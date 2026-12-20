//! SCROLL-03 variable-span virtual grid and LAYOUT-02 lazy grid
//! adapter tests.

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

use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy::ui::{Node, Val};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::scroll::{
    LazyGrid, ScrollTo, SliverGridDelegate, SliverViewportState, VirtualGridItemSpec,
    VirtualGridLayout, VirtualGridView,
};

use super::common::{scroll_test_app, tick};

fn text_item(index: usize, commands: &mut bevy::ecs::system::Commands, parent: Entity) -> Entity {
    UiText::new(format!("Item {index}")).spawn_into(commands, Some(parent))
}

#[test]
fn variable_grid_layout_packs_spans_and_extents() {
    // 4 columns, 100px columns, 50px fallback rows:
    // i0 span1/40, i1 span2/60 share row 0 (height 60);
    // i2 span3/70 wraps because col 3 + 3 > 4 -> row 1 col 0;
    // i3 span1/20 fills col 3 -> row 1 height 70;
    // i4 span5 clamps to 4 columns -> row 2 height 50.
    let layout = VirtualGridLayout::compute(5, 4, 50.0, 100.0, &|index| match index {
        0 => VirtualGridItemSpec::new(1, 40.0),
        1 => VirtualGridItemSpec::new(2, 60.0),
        2 => VirtualGridItemSpec::new(3, 70.0),
        3 => VirtualGridItemSpec::new(1, 20.0),
        _ => VirtualGridItemSpec::new(5, 50.0),
    });
    assert_eq!(layout.row_count(), 3);
    assert_eq!(layout.content_width_px(), 400.0);
    assert_eq!(layout.content_height_px(), 180.0);
    assert_eq!(layout.row_tops_px, vec![0.0, 60.0, 130.0, 180.0]);
    assert_eq!(layout.row_item_starts, vec![0, 2, 4, 5]);

    let i0 = layout.placement(0).unwrap();
    assert_eq!((i0.row, i0.column), (0, 0));
    assert_eq!((i0.left_px, i0.top_px), (0.0, 0.0));
    assert_eq!((i0.width_px, i0.height_px), (100.0, 40.0));

    let i1 = layout.placement(1).unwrap();
    assert_eq!((i1.row, i1.column), (0, 1));
    assert_eq!((i1.left_px, i1.top_px), (100.0, 0.0));
    assert_eq!((i1.width_px, i1.height_px), (200.0, 60.0));

    let i2 = layout.placement(2).unwrap();
    assert_eq!((i2.row, i2.column), (1, 0));
    assert_eq!((i2.left_px, i2.top_px), (0.0, 60.0));
    assert_eq!((i2.width_px, i2.height_px), (300.0, 70.0));

    let i3 = layout.placement(3).unwrap();
    assert_eq!((i3.row, i3.column), (1, 3));
    assert_eq!((i3.left_px, i3.top_px), (300.0, 60.0));
    assert_eq!((i3.width_px, i3.height_px), (100.0, 20.0));

    let i4 = layout.placement(4).unwrap();
    assert_eq!((i4.row, i4.column), (2, 0));
    assert_eq!((i4.left_px, i4.top_px), (0.0, 130.0));
    assert_eq!((i4.width_px, i4.height_px), (400.0, 50.0));

    // Column-0-only rows: a span that exactly fills the row flushes.
    let exact = VirtualGridLayout::compute(2, 2, 50.0, 100.0, &|index| {
        VirtualGridItemSpec::new(2, if index == 0 { 30.0 } else { 45.0 })
    });
    assert_eq!(exact.row_count(), 2);
    assert_eq!(exact.content_height_px(), 75.0);

    // Zero columns or zero items produce an empty plan.
    let none =
        VirtualGridLayout::compute(3, 0, 50.0, 100.0, &|_| VirtualGridItemSpec::new(1, 50.0));
    assert_eq!(none.row_count(), 0);
    assert_eq!(none.content_height_px(), 0.0);
    assert_eq!(none.placement(0), None);
}

#[test]
fn variable_grid_layout_visible_range_uses_row_binary_search() {
    // Rows: [0,60), [60,130), [130,180); items [0..2), [2..4), [4..5).
    let layout = VirtualGridLayout::compute(5, 4, 50.0, 100.0, &|index| match index {
        0 => VirtualGridItemSpec::new(1, 40.0),
        1 => VirtualGridItemSpec::new(2, 60.0),
        2 => VirtualGridItemSpec::new(3, 70.0),
        3 => VirtualGridItemSpec::new(1, 20.0),
        _ => VirtualGridItemSpec::new(4, 50.0),
    });
    assert_eq!(layout.visible_item_range(50.0, 0.0, 0.0), 0..2);
    assert_eq!(layout.visible_item_range(50.0, 60.0, 0.0), 2..4);
    assert_eq!(layout.visible_item_range(50.0, 130.0, 0.0), 4..5);
    // Overscan 20 widens [60,110) to [40,130): rows 0 and 1.
    assert_eq!(layout.visible_item_range(50.0, 60.0, 20.0), 0..4);
    // Fully past the end or zero viewport: empty.
    assert_eq!(layout.visible_item_range(50.0, 500.0, 0.0), 0..0);
    assert_eq!(layout.visible_item_range(0.0, 0.0, 0.0), 0..0);
}

#[test]
fn variable_grid_view_materializes_by_plan_and_scrolls_lazily() {
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = VirtualGridView::new_variable(
            1_000,
            4,
            50.0,
            100.0,
            200.0,
            |index| {
                if index % 2 == 0 {
                    VirtualGridItemSpec::new(2, 80.0)
                } else {
                    VirtualGridItemSpec::new(1, 40.0)
                }
            },
            text_item,
        )
        .cache_extent_px(0.0)
        .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();
    app.update();

    let state = app
        .world()
        .entity(root)
        .get::<bevy_ui_foundation::scroll::VirtualGridState>()
        .unwrap();
    assert_eq!(state.row_count(), 500);
    assert_eq!(state.content_height_px(), 40_000.0);
    assert_eq!(state.content_width_px(), 400.0);
    // Viewport 200 over 80px rows -> 3 rows * 2 items = 6 items.
    assert_eq!(state.visible_range(), 0..6);
    assert_eq!(state.materialized.len(), 6);
    let spacer = state.content_entity.unwrap();
    let spacer_node = app.world().entity(spacer).get::<Node>().unwrap();
    assert_eq!(spacer_node.height, Val::Px(40_000.0));
    assert_eq!(spacer_node.width, Val::Px(400.0));

    // Even item 0: row 0 col 0, span 2 -> 200x80 at (0,0).
    let item0 = state.materialized[&0];
    let node0 = app.world().entity(item0).get::<Node>().unwrap();
    assert_eq!(node0.top, Val::Px(0.0));
    assert_eq!(node0.left, Val::Px(0.0));
    assert_eq!(node0.width, Val::Px(200.0));
    assert_eq!(node0.height, Val::Px(80.0));

    // Odd item 1: row 0 col 2, span 1 -> 100x40 at (200, 0).
    let item1 = state.materialized[&1];
    let node1 = app.world().entity(item1).get::<Node>().unwrap();
    assert_eq!(node1.top, Val::Px(0.0));
    assert_eq!(node1.left, Val::Px(200.0));
    assert_eq!(node1.width, Val::Px(100.0));
    assert_eq!(node1.height, Val::Px(40.0));

    // Item 2 starts row 1 (span 2 did not fit at column 3).
    let item2 = state.materialized[&2];
    let node2 = app.world().entity(item2).get::<Node>().unwrap();
    assert_eq!(node2.top, Val::Px(80.0));
    assert_eq!(node2.left, Val::Px(0.0));

    // Scroll to row 10 (top 800): window [800,1000) covers rows 10..13
    // -> items 20..26.
    app.world_mut()
        .entity_mut(root)
        .get_mut::<bevy_ui_foundation::scroll::VirtualGridState>()
        .unwrap()
        .scroll_offset_px = 800.0;
    app.update();
    app.update();
    let state = app
        .world()
        .entity(root)
        .get::<bevy_ui_foundation::scroll::VirtualGridState>()
        .unwrap();
    assert_eq!(state.visible_range(), 20..26);
    assert_eq!(state.materialized.len(), 6);
    assert!(!state.materialized.contains_key(&0));
    let item20 = state.materialized[&20];
    let scrolled_node = app.world().entity(item20).get::<Node>().unwrap();
    assert_eq!(scrolled_node.top, Val::Px(800.0));
    assert_eq!(scrolled_node.width, Val::Px(200.0));
    assert_eq!(scrolled_node.height, Val::Px(80.0));

    // The uniform fast path is unchanged: row/column arithmetic.
    let uniform = bevy_ui_foundation::scroll::VirtualGridState::new(100, 4, 50.0, 100.0, 200.0);
    assert_eq!(uniform.row_column(6), (1, 2));
    assert_eq!(uniform.row_count(), 25);
    assert_eq!(uniform.content_height_px(), 1_250.0);
}

#[test]
fn selection_edge_scroll_consumes_allow_selection_edge_scrolling_flag() {
    // SCROLL-04: the resolved flag gates the selection-edge entry
    // point (`allowSelectionEdgeScrolling`, scrollable.dart:1312).
    let mut app = scroll_test_app();
    let allowed = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 800.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let denied = {
        let policy = bevy_ui_foundation::scroll::ScrollPhysicsPolicy::from_physics(
            bevy_ui_foundation::scroll::ScrollPhysics::Clamping,
        )
        .with_allow_selection_edge_scrolling(false);
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 800.0))
            .physics_policy(policy)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    {
        let mut state = app
            .world_mut()
            .get_mut::<bevy_ui_foundation::scroll::ScrollViewState>(allowed)
            .unwrap();
        let delta = state.apply_selection_edge_scroll(Vec2::new(0.0, 30.0));
        assert_eq!(delta.consumed.y, 30.0);
        assert_eq!(state.offset.y, 30.0);
    }
    {
        let mut state = app
            .world_mut()
            .get_mut::<bevy_ui_foundation::scroll::ScrollViewState>(denied)
            .unwrap();
        assert!(!state.allow_selection_edge_scrolling);
        let delta = state.apply_selection_edge_scroll(Vec2::new(0.0, 30.0));
        assert_eq!(delta.consumed, Vec2::ZERO);
        assert_eq!(state.offset.y, 0.0);
        // Ordinary user offsets still work on the same view.
        let delta = state.apply_user_offset(Vec2::new(0.0, 10.0));
        assert_eq!(delta.consumed.y, 10.0);
        assert_eq!(state.offset.y, 10.0);
    }
}

#[test]
fn lazy_grid_materializes_bounded_rows_and_scrolls() {
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = LazyGrid::new(
            SliverGridDelegate::FixedCrossAxisCount {
                cross_axis_count: 4,
                main_axis_spacing_px: 0.0,
                cross_axis_spacing_px: 0.0,
                child_aspect_ratio: 1.0,
                main_axis_extent_px: Some(100.0),
            },
            10_000,
            text_item,
        )
        .viewport_extent(Vec2::new(400.0, 400.0))
        .cache_extent_px(0.0)
        .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    tick(&mut app, 0.01);
    tick(&mut app, 0.01);

    let viewport = app
        .world()
        .entity(root)
        .get::<SliverViewportState>()
        .unwrap()
        .clone();
    let materialized = viewport.sections[0].materialized.len();
    assert_eq!(materialized, 16, "4 rows x 4 columns in a 400px viewport");
    assert!(
        materialized < 100,
        "10,000 logical items stay lazy, got {materialized}"
    );
    let scroll = app
        .world()
        .entity(root)
        .get::<bevy_ui_foundation::scroll::ScrollViewState>()
        .unwrap();
    assert_eq!(scroll.content_extent.y, 250_000.0, "2500 rows x 100px");
    assert!(scroll.content_extent.y > 0.0);

    app.world_mut()
        .write_message(ScrollTo::jump(root, Vec2::new(0.0, 10_000.0)));
    tick(&mut app, 0.01);
    tick(&mut app, 0.01);
    let viewport = app
        .world()
        .entity(root)
        .get::<SliverViewportState>()
        .unwrap()
        .clone();
    let keys: Vec<usize> = viewport.sections[0].materialized.keys().copied().collect();
    assert!(
        keys.iter().all(|index| (400..416).contains(index)),
        "{keys:?}"
    );
    assert_eq!(keys.len(), 16);
    assert_eq!(
        app.world()
            .entity(root)
            .get::<bevy_ui_foundation::scroll::ScrollViewState>()
            .unwrap()
            .offset
            .y,
        10_000.0
    );
}
