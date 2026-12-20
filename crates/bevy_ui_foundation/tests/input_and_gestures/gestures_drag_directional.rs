//! WP-23-1 drag-family terminal semantics and directional drags
//! (GEST-01/GEST-02): the Flutter `_DragState` machine
//! (`didStopTrackingLastPointer`, `gestures/monodrag.dart:759-764`,
//! `_checkCancel` at `:902-906`) — a still-possible recognizer cancels,
//! an accepted one ends; `onDown` fires synchronously at press; and the
//! horizontal/vertical recognizers accept on axis-filtered travel only
//! (`_getDeltaForDetails` / `_getPrimaryValueFromOffset`,
//! `gestures/monodrag.dart`), with axis-filtered update deltas and end
//! velocities. Flutter reference values: `kTouchSlop` 18
//! (`gestures/constants.dart:65`), `kPanSlop` 36 (`:76`).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::str_to_string,
    clippy::doc_markdown,
    clippy::too_many_lines,
    clippy::significant_drop_tightening,
    clippy::assert_is_empty,
    clippy::many_single_char_names
)]

use std::sync::{Arc, Mutex};

use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::math::Vec2;
use bevy::picking::events::{
    Pointer, PointerCancel, PointerDrag, PointerDragEnd, PointerDragStart, PointerPress,
    PointerRelease,
};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy_ui_foundation::input::{
    DragDownDetails, DragEndDetails, DragUpdateDetails, GestureArenaKind, GestureDetector,
    GestureDragCancelled, GestureDragDown, GestureDragEnded, GestureHorizontalDragCancelled,
    GestureHorizontalDragStarted, GesturePanCancelled, GestureVerticalDragCancelled,
    GestureVerticalDragStarted,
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

// The WP-23-1 tests follow (moved verbatim from `gestures_drag_scale.rs`
// when that file crossed the 1,000-line limit).
/// An *accepted* drag whose pointer is cancelled by the backend fires
/// end (with the tracker velocity), never cancel — Flutter's
/// `didStopTrackingLastPointer` accepted branch (`_checkEnd`,
/// `gestures/monodrag.dart:763-764`). This inverts the pre-WP-23-1
/// assertion, which pinned the inverted cancel semantics (GEST-01).
#[test]
fn accepted_drag_pointer_cancel_fires_end_not_cancel() {
    let mut app = gesture_test_app();
    let (starts, cancels) = (counter(), counter());
    let ends = Arc::new(Mutex::new(Vec::<DragEndDetails>::new()));
    let (cancel_events, ended_events) = (counter(), counter());
    let detector = {
        let mut commands = app.world_mut().commands();
        let (s, c, e) = (Arc::clone(&starts), Arc::clone(&cancels), Arc::clone(&ends));
        let entity = GestureDetector::new()
            .opaque()
            .on_drag_start(move |_, _| super::bump(&s))
            .on_drag_cancel(move |_| super::bump(&c))
            .on_drag_end(move |_, details| e.lock().unwrap().push(details))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let event_counter = Arc::clone(&cancel_events);
    app.world_mut()
        .entity_mut(detector)
        .observe(move |_: On<GestureDragCancelled>| super::bump(&event_counter));
    let event_counter = Arc::clone(&ended_events);
    app.world_mut()
        .entity_mut(detector)
        .observe(move |_: On<GestureDragEnded>| super::bump(&event_counter));

    let touch = PointerId::Touch(3);
    press(&mut app, detector, touch, 100.0, 100.0);
    drag_start(&mut app, detector, touch, 100.0, 100.0);
    tick(&mut app, 0.01);
    drag(
        &mut app,
        detector,
        touch,
        Vec2::new(40.0, 0.0),
        Vec2::new(40.0, 0.0),
    );
    assert_eq!(count(&starts), 1);
    tick(&mut app, 0.01);
    drag(
        &mut app,
        detector,
        touch,
        Vec2::new(60.0, 0.0),
        Vec2::new(20.0, 0.0),
    );
    tick(&mut app, 0.01);

    app.world_mut().trigger(PointerCancel {
        entity: detector,
        pointer: pointer_with_id(touch, 180.0, 100.0),
        hit: hit(),
    });
    assert_eq!(count(&cancels), 0, "accepted drag never cancels");
    {
        let ends = ends.lock().unwrap();
        assert_eq!(ends.len(), 1, "accepted drag ends on pointer cancel");
        assert!(
            ends[0].velocity.x > 0.0,
            "end carries the +x tracker velocity, got {}",
            ends[0].velocity
        );
        assert_eq!(ends[0].primary_velocity, None, "generic drag is two-axis");
    }
    app.world_mut().flush();
    assert_eq!(count(&ended_events), 1, "GestureDragEnded mirrored");
    assert_eq!(count(&cancel_events), 0, "no cancel event after acceptance");

    drag_end(&mut app, detector, touch, Vec2::new(80.0, 0.0));
    assert_eq!(ends.lock().unwrap().len(), 1, "no second end after cancel");
}

/// A drag still in its `possible` state (down fired, slop not crossed)
/// answers a terminal pointer event with cancel: `PointerCancel` while
/// pending, and a below-slop release (`kTouchSlop - 1` = 17 px, touch)
/// alike (`gestures/monodrag.dart:759-761`, `_checkCancel` at
/// `:902-906`; Flutter's transformed-monodrag test reads cancel count 1
/// for the below-slop drag). Past the slop (`kTouchSlop + 1` = 19 px)
/// the same release ends instead, with no cancel.
#[test]
fn possible_drag_cancels_on_pointer_cancel_and_below_slop_release() {
    let mut app = gesture_test_app();
    let downs = Arc::new(Mutex::new(Vec::<DragDownDetails>::new()));
    let (starts, cancels, ends) = (counter(), counter(), counter());
    let (down_events, cancel_events) = (counter(), counter());
    let detector = {
        let mut commands = app.world_mut().commands();
        let (d, s, c, e) = (
            Arc::clone(&downs),
            Arc::clone(&starts),
            Arc::clone(&cancels),
            Arc::clone(&ends),
        );
        let entity = GestureDetector::new()
            .opaque()
            .on_drag_down(move |_, details| d.lock().unwrap().push(details))
            .on_drag_start(move |_, _| super::bump(&s))
            .on_drag_cancel(move |_| super::bump(&c))
            .on_drag_end(move |_, _| super::bump(&e))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let event_counter = Arc::clone(&down_events);
    app.world_mut()
        .entity_mut(detector)
        .observe(move |_: On<GestureDragDown>| super::bump(&event_counter));
    let event_counter = Arc::clone(&cancel_events);
    app.world_mut()
        .entity_mut(detector)
        .observe(move |_: On<GestureDragCancelled>| super::bump(&event_counter));

    // Press: onDragDown fires synchronously at press, before any move.
    let first = PointerId::Touch(1);
    press(&mut app, detector, first, 100.0, 100.0);
    {
        let downs = downs.lock().unwrap();
        assert_eq!(downs.len(), 1, "onDragDown fired at press");
        assert_eq!(downs[0].global_position, Vec2::new(100.0, 100.0));
    }
    app.world_mut().flush();
    assert_eq!(count(&down_events), 1, "GestureDragDown mirrored");

    // PointerCancel while possible: cancel, no start, no end.
    drag_start(&mut app, detector, first, 100.0, 100.0);
    drag(
        &mut app,
        detector,
        first,
        Vec2::new(10.0, 0.0),
        Vec2::new(10.0, 0.0),
    );
    assert_eq!(count(&starts), 0, "10 px is inside the 18 px touch slop");
    app.world_mut().trigger(PointerCancel {
        entity: detector,
        pointer: pointer_with_id(first, 110.0, 100.0),
        hit: hit(),
    });
    assert_eq!(count(&cancels), 1, "possible drag cancels on PointerCancel");
    assert_eq!(count(&ends), 0);
    app.world_mut().flush();
    assert_eq!(count(&cancel_events), 1, "GestureDragCancelled mirrored");
    drag_end(&mut app, detector, first, Vec2::new(10.0, 0.0));
    assert_eq!(count(&cancels), 1, "terminal is once-only");
    assert_eq!(count(&ends), 0);

    // Below-slop release: 17 px (< kTouchSlop 18) then up — cancel.
    let second = PointerId::Touch(2);
    press(&mut app, detector, second, 100.0, 100.0);
    drag_start(&mut app, detector, second, 100.0, 100.0);
    drag(
        &mut app,
        detector,
        second,
        Vec2::new(17.0, 0.0),
        Vec2::new(17.0, 0.0),
    );
    assert_eq!(count(&starts), 0, "17 px does not accept");
    drag_end(&mut app, detector, second, Vec2::new(17.0, 0.0));
    assert_eq!(count(&cancels), 2, "below-slop release cancels");
    assert_eq!(count(&ends), 0);

    // Past-slop release: 19 px (> kTouchSlop 18) accepts, ends, no cancel.
    let third = PointerId::Touch(3);
    press(&mut app, detector, third, 100.0, 100.0);
    drag_start(&mut app, detector, third, 100.0, 100.0);
    drag(
        &mut app,
        detector,
        third,
        Vec2::new(19.0, 0.0),
        Vec2::new(19.0, 0.0),
    );
    assert_eq!(count(&starts), 1, "19 px accepts past the touch slop");
    drag_end(&mut app, detector, third, Vec2::new(19.0, 0.0));
    assert_eq!(count(&ends), 1, "accepted drag ends at release");
    assert_eq!(count(&cancels), 2, "accepted drag never cancels");
}

/// Pan mirrors drag: `onPanDown` at press, and a release inside the
/// 36 px touch pan slop (`kPanSlop`) cancels the still-possible pan;
/// past it, pan starts and ends.
#[test]
fn possible_pan_cancels_on_below_slop_release() {
    let mut app = gesture_test_app();
    let downs = Arc::new(Mutex::new(Vec::<DragDownDetails>::new()));
    let (starts, cancels, ends) = (counter(), counter(), counter());
    let cancel_events = counter();
    let detector = {
        let mut commands = app.world_mut().commands();
        let (d, s, c, e) = (
            Arc::clone(&downs),
            Arc::clone(&starts),
            Arc::clone(&cancels),
            Arc::clone(&ends),
        );
        let entity = GestureDetector::new()
            .opaque()
            .on_pan_down(move |_, details| d.lock().unwrap().push(details))
            .on_pan_start(move |_, _| super::bump(&s))
            .on_pan_cancel(move |_| super::bump(&c))
            .on_pan_end(move |_, _| super::bump(&e))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let event_counter = Arc::clone(&cancel_events);
    app.world_mut()
        .entity_mut(detector)
        .observe(move |_: On<GesturePanCancelled>| super::bump(&event_counter));

    let first = PointerId::Touch(4);
    press(&mut app, detector, first, 100.0, 100.0);
    assert_eq!(downs.lock().unwrap().len(), 1, "onPanDown fired at press");
    drag_start(&mut app, detector, first, 100.0, 100.0);
    drag(
        &mut app,
        detector,
        first,
        Vec2::new(30.0, 0.0),
        Vec2::new(30.0, 0.0),
    );
    assert_eq!(count(&starts), 0, "30 px is inside the 36 px pan slop");
    release(&mut app, detector, first, 130.0, 100.0);
    assert_eq!(count(&cancels), 1, "possible pan cancels at release");
    assert_eq!(count(&ends), 0);
    app.world_mut().flush();
    assert_eq!(count(&cancel_events), 1, "GesturePanCancelled mirrored");

    let second = PointerId::Touch(5);
    press(&mut app, detector, second, 100.0, 100.0);
    drag_start(&mut app, detector, second, 100.0, 100.0);
    drag(
        &mut app,
        detector,
        second,
        Vec2::new(40.0, 0.0),
        Vec2::new(40.0, 0.0),
    );
    assert_eq!(count(&starts), 1, "40 px breaks the pan slop");
    release(&mut app, detector, second, 140.0, 100.0);
    assert_eq!(count(&ends), 1, "accepted pan ends at release");
    assert_eq!(count(&cancels), 1, "accepted pan never cancels");
}

/// Horizontal drag is axis-locked: pure vertical travel past every slop
/// (40 px down) never accepts it; acceptance needs axis-filtered
/// horizontal travel past the 18 px touch hit slop, updates report
/// `delta.y == 0` with `primary_delta == Some(delta.x)`, and the end
/// velocity is axis-filtered (`velocity.y == 0`).
#[test]
fn horizontal_drag_is_axis_locked_and_filters_update_and_velocity() {
    let mut app = gesture_test_app();
    let downs = Arc::new(Mutex::new(Vec::<DragDownDetails>::new()));
    let updates = Arc::new(Mutex::new(Vec::<DragUpdateDetails>::new()));
    let ends = Arc::new(Mutex::new(Vec::<DragEndDetails>::new()));
    let (starts, cancels) = (counter(), counter());
    let started_events = counter();
    let detector = {
        let mut commands = app.world_mut().commands();
        let (down_sink, update_sink, end_sink, start_counter, cancel_counter) = (
            Arc::clone(&downs),
            Arc::clone(&updates),
            Arc::clone(&ends),
            Arc::clone(&starts),
            Arc::clone(&cancels),
        );
        let entity = GestureDetector::new()
            .opaque()
            .on_horizontal_drag_down(move |_, details| down_sink.lock().unwrap().push(details))
            .on_horizontal_drag_start(move |_, _| super::bump(&start_counter))
            .on_horizontal_drag_update(move |_, details| update_sink.lock().unwrap().push(details))
            .on_horizontal_drag_end(move |_, details| end_sink.lock().unwrap().push(details))
            .on_horizontal_drag_cancel(move |_| super::bump(&cancel_counter))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let event_counter = Arc::clone(&started_events);
    app.world_mut()
        .entity_mut(detector)
        .observe(move |_: On<GestureHorizontalDragStarted>| super::bump(&event_counter));

    let touch = PointerId::Touch(7);
    press(&mut app, detector, touch, 100.0, 100.0);
    {
        let downs = downs.lock().unwrap();
        assert_eq!(downs.len(), 1, "onHorizontalDragDown fired at press");
        assert_eq!(downs[0].global_position, Vec2::new(100.0, 100.0));
    }
    drag_start(&mut app, detector, touch, 100.0, 100.0);

    // Pure vertical travel: 40 px past the 18 px hit slop Euclidean,
    // but zero horizontal travel — a horizontal recognizer must not start.
    drag(
        &mut app,
        detector,
        touch,
        Vec2::new(0.0, 40.0),
        Vec2::new(0.0, 40.0),
    );
    assert_eq!(
        count(&starts),
        0,
        "vertical travel never accepts horizontal drag"
    );
    assert!(
        app.world()
            .resource::<GestureArenaState>()
            .accepted_by(touch)
            .is_none(),
        "no arena accepter on vertical-only travel"
    );

    tick(&mut app, 0.01);
    drag(
        &mut app,
        detector,
        touch,
        Vec2::new(30.0, 40.0),
        Vec2::new(30.0, 0.0),
    );
    assert_eq!(count(&starts), 1, "30 px horizontal travel accepts");
    app.world_mut().flush();
    assert_eq!(
        count(&started_events),
        1,
        "GestureHorizontalDragStarted mirrored"
    );
    assert_eq!(
        app.world()
            .resource::<GestureArenaState>()
            .accepted_by(touch)
            .expect("horizontal accepter")
            .kind(),
        GestureArenaKind::HorizontalDrag,
        "the horizontal arena member accepted"
    );

    tick(&mut app, 0.01);
    drag(
        &mut app,
        detector,
        touch,
        Vec2::new(50.0, 55.0),
        Vec2::new(20.0, 15.0),
    );
    {
        let updates = updates.lock().unwrap();
        assert_eq!(updates.len(), 1);
        assert_eq!(updates[0].delta, Vec2::new(20.0, 0.0), "cross axis zeroed");
        assert_eq!(updates[0].primary_delta, Some(20.0));
    }

    tick(&mut app, 0.01);
    drag_end(&mut app, detector, touch, Vec2::new(50.0, 55.0));
    {
        let ends = ends.lock().unwrap();
        assert_eq!(ends.len(), 1, "accepted horizontal drag ends");
        assert_eq!(ends[0].velocity.y, 0.0, "velocity axis-filtered");
        assert_eq!(
            ends[0].primary_velocity,
            Some(ends[0].velocity.x),
            "primary velocity is the horizontal component"
        );
    }
    assert_eq!(count(&cancels), 0, "accepted horizontal drag never cancels");
}

/// Vertical mirror of the horizontal lock: horizontal-only travel never
/// accepts it, a below-axis-slop release cancels the still-possible
/// vertical recognizer, and an accepted vertical drag reports
/// `delta.x == 0` / `primary_delta == Some(delta.y)` with an
/// axis-filtered end velocity.
#[test]
fn vertical_drag_is_axis_locked_and_cancels_below_slop() {
    let mut app = gesture_test_app();
    let updates = Arc::new(Mutex::new(Vec::<DragUpdateDetails>::new()));
    let ends = Arc::new(Mutex::new(Vec::<DragEndDetails>::new()));
    let (starts, cancels) = (counter(), counter());
    let cancelled_events = counter();
    let detector = {
        let mut commands = app.world_mut().commands();
        let (u, e, s, c) = (
            Arc::clone(&updates),
            Arc::clone(&ends),
            Arc::clone(&starts),
            Arc::clone(&cancels),
        );
        let entity = GestureDetector::new()
            .opaque()
            .on_vertical_drag_start(move |_, _| super::bump(&s))
            .on_vertical_drag_update(move |_, details| u.lock().unwrap().push(details))
            .on_vertical_drag_end(move |_, details| e.lock().unwrap().push(details))
            .on_vertical_drag_cancel(move |_| super::bump(&c))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let event_counter = Arc::clone(&cancelled_events);
    app.world_mut()
        .entity_mut(detector)
        .observe(move |_: On<GestureVerticalDragCancelled>| super::bump(&event_counter));

    // Horizontal-only travel, then release: never accepted, cancels.
    let first = PointerId::Touch(8);
    press(&mut app, detector, first, 100.0, 100.0);
    drag_start(&mut app, detector, first, 100.0, 100.0);
    drag(
        &mut app,
        detector,
        first,
        Vec2::new(40.0, 0.0),
        Vec2::new(40.0, 0.0),
    );
    assert_eq!(
        count(&starts),
        0,
        "horizontal travel never accepts vertical drag"
    );
    release(&mut app, detector, first, 140.0, 100.0);
    assert_eq!(
        count(&cancels),
        1,
        "possible vertical drag cancels at release"
    );
    assert!(ends.lock().unwrap().is_empty());
    app.world_mut().flush();
    assert_eq!(
        count(&cancelled_events),
        1,
        "GestureVerticalDragCancelled mirrored"
    );

    // Vertical travel accepts; updates/end are axis-filtered.
    let second = PointerId::Touch(9);
    press(&mut app, detector, second, 100.0, 100.0);
    drag_start(&mut app, detector, second, 100.0, 100.0);
    drag(
        &mut app,
        detector,
        second,
        Vec2::new(0.0, 30.0),
        Vec2::new(0.0, 30.0),
    );
    assert_eq!(count(&starts), 1, "30 px vertical travel accepts");
    drag(
        &mut app,
        detector,
        second,
        Vec2::new(15.0, 50.0),
        Vec2::new(15.0, 20.0),
    );
    {
        let updates = updates.lock().unwrap();
        assert_eq!(updates.len(), 1);
        assert_eq!(updates[0].delta, Vec2::new(0.0, 20.0), "cross axis zeroed");
        assert_eq!(updates[0].primary_delta, Some(20.0));
    }
    drag_end(&mut app, detector, second, Vec2::new(15.0, 50.0));
    {
        let ends = ends.lock().unwrap();
        assert_eq!(ends.len(), 1, "accepted vertical drag ends");
        assert_eq!(ends[0].velocity.x, 0.0, "velocity axis-filtered");
        assert_eq!(
            ends[0].primary_velocity,
            Some(ends[0].velocity.y),
            "primary velocity is the vertical component"
        );
    }
    assert_eq!(count(&cancels), 1, "accepted vertical drag never cancels");
}

/// Horizontal and vertical recognizers on one surface compete in the
/// arena: the first axis to cross the hit slop wins and the still-
/// possible sibling is cancelled at that moment (Flutter's arena
/// reject), not deferred to release.
#[test]
fn horizontal_and_vertical_compete_first_axis_wins_sibling_cancels() {
    let mut app = gesture_test_app();
    let v_updates = Arc::new(Mutex::new(Vec::<DragUpdateDetails>::new()));
    let (h_starts, v_starts, h_cancels, v_cancels, h_updates, h_ends, v_ends) = (
        counter(),
        counter(),
        counter(),
        counter(),
        counter(),
        counter(),
        counter(),
    );
    let (v_started_events, h_cancelled_events) = (counter(), counter());
    let detector = {
        let mut commands = app.world_mut().commands();
        let (hs, vs, hc, vc, hu, he, ve, vu) = (
            Arc::clone(&h_starts),
            Arc::clone(&v_starts),
            Arc::clone(&h_cancels),
            Arc::clone(&v_cancels),
            Arc::clone(&h_updates),
            Arc::clone(&h_ends),
            Arc::clone(&v_ends),
            Arc::clone(&v_updates),
        );
        let entity = GestureDetector::new()
            .opaque()
            .on_horizontal_drag_start(move |_, _| super::bump(&hs))
            .on_horizontal_drag_update(move |_, _| super::bump(&hu))
            .on_horizontal_drag_end(move |_, _| super::bump(&he))
            .on_horizontal_drag_cancel(move |_| super::bump(&hc))
            .on_vertical_drag_start(move |_, _| super::bump(&vs))
            .on_vertical_drag_update(move |_, details| vu.lock().unwrap().push(details))
            .on_vertical_drag_end(move |_, _| super::bump(&ve))
            .on_vertical_drag_cancel(move |_| super::bump(&vc))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let event_counter = Arc::clone(&v_started_events);
    app.world_mut()
        .entity_mut(detector)
        .observe(move |_: On<GestureVerticalDragStarted>| super::bump(&event_counter));
    let event_counter = Arc::clone(&h_cancelled_events);
    app.world_mut()
        .entity_mut(detector)
        .observe(move |_: On<GestureHorizontalDragCancelled>| super::bump(&event_counter));

    let touch = PointerId::Touch(11);
    press(&mut app, detector, touch, 100.0, 100.0);
    drag_start(&mut app, detector, touch, 100.0, 100.0);
    // Diagonal move: vertical travel 30 px crosses, horizontal 10 px does not.
    drag(
        &mut app,
        detector,
        touch,
        Vec2::new(10.0, 30.0),
        Vec2::new(10.0, 30.0),
    );
    assert_eq!(count(&v_starts), 1, "vertical axis crossed first");
    assert_eq!(count(&h_starts), 0);
    assert_eq!(
        count(&h_cancels),
        1,
        "losing sibling cancels at the arena reject, before release"
    );
    assert_eq!(count(&v_cancels), 0);

    drag(
        &mut app,
        detector,
        touch,
        Vec2::new(40.0, 60.0),
        Vec2::new(30.0, 30.0),
    );
    {
        let updates = v_updates.lock().unwrap();
        assert_eq!(updates.len(), 1);
        assert_eq!(updates[0].delta, Vec2::new(0.0, 30.0));
        assert_eq!(updates[0].primary_delta, Some(30.0));
    }
    assert_eq!(count(&h_updates), 0, "rejected sibling never updates");

    drag_end(&mut app, detector, touch, Vec2::new(40.0, 60.0));
    assert_eq!(count(&v_ends), 1, "winner ends at release");
    assert_eq!(count(&h_ends), 0);
    assert_eq!(count(&h_cancels), 1, "sibling cancel fires exactly once");
    assert_eq!(count(&v_cancels), 0);
    app.world_mut().flush();
    assert_eq!(
        count(&v_started_events),
        1,
        "GestureVerticalDragStarted mirrored"
    );
    assert_eq!(
        count(&h_cancelled_events),
        1,
        "GestureHorizontalDragCancelled mirrored"
    );
}

/// Arena loss on an ancestor: the inner horizontal recognizer accepts
/// and stops `PointerDrag` propagation, so the ancestor's still-
/// possible generic drag never sees the accepting sample — and answers
/// the bubbled release with cancel (not silence, and not end).
#[test]
fn ancestor_drag_cancelled_after_inner_horizontal_wins_arena() {
    let mut app = gesture_test_app();
    // Register the Window component so synthetic pointer events bubble
    // through the hierarchy (mirrors the nested-tap arena test).
    let _window = app.world_mut().spawn(bevy::window::Window::default()).id();
    let (inner_starts, inner_ends, inner_cancels) = (counter(), counter(), counter());
    let (outer_starts, outer_ends, outer_cancels) = (counter(), counter(), counter());
    let outer = {
        let mut commands = app.world_mut().commands();
        let (is, ie, ic) = (
            Arc::clone(&inner_starts),
            Arc::clone(&inner_ends),
            Arc::clone(&inner_cancels),
        );
        let inner = GestureDetector::new()
            .opaque()
            .on_horizontal_drag_start(move |_, _| super::bump(&is))
            .on_horizontal_drag_end(move |_, _| super::bump(&ie))
            .on_horizontal_drag_cancel(move |_| super::bump(&ic));
        let (os, oe, oc) = (
            Arc::clone(&outer_starts),
            Arc::clone(&outer_ends),
            Arc::clone(&outer_cancels),
        );
        let entity = GestureDetector::new()
            .opaque()
            .on_drag_start(move |_, _| super::bump(&os))
            .on_drag_end(move |_, _| super::bump(&oe))
            .on_drag_cancel(move |_| super::bump(&oc))
            .child(inner)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let inner = super::common::children_of(&app, outer)[0];

    let touch = PointerId::Touch(21);
    let drag_at = |app: &mut bevy::app::App, x: f32, y: f32, distance: Vec2, delta: Vec2| {
        app.world_mut().trigger(PointerDrag {
            entity: inner,
            pointer: pointer_with_id(touch, x, y),
            button: PointerButton::Primary,
            distance,
            delta,
        });
    };
    press(&mut app, inner, touch, 10.0, 10.0);
    app.world_mut().flush();
    // 30 px horizontal travel: inner horizontal accepts (axis slop 18),
    // stops propagation; the outer generic drag stays possible.
    drag_at(
        &mut app,
        40.0,
        10.0,
        Vec2::new(30.0, 0.0),
        Vec2::new(30.0, 0.0),
    );
    assert_eq!(count(&inner_starts), 1, "inner horizontal accepts");
    assert_eq!(
        count(&outer_starts),
        0,
        "accepting sample never reaches the ancestor"
    );
    drag_at(
        &mut app,
        60.0,
        10.0,
        Vec2::new(50.0, 0.0),
        Vec2::new(20.0, 0.0),
    );
    assert_eq!(
        count(&outer_starts),
        0,
        "ancestor stays starved while inner tracks"
    );

    // Release bubbles to the ancestor: its possible drag cancels there.
    release(&mut app, inner, touch, 60.0, 10.0);
    assert_eq!(count(&inner_ends), 1, "accepted inner drag ends");
    assert_eq!(count(&inner_cancels), 0);
    assert_eq!(
        count(&outer_cancels),
        1,
        "arena-lost ancestor drag cancels at the terminal release"
    );
    assert_eq!(
        count(&outer_ends),
        0,
        "ancestor never accepted, so never ends"
    );
}
