//! WP-7 kind-aware scroll slop tests.
//!
//! Flutter references: mouse hit slop 1 px (`kPrecisePointerHitSlop`,
//! `gestures/constants.dart:103`), mouse pan slop 2 px (`:106`), touch pan
//! slop 36 px (`kPanSlop`, `:76`); accept rules in
//! `gestures/events.dart:2550-2576` (`computeHitSlop`/`computePanSlop`)
//! and `gestures/monodrag.dart:1090` (pan accept).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::doc_markdown,
    clippy::too_many_lines
)]

use super::helpers::{pointer_with_id, trigger_drag_end_with, trigger_drag_with};
use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::math::Vec2;
use bevy::picking::events::{Pointer, PointerClick, PointerDragStart};
use bevy::picking::pointer::{PointerButton, PointerId};
use bevy_ui_foundation::IntoUiElement;
use bevy_ui_foundation::ScrollViewState;
use bevy_ui_foundation::prelude::ScrollView;
use bevy_ui_foundation::scroll::ScrollAxis;

use super::common::scroll_test_app;
use super::{drag_hit, spawn_vertical_view, tracker, trigger_drag, trigger_drag_start};

fn trigger_drag_start_with(app: &mut App, entity: Entity, pointer: Pointer) {
    app.world_mut().trigger(PointerDragStart {
        entity,
        pointer,
        button: PointerButton::Primary,
        hit: drag_hit(),
    });
}

/// A 1.5 px mouse drag already accepts (precise hit slop 1 px); the
/// acceptance sample itself discards its pending travel (#384), and
/// post-acceptance increments apply — mice never wait for the 18 px
/// touch slop.
#[test]
fn mouse_scroll_drag_accepts_below_two_pixels() {
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    // A host click observer on the root makes the drag contested
    // (#380), so the kind-aware slop values below still drive it.
    app.world_mut()
        .entity_mut(root)
        .observe(|_: On<PointerClick>| {});
    app.world_mut().flush();
    trigger_drag_start(&mut app, root);
    trigger_drag(&mut app, root, Vec2::new(0.0, -1.5), Vec2::new(0.0, -1.5));
    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        state.offset.y.abs() < 1e-3,
        "acceptance sample applies nothing yet, got {}",
        state.offset.y
    );
    assert!(tracker(&app, root).is_scrolling());
    trigger_drag(&mut app, root, Vec2::new(0.0, -3.0), Vec2::new(0.0, -1.5));
    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.offset.y - 1.5).abs() < 1e-3,
        "post-acceptance increments apply, got {}",
        state.offset.y
    );
}

/// A both-axes view breaks only past the 36 px touch pan slop
/// (`kPanSlop`): 30 px of touch travel does not scroll at all, and
/// the acceptance sample at 40 px applies nothing (#384 discard);
/// post-acceptance increments apply.
#[test]
fn both_axis_touch_drag_breaks_past_pan_slop() {
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::new(ScrollAxis::Both)
            .extents(Vec2::new(400.0, 400.0), Vec2::new(2_000.0, 2_000.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.world_mut()
        .entity_mut(root)
        .observe(|_: On<PointerClick>| {});
    app.world_mut().flush();
    let touch = pointer_with_id(PointerId::Touch(4));
    trigger_drag_start_with(&mut app, root, touch.clone());
    trigger_drag_with(
        &mut app,
        root,
        touch.clone(),
        Vec2::new(-30.0, 0.0),
        Vec2::new(-30.0, 0.0),
    );
    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(state.offset, Vec2::ZERO, "30 px is inside the pan slop");
    assert!(!tracker(&app, root).is_scrolling());

    trigger_drag_with(
        &mut app,
        root,
        touch.clone(),
        Vec2::new(-40.0, 0.0),
        Vec2::new(-10.0, 0.0),
    );
    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        state.offset.x.abs() < 1e-3,
        "acceptance sample discards pending travel (#384), got {}",
        state.offset.x
    );
    trigger_drag_with(
        &mut app,
        root,
        touch.clone(),
        Vec2::new(-50.0, 0.0),
        Vec2::new(-10.0, 0.0),
    );
    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.offset.x - 10.0).abs() < 1e-3,
        "post-acceptance increments apply, got {}",
        state.offset.x
    );
    trigger_drag_end_with(&mut app, root, touch, Vec2::new(-40.0, 0.0));
}
