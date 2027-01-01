//! `CupertinoButton` through the real picking path (#398). Its tap has no
//! travel limit of its own (`postAcceptSlopTolerance: null`,
//! `cupertino/button.dart:565`): only where the finger lifts counts,
//! inside the bounds inflated by `tapMoveSlop()`. With a competing
//! recognizer the 18 dp slop stays.

use super::common::spawn_widget;
use super::tap_slop::{picking_app, settle_rect, touch};

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::input::touch::TouchPhase;
use bevy::math::Vec2;

use bevy_ui_cupertino::components::actions::{CupertinoActivated, CupertinoButton};
use bevy_ui_foundation::ScrollViewState;

/// Touches a button, moves through `stops` (offsets from its centre; `x`
/// is counted from the right edge when `from_edge`) and lifts at the
/// last one. Returns the number of activations.
fn activations(button: CupertinoButton, from_edge: bool, stops: &[f32]) -> usize {
    activations_in(button, false, from_edge, stops)
}

fn activations_in(
    button: CupertinoButton,
    scrolling: bool,
    from_edge: bool,
    stops: &[f32],
) -> usize {
    let (mut app, window) = picking_app();
    let entity = spawn_widget(&mut app, |commands, parent, theme| {
        button.press_slop(70.0).spawn(commands, parent, theme)
    });
    let count = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&count);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |_: On<CupertinoActivated>| {
            sink.fetch_add(1, Ordering::SeqCst);
        });
    if scrolling {
        let parent = app
            .world()
            .get::<ChildOf>(entity)
            .expect("button parent")
            .parent();
        app.world_mut()
            .entity_mut(parent)
            .insert(ScrollViewState::default());
    }
    let (centre, size) = settle_rect(&mut app, entity);
    let start = centre;
    touch(&mut app, window, TouchPhase::Started, start);
    app.update();
    app.update();
    let mut position = start;
    for &stop in stops {
        let origin = if from_edge { size.x / 2.0 } else { 0.0 };
        position = centre + Vec2::new(origin + stop, 0.0);
        touch(&mut app, window, TouchPhase::Moved, position);
        app.update();
    }
    touch(&mut app, window, TouchPhase::Ended, position);
    for _ in 0..3 {
        app.update();
    }
    count.load(Ordering::SeqCst)
}

fn wide() -> CupertinoButton {
    CupertinoButton::filled("A button with a long label")
}

#[test]
fn travel_inside_the_button_still_activates() {
    assert_eq!(activations(wide(), false, &[25.0]), 1);
}

#[test]
fn lifting_just_outside_activates_within_the_slop() {
    assert_eq!(activations(wide(), true, &[60.0]), 1);
}

#[test]
fn lifting_beyond_the_slop_does_not_activate() {
    assert_eq!(activations(wide(), true, &[80.0]), 0);
}

#[test]
fn moving_out_and_back_activates() {
    assert_eq!(activations(wide(), true, &[80.0, -20.0]), 1);
}

#[test]
fn a_long_press_handler_keeps_the_touch_slop() {
    assert_eq!(activations(wide().on_long_press(true), false, &[25.0]), 0);
}

#[test]
fn inside_a_scroll_view_the_touch_slop_stays() {
    assert_eq!(activations_in(wide(), true, false, &[25.0]), 0);
}
