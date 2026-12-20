//! WP-6 arena-lite gesture tests: pending tap-down, held single tap /
//! double-tap suppression, long-press move/up lifecycle, primary-pointer
//! guarding, secondary/tertiary sub-states, hover suppression, childless
//! hit-test default, and picking-settings sync.
//!
//! Flutter references: `gestures/constants.dart:14` (`kPressTimeout` 100 ms),
//! `:29` (long-press 500 ms), `:35` (double-tap 300 ms), `:39` (double-tap
//! min time 40 ms), `:49` (double-tap slop 100 dp), `:65` (touch slop 18 dp);
//! `gestures/tap.dart` (deferred down, cancel only after sent down);
//! `gestures/multitap.dart:225-240` (100 px / 40 ms second-tap rules);
//! `gestures/long_press.dart:641-647` (tap rejected on long-press accept).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::str_to_string,
    clippy::doc_markdown,
    clippy::too_many_lines,
    clippy::significant_drop_tightening,
    clippy::assert_is_empty
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::picking::PickingSettings;
use bevy::picking::events::{Pointer, PointerDrag, PointerMove, PointerPress, PointerRelease};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::time::Time;
use bevy::ui_widgets::Activate;
use bevy_ui_foundation::input::{
    AppInteractionUiExt as _, GestureActivated, GestureArenaKind, GestureArenaState, GestureConfig,
    GestureDoubleTapped, GestureLongPressUp, GestureLongPressed, GestureState, GestureTapCancelled,
    GestureTapDown, GestureTertiaryTapped,
};
use bevy_ui_foundation::prelude::*;

use super::common::{gesture_test_app, tick};
use super::{bump, click_event, count, counter, hit, pointer_at, press_at};

fn pointer_with_id(id: PointerId, x: f32, y: f32) -> Pointer {
    Pointer::new(
        id,
        Location {
            target: NormalizedRenderTarget::None {
                width: 800,
                height: 600,
            },
            position: Vec2::new(x, y),
        },
    )
}

fn press_button(
    app: &mut App,
    entity: Entity,
    id: PointerId,
    x: f32,
    y: f32,
    button: PointerButton,
) {
    app.world_mut().trigger(PointerPress {
        entity,
        pointer: pointer_with_id(id, x, y),
        button,
        hit: hit(),
        count: 1,
    });
}

fn release_button(
    app: &mut App,
    entity: Entity,
    id: PointerId,
    x: f32,
    y: f32,
    button: PointerButton,
) {
    app.world_mut().trigger(PointerRelease {
        entity,
        pointer: pointer_with_id(id, x, y),
        button,
        hit: hit(),
    });
}

/// One full pointer tap in Bevy's delivery order (press, click, activation
/// via `ButtonPlugin`, release), mirroring `tap_via_pointer` in gestures.rs.
fn pointer_tap(app: &mut App, entity: Entity, x: f32, y: f32) {
    press_at(app, entity, x, y);
    app.world_mut().flush();
    app.world_mut()
        .trigger(click_event(entity, PointerButton::Primary, 1));
    app.update();
    app.update();
    release_button(app, entity, PointerId::Mouse, x, y, PointerButton::Primary);
    app.update();
}

fn updates(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

/// Single tap with a registered `on_double_tap`: held inside the 300 ms
/// window (`kDoubleTapTimeout`, `gestures/constants.dart:35`), flushed once
/// as a single tap at the timeout.
#[test]
fn single_tap_is_held_then_flushed_at_double_tap_timeout() {
    let mut app = gesture_test_app();
    let (tap, double, activated) = (counter(), counter(), counter());
    let detector = {
        let mut commands = app.world_mut().commands();
        let (tap_fn, double_fn) = (Arc::clone(&tap), Arc::clone(&double));
        let entity = GestureDetector::new()
            .opaque()
            .on_tap(move |_| bump(&tap_fn))
            .on_double_tap(move |_| bump(&double_fn))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let activated_counter = Arc::clone(&activated);
    app.world_mut()
        .entity_mut(detector)
        .observe(move |_: On<GestureActivated>| bump(&activated_counter));

    pointer_tap(&mut app, detector, 100.0, 100.0);
    assert_eq!(count(&tap), 0, "first tap held for the double-tap window");
    assert_eq!(count(&activated), 0);

    updates(&mut app, 4);
    assert_eq!(count(&tap), 1, "held tap flushes once at the timeout");
    assert_eq!(count(&activated), 1);
    assert_eq!(count(&double), 0);
    assert_eq!(
        app.world()
            .entity(detector)
            .get::<GestureState>()
            .unwrap()
            .taps,
        1
    );

    updates(&mut app, 4);
    assert_eq!(count(&tap), 1, "the held tap does not flush twice");
}

/// Qualifying second tap (same spot, after the 40 ms minimum and inside the
/// 300 ms window): both single activations are suppressed, double-tap fires
/// exactly once (`gestures/multitap.dart:225-240`).
#[test]
fn double_tap_suppresses_both_single_taps_and_fires_once() {
    let mut app = gesture_test_app();
    let (tap, double, activated, double_event) = (counter(), counter(), counter(), counter());
    let detector = {
        let mut commands = app.world_mut().commands();
        let (tap_fn, double_fn) = (Arc::clone(&tap), Arc::clone(&double));
        let entity = GestureDetector::new()
            .opaque()
            .on_tap(move |_| bump(&tap_fn))
            .on_double_tap(move |_| bump(&double_fn))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    {
        let counter = Arc::clone(&activated);
        app.world_mut()
            .entity_mut(detector)
            .observe(move |_: On<GestureActivated>| bump(&counter));
    }
    {
        let counter = Arc::clone(&double_event);
        app.world_mut()
            .entity_mut(detector)
            .observe(move |_: On<GestureDoubleTapped>| bump(&counter));
    }

    pointer_tap(&mut app, detector, 100.0, 100.0);
    assert_eq!(count(&tap), 0, "first tap held");
    pointer_tap(&mut app, detector, 100.0, 100.0);
    updates(&mut app, 5);

    assert_eq!(count(&tap), 0, "both single taps suppressed");
    assert_eq!(count(&activated), 0, "no GestureActivated for either tap");
    assert_eq!(count(&double), 1);
    assert_eq!(count(&double_event), 1);
    let state = app.world().entity(detector).get::<GestureState>().unwrap();
    assert_eq!(state.taps, 0);
    assert_eq!(state.double_taps, 1);
}

/// Same confirmation, but driven by Bevy's `PointerClick::count` reaching 2
/// before the button activation: the activation is swallowed via the
/// suppress-next flag instead of double-firing `on_tap`.
#[test]
fn double_tap_confirmed_by_click_count_suppresses_activation() {
    let mut app = gesture_test_app();
    let (tap, double) = (counter(), counter());
    let detector = {
        let mut commands = app.world_mut().commands();
        let (tap_fn, double_fn) = (Arc::clone(&tap), Arc::clone(&double));
        let entity = GestureDetector::new()
            .opaque()
            .on_tap(move |_| bump(&tap_fn))
            .on_double_tap(move |_| bump(&double_fn))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    // First tap held.
    pointer_tap(&mut app, detector, 100.0, 100.0);
    // Second tap: press, then a count-2 click (ButtonPlugin queues the
    // activation from the same click), then release.
    press_at(&mut app, detector, 100.0, 100.0);
    app.world_mut().flush();
    app.world_mut()
        .trigger(click_event(detector, PointerButton::Primary, 2));
    updates(&mut app, 2);
    release_button(
        &mut app,
        detector,
        PointerId::Mouse,
        100.0,
        100.0,
        PointerButton::Primary,
    );
    updates(&mut app, 5);

    assert_eq!(
        count(&double),
        1,
        "click count confirms the double tap once"
    );
    assert_eq!(
        count(&tap),
        0,
        "the confirmed tap's activation is swallowed"
    );
}

/// A second press landing 150 dp from the first (past `kDoubleTapSlop` =
/// 100 dp, `gestures/constants.dart:49`) cannot confirm the held tap: the
/// first flushes as a single tap and the second counts as its own single.
#[test]
fn second_tap_too_far_flushes_first_and_counts_two_singles() {
    let mut app = gesture_test_app();
    let (tap, double) = (counter(), counter());
    let detector = {
        let mut commands = app.world_mut().commands();
        let (tap_fn, double_fn) = (Arc::clone(&tap), Arc::clone(&double));
        let entity = GestureDetector::new()
            .opaque()
            .on_tap(move |_| bump(&tap_fn))
            .on_double_tap(move |_| bump(&double_fn))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    pointer_tap(&mut app, detector, 0.0, 0.0);
    assert_eq!(count(&tap), 0, "first tap held");

    press_at(&mut app, detector, 150.0, 0.0);
    assert_eq!(count(&tap), 1, "disqualifying press flushes the held tap");
    app.world_mut().flush();
    app.world_mut()
        .trigger(click_event(detector, PointerButton::Primary, 1));
    updates(&mut app, 2);
    release_button(
        &mut app,
        detector,
        PointerId::Mouse,
        150.0,
        0.0,
        PointerButton::Primary,
    );
    updates(&mut app, 4);

    assert_eq!(count(&tap), 2, "second far tap counts as its own single");
    assert_eq!(count(&double), 0, "150 dp apart is never a double tap");
}

/// Long-press lifecycle: move updates with a sampled velocity after accept,
/// release emits long-press-up and no tap-up/tap
/// (`gestures/long_press.dart` move/up after accept, unlimited post-accept
/// travel).
#[test]
fn long_press_release_emits_long_press_up_and_no_tap_up() {
    let mut app = gesture_test_app();
    let (long, long_move, long_up, tap_up, tap, long_up_event) = (
        counter(),
        counter(),
        counter(),
        counter(),
        counter(),
        counter(),
    );
    let move_velocity_x = Arc::new(AtomicU32::new(0));
    let detector = {
        let mut commands = app.world_mut().commands();
        let (long_fn, up_fn, tap_up_fn, tap_fn) = (
            Arc::clone(&long),
            Arc::clone(&long_up),
            Arc::clone(&tap_up),
            Arc::clone(&tap),
        );
        let move_fn = Arc::clone(&long_move);
        let velocity_fn = Arc::clone(&move_velocity_x);
        let entity = GestureDetector::new()
            .opaque()
            .on_long_press(move |_| bump(&long_fn))
            .on_long_press_move(move |_, details| {
                bump(&move_fn);
                velocity_fn.store(details.velocity.x.to_bits(), Ordering::SeqCst);
            })
            .on_long_press_up(move |_, _| bump(&up_fn))
            .on_tap_up(move |_| bump(&tap_up_fn))
            .on_tap(move |_| bump(&tap_fn))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    {
        let counter = Arc::clone(&long_up_event);
        app.world_mut()
            .entity_mut(detector)
            .observe(move |_: On<GestureLongPressUp>| bump(&counter));
    }

    press_at(&mut app, detector, 0.0, 0.0);
    updates(&mut app, 6);
    assert_eq!(count(&long), 1, "500 ms stationary hold long-presses");

    // INT-02: the move/up velocity is the least-squares VelocityTracker
    // estimate over the retained 20-sample history, not a two-sample
    // difference. Three moves 20 ms apart at +10 px each form a linear
    // 500 px/s track inside the 100 ms LSQ horizon.
    for step in 1..=3 {
        let x = 10.0 * f32::from(u8::try_from(step).unwrap_or(1));
        tick(&mut app, 0.02);
        app.world_mut().trigger(PointerMove {
            entity: detector,
            pointer: pointer_at(x, 0.0),
            hit: hit(),
            delta: Vec2::new(10.0, 0.0),
        });
    }
    assert_eq!(count(&long_move), 3, "accepted long press reports moves");
    let velocity_x = f32::from_bits(move_velocity_x.load(Ordering::SeqCst));
    assert!(
        (velocity_x - 500.0).abs() < 1.0,
        "least-squares velocity: got {velocity_x}, expected 500"
    );

    release_button(
        &mut app,
        detector,
        PointerId::Mouse,
        30.0,
        0.0,
        PointerButton::Primary,
    );
    app.world_mut().trigger(Activate { entity: detector });
    updates(&mut app, 2);
    assert_eq!(count(&long_up), 1, "release reports long-press-up");
    assert_eq!(count(&long_up_event), 1);
    assert_eq!(count(&tap_up), 0, "no tap-up after a fired long press");
    assert_eq!(count(&tap), 0, "no tap activation after a fired long press");
}

/// G-06-lite: with no `on_long_press` callback registered, the
/// `GestureLongPressed` event still fires for ECS observers, but the held
/// press is not tap-suppressed — Flutter builds no long-press recognizer
/// without a callback, so the press still taps on release.
#[test]
fn long_press_without_callback_fires_event_but_tap_still_fires() {
    let mut app = gesture_test_app();
    let (tap, tap_up, long_event) = (counter(), counter(), counter());
    let detector = {
        let mut commands = app.world_mut().commands();
        let (tap_fn, up_fn) = (Arc::clone(&tap), Arc::clone(&tap_up));
        let entity = GestureDetector::new()
            .opaque()
            .on_tap(move |_| bump(&tap_fn))
            .on_tap_up(move |_| bump(&up_fn))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    {
        let counter = Arc::clone(&long_event);
        app.world_mut()
            .entity_mut(detector)
            .observe(move |_: On<GestureLongPressed>| bump(&counter));
    }

    press_at(&mut app, detector, 0.0, 0.0);
    updates(&mut app, 6);
    assert_eq!(count(&long_event), 1, "event fires without a callback");

    release_button(
        &mut app,
        detector,
        PointerId::Mouse,
        0.0,
        0.0,
        PointerButton::Primary,
    );
    assert_eq!(
        count(&tap_up),
        1,
        "event-only long press does not suppress tap-up"
    );
    app.world_mut().trigger(Activate { entity: detector });
    assert_eq!(
        count(&tap),
        1,
        "event-only long press does not suppress the tap"
    );
}

/// G-20: the long-press deadline is re-evaluated in the release handler, so
/// a release landing past 500 ms with no intervening update-system poll
/// still fires the long press (and then its up) instead of losing it.
#[test]
fn long_press_fires_at_release_when_deadline_passed_without_poll() {
    let mut app = gesture_test_app();
    let (long, long_up, tap_up, down) = (counter(), counter(), counter(), counter());
    let detector = {
        let mut commands = app.world_mut().commands();
        let (long_fn, up_fn, tap_up_fn, down_fn) = (
            Arc::clone(&long),
            Arc::clone(&long_up),
            Arc::clone(&tap_up),
            Arc::clone(&down),
        );
        let entity = GestureDetector::new()
            .opaque()
            .on_long_press(move |_| bump(&long_fn))
            .on_long_press_up(move |_, _| bump(&up_fn))
            .on_tap_up(move |_| bump(&tap_up_fn))
            .on_tap_down(move |_| bump(&down_fn))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    press_at(&mut app, detector, 0.0, 0.0);
    assert_eq!(count(&down), 0, "tap-down still pending before any poll");
    // Advance the clock past the 500 ms deadline without running updates.
    // The gesture observers read the plain `Time` resource (the clock the
    // update system also reads), so advance that one directly.
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(Duration::from_millis(600));
    let elapsed = app.world().resource::<Time>().elapsed_secs_f64();
    let armed = app
        .world()
        .entity(detector)
        .get::<GestureState>()
        .unwrap()
        .long_press_armed;
    assert!(elapsed >= 0.5, "clock advanced, got {elapsed}");
    assert!(armed, "long press armed at press");
    let state_before = app.world().entity(detector).get::<GestureState>().unwrap();
    assert!(
        state_before.press_start_secs.abs() < 0.05,
        "press start near zero, got {}",
        state_before.press_start_secs
    );
    assert!(!state_before.tap_cancelled && !state_before.long_press_fired);
    release_button(
        &mut app,
        detector,
        PointerId::Mouse,
        0.0,
        0.0,
        PointerButton::Primary,
    );

    assert_eq!(
        count(&long),
        1,
        "release handler fires the missed long press"
    );
    assert_eq!(count(&down), 1, "tap-down flushes at the long-press start");
    assert_eq!(count(&long_up), 1, "then the long-press-up follows");
    assert_eq!(count(&tap_up), 0);
}

/// G-09: a second finger's press/move/release must not reset or cancel the
/// primary press (Flutter tracks exactly one primary pointer).
#[test]
fn second_pointer_does_not_touch_primary_press_state() {
    let mut app = gesture_test_app();
    let detector = {
        let mut commands = app.world_mut().commands();
        let entity = GestureDetector::new()
            .opaque()
            .on_tap(|_| {})
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    press_at(&mut app, detector, 10.0, 10.0);
    press_button(
        &mut app,
        detector,
        PointerId::Touch(7),
        90.0,
        90.0,
        PointerButton::Primary,
    );
    let state = app.world().entity(detector).get::<GestureState>().unwrap();
    assert_eq!(state.press_position, Vec2::new(10.0, 10.0));
    assert_eq!(state.primary_pointer, Some(PointerId::Mouse));
    assert!(state.pressed);
    assert_eq!(state.travel, 0.0);

    app.world_mut().trigger(PointerMove {
        entity: detector,
        pointer: pointer_with_id(PointerId::Touch(7), 200.0, 200.0),
        hit: hit(),
        delta: Vec2::new(110.0, 110.0),
    });
    let state = app.world().entity(detector).get::<GestureState>().unwrap();
    assert_eq!(state.travel, 0.0, "foreign-pointer travel is ignored");
    assert!(!state.tap_cancelled);

    release_button(
        &mut app,
        detector,
        PointerId::Touch(7),
        200.0,
        200.0,
        PointerButton::Primary,
    );
    let state = app.world().entity(detector).get::<GestureState>().unwrap();
    assert!(
        state.pressed,
        "foreign release does not end the primary press"
    );

    release_button(
        &mut app,
        detector,
        PointerId::Mouse,
        10.0,
        10.0,
        PointerButton::Primary,
    );
    let state = app.world().entity(detector).get::<GestureState>().unwrap();
    assert!(!state.pressed);
    assert_eq!(state.primary_pointer, None);
}

/// Secondary sub-state: clean press/click/release emits down/tap/up; travel
/// past the 18 dp touch slop cancels the secondary tap (no tap, no up).
#[test]
fn secondary_tap_down_up_and_slop_cancel() {
    let mut app = gesture_test_app();
    let (tap, down, up, cancel) = (counter(), counter(), counter(), counter());
    let spawn = |app: &mut App,
                 tap: &Arc<AtomicU32>,
                 down: &Arc<AtomicU32>,
                 up: &Arc<AtomicU32>,
                 cancel: &Arc<AtomicU32>|
     -> Entity {
        let mut commands = app.world_mut().commands();
        let (tap_fn, down_fn, up_fn, cancel_fn) = (
            Arc::clone(tap),
            Arc::clone(down),
            Arc::clone(up),
            Arc::clone(cancel),
        );
        let entity = GestureDetector::new()
            .opaque()
            .on_secondary_tap(move |_| bump(&tap_fn))
            .on_secondary_tap_down(move |_| bump(&down_fn))
            .on_secondary_tap_up(move |_| bump(&up_fn))
            .on_secondary_tap_cancel(move |_| bump(&cancel_fn))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    // Clean secondary tap: press, click (down flush + tap), release (up).
    let clean = spawn(&mut app, &tap, &down, &up, &cancel);
    press_button(
        &mut app,
        clean,
        PointerId::Mouse,
        10.0,
        10.0,
        PointerButton::Secondary,
    );
    assert_eq!(
        count(&down),
        0,
        "secondary down is pending like the primary"
    );
    assert!(
        app.world().resource::<GestureArenaState>().is_member(
            PointerId::Mouse,
            clean,
            GestureArenaKind::SecondaryTap
        ),
        "secondary press joined the button-keyed SecondaryTap arena member (WP-27-1)"
    );
    app.world_mut()
        .trigger(click_event(clean, PointerButton::Secondary, 1));
    assert_eq!(count(&down), 1, "click win flushes the secondary down");
    assert_eq!(count(&tap), 1);
    release_button(
        &mut app,
        clean,
        PointerId::Mouse,
        10.0,
        10.0,
        PointerButton::Secondary,
    );
    assert_eq!(count(&up), 1);
    assert_eq!(count(&cancel), 0);
    assert_eq!(
        app.world()
            .resource::<GestureArenaState>()
            .winner(PointerId::Mouse)
            .expect("arena resolved")
            .kind(),
        GestureArenaKind::SecondaryTap,
        "secondary tap won its button-keyed arena sweep"
    );

    // Travel past the slop cancels: no tap and no up afterwards.
    let (tap2, down2, up2, cancel2) = (counter(), counter(), counter(), counter());
    let dragged = spawn(&mut app, &tap2, &down2, &up2, &cancel2);
    press_button(
        &mut app,
        dragged,
        PointerId::Mouse,
        10.0,
        10.0,
        PointerButton::Secondary,
    );
    updates(&mut app, 2);
    assert_eq!(
        count(&down2),
        1,
        "100 ms deadline flushed the secondary down"
    );
    app.world_mut().trigger(PointerDrag {
        entity: dragged,
        pointer: pointer_at(60.0, 10.0),
        button: PointerButton::Secondary,
        distance: Vec2::new(50.0, 0.0),
        delta: Vec2::new(50.0, 0.0),
    });
    assert_eq!(
        count(&cancel2),
        1,
        "slop excess cancels the sent secondary down"
    );
    release_button(
        &mut app,
        dragged,
        PointerId::Mouse,
        60.0,
        10.0,
        PointerButton::Secondary,
    );
    app.world_mut()
        .trigger(click_event(dragged, PointerButton::Secondary, 1));
    assert_eq!(count(&up2), 0, "cancelled secondary press emits no up");
    assert_eq!(count(&tap2), 0, "cancelled secondary press emits no tap");
}

/// Tertiary (middle) tap family: down/up/tap with the same slop rules.
#[test]
fn tertiary_tap_down_up_and_slop_cancel() {
    let mut app = gesture_test_app();
    let (tap, down, up, tapped_event) = (counter(), counter(), counter(), counter());
    let detector = {
        let mut commands = app.world_mut().commands();
        let (tap_fn, down_fn, up_fn) = (Arc::clone(&tap), Arc::clone(&down), Arc::clone(&up));
        let entity = GestureDetector::new()
            .opaque()
            .on_tertiary_tap(move |_| bump(&tap_fn))
            .on_tertiary_tap_down(move |_| bump(&down_fn))
            .on_tertiary_tap_up(move |_| bump(&up_fn))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    {
        let counter = Arc::clone(&tapped_event);
        app.world_mut()
            .entity_mut(detector)
            .observe(move |_: On<GestureTertiaryTapped>| bump(&counter));
    }

    press_button(
        &mut app,
        detector,
        PointerId::Mouse,
        10.0,
        10.0,
        PointerButton::Middle,
    );
    assert!(
        app.world().resource::<GestureArenaState>().is_member(
            PointerId::Mouse,
            detector,
            GestureArenaKind::TertiaryTap
        ),
        "tertiary press joined the button-keyed TertiaryTap arena member (WP-27-1)"
    );
    app.world_mut()
        .trigger(click_event(detector, PointerButton::Middle, 1));
    assert_eq!(count(&down), 1);
    assert_eq!(count(&tap), 1);
    app.update();
    assert_eq!(
        count(&tapped_event),
        1,
        "event delivered after the command flush"
    );
    release_button(
        &mut app,
        detector,
        PointerId::Mouse,
        10.0,
        10.0,
        PointerButton::Middle,
    );
    assert_eq!(count(&up), 1);
    assert_eq!(
        app.world()
            .entity(detector)
            .get::<GestureState>()
            .unwrap()
            .tertiary_taps,
        1
    );

    // Slop-cancelled tertiary press: a later click stays suppressed.
    press_button(
        &mut app,
        detector,
        PointerId::Mouse,
        10.0,
        10.0,
        PointerButton::Middle,
    );
    app.world_mut().trigger(PointerDrag {
        entity: detector,
        pointer: pointer_at(60.0, 10.0),
        button: PointerButton::Middle,
        distance: Vec2::new(50.0, 0.0),
        delta: Vec2::new(50.0, 0.0),
    });
    release_button(
        &mut app,
        detector,
        PointerId::Mouse,
        60.0,
        10.0,
        PointerButton::Middle,
    );
    app.world_mut()
        .trigger(click_event(detector, PointerButton::Middle, 1));
    assert_eq!(
        count(&tap),
        1,
        "cancelled tertiary press does not tap again"
    );
}

/// G-11: a cancel before the deferred down flushes is silent (Flutter's
/// `handleTapCancel` requires a sent down); after the 100 ms flush the same
/// excess travel reports exactly one cancel.
#[test]
fn tap_cancel_is_silent_before_down_sent_and_fires_after() {
    let mut app = gesture_test_app();
    let (down, cancel, cancel_event) = (counter(), counter(), counter());
    let detector = {
        let mut commands = app.world_mut().commands();
        let (down_fn, cancel_fn) = (Arc::clone(&down), Arc::clone(&cancel));
        let entity = GestureDetector::new()
            .opaque()
            .on_tap_down(move |_| bump(&down_fn))
            .on_tap_cancel(move |_| bump(&cancel_fn))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    {
        let counter = Arc::clone(&cancel_event);
        app.world_mut()
            .entity_mut(detector)
            .observe(move |_: On<GestureTapCancelled>| bump(&counter));
    }

    // Excess travel while the down is still pending: silent cancel.
    press_at(&mut app, detector, 100.0, 100.0);
    app.world_mut().trigger(PointerMove {
        entity: detector,
        pointer: pointer_at(100.0, 124.0),
        hit: hit(),
        delta: Vec2::new(0.0, 24.0),
    });
    assert_eq!(count(&down), 0);
    assert_eq!(count(&cancel), 0, "no cancel callback before a sent down");
    assert_eq!(count(&cancel_event), 0);
    let state = app.world().entity(detector).get::<GestureState>().unwrap();
    assert!(
        state.tap_cancelled,
        "the press is still rejected internally"
    );
    assert!(!state.down_sent);

    // Fresh press, flush the down at the 100 ms deadline, then travel:
    // exactly one cancel notification.
    press_at(&mut app, detector, 100.0, 100.0);
    updates(&mut app, 2);
    assert_eq!(
        count(&down),
        1,
        "deadline flushed the pending down while held"
    );
    app.world_mut().trigger(PointerMove {
        entity: detector,
        pointer: pointer_at(100.0, 124.0),
        hit: hit(),
        delta: Vec2::new(0.0, 24.0),
    });
    assert_eq!(count(&cancel), 1);
    app.update();
    assert_eq!(
        count(&cancel_event),
        1,
        "event delivered after the command flush"
    );
}

/// G-10 + G-16: a childless detector is translucent-pickable and receives
/// taps; hover callbacks are suppressed while a button is held.
#[test]
fn childless_detector_taps_and_hover_suppressed_while_pressed() {
    let mut app = gesture_test_app();
    let (tap, hover) = (counter(), counter());
    let detector = {
        let mut commands = app.world_mut().commands();
        let (tap_fn, hover_fn) = (Arc::clone(&tap), Arc::clone(&hover));
        let entity = GestureDetector::new()
            .on_tap(move |_| bump(&tap_fn))
            .on_hover(move |_, _| bump(&hover_fn))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let pickable = app.world().entity(detector).get::<Pickable>().unwrap();
    assert!(
        pickable.is_hoverable && !pickable.should_block_lower,
        "childless detector resolves to translucent picking"
    );

    app.world_mut().trigger(PointerMove {
        entity: detector,
        pointer: pointer_at(5.0, 5.0),
        hit: hit(),
        delta: Vec2::ZERO,
    });
    assert_eq!(count(&hover), 1, "unpressed move hovers");

    press_at(&mut app, detector, 5.0, 5.0);
    app.world_mut().trigger(PointerMove {
        entity: detector,
        pointer: pointer_at(6.0, 5.0),
        hit: hit(),
        delta: Vec2::new(1.0, 0.0),
    });
    assert_eq!(
        count(&hover),
        1,
        "hover suppressed while the button is held"
    );

    release_button(
        &mut app,
        detector,
        PointerId::Mouse,
        6.0,
        5.0,
        PointerButton::Primary,
    );
    app.world_mut().trigger(PointerMove {
        entity: detector,
        pointer: pointer_at(7.0, 5.0),
        hit: hit(),
        delta: Vec2::new(1.0, 0.0),
    });
    assert_eq!(count(&hover), 2, "hover resumes after release");

    pointer_tap(&mut app, detector, 5.0, 5.0);
    assert_eq!(count(&tap), 1, "childless detector receives the tap");
}

/// G-12: `GestureConfig`'s double-tap window is mirrored into
/// `PickingSettings::multi_click_interval` at registration and on change.
#[test]
fn picking_settings_multi_click_interval_syncs_from_gesture_config() {
    // Registration-time seed when the resource already exists.
    let mut app = App::new();
    app.add_plugins(bevy::MinimalPlugins);
    app.insert_resource(PickingSettings::default());
    let _ = app.register_interaction_primitives();
    assert_eq!(
        app.world()
            .resource::<PickingSettings>()
            .multi_click_interval,
        Duration::from_millis(300),
        "seeded from the default GestureConfig at registration"
    );

    // Per-frame sync follows later GestureConfig edits.
    let mut app = gesture_test_app();
    app.insert_resource(PickingSettings::default());
    app.update();
    assert_eq!(
        app.world()
            .resource::<PickingSettings>()
            .multi_click_interval,
        Duration::from_millis(300)
    );
    app.world_mut()
        .resource_mut::<GestureConfig>()
        .double_tap_timeout_ms = 123.0;
    app.update();
    assert_eq!(
        app.world()
            .resource::<PickingSettings>()
            .multi_click_interval,
        Duration::from_millis(123),
        "config edit synced into picking settings"
    );
}

/// The deferred tap-down also flushes for observers (event path), at the
/// 100 ms deadline while the press is still held.
#[test]
fn tap_down_event_flushes_at_press_deadline() {
    let mut app = gesture_test_app();
    let (down_event, down) = (counter(), counter());
    let detector = {
        let mut commands = app.world_mut().commands();
        let down_fn = Arc::clone(&down);
        let entity = GestureDetector::new()
            .opaque()
            .on_tap_down(move |_| bump(&down_fn))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    {
        let counter = Arc::clone(&down_event);
        app.world_mut()
            .entity_mut(detector)
            .observe(move |_: On<GestureTapDown>| bump(&counter));
    }

    press_at(&mut app, detector, 0.0, 0.0);
    assert_eq!(count(&down), 0);
    assert_eq!(count(&down_event), 0);
    updates(&mut app, 2);
    assert_eq!(count(&down), 1, "callback flushed at the press deadline");
    assert_eq!(count(&down_event), 1, "event flushed at the press deadline");
    updates(&mut app, 2);
    assert_eq!(count(&down), 1, "flush is one-shot per press");
}
