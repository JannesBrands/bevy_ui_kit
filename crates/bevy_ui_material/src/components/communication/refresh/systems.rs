//! Refresh indicator frame systems: advance, emit requests, sync nodes.

use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::{With, Without};
use bevy::ecs::system::{Commands, Local, Query, Res};
use bevy::math::Vec2;
use bevy::prelude::Visibility;
use bevy::time::Time;
use bevy::ui::{Node, UiTransform, Val};
use bevy_ui_foundation::UiOpacity;

use super::geometry::refresh_clip_height_dp;
use super::spawn::{Md3RefreshClipNode, Md3RefreshIndicatorNode, Md3RefreshRingNode};
use super::state::{Md3RefreshIndicatorState, Md3RefreshRequested};
use crate::effects::circular_arc::Md3CircularArcPaint;
use crate::foundations::theme::Md3Theme;

/// Advances every refresh indicator's snap, spin, done, and cancel animations.
///
/// Reduced Motion freezes the indeterminate phase and snaps the transitions
/// to their end states. Missing [`Time`] and [`Md3Theme`] resources are
/// tolerated so the system runs headless.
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
/// [`Local`] so each pull triggers the event exactly once. An indicator
/// that leaves the refreshing state is forgotten and can report again.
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

/// Resolves the state for a painted node by walking up its ancestors.
///
/// The spawned surface carries the state; older hand-spawned previews put
/// it on a parent instead. Returns `None` without a state ancestor.
fn state_ancestor<'a>(
    mut entity: Entity,
    indicators: &'a Query<&Md3RefreshIndicatorState>,
    parents: &Query<&ChildOf>,
) -> Option<&'a Md3RefreshIndicatorState> {
    for _ in 0..8 {
        if let Ok(state) = indicators.get(entity) {
            return Some(state);
        }
        entity = parents.get(entity).ok()?.parent();
    }
    None
}

/// Mirrors clip height, scale, visibility, and arc paint onto the nodes.
///
/// The clip box height is `(displacement + 49) * position_factor` at the
/// edge offset; the circle itself stays opaque and hangs at its bottom
/// edge. The surface scale is the `done` scale-out. The arc paint follows
/// [`Md3RefreshIndicatorState::arc_paint`].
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
            Without<Md3RefreshClipNode>,
        ),
    >,
    mut clips: Query<&mut Node, With<Md3RefreshClipNode>>,
    mut rings: Query<
        (&ChildOf, &mut Md3CircularArcPaint),
        (
            With<Md3RefreshRingNode>,
            Without<Md3RefreshIndicatorNode>,
            Without<Md3RefreshClipNode>,
        ),
    >,
    parents: Query<&ChildOf>,
    indicators: Query<&Md3RefreshIndicatorState>,
) {
    for (entity, child, mut transform, mut opacity, mut visibility) in &mut surfaces {
        let Some(indicator) = state_ancestor(entity, &indicators, &parents) else {
            continue;
        };
        // Clip box: surface -> clip (parent). A hand-spawned surface without
        // a clip parent simply keeps its authored placement.
        if let Ok(mut clip) = clips.get_mut(child.parent()) {
            let height = refresh_clip_height_dp(
                indicator.displacement_dp,
                indicator.position_factor() / 1.5,
            );
            let next_height = Val::Px(height);
            if clip.height != next_height {
                clip.height = next_height;
            }
            let next_top = Val::Px(indicator.edge_offset_dp);
            if clip.top != next_top {
                clip.top = next_top;
            }
        }
        let next_scale = Vec2::splat(indicator.painted_scale_factor());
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

    for (child, mut paint) in &mut rings {
        let Some(indicator) = state_ancestor(child.parent(), &indicators, &parents) else {
            continue;
        };
        let next = indicator.arc_paint();
        if *paint != next {
            *paint = next;
        }
    }
}
