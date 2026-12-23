//! Step system applying explicit fade, slide and scale transition bindings.

use super::super::animation_handle::{
    AnimationValue, FadeTransition, ScaleTransition, SlideTransition,
};
use super::super::cross_fade_size::CrossFadeLayer;
use super::super::opacity_visibility::{AnimatedOpacityState, AnimatedVisibilityState};
use crate::core::UiStyle;
use crate::display::UiOpacity;
use crate::layout::TickerGate;
use crate::numeric::{finite_or, percent_translation};
use bevy::ecs::entity::Entity;
use bevy::ecs::query::Without;
use bevy::ecs::system::{Local, ParamSet, Query};
use bevy::math::Vec2;
use bevy::ui::UiTransform;
use std::cmp::Ordering;
use std::collections::HashMap;

/// Writes the explicitly driven [`FadeTransition`] / [`SlideTransition`] /
/// [`ScaleTransition`] bindings from their [`AnimationValue`] handles
/// into [`UiOpacity`] / [`UiTransform`] every frame (Flutter's
/// `*Transition` widgets rebuilding from their `Animation`,
/// `widgets/transitions.dart:190,350,588`).
///
/// Handle values are snapshotted first so no two query borrows overlap.
/// Writes are change-guarded, so a settled node stays
/// change-detection-idle. A missing handle entity (despawned or never
/// spawned) leaves the node's property untouched, as does removing the
/// binding component — removal stops updates.
///
/// Local exclusions: the fade query excludes `AnimatedOpacityState` /
/// `AnimatedVisibilityState` / `CrossFadeLayer` because those own the
/// same [`UiOpacity`] component (single owner, mirroring
/// `step_opacities_system`).
///
/// Slide/scale write disjoint `UiTransform` fields; co-locating them
/// with their implicit counterparts (`AnimatedSlide` / `AnimatedScale`)
/// on one node is unsupported (last writer wins per frame order).
///
/// `TickerMode` gate (WP-26-4/C-L16, muted accrual WP-27-3/ANIM-15):
/// a binding node under a disabled gate is not written at all, even
/// when its handle value moved.
///
/// Bindings carry no clock of their own: the handle's source accrued
/// while gated and itself jumps on resume, and a manually moved handle
/// lands on the node in one step when the gate re-opens, rather than
/// tracking live while hidden.
pub(crate) fn step_transitions_system(
    mut queries: ParamSet<(
        Query<
            (Entity, &FadeTransition, &mut UiOpacity),
            (
                Without<AnimatedOpacityState>,
                Without<AnimatedVisibilityState>,
                Without<CrossFadeLayer>,
            ),
        >,
        Query<(Entity, &SlideTransition, &mut UiTransform)>,
        Query<(Entity, &ScaleTransition, &mut UiTransform)>,
        Query<(Entity, &AnimationValue<f32>)>,
        Query<(Entity, &AnimationValue<Vec2>)>,
    )>,
    mut scalars: Local<HashMap<Entity, f32>>,
    mut offsets: Local<HashMap<Entity, Vec2>>,
    ticker_gate: TickerGate,
) {
    // Reused `Local` snapshots (cleared per frame) instead of
    // allocating two `Vec`s and linearly scanning them per binding.
    scalars.clear();
    for (entity, handle) in queries.p3().iter() {
        scalars.insert(entity, handle.value);
    }
    offsets.clear();
    for (entity, handle) in queries.p4().iter() {
        offsets.insert(entity, handle.value);
    }
    let scalar_of = |animation: Entity| scalars.get(&animation).copied();

    for (entity, binding, mut opacity) in queries.p0().iter_mut() {
        if !ticker_gate.allows(entity) {
            continue;
        }
        if let Some(value) = scalar_of(binding.animation) {
            let next = UiStyle::sanitize_opacity(value);
            if opacity.0.total_cmp(&next) != Ordering::Equal {
                opacity.0 = next;
            }
        }
    }
    for (entity, binding, mut transform) in queries.p1().iter_mut() {
        if !ticker_gate.allows(entity) {
            continue;
        }
        if let Some(offset) = offsets.get(&binding.animation).copied() {
            let next =
                percent_translation(finite_or(offset.x, 0.0), finite_or(offset.y, 0.0)).translation;
            if transform.translation.x != next.x || transform.translation.y != next.y {
                transform.translation = next;
            }
        }
    }
    for (entity, binding, mut transform) in queries.p2().iter_mut() {
        if !ticker_gate.allows(entity) {
            continue;
        }
        if let Some(value) = scalar_of(binding.animation)
            && value.is_finite()
            && (transform.scale.x.total_cmp(&value) != Ordering::Equal
                || transform.scale.y.total_cmp(&value) != Ordering::Equal)
        {
            transform.scale = Vec2::splat(value);
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::drop_non_drop,
    reason = "inline tests assert on the fixture entities they spawned; drop(commands) ends the spawn borrow before flushing"
)]
mod tests {
    use super::step_transitions_system;
    use crate::UiFoundationPlugin;
    use crate::display::UiOpacity;
    use crate::motion::animation_handle::{
        AnimationValue, FadeTransition, ScaleTransition, SlideTransition,
        register_animation_value_system,
    };
    use crate::motion::controller::{
        AnimationControllerState, AnimationStatus, AnimationStatusChanged,
    };
    use crate::motion::curve::EasingCurve;
    use bevy::MinimalPlugins;
    use bevy::app::{App, Update};
    use bevy::ecs::entity::Entity;
    use bevy::ecs::observer::On;
    use bevy::ecs::resource::Resource;
    use bevy::ecs::system::ResMut;
    use bevy::math::Vec2;
    use bevy::time::{TimeUpdateStrategy, Virtual};
    use bevy::ui::{Node, UiTransform, Val};
    use std::time::Duration;

    #[derive(Resource, Default)]
    struct StatusLog {
        events: Vec<(Entity, AnimationStatus, AnimationStatus)>,
    }

    /// Plugin app plus host-registered generic steppers for `f32`/`Vec2`
    /// (the plugin itself registers none, per WP-13), a status observer,
    /// and a manually driven clock primed against the empty world.
    fn transition_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, UiFoundationPlugin));
        let _ = register_animation_value_system::<f32>(&mut app);
        let _ = register_animation_value_system::<Vec2>(&mut app);
        app.init_resource::<StatusLog>()
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
        app.world_mut()
            .resource_mut::<bevy::time::Time<Virtual>>()
            .set_max_delta(Duration::from_secs(60));
        app.add_observer(
            |event: On<AnimationStatusChanged>, mut log: ResMut<StatusLog>| {
                log.events
                    .push((event.entity, event.previous_status, event.status));
            },
        );
        app.update();
        app
    }

    /// One frame at `secs`, then a frozen frame so handle/transition
    /// propagation settles regardless of intra-schedule system order.
    fn tick(app: &mut App, secs: f32) {
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
            secs,
        )));
        app.update();
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
        app.update();
    }

    fn forward(app: &mut App, controller: Entity) {
        app.world_mut()
            .get_mut::<AnimationControllerState>(controller)
            .expect("controller")
            .forward();
    }

    fn percent(value: Val) -> f32 {
        match value {
            Val::Percent(p) => p,
            other => panic!("expected Val::Percent, got {other:?}"),
        }
    }

    fn assert_status_event(
        app: &App,
        entity: Entity,
        previous_status: AnimationStatus,
        status: AnimationStatus,
    ) {
        let log = app.world().resource::<StatusLog>();
        assert!(
            log.events.contains(&(entity, previous_status, status)),
            "expected ({entity:?}, {previous_status:?}, {status:?}) in {:?}",
            log.events
        );
    }

    /// Spawns the fade/scale/slide fixture of
    /// `bound_fade_and_scale_follow_controller_...` and forwards both
    /// controllers. Returns `(fade_node, scale_node, slide_node,
    /// fade_handle, scale_handle)`.
    fn spawn_fade_scale_slide(app: &mut App) -> (Entity, Entity, Entity, Entity, Entity) {
        let mut commands = app.world_mut().commands();
        let fade_controller = commands.spawn(AnimationControllerState::new(1.0)).id();
        let fade_handle = commands
            .spawn(AnimationValue::new(0.0, 1.0, fade_controller))
            .id();
        let fade_node = commands
            .spawn((
                FadeTransition::new(fade_handle),
                UiOpacity(1.0),
                Node::default(),
            ))
            .id();
        // Decelerate(0.5) = 0.75 exactly (Flutter Curves.decelerate,
        // animation/curves.dart): scale 0.5 -> 1.5 lands at 1.25.
        let scale_controller = commands.spawn(AnimationControllerState::new(1.0)).id();
        let scale_handle = commands
            .spawn(AnimationValue::new(0.5, 1.5, scale_controller))
            .id();
        let scale_node = commands
            .spawn((
                ScaleTransition::new(scale_handle),
                UiTransform::default(),
                Node::default(),
            ))
            .id();
        // Externally driven handle (no controller): the WP-13
        // acceptance shape — setting the value moves the node.
        let slide_handle = commands
            .spawn(AnimationValue::manual(Vec2::new(0.25, -0.5)))
            .id();
        let slide_node = commands
            .spawn((
                SlideTransition::new(slide_handle),
                UiTransform::default(),
                Node::default(),
            ))
            .id();
        drop(commands);
        app.world_mut().flush();
        forward(app, fade_controller);
        // Per-call Decelerate curve (WP-2/ANIM-03) instead of the
        // deprecated controller curve field.
        app.world_mut()
            .get_mut::<AnimationControllerState>(scale_controller)
            .expect("scale controller")
            .animate_to_with(1.0, 1.0, EasingCurve::Decelerate);
        (fade_node, scale_node, slide_node, fade_handle, scale_handle)
    }

    #[test]
    fn bound_fade_and_scale_follow_controller_manually_driven_slide_moves_node() {
        let mut app = transition_app();
        let (fade_node, scale_node, slide_node, fade_handle, scale_handle) =
            spawn_fade_scale_slide(&mut app);

        tick(&mut app, 0.5);

        let opacity = app.world().get::<UiOpacity>(fade_node).expect("opacity").0;
        assert!(
            (opacity - 0.5).abs() < 1e-6,
            "linear fade halfway: {opacity}"
        );
        let scale = app
            .world()
            .get::<UiTransform>(scale_node)
            .expect("transform")
            .scale;
        assert!((scale.x - 1.25).abs() < 1e-6, "decelerate scale: {scale:?}");
        assert!((scale.y - 1.25).abs() < 1e-6, "uniform scale: {scale:?}");
        let translation = app
            .world()
            .get::<UiTransform>(slide_node)
            .expect("transform")
            .translation;
        assert!((percent(translation.x) - 25.0).abs() < 1e-6);
        assert!((percent(translation.y) + 50.0).abs() < 1e-6);

        // Status events fire on the handle entities, not only the controllers.
        assert_status_event(
            &app,
            fade_handle,
            AnimationStatus::Dismissed,
            AnimationStatus::Forward,
        );
        assert_status_event(
            &app,
            scale_handle,
            AnimationStatus::Dismissed,
            AnimationStatus::Forward,
        );

        // 0.51 s overshoots the 1 s run: controller completion is
        // strict (t > duration, WP-2), so the completed status only
        // reports on an overshooting tick.
        tick(&mut app, 0.51);
        let opacity = app.world().get::<UiOpacity>(fade_node).expect("opacity").0;
        assert!(
            (opacity - 1.0).abs() < 1e-6,
            "fade completes at 1.0: {opacity}"
        );
        let scale = app
            .world()
            .get::<UiTransform>(scale_node)
            .expect("transform")
            .scale;
        assert!((scale.x - 1.5).abs() < 1e-6, "scale completes: {scale:?}");
        assert_status_event(
            &app,
            fade_handle,
            AnimationStatus::Forward,
            AnimationStatus::Completed,
        );
    }

    #[test]
    fn bound_slide_follows_controller_and_removal_stops_updates() {
        let mut app = transition_app();
        let (slide_node, bound_handle, fade_node, manual_handle) = {
            let mut commands = app.world_mut().commands();
            let controller = commands.spawn(AnimationControllerState::new(1.0)).id();
            let bound_handle = commands
                .spawn(AnimationValue::new(
                    Vec2::ZERO,
                    Vec2::new(2.0, -1.0),
                    controller,
                ))
                .id();
            let slide_node = commands
                .spawn((
                    SlideTransition::new(bound_handle),
                    UiTransform::default(),
                    Node::default(),
                ))
                .id();
            let manual_handle = commands.spawn(AnimationValue::manual(0.25)).id();
            let fade_node = commands
                .spawn((
                    FadeTransition::new(manual_handle),
                    UiOpacity(1.0),
                    Node::default(),
                ))
                .id();
            drop(commands);
            app.world_mut().flush();
            forward(&mut app, controller);
            (slide_node, bound_handle, fade_node, manual_handle)
        };

        // Quarter of a linear 1 s run: (2, -1) * 0.25 = (0.5, -0.25),
        // written as fractional translation percentages (50, -25).
        tick(&mut app, 0.25);
        let translation = app
            .world()
            .get::<UiTransform>(slide_node)
            .expect("transform")
            .translation;
        assert!((percent(translation.x) - 50.0).abs() < 1e-6);
        assert!((percent(translation.y) + 25.0).abs() < 1e-6);
        let log = app.world().resource::<StatusLog>();
        assert!(
            log.events.contains(&(
                bound_handle,
                AnimationStatus::Dismissed,
                AnimationStatus::Forward
            )),
            "slide handle events: {:?}",
            log.events
        );

        // Removing the binding stops writes even though the handle moves.
        app.world_mut()
            .entity_mut(slide_node)
            .remove::<SlideTransition>();
        tick(&mut app, 0.25);
        let translation = app
            .world()
            .get::<UiTransform>(slide_node)
            .expect("transform")
            .translation;
        assert!(
            (percent(translation.x) - 50.0).abs() < 1e-6,
            "binding removed"
        );

        // Despawning the source handle stops writes the same way.
        assert!((app.world().get::<UiOpacity>(fade_node).expect("opacity").0 - 0.25).abs() < 1e-6);
        app.world_mut().despawn(manual_handle);
        app.world_mut().flush();
        tick(&mut app, 0.1);
        assert!((app.world().get::<UiOpacity>(fade_node).expect("opacity").0 - 0.25).abs() < 1e-6);
    }

    #[test]
    fn transition_system_runs_without_registered_stepper_for_manual_handles() {
        // Manual handles need no stepper writes; the plugin-chain
        // transition system alone still applies their values.
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_systems(Update, step_transitions_system);
        let (node, handle) = {
            let mut commands = app.world_mut().commands();
            let handle = commands
                .spawn(AnimationValue::manual(Vec2::new(1.0, 0.5)))
                .id();
            let node = commands
                .spawn((
                    SlideTransition::new(handle),
                    UiTransform::default(),
                    Node::default(),
                ))
                .id();
            app.world_mut().flush();
            (node, handle)
        };
        app.update();
        let translation = app
            .world()
            .get::<UiTransform>(node)
            .expect("transform")
            .translation;
        assert!((percent(translation.x) - 100.0).abs() < 1e-6);
        assert!((percent(translation.y) - 50.0).abs() < 1e-6);
        let _ = handle;
    }
}
