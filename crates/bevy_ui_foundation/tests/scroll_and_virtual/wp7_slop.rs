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

use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy::picking::events::{Pointer, PointerDrag, PointerDragEnd, PointerDragStart};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy_ui_foundation::IntoUiElement;
use bevy_ui_foundation::ScrollViewState;
use bevy_ui_foundation::prelude::ScrollView;
use bevy_ui_foundation::scroll::ScrollAxis;

use super::common::scroll_test_app;
use super::{drag_hit, spawn_vertical_view, tracker, trigger_drag, trigger_drag_start};

fn pointer_with_id(id: PointerId) -> Pointer {
    Pointer::new(
        id,
        Location {
            target: NormalizedRenderTarget::None {
                width: 800,
                height: 600,
            },
            position: Vec2::new(100.0, 100.0),
        },
    )
}

fn trigger_drag_start_with(app: &mut App, entity: Entity, pointer: Pointer) {
    app.world_mut().trigger(PointerDragStart {
        entity,
        pointer,
        button: PointerButton::Primary,
        hit: drag_hit(),
    });
}

fn trigger_drag_with(app: &mut App, entity: Entity, pointer: Pointer, distance: Vec2, delta: Vec2) {
    app.world_mut().trigger(PointerDrag {
        entity,
        pointer,
        button: PointerButton::Primary,
        distance,
        delta,
    });
}

fn trigger_drag_end_with(app: &mut App, entity: Entity, pointer: Pointer, distance: Vec2) {
    app.world_mut().trigger(PointerDragEnd {
        entity,
        pointer,
        button: PointerButton::Primary,
        distance,
    });
}

/// A 1.5 px mouse drag already accepts (precise hit slop 1 px) and
/// applies the 0.5 px excess — mice never wait for the 18 px touch slop.
#[test]
fn mouse_scroll_drag_accepts_below_two_pixels() {
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    trigger_drag_start(&mut app, root);
    trigger_drag(&mut app, root, Vec2::new(0.0, -1.5), Vec2::new(0.0, -1.5));
    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.offset.y - 0.5).abs() < 1e-3,
        "1.5 px mouse travel applies its 0.5 px excess, got {}",
        state.offset.y
    );
    assert!(tracker(&app, root).is_scrolling());
}

/// A both-axes view breaks only past the 36 px touch pan slop
/// (`kPanSlop`): 30 px of touch travel does not scroll at all, 40 px
/// applies the 4 px excess.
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
        (state.offset.x - 4.0).abs() < 1e-3,
        "40 px travel applies the 4 px excess past the pan slop, got {}",
        state.offset.x
    );
    trigger_drag_end_with(&mut app, root, touch, Vec2::new(-40.0, 0.0));
}
