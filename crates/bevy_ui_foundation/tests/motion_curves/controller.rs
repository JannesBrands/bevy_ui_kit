//! `AnimationControllerState` tests (found-motion WP-1).
//!
//! Flutter references are to `packages/flutter/lib/src/animation/`
//! (`animation_controller.dart`, `animation.dart`, `animations.dart`)
//! in the Flutter checkout.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::assert_is_empty,
    clippy::panic,
    clippy::cast_precision_loss,
    clippy::unreadable_literal,
    clippy::explicit_iter_loop,
    clippy::float_cmp
)]

use std::time::Duration;

use bevy::app::{App, Update};
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::ecs::query::Changed;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, ResMut};
use bevy::time::{Time, Virtual};
use bevy_ui_foundation::motion::{
    AnimationBehavior, AnimationControllerState, AnimationSimulation, AnimationStatus,
    AnimationStatusChanged, SpringScalar, TimedConfig, TweenAnimationState,
};
use bevy_ui_foundation::{
    EasingCurve, SpringDescription, SpringSimulation, TimedColor, TimedCurve, UiMotionConfig,
};

use super::common;

#[derive(Resource, Default)]
struct StatusLog {
    events: Vec<(Entity, AnimationStatus, AnimationStatus)>,
}

#[derive(Resource, Default)]
struct ValueLog {
    values: Vec<f32>,
}

/// Value observer over `Changed<AnimationControllerState>` (the ECS
/// reading of Flutter's per-tick value listeners, WP-2/ANIM-07).
fn observe_controller_values(
    query: Query<&AnimationControllerState, Changed<AnimationControllerState>>,
    mut log: ResMut<ValueLog>,
) {
    for state in &query {
        log.values.push(state.value());
    }
}

fn controller_app() -> App {
    let mut app = common::test_app();
    // `common::tick` steps beyond Bevy's default 250 ms virtual
    // delta clamp, so raise it like `common::scroll_test_app` does.
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    app.init_resource::<StatusLog>().add_observer(
        |event: On<AnimationStatusChanged>, mut log: ResMut<StatusLog>| {
            log.events
                .push((event.entity, event.previous_status, event.status));
        },
    );
    // Prime the virtual clock so the first `tick` sees its full
    // delta (the first frame otherwise reports a zero delta).
    common::tick(&mut app, 0.0);
    app
}

fn spawn_controller(app: &mut App, state: AnimationControllerState) -> Entity {
    app.world_mut().spawn(state).id()
}

fn controller(app: &App, entity: Entity) -> AnimationControllerState {
    app.world()
        .entity(entity)
        .get::<AnimationControllerState>()
        .unwrap()
        .clone()
}

fn with_controller<R>(
    app: &mut App,
    entity: Entity,
    f: impl FnOnce(&mut AnimationControllerState) -> R,
) -> R {
    let mut entity_mut = app.world_mut().entity_mut(entity);
    let mut component = entity_mut.get_mut::<AnimationControllerState>().unwrap();
    f(&mut component)
}

#[test]
fn controller_status_sequence_dismissed_forward_completed() {
    // Flutter `AnimationController.forward` reports `forward` and
    // switches to `completed` at the upper bound
    // (`animation_controller.dart:470-491,941-944`), starting from
    // `dismissed` at the lower bound.
    let mut app = controller_app();
    let entity = spawn_controller(&mut app, AnimationControllerState::new(1.0));
    common::tick(&mut app, 0.0);
    assert_eq!(
        controller(&app, entity).status(),
        AnimationStatus::Dismissed
    );

    with_controller(&mut app, entity, AnimationControllerState::forward);
    common::tick(&mut app, 0.5);
    let state = controller(&app, entity);
    assert_eq!(state.status(), AnimationStatus::Forward);
    assert!((state.value() - 0.5).abs() < 1e-4, "{}", state.value());
    assert!(state.is_animating());
    assert!(
        state
            .last_elapsed_secs()
            .is_some_and(|elapsed| elapsed > 0.4)
    );

    // Landing exactly on the duration still reports `forward`:
    // `_InterpolationSimulation.isDone` is strict (`t > duration`,
    // `animation_controller.dart:993`; WP-2). The overshooting tick
    // completes the run.
    common::tick(&mut app, 0.5);
    let state = controller(&app, entity);
    assert_eq!(state.status(), AnimationStatus::Forward);
    assert!((state.value() - 1.0).abs() < 1e-4);
    assert!(state.is_animating());

    common::tick(&mut app, 0.01);
    let state = controller(&app, entity);
    assert_eq!(state.status(), AnimationStatus::Completed);
    assert!((state.value() - 1.0).abs() < 1e-4);
    assert!(!state.is_animating());
    assert_eq!(state.velocity(), 0.0);

    let log = &app.world().resource::<StatusLog>().events;
    assert_eq!(
        *log,
        [
            (entity, AnimationStatus::Dismissed, AnimationStatus::Forward),
            (entity, AnimationStatus::Forward, AnimationStatus::Completed),
        ]
    );
}

#[test]
fn controller_proportional_interrupt_takes_remaining_duration() {
    // Interrupting at halfway and reversing reaches the bound in
    // half the full duration (Flutter's remaining-fraction scaling,
    // `animation_controller.dart:660-670`): proportional, not a
    // full restart and not a snap.
    let mut app = controller_app();
    let entity = spawn_controller(&mut app, AnimationControllerState::new(1.0));
    with_controller(&mut app, entity, AnimationControllerState::forward);
    common::tick(&mut app, 0.5);
    assert!((controller(&app, entity).value() - 0.5).abs() < 1e-4);

    with_controller(&mut app, entity, AnimationControllerState::reverse);
    common::tick(&mut app, 0.25);
    let state = controller(&app, entity);
    assert_eq!(state.status(), AnimationStatus::Reverse);
    assert!(
        (state.value() - 0.25).abs() < 1e-4,
        "reverse halfway: {}",
        state.value()
    );
    assert!(state.is_animating(), "must not have snapped at halfway");

    // Exactly at the leg duration the run is still reversing
    // (strict `t > duration` completion, WP-2); overshoot dismisses.
    common::tick(&mut app, 0.25);
    let state = controller(&app, entity);
    assert_eq!(state.status(), AnimationStatus::Reverse);
    assert!(state.value().abs() < 1e-4);

    common::tick(&mut app, 0.01);
    let state = controller(&app, entity);
    assert_eq!(state.status(), AnimationStatus::Dismissed);
    assert!(state.value().abs() < 1e-4);
}

#[test]
fn controller_settled_animate_back_uses_full_proportional_duration() {
    // From the settled (completed) state Flutter scales by the
    // remaining fraction of the *bounds*; a mid-range target takes
    // the matching share of the full duration instead of snapping
    // (`animation_controller.dart:660-670`).
    let mut app = controller_app();
    let entity = spawn_controller(&mut app, AnimationControllerState::new(2.0).with_value(1.0));
    assert_eq!(
        controller(&app, entity).status(),
        AnimationStatus::Completed
    );

    with_controller(&mut app, entity, |state| state.animate_back(0.5));
    common::tick(&mut app, 0.5);
    let state = controller(&app, entity);
    assert!(
        (state.value() - 0.75).abs() < 1e-4,
        "half of the 1 s proportional leg: {}",
        state.value()
    );
    assert!(state.is_animating());

    common::tick(&mut app, 0.5);
    let state = controller(&app, entity);
    assert!((state.value() - 0.5).abs() < 1e-4);
    assert_eq!(
        state.status(),
        AnimationStatus::Reverse,
        "strict completion: t == duration still runs (WP-2)"
    );

    common::tick(&mut app, 0.01);
    let state = controller(&app, entity);
    assert!((state.value() - 0.5).abs() < 1e-4);
    // A finished reverse-direction run reports `dismissed` even
    // mid-range (Flutter `_tick`, `animation_controller.dart:941-944`).
    assert_eq!(state.status(), AnimationStatus::Dismissed);
}

#[test]
fn controller_bounds_scale_and_unbounded_fraction() {
    // Bounds `0..100`: the full run still takes the duration, and
    // targets clamp into the bounds. An unbounded range uses
    // fraction `1.0` (`animation_controller.dart:660-662`).
    let mut app = controller_app();
    let entity = spawn_controller(
        &mut app,
        AnimationControllerState::new(1.0).with_bounds(0.0, 100.0),
    );
    with_controller(&mut app, entity, AnimationControllerState::forward);
    common::tick(&mut app, 0.5);
    assert!((controller(&app, entity).value() - 50.0).abs() < 1e-3);

    let unbounded = spawn_controller(
        &mut app,
        AnimationControllerState::unbounded(1.0).with_value(10.0),
    );
    assert_eq!(
        controller(&app, unbounded).behavior,
        AnimationBehavior::Preserve
    );
    with_controller(&mut app, unbounded, AnimationControllerState::forward);
    assert!(
        !controller(&app, unbounded).is_animating(),
        "forward is a no-op without a finite upper bound"
    );
    with_controller(&mut app, unbounded, |state| state.animate_to(20.0));
    common::tick(&mut app, 0.5);
    assert!((controller(&app, unbounded).value() - 15.0).abs() < 1e-3);
    common::tick(&mut app, 0.5);
    let state = controller(&app, unbounded);
    assert_eq!(
        state.status(),
        AnimationStatus::Forward,
        "strict completion at t == duration (WP-2)"
    );
    common::tick(&mut app, 0.01);
    let state = controller(&app, unbounded);
    assert_eq!(state.status(), AnimationStatus::Completed);
    assert!((state.value() - 20.0).abs() < 1e-3);
}

#[test]
fn controller_repeat_alternates_and_count_terminates() {
    // Flutter `_RepeatingSimulation` (`animation_controller.dart:998-1054`):
    // sweeps alternate with `reverse`, status follows the leg, and
    // `count` iterations terminate on the final leg's end bound.
    // The finish value/status pinned here are the documented WP-2
    // deviation (leg-end landing instead of Flutter's wrap-at-exit):
    // `reverse` with an even count ends at `min`/`dismissed`, where
    // Flutter's exit-tick wrap would read `min`/`completed`
    // (`animation_controller.dart:1029-1053`).
    let mut app = controller_app();
    let entity = spawn_controller(&mut app, AnimationControllerState::new(1.0));
    with_controller(&mut app, entity, |state| {
        state.repeat(0.5, Some(2), true);
    });
    common::tick(&mut app, 0.25);
    let state = controller(&app, entity);
    assert_eq!(state.status(), AnimationStatus::Forward);
    assert!((state.value() - 0.5).abs() < 1e-4);

    common::tick(&mut app, 0.25);
    let state = controller(&app, entity);
    assert_eq!(state.status(), AnimationStatus::Reverse);
    assert!(
        (state.value() - 1.0).abs() < 1e-4,
        "top of leg 1: {}",
        state.value()
    );

    common::tick(&mut app, 0.25);
    let state = controller(&app, entity);
    assert_eq!(state.status(), AnimationStatus::Reverse);
    assert!((state.value() - 0.5).abs() < 1e-4);

    common::tick(&mut app, 0.25);
    let state = controller(&app, entity);
    assert!(!state.is_animating(), "count=2 must terminate");
    assert_eq!(state.status(), AnimationStatus::Dismissed);
    assert!(state.value().abs() < 1e-4);
}

#[test]
fn controller_fling_lands_on_bound() {
    // Flutter `fling` drives the default spring (mass 1, stiffness
    // 500, critically damped) at the bound past the target and
    // lands on the bound (`animation_controller.dart:773-797`).
    let mut app = controller_app();
    let entity = spawn_controller(&mut app, AnimationControllerState::new(1.0).with_value(0.2));
    with_controller(&mut app, entity, |state| state.fling(3.0));
    assert_eq!(controller(&app, entity).status(), AnimationStatus::Forward);
    for _ in 0..200 {
        if !controller(&app, entity).is_animating() {
            break;
        }
        common::tick(&mut app, 0.05);
    }
    let state = controller(&app, entity);
    assert!(!state.is_animating(), "fling must settle");
    assert_eq!(state.status(), AnimationStatus::Completed);
    assert!((state.value() - 1.0).abs() < 1e-6, "{}", state.value());

    // Negative velocity dismisses onto the lower bound.
    with_controller(&mut app, entity, |state| state.fling(-3.0));
    assert_eq!(controller(&app, entity).status(), AnimationStatus::Reverse);
    for _ in 0..200 {
        if !controller(&app, entity).is_animating() {
            break;
        }
        common::tick(&mut app, 0.05);
    }
    let state = controller(&app, entity);
    assert_eq!(state.status(), AnimationStatus::Dismissed);
    assert!(state.value().abs() < 1e-6);

    // The tolerance hook behind the fling done-test
    // (`physics/tolerance.dart:14-24`): infinite velocity tolerance
    // passes at any speed within the distance bound.
    let mut spring = SpringScalar::new(0.995);
    spring.set_target(1.0);
    spring.velocity = 500.0;
    assert!(spring.is_settled_within(0.01, f32::INFINITY));
    assert!(!spring.is_settled_within(0.01, 100.0));
}

#[test]
fn controller_muted_writes_no_values_or_events_but_clock_runs() {
    // Muted (Flutter's muted ticker): no value writes, no status
    // events while muted; the accrued elapsed applies on unmute and
    // the deferred transitions flush in queued order (WP-2).
    let mut app = controller_app();
    let entity = spawn_controller(
        &mut app,
        AnimationControllerState::new(1.0).with_muted(true),
    );
    with_controller(&mut app, entity, AnimationControllerState::forward);
    common::tick(&mut app, 2.0);
    let state = controller(&app, entity);
    assert!(state.value().abs() < 1e-6, "muted must not write values");
    assert!(state.is_animating());
    assert!(
        app.world()
            .resource::<StatusLog>()
            .events
            .iter()
            .all(|(owner, ..)| *owner != entity),
        "muted must not emit events"
    );

    with_controller(&mut app, entity, |state| state.muted = false);
    common::tick(&mut app, 0.1);
    let state = controller(&app, entity);
    assert_eq!(state.status(), AnimationStatus::Completed);
    assert!((state.value() - 1.0).abs() < 1e-4);
    // The queue preserves both transitions in order instead of the
    // former coalesced net change (WP-2, ANIM-07).
    let log = &app.world().resource::<StatusLog>().events;
    assert_eq!(
        *log,
        [
            (entity, AnimationStatus::Dismissed, AnimationStatus::Forward),
            (entity, AnimationStatus::Forward, AnimationStatus::Completed),
        ]
    );
}

#[test]
#[allow(
    deprecated,
    reason = "pins the deprecated TimedConfig->controller curve fallback fields (WP-2)"
)]
fn timed_config_reverse_fields_drive_controller() {
    // `AnimationStyle.reverseCurve`/`reverseDuration` selection
    // (`animation/animation_style.dart:43-50`) and
    // `CurvedAnimation` direction-aware curves
    // (`animation/animations.dart:438-446`) live on `TimedConfig`
    // and feed the controller's deprecated fallback fields.
    let config = TimedConfig::new(1.0, EasingCurve::EaseIn)
        .with_reverse_curve(EasingCurve::EaseOut)
        .with_reverse_duration_secs(0.5)
        .with_behavior(AnimationBehavior::Preserve);
    assert_eq!(config.active_curve(false), EasingCurve::EaseIn);
    assert_eq!(config.active_curve(true), EasingCurve::EaseOut);
    assert_eq!(config.active_duration_secs(false), 1.0);
    assert_eq!(config.active_duration_secs(true), 0.5);
    assert!(
        config.animations_enabled(true),
        "preserve ignores reduced motion"
    );
    assert!(!TimedConfig::new(1.0, EasingCurve::Linear).animations_enabled(true));

    let mut app = controller_app();
    let from_config = AnimationControllerState::from_timed_config(config).with_value(1.0);
    assert_eq!(from_config.reverse_duration_secs, Some(0.5));
    assert_eq!(from_config.reverse_curve, Some(EasingCurve::EaseOut));
    let entity = spawn_controller(&mut app, from_config);
    with_controller(&mut app, entity, AnimationControllerState::reverse);
    // EaseOut at half progress is past halfway, and the 0.5 s
    // reverse duration completes within the next 0.25 s tick.
    common::tick(&mut app, 0.25);
    let state = controller(&app, entity);
    assert!(state.value() < 0.5, "easeOut reverse: {}", state.value());
    common::tick(&mut app, 0.25);
    let state = controller(&app, entity);
    assert_eq!(
        state.status(),
        AnimationStatus::Reverse,
        "strict completion at t == duration (WP-2)"
    );
    common::tick(&mut app, 0.01);
    let state = controller(&app, entity);
    assert_eq!(state.status(), AnimationStatus::Dismissed);
    assert!(state.value().abs() < 1e-4);
}

#[test]
#[allow(
    deprecated,
    reason = "pins resync re-anchoring onto the deprecated fallback curve field (WP-2)"
)]
fn controller_resync_reanchors_timed_run() {
    // Changing the curve field mid-run and resyncing keeps the
    // target and remaining end time (no ticker exists to swap,
    // `animation_controller.dart:338-342`).
    let mut app = controller_app();
    let entity = spawn_controller(&mut app, AnimationControllerState::new(1.0));
    with_controller(&mut app, entity, AnimationControllerState::forward);
    common::tick(&mut app, 0.5);
    with_controller(&mut app, entity, |state| {
        state.curve = EasingCurve::EaseIn;
        state.resync();
    });
    common::tick(&mut app, 0.25);
    let value = controller(&app, entity).value();
    // Linear would read 0.75; easeIn is behind it, still > 0.5.
    assert!(
        (0.55..0.74).contains(&value),
        "resynced easeIn halfway: {value}"
    );
    common::tick(&mut app, 0.25);
    let state = controller(&app, entity);
    assert_eq!(
        state.status(),
        AnimationStatus::Forward,
        "strict completion at t == duration (WP-2)"
    );
    assert!((state.value() - 1.0).abs() < 1e-4);
    common::tick(&mut app, 0.01);
    let state = controller(&app, entity);
    assert_eq!(state.status(), AnimationStatus::Completed);
    assert!((state.value() - 1.0).abs() < 1e-4);
}

#[test]
fn controller_toggle_stop_and_reset() {
    // Flutter: `toggle` reverses when forward-or-completed and
    // forwards otherwise (`animation_controller.dart:532-569`),
    // `stop` freezes value and status (`:886-896`), and `reset`
    // sets the lower bound (`:400-402`).
    let mut app = controller_app();
    let entity = spawn_controller(&mut app, AnimationControllerState::new(1.0));
    with_controller(&mut app, entity, AnimationControllerState::forward);
    common::tick(&mut app, 0.5);

    with_controller(&mut app, entity, AnimationControllerState::stop);
    let state = controller(&app, entity);
    assert!(!state.is_animating());
    assert_eq!(state.status(), AnimationStatus::Forward);
    assert_eq!(state.velocity(), 0.0);
    assert_eq!(state.last_elapsed_secs(), None);
    common::tick(&mut app, 0.5);
    assert!((controller(&app, entity).value() - 0.5).abs() < 1e-4);

    with_controller(&mut app, entity, AnimationControllerState::toggle);
    common::tick(&mut app, 0.25);
    let state = controller(&app, entity);
    assert_eq!(state.status(), AnimationStatus::Reverse);
    assert!((state.value() - 0.25).abs() < 1e-4);
    common::tick(&mut app, 0.25);
    assert_eq!(
        controller(&app, entity).status(),
        AnimationStatus::Reverse,
        "strict completion at t == duration (WP-2)"
    );
    common::tick(&mut app, 0.01);
    assert_eq!(
        controller(&app, entity).status(),
        AnimationStatus::Dismissed
    );

    with_controller(&mut app, entity, AnimationControllerState::toggle);
    common::tick(&mut app, 0.5);
    assert_eq!(controller(&app, entity).status(), AnimationStatus::Forward);

    with_controller(&mut app, entity, AnimationControllerState::reset);
    let state = controller(&app, entity);
    assert!(!state.is_animating());
    assert_eq!(state.status(), AnimationStatus::Dismissed);
    assert!(state.value().abs() < 1e-6);
    common::tick(&mut app, 0.0);

    let log = &app.world().resource::<StatusLog>().events;
    assert_eq!(
        *log,
        [
            (entity, AnimationStatus::Dismissed, AnimationStatus::Forward),
            (entity, AnimationStatus::Forward, AnimationStatus::Reverse),
            (entity, AnimationStatus::Reverse, AnimationStatus::Dismissed),
            (entity, AnimationStatus::Dismissed, AnimationStatus::Forward),
            (entity, AnimationStatus::Forward, AnimationStatus::Dismissed),
        ]
    );
}

#[test]
fn controller_explicit_duration_is_total_not_proportional() {
    // Flutter's `_animateToInternal`: a provided `duration` is the
    // simulation duration verbatim; only the default duration is
    // scaled by the remaining fraction
    // (`animation/animation_controller.dart:642-670`).
    let mut app = controller_app();
    let entity = spawn_controller(&mut app, AnimationControllerState::new(10.0));
    with_controller(&mut app, entity, |state| {
        state.animate_to_with(0.5, 2.0, EasingCurve::Linear);
    });
    common::tick(&mut app, 1.0);
    let state = controller(&app, entity);
    assert_eq!(state.status(), AnimationStatus::Forward);
    assert!(
        (state.value() - 0.25).abs() < 1e-4,
        "half of the explicit 2 s run: {}",
        state.value()
    );
    common::tick(&mut app, 1.0);
    let state = controller(&app, entity);
    assert_eq!(
        state.status(),
        AnimationStatus::Forward,
        "strict completion at t == duration (WP-2)"
    );
    assert!((state.value() - 0.5).abs() < 1e-4);
    common::tick(&mut app, 0.01);
    let state = controller(&app, entity);
    assert_eq!(state.status(), AnimationStatus::Completed);
    assert!((state.value() - 0.5).abs() < 1e-4);

    with_controller(&mut app, entity, |state| {
        state.animate_back_with(0.0, 2.0, EasingCurve::Linear);
    });
    common::tick(&mut app, 1.0);
    let state = controller(&app, entity);
    assert_eq!(state.status(), AnimationStatus::Reverse);
    assert!((state.value() - 0.25).abs() < 1e-4);
    common::tick(&mut app, 1.0);
    assert_eq!(
        controller(&app, entity).status(),
        AnimationStatus::Reverse,
        "strict completion at t == duration (WP-2)"
    );
    common::tick(&mut app, 0.01);
    assert_eq!(
        controller(&app, entity).status(),
        AnimationStatus::Dismissed
    );

    // Already at the target: completes immediately, no run.
    with_controller(&mut app, entity, |state| {
        state.animate_back_with(0.0, 2.0, EasingCurve::Linear);
    });
    let state = controller(&app, entity);
    assert!(!state.is_animating());
    assert_eq!(state.status(), AnimationStatus::Dismissed);
    assert!(state.value().abs() < 1e-6);
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "underdamped fling spring")]
fn controller_fling_with_underdamped_spring_clamps_and_lands() {
    // Flutter asserts `fling` springs are not underdamped
    // (`animation/animation_controller.dart:789-794`); debug builds
    // keep that contract as a `debug_assert!` (WP-2, ANIM-06).
    let mut app = controller_app();
    let entity = spawn_controller(&mut app, AnimationControllerState::new(1.0).with_value(0.2));
    with_controller(&mut app, entity, |state| {
        state.fling_with_spring(3.0, 1.0, 500.0, 0.0);
    });
}

#[cfg(not(debug_assertions))]
#[test]
fn controller_fling_with_underdamped_spring_clamps_and_lands() {
    // Release fallback (WP-2, ANIM-06): the damping is raised to
    // critical instead of being rejected, and the flight still
    // lands monotonically on the bound.
    let mut app = controller_app();
    let entity = spawn_controller(&mut app, AnimationControllerState::new(1.0).with_value(0.2));
    with_controller(&mut app, entity, |state| {
        state.fling_with_spring(3.0, 1.0, 500.0, 0.0);
    });
    let mut previous = 0.2;
    for _ in 0..200 {
        if !controller(&app, entity).is_animating() {
            break;
        }
        common::tick(&mut app, 0.05);
        let value = controller(&app, entity).value();
        assert!(value >= previous - 1e-6, "oscillated backwards: {value}");
        previous = value;
    }
    let state = controller(&app, entity);
    assert!(!state.is_animating(), "fling must settle");
    assert_eq!(state.status(), AnimationStatus::Completed);
    assert!((state.value() - 1.0).abs() < 1e-6);
}

#[test]
fn timed_proportional_retargets_use_immutable_full_duration() {
    // Completed 0 -> 100 over 1 s, proportional back to 0 takes
    // the full second scaled by the remaining bounds fraction
    // (here the leg range) — no settled snap
    // (`animation_controller.dart:660-670`).
    let mut curve = TimedCurve::new(0.0, 100.0, 1.0, EasingCurve::Linear);
    let _ = curve.step(1.0, false);
    assert!(curve.is_complete());
    curve.set_target_proportional(0.0);
    assert!(!curve.is_complete(), "settled retarget must not snap");
    assert!((curve.duration_secs - 1.0).abs() < 1e-6);
    let _ = curve.step(0.5, false);
    assert!((curve.value() - 50.0).abs() < 1e-4);

    // A settled-at curve (`from == to`) has no range: full duration
    // instead of the former immediate completion.
    let mut settled = TimedCurve::new(50.0, 50.0, 2.0, EasingCurve::Linear);
    settled.set_target_proportional(100.0);
    assert!(!settled.is_complete());
    assert!((settled.duration_secs - 2.0).abs() < 1e-6);
    assert!((settled.full_duration_secs - 2.0).abs() < 1e-6);
    let _ = settled.step(1.0, false);
    assert!((settled.value() - 75.0).abs() < 1e-4);

    // `set_target` after a proportional leg restarts at the full
    // duration again.
    let mut curve = TimedCurve::new(0.0, 100.0, 1.0, EasingCurve::Linear);
    let _ = curve.step(0.5, false);
    curve.set_target_proportional(0.0);
    assert!((curve.duration_secs - 0.5).abs() < 1e-6);
    curve.set_target(100.0);
    assert!(
        (curve.duration_secs - 1.0).abs() < 1e-6,
        "full restart: {}",
        curve.duration_secs
    );
}

#[test]
fn timed_color_proportional_retarget_never_shrinks_full_duration() {
    // The former `duration_secs *= ratio` compounded on every
    // retarget; proportional durations now always derive from the
    // immutable full duration.
    let mut color = TimedColor::new(Color::BLACK, Color::WHITE, 1.0, EasingCurve::Linear);
    let _ = color.step(0.5, false);
    color.set_target_proportional(Color::BLACK);
    assert!((color.duration_secs - 0.5).abs() < 1e-6);
    assert!((color.full_duration_secs - 1.0).abs() < 1e-6);

    let _ = color.step(0.25, false);
    assert!((color.value().to_srgba().red - 0.25).abs() < 1e-3);
    color.set_target_proportional(Color::BLACK);
    assert!(
        (color.duration_secs - 0.5).abs() < 1e-6,
        "second proportional retarget must not shrink again: {}",
        color.duration_secs
    );
    assert!((color.full_duration_secs - 1.0).abs() < 1e-6);
    let _ = color.step(0.5, false);
    assert!(color.is_complete());
    assert!(color.value().to_srgba().red.abs() < 1e-3);
}

#[test]
fn tween_animation_proportional_uses_old_range_before_rebasing() {
    // Flutter proportional duration from the interrupted tween's
    // range (`animation_controller.dart:660-670`); rebasing first
    // made the former implementation always take the full duration.
    let mut state = TweenAnimationState::new(0.0, 100.0, 1.0, EasingCurve::Linear);
    let _ = state.timed.step(0.5, false);
    assert!((state.value() - 50.0).abs() < 1e-4);
    state.set_end_proportional(0.0);
    assert!(
        (state.timed.duration_secs - 0.5).abs() < 1e-6,
        "halfway back takes half the duration: {}",
        state.timed.duration_secs
    );
    assert!((state.timed.full_duration_secs - 1.0).abs() < 1e-6);
    assert!((state.tween.begin - 50.0).abs() < 1e-4);

    // `begin == end` starts completed and never animates
    // (`widgets/tween_animation_builder.dart:124-131`).
    let settled = TweenAnimationState::new(5.0, 5.0, 1.0, EasingCurve::Linear);
    assert!(settled.timed.is_complete());
    assert!((settled.value() - 5.0).abs() < 1e-6);
}

#[test]
fn controller_status_queue_reports_forward_then_completed_in_one_step() {
    // WP-2/ANIM-07: a run that starts and finishes inside a single
    // step reports every transition in order (Flutter notifies
    // `forward` at start and `completed` at the finishing tick,
    // `animation/animation_controller.dart:862-865,940-947`) instead
    // of one coalesced dismissed->completed net change.
    let mut app = controller_app();
    let entity = spawn_controller(&mut app, AnimationControllerState::new(1.0));
    common::tick(&mut app, 0.0);
    with_controller(&mut app, entity, AnimationControllerState::forward);
    common::tick(&mut app, 2.0);
    let state = controller(&app, entity);
    assert_eq!(state.status(), AnimationStatus::Completed);
    let log = &app.world().resource::<StatusLog>().events;
    assert_eq!(
        *log,
        [
            (entity, AnimationStatus::Dismissed, AnimationStatus::Forward),
            (entity, AnimationStatus::Forward, AnimationStatus::Completed),
        ]
    );
}

#[test]
fn controller_value_changes_observe_through_changed_filter() {
    // WP-2/ANIM-07: per-tick value observation is the Bevy
    // `Changed<AnimationControllerState>` filter over the stepped
    // component (Flutter's value listeners fire every tick,
    // `animation/animation_controller.dart:946`).
    let mut app = controller_app();
    app.init_resource::<ValueLog>()
        .add_systems(Update, observe_controller_values);
    let entity = spawn_controller(&mut app, AnimationControllerState::new(1.0));
    with_controller(&mut app, entity, AnimationControllerState::forward);
    common::tick(&mut app, 0.5);
    common::tick(&mut app, 0.5);
    common::tick(&mut app, 0.01);
    // One extra frozen frame so the observer sees the completion
    // frame regardless of intra-schedule system order.
    common::tick(&mut app, 0.0);

    let values = &app.world().resource::<ValueLog>().values;
    assert!(
        values.iter().any(|value| (value - 0.5).abs() < 1e-4),
        "observer saw the halfway value: {values:?}"
    );
    assert!(
        values
            .last()
            .is_some_and(|value| (value - 1.0).abs() < 1e-4),
        "observer saw the final value: {values:?}"
    );
    assert!(values.len() >= 2, "per-tick values recorded: {values:?}");
}

#[test]
fn controller_repeat_period_is_not_scaled_by_reduced_motion() {
    // WP-2/ANIM-05 through the real step system: with reduced
    // motion on (Scale style), an endless repeat still sweeps at
    // its own period (`_RepeatingSimulation` carries no scale,
    // `animation/animation_controller.dart:998-1054`).
    let mut app = controller_app();
    app.world_mut()
        .resource_mut::<UiMotionConfig>()
        .reduced_motion = true;
    let entity = spawn_controller(&mut app, AnimationControllerState::new(1.0));
    with_controller(&mut app, entity, |state| {
        state.repeat(1.0, None, false);
    });
    common::tick(&mut app, 0.25);
    let state = controller(&app, entity);
    assert!(
        (state.value() - 0.25).abs() < 1e-4,
        "unscaled period quarter: {}",
        state.value()
    );
    assert!(state.is_animating(), "endless repeat must not terminate");
    common::tick(&mut app, 0.25);
    let state = controller(&app, entity);
    assert!((state.value() - 0.5).abs() < 1e-4);
    assert!(state.is_animating());
}

#[test]
fn controller_spring_simulation_settles_and_reports_completion() {
    // WP-2/ANIM-04+07 through the step system: an external spring
    // simulation drives the controller (`animateWith`,
    // `animation/animation_controller.dart:821-830`) and its settle
    // raises `AnimatedPrimitiveCompleted` once.
    // WP-23-2/ANIM-03: the motion-layer `SpringSimulation` carries the
    // controller-unit default tolerance (±0.001) itself — no manual
    // tightening away from the scroll default (1px/20px/s, which would
    // call a 0..=1 spring done immediately) is needed any more.
    let mut app = super::motion_test_app();
    let spring = SpringSimulation::new(SpringDescription::DEFAULT, 0.0, 1.0, 0.0);
    let mut state = AnimationControllerState::new(1.0);
    state.animate_with(AnimationSimulation::spring(spring));
    let entity = app.world_mut().spawn(state).id();

    for _ in 0..300 {
        if controller(&app, entity).status() == AnimationStatus::Completed {
            break;
        }
        app.update();
    }
    let state = controller(&app, entity);
    assert_eq!(state.status(), AnimationStatus::Completed);
    assert!(!state.is_animating());
    assert!((state.value() - 1.0).abs() < 1e-3, "{}", state.value());

    let completions = &app.world().resource::<super::CompletionLog>().events;
    assert_eq!(
        completions.iter().filter(|owner| **owner == entity).count(),
        1,
        "spring settle reports completion exactly once: {completions:?}"
    );
}
