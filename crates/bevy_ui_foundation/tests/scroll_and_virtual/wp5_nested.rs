//! WP-5 nested handoff tests (found-scroll-sliver WP-5: S-07/S-08/F-08
//! simplified — innermost consumes first, the unconsumed remainder
//! forwards to ancestors in the same event; see `scroll/nested.rs`).
//! The wheel-chain cases that replaced the pre-WP-5 trap test live in
//! `core.rs`; these pin the drag handoff and the registration gates.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_precision_loss,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::excessive_precision,
    clippy::suboptimal_flops,
    clippy::doc_markdown,
    clippy::field_reassign_with_default,
    clippy::items_after_statements,
    clippy::explicit_iter_loop,
    clippy::too_many_lines,
    clippy::redundant_clone,
    clippy::assert_is_empty
)]

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::input::touch::TouchPhase;
use bevy::math::Vec2;
use bevy_ui_foundation::ScrollViewState;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::scroll::ScrollPhysics;

use bevy::ui::RelativeCursorPosition;

use super::common::scroll_test_app;
use super::common::tick;
use super::{command_drag_end, command_drag_start, command_trigger_drag, hover, send_wheel};

/// Outer 400x400 viewport / 2000px content with a vertical inner view
/// (300x200 viewport, 500px content, 300px range) nested inside it.
fn spawn_nested(
    app: &mut App,
    inner_offset_y: f32,
    inner_physics: ScrollPhysics,
    inner_content: Vec2,
) -> (Entity, Entity) {
    let outer = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 400.0), Vec2::new(400.0, 2_000.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let inner = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), inner_content)
            .offset(Vec2::new(0.0, inner_offset_y))
            .physics(inner_physics)
            .spawn_into(&mut commands, Some(outer));
        app.world_mut().flush();
        entity
    };
    (outer, inner)
}

fn offset_y(app: &App, entity: Entity) -> f32 {
    app.world()
        .entity(entity)
        .get::<ScrollViewState>()
        .unwrap()
        .offset
        .y
}

/// Spawns the nested pair and inserts a WP-10 coordinator (header
/// `header_px`) on the outer root, at the given outer offset.
fn spawn_coordinated(
    app: &mut App,
    outer_offset_y: f32,
    inner_offset_y: f32,
    header_px: f32,
) -> (Entity, Entity) {
    let (outer, inner) = spawn_nested(
        app,
        inner_offset_y,
        ScrollPhysics::Clamping,
        Vec2::new(300.0, 500.0),
    );
    app.world_mut()
        .entity_mut(outer)
        .insert(NestedScrollCoordinator::new(outer, [inner]).with_header_extent_px(header_px));
    app.world_mut()
        .entity_mut(outer)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .offset
        .y = outer_offset_y;
    (outer, inner)
}

fn set_velocity_y(app: &mut App, entity: Entity, velocity_y: f32) {
    app.world_mut()
        .entity_mut(entity)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .scroll_velocity = Vec2::new(0.0, velocity_y);
}

fn velocity_y(app: &App, entity: Entity) -> f32 {
    app.world()
        .entity(entity)
        .get::<ScrollViewState>()
        .unwrap()
        .scroll_velocity
        .y
}

#[test]
fn drag_at_inner_end_does_not_transfer_gesture_to_outer() {
    // A continuous drag gesture that started on the inner view stays
    // owned by it: when the inner reaches its end the remaining delta is
    // absorbed at the edge instead of being handed to the outer view
    // (no parent scrollbar takeover mid-gesture).
    let mut app = scroll_test_app();
    let (outer, inner) = spawn_nested(
        &mut app,
        300.0,
        ScrollPhysics::Clamping,
        Vec2::new(300.0, 500.0),
    );

    command_drag_start(&mut app, inner);
    // Mouse hit slop is 1px: a -50px drag applies 49px of offset delta.
    command_trigger_drag(
        &mut app,
        inner,
        Vec2::new(0.0, -50.0),
        Vec2::new(0.0, -50.0),
    );

    assert!(
        (offset_y(&app, inner) - 300.0).abs() < 1e-3,
        "inner stays clamped at its end, got {}",
        offset_y(&app, inner)
    );
    assert_eq!(
        offset_y(&app, outer),
        0.0,
        "the outer view must not take over the drag at the inner end"
    );

    command_drag_end(&mut app, inner, Vec2::new(0.0, -50.0));
    app.update();
}

#[test]
fn drag_continues_past_inner_end_without_transferring_to_outer() {
    // The gesture starts on the inner view, scrolls it to its end, and
    // continues with another drag sample in the same gesture: the outer
    // view stays untouched for the whole gesture.
    let mut app = scroll_test_app();
    let (outer, inner) = spawn_nested(
        &mut app,
        280.0,
        ScrollPhysics::Clamping,
        Vec2::new(300.0, 500.0),
    );

    command_drag_start(&mut app, inner);
    command_trigger_drag(
        &mut app,
        inner,
        Vec2::new(0.0, -11.0),
        Vec2::new(0.0, -11.0),
    );
    // Acceptance sample discards its pending travel (#384): the
    // inner has not moved yet.
    assert!((offset_y(&app, inner) - 280.0).abs() < 1e-3);
    assert_eq!(offset_y(&app, outer), 0.0);

    // Continuing the same gesture beyond the inner end must not hand off.
    command_trigger_drag(
        &mut app,
        inner,
        Vec2::new(0.0, -51.0),
        Vec2::new(0.0, -40.0),
    );
    assert!((offset_y(&app, inner) - 300.0).abs() < 1e-3);
    assert_eq!(
        offset_y(&app, outer),
        0.0,
        "continuing the inner drag past its end must not scroll the outer view"
    );

    command_drag_end(&mut app, inner, Vec2::new(0.0, -51.0));
    app.update();
}

#[test]
fn drag_mid_inner_consumes_without_touching_outer() {
    // Innermost-first: while the inner view can consume the whole
    // delta, the outer view must not move (no double application
    // through the outer view's own — inactive — drag observer).
    let mut app = scroll_test_app();
    let (outer, inner) = spawn_nested(
        &mut app,
        0.0,
        ScrollPhysics::Clamping,
        Vec2::new(300.0, 500.0),
    );

    command_drag_start(&mut app, inner);
    command_trigger_drag(
        &mut app,
        inner,
        Vec2::new(0.0, -50.0),
        Vec2::new(0.0, -50.0),
    );
    assert!(
        offset_y(&app, inner).abs() < 1e-3,
        "acceptance sample discards pending travel (#384), got {}",
        offset_y(&app, inner)
    );
    command_trigger_drag(
        &mut app,
        inner,
        Vec2::new(0.0, -100.0),
        Vec2::new(0.0, -50.0),
    );
    assert!(
        (offset_y(&app, inner) - 50.0).abs() < 1e-3,
        "inner consumed the post-acceptance increments, got {}",
        offset_y(&app, inner)
    );
    assert_eq!(offset_y(&app, outer), 0.0, "outer untouched mid-range");

    command_drag_end(&mut app, inner, Vec2::new(0.0, -50.0));
    app.update();
}

#[test]
fn drag_at_inner_edge_clamps_without_transferring_to_outer() {
    // A drag that starts on the inner view takes it to its edge and
    // beyond: the inner consumes only what remains of its range, and the
    // unconsumed remainder is not transferred to the outer view.
    let mut app = scroll_test_app();
    let (outer, inner) = spawn_nested(
        &mut app,
        280.0,
        ScrollPhysics::Clamping,
        Vec2::new(300.0, 500.0),
    );

    command_drag_start(&mut app, inner);
    // First sample is the acceptance sample: its 101px of travel is
    // discarded (#384). The second sample's 101px offset delta then
    // takes the inner from 280 to its 300 end; the leftover stays.
    command_trigger_drag(
        &mut app,
        inner,
        Vec2::new(0.0, -101.0),
        Vec2::new(0.0, -101.0),
    );
    command_trigger_drag(
        &mut app,
        inner,
        Vec2::new(0.0, -202.0),
        Vec2::new(0.0, -101.0),
    );

    assert!((offset_y(&app, inner) - 300.0).abs() < 1e-3);
    assert_eq!(
        offset_y(&app, outer),
        0.0,
        "the leftover past the inner end must stay with the inner gesture"
    );

    command_drag_end(&mut app, inner, Vec2::new(0.0, -101.0));
    app.update();
}

#[test]
fn trackpad_pan_at_inner_end_does_not_transfer_to_outer() {
    // A trackpad two-finger pan is one continuous gesture too: once the
    // inner view reaches its end, continued pan deltas stay clamped on
    // the inner view instead of scrolling the outer view.
    let mut app = scroll_test_app();
    let (outer, inner) = spawn_nested(
        &mut app,
        250.0,
        ScrollPhysics::Clamping,
        Vec2::new(300.0, 500.0),
    );
    hover(&mut app, outer);
    hover(&mut app, inner);

    let send_pan = |app: &mut App, raw_y: f32, phase: TouchPhase| {
        app.world_mut().write_message(MouseWheel {
            unit: MouseScrollUnit::Pixel,
            x: 0.0,
            y: raw_y,
            window: Entity::PLACEHOLDER,
            phase,
        });
    };

    // Started + Moved: raw -10 Wayland units -> +53 logical px each.
    send_pan(&mut app, -10.0, TouchPhase::Started);
    app.update();
    assert!((offset_y(&app, inner) - 300.0).abs() < 1e-3);
    assert_eq!(offset_y(&app, outer), 0.0);

    send_pan(&mut app, -10.0, TouchPhase::Moved);
    app.update();
    assert!((offset_y(&app, inner) - 300.0).abs() < 1e-3);
    assert_eq!(
        offset_y(&app, outer),
        0.0,
        "continuing the pan past the inner end must not scroll the outer view"
    );

    send_pan(&mut app, 0.0, TouchPhase::Ended);
    app.update();
    assert_eq!(offset_y(&app, outer), 0.0);
}

#[test]
fn fits_content_inner_wheel_passes_through_to_outer() {
    // S-07 registration gate: a measured inner view whose content fits
    // its viewport rejects user offsets (`shouldAcceptUserOffset`), so
    // the wheel event reaches the scrollable outer view untouched
    // instead of being trapped at the inner edge.
    let mut app = scroll_test_app();
    let (outer, inner) = spawn_nested(
        &mut app,
        0.0,
        ScrollPhysics::Clamping,
        Vec2::new(300.0, 150.0),
    );
    hover(&mut app, outer);
    hover(&mut app, inner);

    send_wheel(&mut app, -1.0);
    app.update();

    assert_eq!(offset_y(&app, inner), 0.0, "fits-content inner never moves");
    assert!(
        (offset_y(&app, outer) - 53.0).abs() < 1e-3,
        "the whole notch reaches the outer view, got {}",
        offset_y(&app, outer)
    );
}

#[test]
fn bouncing_inner_wheel_traps_scroll_axis_at_edge() {
    // WP-5 stop condition: bouncing physics rubber-consumes its
    // scroll-axis share past the edge (`applyBoundaryConditions`
    // returns 0), so the wheel event does not forward along that axis
    // while the inner view sits at its end.
    let mut app = scroll_test_app();
    let (outer, inner) = spawn_nested(
        &mut app,
        300.0,
        ScrollPhysics::Bouncing,
        Vec2::new(300.0, 500.0),
    );
    hover(&mut app, outer);
    hover(&mut app, inner);

    send_wheel(&mut app, -1.0);
    app.update();

    assert_eq!(offset_y(&app, outer), 0.0, "bouncing inner traps its axis");
    assert!(
        (offset_y(&app, inner) - 300.0).abs() < 1e-3,
        "wheel path stays clamped in-range, got {}",
        offset_y(&app, inner)
    );
}

// ---------------------------------------------------------------------------
// WP-10 NestedScrollCoordinator (SCROLL-07): Flutter's coordinator
// table (`nested_scroll_view.dart:981-1130`, flipped into offset
// space). The legacy tests above keep pinning the no-coordinator
// fallback; these pin the opt-in distribution.
// ---------------------------------------------------------------------------

#[test]
fn coordinator_wheel_forward_collapses_header_before_inner() {
    // One 53px notch towards the end: the outer header consumes it
    // all (150px header room), the inner does not move yet — the
    // exact inverse of the legacy innermost-first chain.
    let mut app = scroll_test_app();
    let (outer, inner) = spawn_coordinated(&mut app, 0.0, 0.0, 150.0);
    hover(&mut app, outer);
    hover(&mut app, inner);

    send_wheel(&mut app, -1.0);
    app.update();

    assert!(
        (offset_y(&app, outer) - 53.0).abs() < 1e-3,
        "header collapses first, got {}",
        offset_y(&app, outer)
    );
    assert_eq!(offset_y(&app, inner), 0.0, "inner waits for the header");
}

#[test]
fn coordinator_wheel_forward_past_header_reaches_inner() {
    // Header room is 100 - 80 = 20px of the 106px (2-notch) delta;
    // the remaining 86px scrolls the inner.
    let mut app = scroll_test_app();
    let (outer, inner) = spawn_coordinated(&mut app, 80.0, 0.0, 100.0);
    hover(&mut app, outer);
    hover(&mut app, inner);

    send_wheel(&mut app, -2.0);
    app.update();

    assert!(
        (offset_y(&app, outer) - 100.0).abs() < 1e-3,
        "outer stops at the header extent, got {}",
        offset_y(&app, outer)
    );
    assert!(
        (offset_y(&app, inner) - 86.0).abs() < 1e-3,
        "leftover 106 - 20 = 86px reaches the inner, got {}",
        offset_y(&app, inner)
    );
}

#[test]
fn coordinator_wheel_backward_scrolls_inner_before_header() {
    // One notch back (-53px): inner gives back its 40px to its start
    // first, only the remaining 13px expands the header (100 -> 87).
    let mut app = scroll_test_app();
    let (outer, inner) = spawn_coordinated(&mut app, 100.0, 40.0, 150.0);
    hover(&mut app, outer);
    hover(&mut app, inner);

    send_wheel(&mut app, 1.0);
    app.update();

    assert_eq!(offset_y(&app, inner), 0.0, "inner scrolls back first");
    assert!(
        (offset_y(&app, outer) - 87.0).abs() < 1e-3,
        "header expands only with the leftover, got {}",
        offset_y(&app, outer)
    );
}

#[test]
fn coordinator_wheel_over_outer_only_does_not_engage() {
    // The pointer is over the outer but not the inner: single-view
    // path on the outer, coordinator membership does not pull the
    // inner into the event.
    let mut app = scroll_test_app();
    let (outer, inner) = spawn_coordinated(&mut app, 0.0, 0.0, 150.0);
    hover(&mut app, outer);
    app.world_mut()
        .entity_mut(inner)
        .insert(RelativeCursorPosition {
            cursor_over: false,
            normalized: Some(Vec2::new(0.5, 0.5)),
        });

    send_wheel(&mut app, -1.0);
    app.update();

    assert!((offset_y(&app, outer) - 53.0).abs() < 1e-3);
    assert_eq!(offset_y(&app, inner), 0.0);
}

#[test]
fn coordinator_drag_forward_collapses_header_before_inner() {
    // The first 101px sample is the acceptance sample and discards
    // its pending travel (#384); the second 101px sample's delta
    // then collapses the 150px header first, before the inner moves.
    let mut app = scroll_test_app();
    let (outer, inner) = spawn_coordinated(&mut app, 0.0, 0.0, 150.0);

    command_drag_start(&mut app, inner);
    command_trigger_drag(
        &mut app,
        inner,
        Vec2::new(0.0, -101.0),
        Vec2::new(0.0, -101.0),
    );
    command_trigger_drag(
        &mut app,
        inner,
        Vec2::new(0.0, -202.0),
        Vec2::new(0.0, -101.0),
    );

    assert!(
        (offset_y(&app, outer) - 101.0).abs() < 1e-3,
        "drag delta collapses the header first, got {}",
        offset_y(&app, outer)
    );
    assert_eq!(offset_y(&app, inner), 0.0, "inner untouched behind header");

    command_drag_end(&mut app, inner, Vec2::new(0.0, -202.0));
    app.update();
}

#[test]
fn coordinator_drag_backward_inner_first_then_header() {
    // The first 51px sample is the acceptance sample and discards
    // its pending travel (#384); the second 51px sample applies
    // -51px of offset delta: the inner gives back its 40px to the
    // start, the header expands by the leftover 11px.
    let mut app = scroll_test_app();
    let (outer, inner) = spawn_coordinated(&mut app, 100.0, 40.0, 150.0);

    command_drag_start(&mut app, inner);
    command_trigger_drag(&mut app, inner, Vec2::new(0.0, 51.0), Vec2::new(0.0, 51.0));
    command_trigger_drag(&mut app, inner, Vec2::new(0.0, 102.0), Vec2::new(0.0, 51.0));

    assert_eq!(offset_y(&app, inner), 0.0, "inner scrolls back first");
    assert!(
        (offset_y(&app, outer) - 89.0).abs() < 1e-3,
        "header expands with the leftover 11px, got {}",
        offset_y(&app, outer)
    );

    command_drag_end(&mut app, inner, Vec2::new(0.0, 102.0));
    app.update();
}

#[test]
fn coordinator_fling_at_inner_end_hands_residual_velocity_to_outer() {
    // A release velocity of 800 px/s seeded on the inner (the value
    // `finalize_scroll_drag` would leave after a fast flick: above
    // the 50 px/s clamping fling gate, below the 8000 px/s maximum)
    // at the inner's end (300px) crosses to the outer in the same
    // frame the sync pass steps ballistics, instead of dying at the
    // inner edge.
    let mut app = scroll_test_app();
    let (outer, inner) = spawn_coordinated(&mut app, 0.0, 300.0, 1_000.0);
    set_velocity_y(&mut app, inner, 800.0);

    tick(&mut app, 0.1);

    assert!(
        (offset_y(&app, inner) - 300.0).abs() < 1e-3,
        "inner stays clamped at its end, got {}",
        offset_y(&app, inner)
    );
    assert_eq!(velocity_y(&app, inner), 0.0, "residual handed off");
    assert!(
        offset_y(&app, outer) > 20.0,
        "outer coasts on the handed-off velocity, got {}",
        offset_y(&app, outer)
    );
    assert!(
        velocity_y(&app, outer) > 0.0,
        "outer keeps coasting after the handoff frame"
    );
}

#[test]
fn coordinator_fling_at_inner_start_hands_residual_velocity_to_outer() {
    // Mirror image: inner at its start with -800 px/s hands the
    // velocity to the outer, which expands its header.
    let mut app = scroll_test_app();
    let (outer, inner) = spawn_coordinated(&mut app, 100.0, 0.0, 1_000.0);
    set_velocity_y(&mut app, inner, -800.0);

    tick(&mut app, 0.1);

    assert_eq!(offset_y(&app, inner), 0.0, "inner stays at its start");
    assert_eq!(velocity_y(&app, inner), 0.0, "residual handed off");
    assert!(
        offset_y(&app, outer) < 80.0,
        "outer expands on the handed-off velocity, got {}",
        offset_y(&app, outer)
    );
}
