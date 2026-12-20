//! Core tests, split from `scroll_and_virtual`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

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
use bevy::ui::{
    ComputedNode, FlexDirection, Node, Overflow, OverflowAxis, RelativeCursorPosition,
    ScrollPosition, Val,
};
use bevy::ui_widgets::ScrollArea;
use bevy_ui_foundation::ScrollViewState;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::scroll::ScrollPhysics;

use super::common::{component_of, scroll_test_app, tick};
use super::{hover, send_wheel, spawn_vertical_view};

#[test]
fn scroll_view_vertical_clips_cross_axis_and_pins_zero_min_width() {
    let mut app = scroll_test_app();

    let vertical = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical().spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let node = app.world().entity(vertical).get::<Node>().unwrap();
    assert_eq!(
        node.overflow,
        Overflow {
            x: OverflowAxis::Clip,
            y: OverflowAxis::Scroll,
        },
        "a vertical ScrollView must clip horizontally and scroll vertically"
    );
    assert_eq!(node.min_width, Val::Px(0.0));
    assert_eq!(node.flex_direction, FlexDirection::Column);

    let horizontal = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::horizontal().spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let node = app.world().entity(horizontal).get::<Node>().unwrap();
    assert_eq!(
        node.overflow,
        Overflow {
            x: OverflowAxis::Scroll,
            y: OverflowAxis::Clip,
        }
    );
    assert_eq!(node.min_height, Val::Px(0.0));
}

#[test]
fn scroll_view_measures_its_extents_from_computed_node() {
    let mut app = scroll_test_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical().spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    // No explicit `.extents(...)`: the state starts unmeasured, like Flutter's
    // viewport before the first layout pass.
    assert_eq!(
        app.world()
            .entity(entity)
            .get::<ScrollViewState>()
            .unwrap()
            .viewport_extent,
        Vec2::ZERO
    );

    // Simulate the `ui_layout_system` result for a 300x200 viewport with 500px
    // of scrollable content.
    app.world_mut().entity_mut(entity).insert(ComputedNode {
        size: Vec2::new(300.0, 200.0),
        content_size: Vec2::new(300.0, 500.0),
        inverse_scale_factor: 1.0,
        ..ComputedNode::default()
    });

    // The first pass after spawning skips measurement once (newly added state),
    // just like the real layout pass runs after the first `Update`, so tick
    // until the measurement lands instead of counting exact frames.
    for _ in 0..10 {
        if app
            .world()
            .entity(entity)
            .get::<ScrollViewState>()
            .unwrap()
            .has_measured_extents()
        {
            break;
        }
        app.update();
    }

    let state = app.world().entity(entity).get::<ScrollViewState>().unwrap();
    assert_eq!(state.viewport_extent, Vec2::new(300.0, 200.0));
    assert_eq!(state.content_extent, Vec2::new(300.0, 500.0));
    assert!((state.max_offset().y - 300.0).abs() < 1e-4);
    assert!(state.auto_measure);

    // Scrolling works out of the box once extents are measured.
    // Three line notches move 3 * 53 px = 159 px (Flutter Linux embedder
    // `kScrollOffsetMultiplier = 53` per discrete step).
    send_wheel(&mut app, -3.0);
    for _ in 0..10 {
        if (scroll_offset_y(&app, entity) - 159.0).abs() < 1e-4 {
            break;
        }
        tick(&mut app, 0.0);
    }
    let state = app.world().entity(entity).get::<ScrollViewState>().unwrap();
    assert!((state.offset.y - 159.0).abs() < 1e-4);
}

#[test]
fn initial_offset_survives_until_the_first_layout_pass() {
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .offset(Vec2::new(0.0, 620.0))
            .show_scrollbar(true)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    // Before layout both extents are zero. Clamping against that zero-sized
    // viewport would reset every restored scroll position to the top.
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(!state.has_measured_extents());
    assert!((state.offset.y - 620.0).abs() < 1e-3);

    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.offset.y - 620.0).abs() < 1e-3,
        "the initial offset must survive the unmeasured frames"
    );

    // Now the layout pass reports a 400x800 viewport with 4000 px of content.
    app.world_mut().entity_mut(root).insert(ComputedNode {
        size: Vec2::new(400.0, 800.0),
        content_size: Vec2::new(400.0, 4_000.0),
        inverse_scale_factor: 1.0,
        ..ComputedNode::default()
    });
    // Tick until the measurement lands (bounded) rather than counting the
    // exact skip-then-measure frames.
    for _ in 0..10 {
        if app
            .world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .has_measured_extents()
        {
            break;
        }
        app.update();
    }

    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(state.viewport_extent, Vec2::new(400.0, 800.0));
    assert_eq!(state.content_extent, Vec2::new(400.0, 4_000.0));
    assert!((state.offset.y - 620.0).abs() < 1e-3);
    assert!((state.max_offset().y - 3_200.0).abs() < 1e-3);

    let position = app.world().entity(root).get::<ScrollPosition>().unwrap();
    assert!((position.y - 620.0).abs() < 1e-3);
}

#[test]
fn scroll_view_wheel_input_moves_offset_and_scroll_position() {
    let mut app = scroll_test_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 800.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    send_wheel(&mut app, -3.0);
    // Tick until the wheel delta and the synced `ScrollPosition` land
    // (bounded) instead of assuming they arrive in the very next update.
    for _ in 0..10 {
        let offset_done = (scroll_offset_y(&app, entity) - 159.0).abs() < 1e-4;
        let position_done = (app
            .world()
            .entity(entity)
            .get::<ScrollPosition>()
            .unwrap()
            .y
            - 159.0)
            .abs()
            < 1e-4;
        if offset_done && position_done {
            break;
        }
        tick(&mut app, 0.0);
    }

    let state = app.world().entity(entity).get::<ScrollViewState>().unwrap();
    assert!((state.offset.y - 159.0).abs() < 1e-4);
    let position = app.world().entity(entity).get::<ScrollPosition>().unwrap();
    assert!((position.y - 159.0).abs() < 1e-4);
}

#[test]
fn scroll_view_clamps_bounds_and_nested_scroll_consumes_delta_first() {
    let mut inner = ScrollViewState::default();
    inner.set_extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 500.0));
    assert!((inner.max_offset().y - 300.0).abs() < 1e-4);

    // Content smaller than viewport stays clamped at zero.
    let mut small = ScrollViewState::default();
    small.set_extents(Vec2::new(300.0, 400.0), Vec2::new(300.0, 150.0));
    assert_eq!(small.scroll_by(Vec2::new(0.0, 50.0)), Vec2::ZERO);
    assert_eq!(small.offset, Vec2::ZERO);

    // Inner consumes 250px, then on a 100px scroll consumes only remaining 50px.
    assert_eq!(
        inner.scroll_by(Vec2::new(0.0, 250.0)),
        Vec2::new(0.0, 250.0)
    );
    let consumed = inner.scroll_by(Vec2::new(0.0, 100.0));
    assert!((consumed.y - 50.0).abs() < 1e-4);
    assert!((inner.offset.y - 300.0).abs() < 1e-4);

    // Scrollbar ratio & offset stay in valid normalized bounds.
    let (ratio, norm_offset) = inner.thumb_fraction_and_offset();
    assert!((0.05..=1.0).contains(&ratio));
    assert!((norm_offset - 1.0).abs() < 1e-4);
}

/// Spawns a vertical outer view (400x400 viewport, 2000px of content) with a
/// vertical inner view (300x200 viewport, 500px of content, so a 300px range)
/// nested inside it, for wheel-chaining tests.
fn spawn_nested_vertical_views(
    app: &mut App,
    inner_offset_y: f32,
    inner_physics: ScrollPhysics,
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
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 500.0))
            .offset(Vec2::new(0.0, inner_offset_y))
            .physics(inner_physics)
            .spawn_into(&mut commands, Some(outer));
        app.world_mut().flush();
        entity
    };
    (outer, inner)
}

fn scroll_offset_y(app: &App, entity: Entity) -> f32 {
    component_of::<ScrollViewState>(app, entity).offset.y
}

/// Marks `entity` as measured-but-not-hovered for wheel gating: a plain
/// `cursor_over: false` with `normalized: None` would still count as
/// hovered, so the normalized point must be present.
fn leave_unhovered(app: &mut App, entity: Entity) {
    app.world_mut()
        .entity_mut(entity)
        .insert(RelativeCursorPosition {
            cursor_over: false,
            normalized: Some(Vec2::new(0.5, 0.5)),
        });
}

#[test]
fn nested_wheel_inner_mid_scroll_moves_inner_only() {
    let mut app = scroll_test_app();
    let (outer, inner) = spawn_nested_vertical_views(&mut app, 0.0, ScrollPhysics::Clamping);
    hover(&mut app, outer);
    hover(&mut app, inner);

    send_wheel(&mut app, -1.0);
    app.update();

    assert!((scroll_offset_y(&app, inner) - 53.0).abs() < 1e-3);
    assert_eq!(scroll_offset_y(&app, outer), 0.0, "parent must not move");
}

#[test]
fn nested_wheel_inner_at_end_chains_remainder_to_parent() {
    // Found-scroll-sliver WP-5/S-07 (inverted from the pre-WP-5 trap
    // test): the delta distributes innermost-first — the inner view
    // consumes what its clamped target can move, and the unconsumed
    // remainder chains to the parent in the same event (Flutter's
    // `NestedScrollView` leftover distribution,
    // `widgets/nested_scroll_view.dart:981-1022`), instead of being
    // trapped/discarded at the first registered handler.
    let mut app = scroll_test_app();
    let (outer, inner) = spawn_nested_vertical_views(&mut app, 250.0, ScrollPhysics::Clamping);
    hover(&mut app, outer);
    hover(&mut app, inner);

    // One event of 2 notches = 106px: inner can only consume 50px before
    // clamping at its 300px maximum; the remaining 56px chains on.
    send_wheel(&mut app, -2.0);
    app.update();
    assert!((scroll_offset_y(&app, inner) - 300.0).abs() < 1e-3);
    assert!(
        (scroll_offset_y(&app, outer) - 56.0).abs() < 1e-3,
        "the unconsumed remainder must chain to the parent in the same event, got {}",
        scroll_offset_y(&app, outer)
    );

    // Now fully at the end: another notch consumes nothing inner-side
    // and the whole event reaches the parent.
    send_wheel(&mut app, -1.0);
    app.update();
    assert!((scroll_offset_y(&app, inner) - 300.0).abs() < 1e-3);
    assert!(
        (scroll_offset_y(&app, outer) - 109.0).abs() < 1e-3,
        "wheeling at the inner end must keep scrolling the parent, got {}",
        scroll_offset_y(&app, outer)
    );
}

#[test]
fn nested_wheel_over_outer_only_area_moves_outer() {
    let mut app = scroll_test_app();
    let (outer, inner) = spawn_nested_vertical_views(&mut app, 0.0, ScrollPhysics::Clamping);
    hover(&mut app, outer);
    leave_unhovered(&mut app, inner);

    send_wheel(&mut app, -1.0);
    app.update();

    assert_eq!(scroll_offset_y(&app, inner), 0.0);
    assert!((scroll_offset_y(&app, outer) - 53.0).abs() < 1e-3);
}

#[test]
fn nested_wheel_never_scrollable_inner_propagates_to_parent() {
    // Flutter evidence: `ScrollableState._receivedPointerSignal` returns
    // without registering when `shouldAcceptUserOffset` is false, which
    // `NeverScrollableScrollPhysics` (`allowUserScrolling == false`) always
    // is — so the signal reaches the next ancestor Listener. The inner view
    // must neither move nor trap the event.
    let mut app = scroll_test_app();
    let (outer, inner) = spawn_nested_vertical_views(&mut app, 0.0, ScrollPhysics::NeverScrollable);
    hover(&mut app, outer);
    hover(&mut app, inner);

    send_wheel(&mut app, -1.0);
    app.update();

    assert_eq!(scroll_offset_y(&app, inner), 0.0);
    assert!(
        (scroll_offset_y(&app, outer) - 53.0).abs() < 1e-3,
        "a NeverScrollable inner view must not swallow the wheel event"
    );
}

#[test]
fn nested_wheel_cross_axis_component_still_reaches_parent() {
    // Per-axis trapping: a vertical inner view consumes the vertical
    // component (including its clamped excess), but the horizontal
    // component — which `scroll_by` masks out for a vertical view — still
    // reaches a horizontal parent.
    let mut app = scroll_test_app();
    let outer = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::horizontal()
            .extents(Vec2::new(400.0, 400.0), Vec2::new(2_000.0, 400.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let inner = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 500.0))
            .spawn_into(&mut commands, Some(outer));
        app.world_mut().flush();
        entity
    };
    hover(&mut app, outer);
    hover(&mut app, inner);

    // Diagonal wheel: +1 line horizontally, 1 notch down vertically.
    app.world_mut().write_message(MouseWheel {
        unit: MouseScrollUnit::Line,
        x: 1.0,
        y: -1.0,
        window: Entity::PLACEHOLDER,
        phase: TouchPhase::Moved,
    });
    app.update();

    let inner_state = app.world().entity(inner).get::<ScrollViewState>().unwrap();
    assert!((inner_state.offset.y - 53.0).abs() < 1e-3);
    assert_eq!(inner_state.offset.x, 0.0);
    let outer_state = app.world().entity(outer).get::<ScrollViewState>().unwrap();
    assert!((outer_state.offset.x - 53.0).abs() < 1e-3);
    assert_eq!(outer_state.offset.y, 0.0);
}

#[test]
fn scroll_view_entity_syncs_scroll_position() {
    let mut app = scroll_test_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let e = ScrollView::vertical()
            .extents(Vec2::new(320.0, 240.0), Vec2::new(320.0, 800.0))
            .show_scrollbar(true)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        e
    };

    let _ = app
        .world_mut()
        .entity_mut(entity)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .scroll_by(Vec2::new(0.0, 120.0));
    app.update();

    let pos = app.world().entity(entity).get::<ScrollPosition>().unwrap();
    assert!((pos.y - 120.0).abs() < 1e-4);
}

#[test]
fn scroll_metrics_derived_extents_match_flutter() {
    let mut state = ScrollViewState::default();
    state.set_extents(Vec2::new(0.0, 200.0), Vec2::new(0.0, 500.0));
    state.offset = Vec2::new(0.0, 100.0);

    assert_eq!(state.extent_before(), Vec2::new(0.0, 100.0));
    assert_eq!(state.extent_inside(), Vec2::new(0.0, 200.0));
    assert_eq!(state.extent_after(), Vec2::new(0.0, 200.0));
    assert_eq!(state.extent_total(), Vec2::new(0.0, 500.0));
    assert!(!state.at_edge());
    assert!(!state.out_of_range());

    state.offset = Vec2::new(0.0, 300.0);
    assert!(state.at_edge());

    // The offset field is public: an out-of-range write is detectable.
    state.offset = Vec2::new(0.0, 350.0);
    assert!(state.out_of_range());
}

#[test]
fn scroll_roots_do_not_carry_stock_scroll_area() {
    // Both primitives roots are driven solely by `handle_mouse_wheel_scroll_system`.
    // A stock `ScrollArea` component would enable Bevy's phase-blind wheel
    // observer on the same entity: it writes `ScrollPosition` directly (including
    // on a pan's zero-delta `Ended`), and the sync pass would adopt that write as
    // native input and stop a seeded pan coast. Scrollbar thumb dragging does not
    // need it (the thumb writes `ScrollPosition` itself; see
    // `scrollbar_thumb_drag_position_is_adopted_with_staged_mapping`).
    let mut app = scroll_test_app();
    let view = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    let list = {
        let mut commands = app.world_mut().commands();
        let entity = VirtualListView::new(10, 48.0, 480.0, |index, commands, parent| {
            UiText::new(format!("Item {index}")).spawn_into(commands, Some(parent))
        })
        .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    assert!(
        !app.world().entity(view).contains::<ScrollArea>(),
        "ScrollView root must not carry the stock ScrollArea"
    );
    assert!(
        !app.world().entity(list).contains::<ScrollArea>(),
        "VirtualListView root must not carry the stock ScrollArea"
    );
    assert!(app.world().entity(view).contains::<ScrollViewState>());
    assert!(app.world().entity(list).contains::<ScrollViewState>());
}

#[test]
fn stock_scroll_area_writes_are_not_adopted_on_foundation_roots() {
    // ARCH-01 guard (found-scroll-sliver WP-13): a host that accidentally
    // stacks Bevy's stock `ScrollArea` on a foundation root must not get
    // its phase-blind `ScrollPosition` writes adopted as native input —
    // the foundation state stays the single writer and the stock write is
    // overwritten back. Removing the marker restores normal adoption
    // (scrollbar thumb drags / host `jumpTo` writes).
    let mut app = scroll_test_app();
    let view = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    app.update();

    app.world_mut().entity_mut(view).insert(ScrollArea);
    app.world_mut().get_mut::<ScrollPosition>(view).unwrap().0 = Vec2::new(0.0, 120.0);
    app.update();

    let state = app.world().entity(view).get::<ScrollViewState>().unwrap();
    assert_eq!(
        state.offset,
        Vec2::ZERO,
        "stock ScrollArea write must not be adopted into the foundation state"
    );
    let pos = app.world().entity(view).get::<ScrollPosition>().unwrap();
    assert_eq!(
        pos.0,
        Vec2::ZERO,
        "the foundation offset is written back over the stock write"
    );

    app.world_mut().entity_mut(view).remove::<ScrollArea>();
    app.world_mut().get_mut::<ScrollPosition>(view).unwrap().0 = Vec2::new(0.0, 120.0);
    app.update();
    let state = app.world().entity(view).get::<ScrollViewState>().unwrap();
    assert_eq!(
        state.offset,
        Vec2::new(0.0, 120.0),
        "without the stock marker, native ScrollPosition writes adopt again"
    );
}
