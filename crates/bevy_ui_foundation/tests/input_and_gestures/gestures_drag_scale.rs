//! WP-7 drag/pan/scale recognizer tests: public drag/pan callback
//! lifecycles, kind-aware slop thresholds, cancel handling, pinch scale /
//! focal / rotation, and recognizer-existence gating.
//!
//! Flutter references: `gestures/constants.dart:65` (`kTouchSlop` 18),
//! `:76` (`kPanSlop` 36), `:79` (`kScaleSlop` 18), `:103`
//! (`kPrecisePointerHitSlop` 1), `:106` (precise pan 2), `:109` (precise
//! scale 1); `gestures/events.dart:2550-2589`
//! (`computeHitSlop`/`computePanSlop`/`computeScaleSlop`);
//! `gestures/monodrag.dart` (drag accept at hit slop, pan accept at pan
//! slop `hasSufficientGlobalDistanceToAccept`); `gestures/scale.dart`
//! (focal = average `:600-640`, span = average deviation, accept at
//! `:740-755`, rotation `_computeRotationFactor` `:487-510`, start+update
//! on the accepting move).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::str_to_string,
    clippy::doc_markdown,
    clippy::too_many_lines,
    clippy::significant_drop_tightening,
    clippy::assert_is_empty
)]

use std::sync::{Arc, Mutex};

use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::math::Vec2;
use bevy::picking::events::{
    Pointer, PointerDrag, PointerDragEnd, PointerDragStart, PointerPress, PointerRelease,
};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::ui::{ComputedNode, UiGlobalTransform};
use bevy_ui_foundation::input::{
    DragDownDetails, DragGestureState, DragStartDetails, DragUpdateDetails, GestureArenaKind,
    GestureConfig, GestureDetector, GestureDragStarted, GesturePointerKind, ScaleEndDetails,
    ScaleUpdateDetails, compute_slops,
};
use bevy_ui_foundation::prelude::*;

use super::common::{gesture_test_app, tick};
use super::{count, counter, hit};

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

fn press(app: &mut bevy::app::App, entity: Entity, id: PointerId, x: f32, y: f32) {
    app.world_mut().trigger(PointerPress {
        entity,
        pointer: pointer_with_id(id, x, y),
        button: PointerButton::Primary,
        hit: hit(),
        count: 1,
    });
}

fn drag_start(app: &mut bevy::app::App, entity: Entity, id: PointerId, x: f32, y: f32) {
    app.world_mut().trigger(PointerDragStart {
        entity,
        pointer: pointer_with_id(id, x, y),
        button: PointerButton::Primary,
        hit: hit(),
    });
}

/// One `PointerDrag` sample: press origin is `(100, 100)`, so `distance`
/// is the offset from it and `delta` the step since the previous sample.
fn drag(app: &mut bevy::app::App, entity: Entity, id: PointerId, distance: Vec2, delta: Vec2) {
    app.world_mut().trigger(PointerDrag {
        entity,
        pointer: pointer_with_id(id, 100.0 + distance.x, 100.0 + distance.y),
        button: PointerButton::Primary,
        distance,
        delta,
    });
}

fn drag_end(app: &mut bevy::app::App, entity: Entity, id: PointerId, distance: Vec2) {
    app.world_mut().trigger(PointerDragEnd {
        entity,
        pointer: pointer_with_id(id, 100.0 + distance.x, 100.0 + distance.y),
        button: PointerButton::Primary,
        distance,
    });
}

fn release(app: &mut bevy::app::App, entity: Entity, id: PointerId, x: f32, y: f32) {
    app.world_mut().trigger(PointerRelease {
        entity,
        pointer: pointer_with_id(id, x, y),
        button: PointerButton::Primary,
        hit: hit(),
    });
}

/// `computeHitSlop`/`computePanSlop`/`computeScaleSlop` value table
/// (Flutter `gestures/events.dart:2550-2589`, constants in
/// `gestures/constants.dart:65-109`).
#[test]
fn compute_slops_matches_flutter_kind_table() {
    let config = GestureConfig::default();
    let mouse = compute_slops(GesturePointerKind::Mouse, &config);
    assert_eq!((mouse.hit, mouse.pan, mouse.scale), (1.0, 2.0, 1.0));

    let touch = compute_slops(GesturePointerKind::Touch, &config);
    assert_eq!((touch.hit, touch.pan, touch.scale), (18.0, 36.0, 18.0));

    // Unknown kinds resolve like touch (Flutter's `unknown` arm).
    let unknown = compute_slops(GesturePointerKind::Unknown, &config);
    assert_eq!(unknown, touch);

    // Configured touch/pan slops drive the touch family; the mouse
    // precise constants ignore the config entirely.
    let mut custom = GestureConfig::default();
    custom.set_touch_slop_dp(5.0);
    custom.set_pan_slop_dp(40.0);
    let touch = compute_slops(GesturePointerKind::Touch, &custom);
    assert_eq!((touch.hit, touch.pan, touch.scale), (5.0, 40.0, 5.0));
    assert_eq!(compute_slops(GesturePointerKind::Mouse, &custom), mouse);

    // Hand-edited non-finite/negative fields sanitise to the defaults.
    let mut broken = GestureConfig::default();
    broken.touch_slop_dp = f32::NAN;
    broken.pan_slop_dp = -3.0;
    let touch = compute_slops(GesturePointerKind::Touch, &broken);
    assert_eq!((touch.hit, touch.pan, touch.scale), (18.0, 36.0, 18.0));
}

/// `local_position` counts from the top left corner of the widget and is in
/// logical pixels like `global_position`, also in
/// a window with a scale factor, where nodes are laid out in physical
/// pixels (issue #134).
#[test]
fn drag_local_position_is_logical_on_hidpi() {
    let scale = 2.0;
    let mut app = gesture_test_app();
    let downs = Arc::new(Mutex::new(Vec::<DragDownDetails>::new()));
    let detector = {
        let downs = Arc::clone(&downs);
        let mut commands = app.world_mut().commands();
        let entity = GestureDetector::new()
            .opaque()
            .on_drag_down(move |_, details| downs.lock().unwrap().push(details))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.world_mut().entity_mut(detector).insert((
        ComputedNode {
            size: Vec2::new(100.0, 40.0) * scale,
            inverse_scale_factor: 1.0 / scale,
            ..ComputedNode::default()
        },
        UiGlobalTransform::from_translation(Vec2::new(150.0, 100.0) * scale),
    ));

    press(&mut app, detector, PointerId::Mouse, 175.0, 110.0);

    let downs = downs.lock().unwrap();
    assert_eq!(downs[0].global_position, Vec2::new(175.0, 110.0));
    assert_eq!(downs[0].local_position, Vec2::new(75.0, 30.0));
}

/// Full touch drag lifecycle: no start inside the 18 px hit slop, start on
/// the accepting move, updates from the next move (delta sum = post-slop
/// travel), end with a positive release velocity.
#[test]
fn drag_lifecycle_start_update_end_with_delta_sum() {
    let mut app = gesture_test_app();
    let starts = Arc::new(Mutex::new(Vec::<DragStartDetails>::new()));
    let updates = Arc::new(Mutex::new(Vec::<DragUpdateDetails>::new()));
    let ends = counter();
    let started_events = counter();
    let detector = {
        let mut commands = app.world_mut().commands();
        let (starts_fn, updates_fn, ends_fn) =
            (Arc::clone(&starts), Arc::clone(&updates), Arc::clone(&ends));
        let entity = GestureDetector::new()
            .opaque()
            .on_drag_start(move |_, details| starts_fn.lock().unwrap().push(details))
            .on_drag_update(move |_, details| updates_fn.lock().unwrap().push(details))
            .on_drag_end(move |_, _| super::bump(&ends_fn))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let event_counter = Arc::clone(&started_events);
    app.world_mut()
        .entity_mut(detector)
        .observe(move |_: On<GestureDragStarted>| super::bump(&event_counter));

    let touch = PointerId::Touch(7);
    press(&mut app, detector, touch, 100.0, 100.0);
    drag_start(&mut app, detector, touch, 100.0, 100.0);
    tick(&mut app, 0.01);
    drag(
        &mut app,
        detector,
        touch,
        Vec2::new(10.0, 0.0),
        Vec2::new(10.0, 0.0),
    );
    assert!(
        starts.lock().unwrap().is_empty(),
        "10 px is inside the touch slop"
    );

    tick(&mut app, 0.01);
    drag(
        &mut app,
        detector,
        touch,
        Vec2::new(30.0, 0.0),
        Vec2::new(20.0, 0.0),
    );
    {
        let starts = starts.lock().unwrap();
        assert_eq!(starts.len(), 1, "accepting move fires the start");
        assert_eq!(starts[0].global_position, Vec2::new(130.0, 100.0));
        assert_eq!(starts[0].kind, GesturePointerKind::Touch);
    }
    app.world_mut().flush();
    assert_eq!(count(&started_events), 1, "GestureDragStarted mirrored");
    assert!(
        updates.lock().unwrap().is_empty(),
        "no update on the accepting move (Flutter monodrag)"
    );

    tick(&mut app, 0.01);
    drag(
        &mut app,
        detector,
        touch,
        Vec2::new(50.0, 0.0),
        Vec2::new(20.0, 0.0),
    );
    tick(&mut app, 0.01);
    drag(
        &mut app,
        detector,
        touch,
        Vec2::new(70.0, 0.0),
        Vec2::new(20.0, 0.0),
    );
    {
        let updates = updates.lock().unwrap();
        let delta_sum: f32 = updates.iter().map(|u| u.delta.x).sum();
        assert_eq!(updates.len(), 2);
        assert_eq!(delta_sum, 40.0, "update deltas sum to post-accept travel");
    }

    drag_end(&mut app, detector, touch, Vec2::new(70.0, 0.0));
    assert_eq!(count(&ends), 1, "drag end fired once");
    let state = app
        .world()
        .entity(detector)
        .get::<DragGestureState>()
        .unwrap();
    assert!(!state.is_tracking(), "tracking cleared after end");
}

/// Mouse drags accept past the 1 px precise hit slop — well below 2 px
/// (`kPrecisePointerHitSlop`, `gestures/constants.dart:103`).
#[test]
fn mouse_drag_accepts_below_two_pixels() {
    let mut app = gesture_test_app();
    let starts = counter();
    let detector = {
        let mut commands = app.world_mut().commands();
        let counter_fn = Arc::clone(&starts);
        let entity = GestureDetector::new()
            .opaque()
            .on_drag_start(move |_, _| super::bump(&counter_fn))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    press(&mut app, detector, PointerId::Mouse, 100.0, 100.0);
    drag_start(&mut app, detector, PointerId::Mouse, 100.0, 100.0);
    drag(
        &mut app,
        detector,
        PointerId::Mouse,
        Vec2::new(1.5, 0.0),
        Vec2::new(1.5, 0.0),
    );
    assert_eq!(count(&starts), 1, "1.5 px mouse travel accepts");
}

/// Pan thresholds by kind: touch needs the 36 px pan slop
/// (`kPanSlop`, `gestures/constants.dart:76`), mouse the 2 px precise
/// pan slop (`kPrecisePointerPanSlop`, `:106`).
#[test]
fn pan_thresholds_are_kind_aware() {
    let mut app = gesture_test_app();
    let touch_starts = counter();
    let mouse_starts = counter();
    let spawn_pan = |app: &mut bevy::app::App, counter_fn: &Arc<std::sync::atomic::AtomicU32>| {
        let mut commands = app.world_mut().commands();
        let counter_fn = Arc::clone(counter_fn);
        let entity = GestureDetector::new()
            .opaque()
            .on_pan_start(move |_, _| super::bump(&counter_fn))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let touch_detector = spawn_pan(&mut app, &touch_starts);
    let mouse_detector = spawn_pan(&mut app, &mouse_starts);

    let touch = PointerId::Touch(1);
    press(&mut app, touch_detector, touch, 100.0, 100.0);
    drag_start(&mut app, touch_detector, touch, 100.0, 100.0);
    drag(
        &mut app,
        touch_detector,
        touch,
        Vec2::new(30.0, 0.0),
        Vec2::new(30.0, 0.0),
    );
    assert_eq!(
        count(&touch_starts),
        0,
        "30 px is inside the 36 px pan slop"
    );
    drag(
        &mut app,
        touch_detector,
        touch,
        Vec2::new(40.0, 0.0),
        Vec2::new(10.0, 0.0),
    );
    assert_eq!(count(&touch_starts), 1, "40 px breaks the touch pan slop");

    press(&mut app, mouse_detector, PointerId::Mouse, 100.0, 100.0);
    drag_start(&mut app, mouse_detector, PointerId::Mouse, 100.0, 100.0);
    drag(
        &mut app,
        mouse_detector,
        PointerId::Mouse,
        Vec2::new(1.5, 0.0),
        Vec2::new(1.5, 0.0),
    );
    assert_eq!(
        count(&mouse_starts),
        0,
        "1.5 px is inside the 2 px pan slop"
    );
    drag(
        &mut app,
        mouse_detector,
        PointerId::Mouse,
        Vec2::new(2.5, 0.0),
        Vec2::new(1.0, 0.0),
    );
    assert_eq!(count(&mouse_starts), 1, "2.5 px breaks the mouse pan slop");
}

/// Without any drag callback the recognizer does not exist (Flutter's
/// construction rule): no events, no tracking state.
#[test]
fn drag_recognizer_inactive_without_callbacks() {
    let mut app = gesture_test_app();
    let started_events = counter();
    let detector = {
        let mut commands = app.world_mut().commands();
        let entity = GestureDetector::new()
            .opaque()
            .on_tap(|_| {})
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let event_counter = Arc::clone(&started_events);
    app.world_mut()
        .entity_mut(detector)
        .observe(move |_: On<GestureDragStarted>| super::bump(&event_counter));

    let touch = PointerId::Touch(5);
    press(&mut app, detector, touch, 100.0, 100.0);
    drag_start(&mut app, detector, touch, 100.0, 100.0);
    drag(
        &mut app,
        detector,
        touch,
        Vec2::new(100.0, 0.0),
        Vec2::new(100.0, 0.0),
    );
    assert_eq!(count(&started_events), 0, "no recognizer, no event");
    let state = app
        .world()
        .entity(detector)
        .get::<DragGestureState>()
        .unwrap();
    assert!(!state.is_tracking(), "no drag tracking without callbacks");
}

/// Two-finger pinch: scale factor goes 1 → 2 when the second finger
/// moves from 100 px to 200 px away from the first (span 50 → 100,
/// focal = midpoint), with start+update on the accepting move and an
/// end when a finger lifts (Flutter `gestures/scale.dart`).
#[test]
fn pinch_scale_focal_and_end_on_lift() {
    let mut app = gesture_test_app();
    let updates = Arc::new(Mutex::new(Vec::<ScaleUpdateDetails>::new()));
    let (starts, ends) = (counter(), counter());
    let detector = {
        let mut commands = app.world_mut().commands();
        let (u, s, e) = (Arc::clone(&updates), Arc::clone(&starts), Arc::clone(&ends));
        let entity = GestureDetector::new()
            .opaque()
            .on_scale_start(move |_, _| super::bump(&s))
            .on_scale_update(move |_, details| u.lock().unwrap().push(details))
            .on_scale_end(move |_, _: ScaleEndDetails| super::bump(&e))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    let first = PointerId::Touch(1);
    let second = PointerId::Touch(2);
    press(&mut app, detector, first, 100.0, 100.0);
    press(&mut app, detector, second, 200.0, 100.0);
    // Second finger moves out: focal (150,100) → (200,100), span 50 → 100.
    app.world_mut().trigger(PointerDrag {
        entity: detector,
        pointer: pointer_with_id(second, 300.0, 100.0),
        button: PointerButton::Primary,
        distance: Vec2::new(100.0, 0.0),
        delta: Vec2::new(100.0, 0.0),
    });
    assert_eq!(count(&starts), 1, "scale start fired on the accepting move");
    {
        let updates = updates.lock().unwrap();
        assert_eq!(updates.len(), 1, "update fires on the accepting move too");
        let update = &updates[0];
        assert!((update.scale - 2.0).abs() < 1e-4, "scale {}", update.scale);
        assert_eq!(
            update.focal_point,
            Vec2::new(200.0, 100.0),
            "focal midpoint"
        );
        assert_eq!(update.pointer_count, 2);
        assert_eq!(update.focal_point_delta, Vec2::new(50.0, 0.0));
    }

    // Lifting the second finger reconfigures: end fires.
    release(&mut app, detector, second, 300.0, 100.0);
    assert_eq!(count(&ends), 1, "reconfigure fired scale end");
    // Lifting the last finger while not started fires nothing more.
    release(&mut app, detector, first, 100.0, 100.0);
    assert_eq!(count(&ends), 1);
}

/// Rotation follows Flutter's `_computeRotationFactor` verbatim
/// (`gestures/scale.dart:487-510`): angle of (start − end) now minus the
/// angle at rebase, with no normalization.
/// INT-02: scale end velocity and scale-factor velocity come from
/// Flutter's least-squares VelocityTracker over retained samples
/// (`gestures/scale.dart:694-709,762`), not two-sample differences.
#[test]
fn scale_end_velocities_use_least_squares_tracker() {
    let mut app = gesture_test_app();
    let end_details: Arc<Mutex<Option<ScaleEndDetails>>> = Arc::new(Mutex::new(None));
    let end_for_callback = Arc::clone(&end_details);
    let detector = {
        let mut commands = app.world_mut().commands();
        let entity = GestureDetector::new()
            .opaque()
            .on_scale_end(move |_, details: ScaleEndDetails| {
                *end_for_callback.lock().unwrap() = Some(details);
            })
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    // Prime the clock so every tick below advances exactly 20 ms.
    tick(&mut app, 0.01);
    let first = PointerId::Touch(1);
    let second = PointerId::Touch(2);
    press(&mut app, detector, first, 0.0, 0.0);
    press(&mut app, detector, second, 100.0, 0.0);
    // Three moves 20 ms apart at +20 px each: the second pointer's
    // LSQ velocity is 1000 px/s and the span ratio goes 1.2, 1.4, 1.6
    // (LSQ scale rate 10.0/s).
    for step in 1..=3 {
        tick(&mut app, 0.02);
        let x = 20.0_f32.mul_add(f32::from(u8::try_from(step).unwrap_or(1)), 100.0);
        app.world_mut().trigger(PointerDrag {
            entity: detector,
            pointer: pointer_with_id(second, x, 0.0),
            button: PointerButton::Primary,
            distance: Vec2::new(x - 100.0, 0.0),
            delta: Vec2::new(20.0, 0.0),
        });
    }
    release(&mut app, detector, second, 160.0, 0.0);
    let details = end_details.lock().unwrap().expect("scale end fired");
    assert!(
        (details.velocity.x - 1000.0).abs() < 2.0,
        "least-squares departing velocity, got {:?}",
        details.velocity
    );
    assert!(
        (details.scale_velocity - 10.0).abs() < 0.2,
        "least-squares scale velocity, got {}",
        details.scale_velocity
    );
}

#[test]
fn scale_rotation_matches_flutter_formula() {
    let mut app = gesture_test_app();
    let updates = Arc::new(Mutex::new(Vec::<ScaleUpdateDetails>::new()));
    let detector = {
        let mut commands = app.world_mut().commands();
        let u = Arc::clone(&updates);
        let entity = GestureDetector::new()
            .opaque()
            .on_scale_update(move |_, details| u.lock().unwrap().push(details))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let first = PointerId::Touch(1);
    let second = PointerId::Touch(2);
    press(&mut app, detector, first, 100.0, 100.0);
    press(&mut app, detector, second, 200.0, 100.0);
    // Rotate the pair by 90°: second finger (200,100) → (100,200).
    // Initial angle atan2(0, -100) = π; current atan2(-100, 0) = −π/2;
    // Flutter reports the raw difference −3π/2.
    app.world_mut().trigger(PointerDrag {
        entity: detector,
        pointer: pointer_with_id(second, 100.0, 200.0),
        button: PointerButton::Primary,
        distance: Vec2::new(-100.0, 100.0),
        delta: Vec2::new(-100.0, 100.0),
    });
    let updates = updates.lock().unwrap();
    assert_eq!(updates.len(), 1, "focal travel past the pan slop accepts");
    let expected = -3.0 * std::f32::consts::PI / 2.0;
    assert!(
        (updates[0].rotation - expected).abs() < 0.01,
        "rotation {} vs Flutter formula {}",
        updates[0].rotation,
        expected
    );
}

/// Bug 1 regression (scale accept across pointer arenas): the first
/// tracked pointer's arena already has another member accepted, so the
/// scale recognizer must reject overall and must not mark the second
/// pointer's arena either. On the old code the loop kept resolving the
/// remaining pointers after the first rejection, so the second arena
/// recorded the scale member as its accepter (and its tap/drag members
/// were rejected) even though scale never started.
#[test]
fn scale_accept_rejected_by_first_pointer_marks_no_other_arena() {
    let mut app = gesture_test_app();
    let starts = counter();
    let detector = {
        let mut commands = app.world_mut().commands();
        let starts_fn = Arc::clone(&starts);
        let entity = GestureDetector::new()
            .opaque()
            .on_scale_start(move |_, _| super::bump(&starts_fn))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    let first = PointerId::Touch(1);
    let second = PointerId::Touch(2);
    press(&mut app, detector, first, 100.0, 100.0);
    press(&mut app, detector, second, 200.0, 100.0);

    // Another member wins the first pointer's arena before scale can
    // accept: that arena must decide against scale.
    let other = app.world_mut().spawn_empty().id();
    {
        let mut arena = app.world_mut().resource_mut::<GestureArenaState>();
        arena.add_member(first, other, GestureArenaKind::Tap);
        assert!(arena.resolve_accepted(first, other, GestureArenaKind::Tap,));
    }

    // Accepting pinch move for the second finger (span 50 -> 100).
    app.world_mut().trigger(PointerDrag {
        entity: detector,
        pointer: pointer_with_id(second, 300.0, 100.0),
        button: PointerButton::Primary,
        distance: Vec2::new(100.0, 0.0),
        delta: Vec2::new(100.0, 0.0),
    });

    assert_eq!(
        count(&starts),
        0,
        "scale must not start when the first pointer's arena rejects it"
    );
    let arena = app.world().resource::<GestureArenaState>();
    assert_eq!(
        arena
            .accepted_by(first)
            .expect("first arena accepter")
            .kind(),
        GestureArenaKind::Tap,
        "first arena keeps its earlier accepter"
    );
    assert!(
        arena.accepted_by(second).is_none(),
        "second arena must stay unmarked when the overall accept rejects"
    );
}
