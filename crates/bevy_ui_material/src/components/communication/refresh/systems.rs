//! Refresh indicator frame systems: advance, emit requests, sync nodes.

use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::{With, Without};
use bevy::ecs::system::{Commands, Local, Query, Res};
use bevy::math::Rot2;
use bevy::prelude::Visibility;
use bevy::time::Time;
use bevy::ui::{UiTransform, Val2};
use bevy_ui_foundation::UiOpacity;

use super::geometry::REFRESH_INDICATOR_SIZE_DP;
use super::spawn::{Md3RefreshArrowNode, Md3RefreshIndicatorNode, Md3RefreshRingNode};
use super::state::{Md3RefreshIndicatorState, Md3RefreshRequested};
use crate::foundations::theme::Md3Theme;

/// Advances every refresh indicator's snap, spin, done, and cancel animations.
///
/// Reduced Motion freezes the spin at its current angle and snaps the
/// transitions to their end states. Missing [`Time`] and [`Md3Theme`]
/// resources are tolerated so the system runs headless.
pub fn advance_refresh_indicators_system(
    time: Option<Res<Time>>,
    theme: Option<Res<Md3Theme>>,
    mut indicators: Query<&mut Md3RefreshIndicatorState>,
) {
    let delta_secs = time.as_ref().map_or(0.0, |time| time.delta_secs());
    let reduced_motion = theme.as_ref().is_some_and(|theme| theme.reduced_motion);
    for mut indicator in &mut indicators {
        // Advance on a plain copy: calling `advance` through `&mut`
        // marks the component even for an idle phase that rewrites
        // the same fields (or none), so a resting indicator stayed
        // changed on every frame.
        let current: &Md3RefreshIndicatorState = &indicator;
        let mut next = current.clone();
        next.advance(delta_secs, reduced_motion);
        indicator.set_if_neq(next);
    }
}

/// Emits [`Md3RefreshRequested`] when an indicator enters the refreshing state.
///
/// The system keeps the set of indicators it has already reported in a
/// [`Local`] so each pull triggers the event exactly once, mirroring Flutter's
/// single `onRefresh` call per armed gesture. An indicator that leaves the
/// refreshing state is forgotten and can report the next pull.
pub fn emit_refresh_requests_system(
    indicators: Query<(Entity, &Md3RefreshIndicatorState)>,
    mut reported: Local<Vec<Entity>>,
    mut commands: Commands,
) {
    let mut refreshing = Vec::with_capacity(reported.len());
    for (entity, indicator) in &indicators {
        if !indicator.is_refreshing() {
            continue;
        }
        refreshing.push(entity);
        if !reported.contains(&entity) {
            commands.trigger(Md3RefreshRequested { entity });
        }
    }
    *reported = refreshing;
}

/// Mirrors position, opacity, scale, and spin onto the painted refresh nodes.
///
/// Travel follows [`Md3RefreshIndicatorState::position_factor`] (overshooting
/// to `1.5 × displacement` at the arm point, resting at `1.0 ×` after the
/// snap), opacity follows [`Md3RefreshIndicatorState::painted_opacity`], and
/// the surface scale follows the `done` scale-out.
///
/// The ring rotates by the preserved spin angle, and the arrowhead container
/// scales by [`Md3RefreshIndicatorState::arrowhead_scale`] so the triangle
/// grows with the pull exactly like Flutter's `Interval(0.1, 0.33)`
/// arrowhead.
pub fn sync_refresh_indicator_nodes_system(
    mut surfaces: Query<
        (
            Entity,
            &ChildOf,
            &mut UiTransform,
            &mut UiOpacity,
            &mut Visibility,
        ),
        (
            With<Md3RefreshIndicatorNode>,
            Without<Md3RefreshRingNode>,
            Without<Md3RefreshArrowNode>,
        ),
    >,
    mut rings: Query<
        (&ChildOf, &mut UiTransform, &mut Visibility),
        (
            With<Md3RefreshRingNode>,
            Without<Md3RefreshIndicatorNode>,
            Without<Md3RefreshArrowNode>,
        ),
    >,
    mut arrows: Query<(&ChildOf, &mut UiTransform), With<Md3RefreshArrowNode>>,
    parents: Query<&ChildOf>,
    indicators: Query<&Md3RefreshIndicatorState>,
) {
    for (entity, child, mut transform, mut opacity, mut visibility) in &mut surfaces {
        // The spawned surface owns the state itself; a host that wraps it in an
        // extra entity can also put the state on the parent.
        let Ok(indicator) = indicators
            .get(entity)
            .or_else(|_| indicators.get(child.parent()))
        else {
            continue;
        };
        let travel = indicator.displacement_dp * indicator.position_factor();
        let edge = indicator.edge_offset_dp;
        let next = Val2::px(0.0, travel - REFRESH_INDICATOR_SIZE_DP - edge);
        if transform.translation != next {
            transform.translation = next;
        }
        let next_scale = bevy::math::Vec2::splat(indicator.painted_scale_factor());
        if transform.scale != next_scale {
            transform.scale = next_scale;
        }
        let next_opacity = indicator.painted_opacity();
        if (opacity.0 - next_opacity).abs() > f32::EPSILON {
            opacity.0 = next_opacity;
        }
        let next_visibility = if indicator.is_painted() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != next_visibility {
            *visibility = next_visibility;
        }
    }

    for (child, mut transform, mut visibility) in &mut rings {
        // The ring is a direct child of the surface that owns the state.
        let Ok(indicator) = indicators.get(child.parent()) else {
            continue;
        };
        let scale = 0.3f32.mul_add(indicator.painted_opacity(), 0.7);
        let next_scale = bevy::math::Vec2::splat(scale);
        if transform.scale != next_scale {
            transform.scale = next_scale;
        }
        let rotation = Rot2::radians(indicator.spin_radians);
        if transform.rotation != rotation {
            transform.rotation = rotation;
        }
        let next_visibility = if indicator.is_painted() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != next_visibility {
            *visibility = next_visibility;
        }
    }

    for (child, mut transform) in &mut arrows {
        // arrow -> ring -> surface, which owns the state. Hand-spawned
        // previews without a state ancestor keep their spawn transform.
        let Ok(ring) = parents.get(child.parent()) else {
            continue;
        };
        let Ok(indicator) = indicators.get(ring.parent()) else {
            continue;
        };
        let next_scale = bevy::math::Vec2::splat(indicator.arrowhead_scale());
        if transform.scale != next_scale {
            transform.scale = next_scale;
        }
    }
}
