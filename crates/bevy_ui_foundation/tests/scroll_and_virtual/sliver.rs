//! WP-24-12 sliver protocol + `CustomScrollView` tests
//! (found-scroll-sliver SCROLL-01).
//!
//! Flutter reference values: `SliverConstraints`/`SliverGeometry`
//! (`rendering/sliver.dart:197-920`), the forward
//! `layoutChildSequence` parameters and accumulation
//! (`rendering/viewport.dart:830-910,2190-2199`), the box-adapter
//! geometry (`rendering/sliver.dart:2082-2114`), padding geometry
//! (`rendering/sliver_padding.dart:108-230`), and the regular-tile
//! grid delegates (`rendering/sliver_grid.dart:346-530`, incl. the
//! doc example: 500px at a 150px maximum is four 125px columns).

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

use std::sync::Arc;

use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::message::Messages;
use bevy::input::mouse::MouseScrollUnit;
use bevy::input::mouse::MouseWheel;
use bevy::input::touch::TouchPhase;
use bevy::math::Vec2;
use bevy::ui::Node;
use bevy::ui::ScrollPosition;
use bevy::ui::Val;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::scroll::{
    AxisDirection, ControllerId, FloatingHeaderState, GrowthDirection, OverscrollIndicator,
    OverscrollIndicatorMode, PersistentHeaderMode, PrimaryScrollView, ScrollControllerMembership,
    ScrollControllerRegistry, ScrollDirection, ScrollNotification, ScrollRestorationStore,
    ScrollTo, ScrollToController, ScrollToTop, ScrollViewState, Sliver, SliverConstraints,
    SliverFixedExtentList, SliverGeometry, SliverGrid, SliverGridDelegate, SliverItemPosition,
    SliverList, SliverPadding, SliverPersistentHeader, SliverSection, SliverToBoxAdapter,
    SliverViewportState, standard_box_geometry,
};

use super::common::{scroll_test_app, tick};
use super::{hover, send_wheel};

fn text_item(index: usize, commands: &mut bevy::ecs::system::Commands, parent: Entity) -> Entity {
    UiText::new(format!("Item {index}")).spawn_into(commands, Some(parent))
}

fn box_item(commands: &mut bevy::ecs::system::Commands, parent: Entity) -> Entity {
    UiText::new("box").spawn_into(commands, Some(parent))
}

fn header_item(
    shrink_offset: f32,
    overlaps_content: bool,
    commands: &mut bevy::ecs::system::Commands,
    parent: Entity,
) -> Entity {
    UiText::new(format!("hdr {shrink_offset} {overlaps_content}"))
        .spawn_into(commands, Some(parent))
}

fn viewport_state_of(app: &bevy::app::App, entity: Entity) -> SliverViewportState {
    app.world()
        .entity(entity)
        .get::<SliverViewportState>()
        .unwrap()
        .clone()
}

fn header_container_top(app: &bevy::app::App, entity: Entity, section: usize) -> Val {
    let container = viewport_state_of(app, entity).sections[section]
        .container
        .expect("header container");
    app.world().entity(container).get::<Node>().unwrap().top
}

fn state_of(app: &bevy::app::App, entity: Entity) -> ScrollViewState {
    app.world()
        .entity(entity)
        .get::<ScrollViewState>()
        .unwrap()
        .clone()
}

fn item_positions(app: &mut bevy::app::App, section: usize) -> Vec<SliverItemPosition> {
    let mut query = app.world_mut().query::<&SliverItemPosition>();
    let mut positions: Vec<SliverItemPosition> = query
        .iter(app.world())
        .copied()
        .filter(|position| position.section_index == section)
        .collect();
    positions.sort_by_key(|position| position.item_index);
    positions
}

const fn constraints(
    scroll_offset: f32,
    remaining_paint: f32,
    remaining_cache: f32,
) -> SliverConstraints {
    SliverConstraints::new(
        AxisDirection::Down,
        GrowthDirection::Forward,
        ScrollDirection::Idle,
        scroll_offset,
        0.0,
        0.0,
        remaining_paint,
        400.0,
        AxisDirection::Right,
        400.0,
        remaining_cache,
        -100.0,
    )
}

#[test]
fn sequence_geometry_matches_flutter_layout_child_sequence() {
    // Viewport 400, cache 100 (initial remainingCache = 400 + 2*100
    // = 600, cacheOrigin = -100), global offset 250 over
    // [box 100, fixed 10x50=500, box 200] — hand-computed from
    // `layoutChildSequence` (`viewport.dart:830-910`).
    let sections: Vec<Box<dyn Sliver>> = vec![
        Box::new(SliverToBoxAdapter::new(100.0)),
        Box::new(SliverFixedExtentList::new(50.0, 10)),
        Box::new(SliverToBoxAdapter::new(200.0)),
    ];
    let drefs: Vec<&dyn Sliver> = sections.iter().map(Box::as_ref).collect();
    let layout = bevy_ui_foundation::layout_sliver_sequence(
        &drefs,
        AxisDirection::Down,
        ScrollDirection::Idle,
        250.0,
        400.0,
        400.0,
        100.0,
    );
    assert_eq!(layout.total_scroll_extent, 800.0);
    assert_eq!(layout.shrink_wrap_extent, 800.0);
    assert!(layout.has_visual_overflow);
    assert_eq!(layout.sections.len(), 3);

    let first = &layout.sections[0];
    assert_eq!(first.constraints.scroll_offset, 250.0);
    assert_eq!(first.constraints.preceding_scroll_extent, 0.0);
    assert_eq!(first.constraints.remaining_paint_extent, 400.0);
    assert_eq!(first.constraints.remaining_cache_extent, 600.0);
    assert_eq!(first.constraints.cache_origin, -100.0);
    assert_eq!(first.geometry.paint_extent, 0.0);
    assert_eq!(first.geometry.cache_extent, 0.0);
    assert!(first.geometry.has_visual_overflow);

    let second = &layout.sections[1];
    assert_eq!(second.constraints.scroll_offset, 150.0);
    assert_eq!(second.constraints.preceding_scroll_extent, 100.0);
    assert_eq!(second.constraints.remaining_paint_extent, 400.0);
    assert_eq!(second.geometry.paint_extent, 350.0);
    assert_eq!(second.geometry.layout_extent, 350.0);
    assert_eq!(second.geometry.cache_extent, 450.0);
    assert_eq!(second.geometry.max_paint_extent, 500.0);
    assert_eq!(second.layout_offset_px, 0.0);

    let third = &layout.sections[2];
    assert_eq!(third.constraints.scroll_offset, 0.0);
    assert_eq!(third.constraints.preceding_scroll_extent, 600.0);
    assert_eq!(third.constraints.remaining_paint_extent, 50.0);
    assert_eq!(third.constraints.remaining_cache_extent, 150.0);
    assert_eq!(third.constraints.cache_origin, 0.0);
    assert_eq!(third.geometry.paint_extent, 50.0);
    assert_eq!(third.geometry.cache_extent, 150.0);

    for section in &layout.sections {
        assert!(section.geometry.is_valid(), "valid: {:?}", section.geometry);
    }
}

#[test]
fn sequence_at_offset_zero_paints_in_order() {
    let sections: Vec<Box<dyn Sliver>> = vec![
        Box::new(SliverToBoxAdapter::new(100.0)),
        Box::new(SliverFixedExtentList::new(50.0, 10)),
        Box::new(SliverToBoxAdapter::new(200.0)),
    ];
    let drefs: Vec<&dyn Sliver> = sections.iter().map(Box::as_ref).collect();
    let layout = bevy_ui_foundation::layout_sliver_sequence(
        &drefs,
        AxisDirection::Down,
        ScrollDirection::Idle,
        0.0,
        400.0,
        400.0,
        100.0,
    );
    let paints: Vec<f32> = layout
        .sections
        .iter()
        .map(|section| section.geometry.paint_extent)
        .collect();
    assert_eq!(paints, vec![100.0, 300.0, 0.0]);
    assert_eq!(layout.total_scroll_extent, 800.0);
}

#[test]
fn geometry_defaults_follow_flutter_and_validity_rules() {
    let geometry = SliverGeometry::from_paint(200.0, 50.0);
    assert_eq!(geometry.layout_extent, 50.0);
    assert_eq!(geometry.hit_test_extent, 50.0);
    assert_eq!(geometry.cache_extent, 50.0);
    assert_eq!(geometry.max_paint_extent, 200.0);
    assert!(geometry.visible);
    assert!(geometry.is_valid());

    assert!(SliverGeometry::ZERO.is_valid());
    assert!(
        !geometry.with_layout_extent(60.0).is_valid(),
        "layout > paint"
    );
    let mut corrected = geometry;
    corrected.scroll_offset_correction = Some(0.0);
    assert!(
        !corrected.is_valid(),
        "zero correction is invalid in Flutter"
    );
}

#[test]
fn box_geometry_uses_calculate_paint_and_cache_offsets() {
    // Scroll offset 30 of a 100px box in a 400px paint window with
    // cache window [30-100, 30+600]: paint 70, cache 100 (the whole
    // remaining box is inside the cache window).
    let geometry = standard_box_geometry(&constraints(30.0, 400.0, 600.0), 100.0);
    assert_eq!(geometry.paint_extent, 70.0);
    assert_eq!(geometry.cache_extent, 100.0);
    assert_eq!(geometry.scroll_extent, 100.0);
    assert!(geometry.has_visual_overflow, "partially scrolled past");
}

#[test]
fn grid_delegates_match_flutter_regular_tile_layouts() {
    // Fixed count: usable 400 - 10 = 390, tiles 195 (ratio 1).
    let fixed = SliverGridDelegate::FixedCrossAxisCount {
        cross_axis_count: 2,
        main_axis_spacing_px: 10.0,
        cross_axis_spacing_px: 10.0,
        child_aspect_ratio: 1.0,
        main_axis_extent_px: None,
    };
    let layout = fixed.layout(400.0);
    assert_eq!(layout.cross_axis_count, 2);
    assert_eq!(layout.child_cross_axis_extent_px, 195.0);
    assert_eq!(layout.child_main_axis_extent_px, 195.0);
    assert_eq!(layout.main_axis_stride_px, 205.0);
    let grid = SliverGrid::new(fixed, 5);
    assert_eq!(grid.scroll_extent(400.0), 3.0 * 195.0 + 2.0 * 10.0);

    // Max cross extent: Flutter's doc example (500px, max 150px ->
    // four 125px columns, `sliver_grid.dart:425-430`).
    let maxed = SliverGridDelegate::MaxCrossAxisExtent {
        max_cross_axis_extent_px: 150.0,
        main_axis_spacing_px: 0.0,
        cross_axis_spacing_px: 0.0,
        child_aspect_ratio: 1.0,
        main_axis_extent_px: None,
    };
    let layout = maxed.layout(500.0);
    assert_eq!(layout.cross_axis_count, 4);
    assert_eq!(layout.child_cross_axis_extent_px, 125.0);
    assert_eq!(SliverGrid::new(maxed, 9).scroll_extent(500.0), 375.0);

    // Aspect ratio and explicit main-axis extent.
    let ratio = SliverGridDelegate::FixedCrossAxisCount {
        cross_axis_count: 1,
        main_axis_spacing_px: 0.0,
        cross_axis_spacing_px: 0.0,
        child_aspect_ratio: 2.0,
        main_axis_extent_px: None,
    };
    assert_eq!(ratio.layout(200.0).child_main_axis_extent_px, 100.0);
    let explicit = SliverGridDelegate::FixedCrossAxisCount {
        cross_axis_count: 1,
        main_axis_spacing_px: 0.0,
        cross_axis_spacing_px: 0.0,
        child_aspect_ratio: 2.0,
        main_axis_extent_px: Some(33.0),
    };
    assert_eq!(explicit.layout(200.0).child_main_axis_extent_px, 33.0);

    // Child geometry: row-major (index 5 in 2 columns = row 2, col 1).
    let geometry = SliverGrid::new(fixed, 10).child_geometry(5, fixed.layout(400.0));
    assert_eq!(geometry.scroll_offset_px, 410.0);
    assert_eq!(geometry.cross_axis_offset_px, 205.0);
    assert_eq!(geometry.trailing_scroll_offset_px(), 410.0 + 195.0);
}

#[test]
fn padding_geometry_matches_flutter_edge_insets_padding() {
    // Before 10, after 20, cross 5+5 around a 100px box at offset
    // 0 in a 400px paint / 600px cache window
    // (`sliver_padding.dart:108-230`): every extent is 130.
    let padding = SliverPadding {
        leading_px: 10.0,
        trailing_px: 20.0,
        cross_leading_px: 5.0,
        cross_trailing_px: 5.0,
        inner: Arc::new(SliverToBoxAdapter::new(100.0)),
    };
    assert_eq!(padding.scroll_extent(400.0), 130.0);
    let mut c = constraints(0.0, 400.0, 600.0);
    c.cache_origin = 0.0;
    let geometry = padding.layout(&c);
    assert_eq!(geometry.scroll_extent, 130.0);
    assert_eq!(geometry.paint_extent, 130.0);
    assert_eq!(geometry.layout_extent, 130.0);
    assert_eq!(geometry.cache_extent, 130.0);
    assert_eq!(geometry.max_paint_extent, 130.0);
    assert_eq!(geometry.hit_test_extent, 130.0);
    assert!(geometry.is_valid());
}

#[test]
fn list_prefix_and_window_ranges() {
    let list = SliverList::new(vec![10.0, 50.0, 200.0, 30.0]);
    assert_eq!(list.prefix_extents(), vec![0.0, 10.0, 60.0, 260.0, 290.0]);
    assert_eq!(list.scroll_extent(400.0), 290.0);
    assert_eq!(list.window_range(55.0, 65.0), 1..3);
    assert_eq!(list.window_range(60.0, 260.0), 2..3);
    assert_eq!(list.window_range(290.0, 400.0), 4..4);

    let fixed = SliverFixedExtentList::new(50.0, 100);
    assert_eq!(fixed.item_offset(3), 150.0);
    assert_eq!(fixed.window_range(120.0, 180.0), 2..4);
    assert_eq!(fixed.semantic_child_count(), Some(100));
}

#[test]
fn mixed_sequence_scrolls_reports_extent_and_places_items() {
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        CustomScrollView::new()
            .viewport_extent(Vec2::new(400.0, 400.0))
            .sliver(SliverSection::to_box(100.0, box_item))
            .sliver(SliverSection::fixed_extent_list(50.0, 10, text_item))
            .sliver(SliverSection::grid(
                SliverGridDelegate::FixedCrossAxisCount {
                    cross_axis_count: 2,
                    main_axis_spacing_px: 0.0,
                    cross_axis_spacing_px: 0.0,
                    child_aspect_ratio: 1.0,
                    main_axis_extent_px: None,
                },
                4,
                text_item,
            ))
            .spawn_into(&mut commands, None)
    };
    app.world_mut().flush();
    tick(&mut app, 0.01);
    tick(&mut app, 0.01);

    // Total 100 + 500 + 400 (2 rows of 200) = 1000; range 0..=600.
    let state = state_of(&app, root);
    assert_eq!(state.content_extent.y, 1000.0);
    assert_eq!(state.finite_max_offset().y, 600.0);

    let viewport_state = app
        .world()
        .entity(root)
        .get::<SliverViewportState>()
        .unwrap()
        .clone();
    assert_eq!(viewport_state.last_layout.total_scroll_extent, 1000.0);
    let scroll_extents: Vec<f32> = viewport_state
        .last_layout
        .sections
        .iter()
        .map(|section| section.geometry.scroll_extent)
        .collect();
    assert_eq!(scroll_extents, vec![100.0, 500.0, 400.0]);

    // The spacer carries the total extent.
    let spacer = viewport_state.content_entity.expect("spacer");
    assert_eq!(
        app.world().entity(spacer).get::<Node>().unwrap().height,
        Val::Px(1000.0)
    );

    // Section 1 (the fixed list) item 2 sits at preceding 100 +
    // 2 * 50 = 200 in its container coordinates (200 - 100 = 100
    // local), painted absolutely by the position system.
    let items = item_positions(&mut app, 1);
    assert_eq!(items.len(), 10);
    assert_eq!(items[2].main_offset_px, 100.0);
    let item_entity = viewport_state.sections[1].materialized[&2];
    assert_eq!(
        app.world().entity(item_entity).get::<Node>().unwrap().top,
        Val::Px(100.0)
    );

    // Wheel input drives the shared scroll state (53px notch).
    hover(&mut app, root);
    send_wheel(&mut app, -1.0);
    tick(&mut app, 0.01);
    assert_eq!(state_of(&app, root).offset.y, 53.0);

    // A jump to the end reports Flutter-shaped metrics.
    let _ = app
        .world_mut()
        .resource_mut::<Messages<ScrollNotification>>()
        .drain()
        .collect::<Vec<_>>();
    app.world_mut()
        .write_message(ScrollTo::jump(root, Vec2::new(0.0, 600.0)));
    tick(&mut app, 0.01);
    tick(&mut app, 0.01);
    assert_eq!(state_of(&app, root).offset.y, 600.0);
    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollPosition>()
            .unwrap()
            .0
            .y,
        600.0
    );
    let notifications: Vec<ScrollNotification> = app
        .world_mut()
        .resource_mut::<Messages<ScrollNotification>>()
        .drain()
        .collect();
    let updated = notifications
        .iter()
        .find_map(|n| match n {
            ScrollNotification::Updated { .. } => Some(*n),
            _ => None,
        })
        .expect("jump emits Updated");
    assert_eq!(updated.metrics().pixels.y, 600.0);
    assert_eq!(updated.metrics().max_extent.y, 600.0);

    // The grid section at the end is materialized.
    assert_eq!(item_positions(&mut app, 2).len(), 4);
    assert_eq!(
        item_positions(&mut app, 0).len(),
        1,
        "box stays materialized"
    );
}

#[test]
fn cache_window_bounds_materialization_for_huge_list() {
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        CustomScrollView::new()
            .viewport_extent(Vec2::new(400.0, 400.0))
            .sliver(SliverSection::fixed_extent_list(50.0, 10_000, text_item))
            .spawn_into(&mut commands, None)
    };
    app.world_mut().flush();
    tick(&mut app, 0.01);
    tick(&mut app, 0.01);

    // Default cache 0.8 * 400 = 320: window [-320, 720] over 50px
    // rows is indices 0..15 — bounded, never 10_000 entities.
    let initial = item_positions(&mut app, 0);
    assert_eq!(initial.len(), 15);
    assert_eq!(initial.first().unwrap().item_index, 0);
    assert_eq!(initial.last().unwrap().item_index, 14);

    app.world_mut()
        .write_message(ScrollTo::jump(root, Vec2::new(0.0, 5_000.0)));
    tick(&mut app, 0.01);
    tick(&mut app, 0.01);

    // Window [4680, 5720]: rows floor(4680/50)=93 .. ceil(5720/50)=115.
    let moved = item_positions(&mut app, 0);
    assert_eq!(moved.len(), 22);
    assert_eq!(moved.first().unwrap().item_index, 93);
    assert_eq!(moved.last().unwrap().item_index, 114);
    assert_eq!(moved[7].main_offset_px, 100.0 * 50.0);
}

#[test]
fn padding_section_offsets_inner_items() {
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        CustomScrollView::new()
            .viewport_extent(Vec2::new(400.0, 400.0))
            .sliver(SliverSection::padding(
                20.0,
                30.0,
                5.0,
                5.0,
                SliverSection::fixed_extent_list(40.0, 5, text_item),
            ))
            .spawn_into(&mut commands, None)
    };
    app.world_mut().flush();
    tick(&mut app, 0.01);

    let viewport_state = app
        .world()
        .entity(root)
        .get::<SliverViewportState>()
        .unwrap();
    assert_eq!(viewport_state.last_layout.total_scroll_extent, 250.0);
    assert_eq!(
        viewport_state.last_layout.sections[0].geometry.paint_extent,
        250.0
    );

    let items = item_positions(&mut app, 0);
    assert_eq!(items.len(), 5);
    assert_eq!(items[0].main_offset_px, 20.0, "leading padding");
    assert_eq!(items[0].cross_offset_px, 5.0, "cross-leading padding");
    assert_eq!(items[2].main_offset_px, 20.0 + 80.0);
}

#[test]
fn grid_section_uses_max_cross_extent_delegate() {
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        CustomScrollView::new()
            .viewport_extent(Vec2::new(500.0, 400.0))
            .sliver(SliverSection::grid(
                SliverGridDelegate::MaxCrossAxisExtent {
                    max_cross_axis_extent_px: 150.0,
                    main_axis_spacing_px: 0.0,
                    cross_axis_spacing_px: 0.0,
                    child_aspect_ratio: 1.0,
                    main_axis_extent_px: None,
                },
                100,
                text_item,
            ))
            .spawn_into(&mut commands, None)
    };
    app.world_mut().flush();
    tick(&mut app, 0.01);
    tick(&mut app, 0.01);

    // 500px at max 150px = 4 columns of 125px; 25 rows = 3125 total.
    // Window rows: [-320, 720] over 125px strides = rows 0..6.
    let viewport_state = app
        .world()
        .entity(root)
        .get::<SliverViewportState>()
        .unwrap();
    assert_eq!(viewport_state.last_layout.total_scroll_extent, 3125.0);
    let items = item_positions(&mut app, 0);
    assert_eq!(items.len(), 24);
    assert_eq!(items[5].main_offset_px, 125.0, "row 1");
    assert_eq!(items[5].cross_offset_px, 125.0, "column 1");
    assert_eq!(items[6].cross_offset_px, 250.0, "column 2");
    assert_eq!(items[5].cross_extent_px, 125.0);
    let _ = root;
}

#[test]
fn variable_list_and_horizontal_viewport() {
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        CustomScrollView::new()
            .axis_direction(AxisDirection::Right)
            .viewport_extent(Vec2::new(400.0, 300.0))
            .sliver(SliverSection::list(
                vec![10.0, 50.0, 200.0, 300.0],
                text_item,
            ))
            .spawn_into(&mut commands, None)
    };
    app.world_mut().flush();
    tick(&mut app, 0.01);

    let state = state_of(&app, root);
    assert_eq!(state.content_extent.x, 560.0, "total 560 > viewport 400");
    let items = item_positions(&mut app, 0);
    assert_eq!(items.len(), 4);
    assert_eq!(items[2].main_offset_px, 60.0);
    assert_eq!(items[2].main_extent_px, 200.0);
    assert_eq!(items[2].cross_extent_px, 300.0);

    // Horizontal wheel notch drives the x axis.
    hover(&mut app, root);
    app.world_mut().write_message(MouseWheel {
        unit: MouseScrollUnit::Line,
        x: 1.0,
        y: 0.0,
        window: Entity::PLACEHOLDER,
        phase: TouchPhase::Moved,
    });
    tick(&mut app, 0.01);
    assert_eq!(state_of(&app, root).offset.x, 53.0);
}

#[test]
fn scrolling_header_geometry_matches_flutter() {
    // WP-25-2/SCROLL-01a: `RenderSliverScrollingPersistentHeader`
    // (`rendering/sliver_persistent_header.dart:367-385`): min 50,
    // max 100; child extent is `max(min, max - shrink)`.
    let header = SliverPersistentHeader::new(50.0, 100.0);
    assert_eq!(header.mode(), PersistentHeaderMode::Scrolling);
    assert_eq!(header.scroll_extent(400.0), 100.0);
    assert_eq!(header.semantic_child_count(), Some(1));

    let at_start = header.layout_header(&constraints(0.0, 400.0, 600.0));
    assert_eq!(at_start.shrink_offset_px, 0.0);
    assert_eq!(at_start.child_extent_px, 100.0);
    assert_eq!(at_start.child_main_axis_position_px, 0.0);
    assert_eq!(at_start.geometry.paint_extent, 100.0);
    assert_eq!(at_start.geometry.layout_extent, 100.0);
    assert!(at_start.geometry.is_valid());

    // Scrolled 60: paint 40 of a 50px (min-sized) child whose top
    // sits 10px above the visible paint window.
    let mid = header.layout_header(&constraints(60.0, 400.0, 600.0));
    assert_eq!(mid.shrink_offset_px, 60.0);
    assert_eq!(mid.child_extent_px, 50.0);
    assert_eq!(mid.child_main_axis_position_px, -10.0);
    assert_eq!(mid.geometry.paint_extent, 40.0);
    assert_eq!(mid.geometry.scroll_extent, 100.0);
    assert_eq!(mid.geometry.max_paint_extent, 100.0);
    assert!(!mid.overlaps_content);
    assert!(mid.geometry.is_valid());

    // Scrolled past the header entirely: nothing paints, the
    // child sits fully above (disappearing case).
    let gone = header.layout_header(&constraints(250.0, 400.0, 600.0));
    assert_eq!(gone.shrink_offset_px, 100.0, "shrink clamps to maxExtent");
    assert_eq!(gone.child_extent_px, 50.0);
    assert_eq!(gone.child_main_axis_position_px, -200.0);
    assert_eq!(gone.geometry.paint_extent, 0.0);
    assert!(!gone.geometry.visible);
    assert!(gone.geometry.is_valid());
}

#[test]
fn pinned_header_geometry_and_overlap_match_flutter() {
    // WP-25-2/SCROLL-01a: `RenderSliverPinnedPersistentHeader`
    // (`sliver_persistent_header.dart:421-447`): paint sticks at
    // the shrunken childExtent while layoutExtent keeps
    // shrinking, so the following sliver receives the excess as
    // `overlap` (`viewport.dart:830-910` accumulation).
    let header = SliverPersistentHeader::pinned(50.0, 100.0);
    assert_eq!(header.mode(), PersistentHeaderMode::Pinned);

    // Mid-shrink at offset 30: child/paint/layout all 70.
    let mid = header.layout_header(&constraints(30.0, 400.0, 600.0));
    assert_eq!(mid.child_extent_px, 70.0);
    assert_eq!(mid.geometry.paint_extent, 70.0);
    assert_eq!(mid.geometry.layout_extent, 70.0);
    assert_eq!(mid.geometry.max_scroll_obstruction_extent, 50.0);
    assert_eq!(
        mid.geometry.cache_extent,
        100.0 + 70.0,
        "-cacheOrigin + layout"
    );
    assert!(!mid.overlaps_content);
    assert!(mid.geometry.is_valid());

    // With incoming overlap 50 (a previous sliver paints past its
    // layout slot): paintOrigin carries it and the delegate sees
    // overlapsContent.
    let mut overlapping = constraints(60.0, 400.0, 600.0);
    overlapping.overlap = 50.0;
    let over = header.layout_header(&overlapping);
    assert_eq!(over.geometry.paint_origin, 50.0);
    assert!(over.overlaps_content);
    assert_eq!(over.child_extent_px, 50.0);
    assert_eq!(
        over.geometry.paint_extent, 50.0,
        "clamped by remaining-overlap"
    );
    assert_eq!(over.geometry.layout_extent, 40.0, "max - scrollOffset");
    assert!(over.geometry.is_valid());

    // In a sequence at global offset 250, the pinned header
    // paints its 50px minimum at the top and reserves no layout
    // space, so the next sliver's overlap is the full 50.
    let sections: Vec<Box<dyn Sliver>> = vec![
        Box::new(SliverPersistentHeader::pinned(50.0, 100.0)),
        Box::new(SliverToBoxAdapter::new(200.0)),
    ];
    let drefs: Vec<&dyn Sliver> = sections.iter().map(Box::as_ref).collect();
    let layout = bevy_ui_foundation::layout_sliver_sequence(
        &drefs,
        AxisDirection::Down,
        ScrollDirection::Idle,
        250.0,
        400.0,
        400.0,
        100.0,
    );
    let head = &layout.sections[0];
    assert_eq!(head.geometry.scroll_extent, 100.0);
    assert_eq!(head.geometry.paint_extent, 50.0);
    assert_eq!(head.geometry.layout_extent, 0.0);
    assert_eq!(head.geometry.paint_origin, 0.0);
    let next = &layout.sections[1];
    assert_eq!(next.constraints.overlap, 50.0, "header paint excess");
    assert_eq!(next.constraints.scroll_offset, 150.0);
    assert_eq!(next.geometry.paint_extent, 50.0);
    for section in &layout.sections {
        assert!(section.geometry.is_valid(), "valid: {:?}", section.geometry);
    }
}

#[test]
fn floating_header_state_and_geometry_match_flutter() {
    // WP-25-2/SCROLL-01a: `RenderSliverFloatingPersistentHeader`
    // (`sliver_persistent_header.dart:582-599,651-691`): the
    // effective offset trails the actual one; reverse user
    // scroll (Forward = towards smaller offsets) reveals.
    assert_eq!(
        PersistentHeaderMode::from_flags(true, true),
        PersistentHeaderMode::FloatingPinned
    );
    assert_eq!(
        PersistentHeaderMode::from_flags(false, true),
        PersistentHeaderMode::Floating
    );

    let mut state = FloatingHeaderState::new();
    let update = |state: &mut FloatingHeaderState, actual: f32, dir: ScrollDirection| {
        state.update_effective_scroll_offset(actual, dir, 100.0)
    };
    assert_eq!(
        update(&mut state, 0.0, ScrollDirection::Idle),
        0.0,
        "first layout"
    );
    // Forward scroll (offset grows): effective tracks actual.
    assert_eq!(update(&mut state, 150.0, ScrollDirection::Reverse), 150.0);
    // Reverse scroll by 30: reveal — first pulled back to
    // maxExtent (100), then trails by the 30 delta.
    assert_eq!(update(&mut state, 120.0, ScrollDirection::Forward), 70.0);
    assert_eq!(update(&mut state, 100.0, ScrollDirection::Forward), 50.0);
    // Forward again by 80: effective overshoots past maxExtent
    // (paint clamps to zero — the header disappears).
    assert_eq!(update(&mut state, 180.0, ScrollDirection::Reverse), 130.0);

    let floating = SliverPersistentHeader::floating(50.0, 100.0);
    let revealed = floating.layout_resolved(&constraints(120.0, 400.0, 600.0), 70.0);
    assert_eq!(revealed.geometry.paint_extent, 30.0, "max - effective");
    assert_eq!(
        revealed.geometry.layout_extent, 0.0,
        "max - actual, clamped"
    );
    assert_eq!(revealed.child_extent_px, 50.0);
    assert_eq!(revealed.child_main_axis_position_px, -20.0);
    assert_eq!(revealed.shrink_offset_px, 70.0);
    assert!(revealed.overlaps_content, "effective < actual");
    assert!(revealed.geometry.is_valid());

    // Floating-pinned at the same effective offsets sticks at
    // minExtent instead of disappearing.
    let floating_pinned = SliverPersistentHeader::floating_pinned(50.0, 100.0);
    let stuck = floating_pinned.layout_resolved(&constraints(150.0, 400.0, 600.0), 150.0);
    assert_eq!(stuck.geometry.paint_extent, 50.0, "minExtent floor");
    assert_eq!(stuck.geometry.layout_extent, 0.0);
    assert_eq!(stuck.geometry.max_scroll_obstruction_extent, 50.0);
    assert_eq!(stuck.child_main_axis_position_px, 0.0);
    assert!(!stuck.overlaps_content);
    assert!(stuck.geometry.is_valid());

    let expanded = floating_pinned.layout_resolved(&constraints(30.0, 400.0, 600.0), 30.0);
    assert_eq!(expanded.geometry.paint_extent, 70.0);
    assert_eq!(expanded.geometry.layout_extent, 70.0);
    assert_eq!(expanded.child_extent_px, 70.0);
    assert!(expanded.geometry.is_valid());
}

#[test]
fn pinned_header_sticks_to_top_in_custom_scroll_view() {
    // WP-25-2/SCROLL-01a in the ECS viewport: at offset 300 the
    // container sits at spacer offset 300 (painting at the
    // viewport top) with the child shrunk to its 50px minimum,
    // while the following list receives overlap 50.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        CustomScrollView::new()
            .viewport_extent(Vec2::new(400.0, 400.0))
            .sliver(SliverSection::pinned_header(50.0, 100.0, header_item))
            .sliver(SliverSection::fixed_extent_list(50.0, 20, text_item))
            .spawn_into(&mut commands, None)
    };
    app.world_mut().flush();
    tick(&mut app, 0.01);
    tick(&mut app, 0.01);

    let items = item_positions(&mut app, 0);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].main_extent_px, 100.0, "expanded at offset 0");
    assert_eq!(header_container_top(&app, root, 0), Val::Px(0.0));

    app.world_mut()
        .write_message(ScrollTo::jump(root, Vec2::new(0.0, 300.0)));
    tick(&mut app, 0.01);
    tick(&mut app, 0.01);

    assert_eq!(state_of(&app, root).offset.y, 300.0);
    let items = item_positions(&mut app, 0);
    assert_eq!(items.len(), 1, "header child stays materialized");
    assert_eq!(items[0].main_extent_px, 50.0, "shrunk to minExtent");
    assert_eq!(
        header_container_top(&app, root, 0),
        Val::Px(300.0),
        "container compensates the scroll offset: painted at top"
    );
    let layout = viewport_state_of(&app, root).last_layout;
    assert_eq!(layout.sections[0].geometry.paint_extent, 50.0);
    assert_eq!(layout.sections[0].geometry.layout_extent, 0.0);
    assert_eq!(layout.sections[1].constraints.overlap, 50.0);
}

#[test]
fn floating_header_reveals_on_reverse_wheel_scroll() {
    // WP-25-2/SCROLL-01a in the ECS viewport: three wheel
    // notches down hide the header (effective tracks actual);
    // one notch back up reveals 53px of it at the top.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        CustomScrollView::new()
            .viewport_extent(Vec2::new(400.0, 400.0))
            .sliver(SliverSection::floating_header(50.0, 100.0, header_item))
            .sliver(SliverSection::fixed_extent_list(50.0, 20, text_item))
            .spawn_into(&mut commands, None)
    };
    app.world_mut().flush();
    tick(&mut app, 0.01);
    tick(&mut app, 0.01);
    assert_eq!(item_positions(&mut app, 0)[0].main_extent_px, 100.0);

    hover(&mut app, root);
    for _ in 0..3 {
        send_wheel(&mut app, -1.0);
        tick(&mut app, 0.01);
    }
    assert_eq!(state_of(&app, root).offset.y, 159.0, "3 notches of 53px");
    let hidden = viewport_state_of(&app, root);
    assert_eq!(
        hidden.sections[0].header_state.effective_scroll_offset_px(),
        159.0
    );
    assert_eq!(hidden.last_layout.sections[0].geometry.paint_extent, 0.0);
    assert_eq!(item_positions(&mut app, 0)[0].main_extent_px, 50.0);
    // Container at 159 + childPos(-109) = 50: fully above the top.
    assert_eq!(header_container_top(&app, root, 0), Val::Px(50.0));

    send_wheel(&mut app, 1.0);
    tick(&mut app, 0.01);
    assert_eq!(state_of(&app, root).offset.y, 106.0);
    let revealed = viewport_state_of(&app, root);
    // Effective: pulled to maxExtent (100) then trails by the
    // 53px reverse delta.
    assert_eq!(
        revealed.sections[0]
            .header_state
            .effective_scroll_offset_px(),
        47.0
    );
    assert_eq!(revealed.last_layout.sections[0].geometry.paint_extent, 53.0);
    assert_eq!(
        item_positions(&mut app, 0)[0].main_extent_px,
        53.0,
        "child extent at shrink 47"
    );
    assert_eq!(
        header_container_top(&app, root, 0),
        Val::Px(106.0),
        "painted flush at the top"
    );
}

#[test]
fn scrolling_header_disappears_in_custom_scroll_view() {
    // WP-25-2/SCROLL-01a: the neither-pinned-nor-floating header
    // shrinks to its minimum and scrolls off for good.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        CustomScrollView::new()
            .viewport_extent(Vec2::new(400.0, 400.0))
            .sliver(SliverSection::persistent_header(
                50.0,
                100.0,
                false,
                false,
                header_item,
            ))
            .sliver(SliverSection::fixed_extent_list(50.0, 20, text_item))
            .spawn_into(&mut commands, None)
    };
    app.world_mut().flush();
    tick(&mut app, 0.01);
    tick(&mut app, 0.01);
    assert_eq!(item_positions(&mut app, 0)[0].main_extent_px, 100.0);

    app.world_mut()
        .write_message(ScrollTo::jump(root, Vec2::new(0.0, 300.0)));
    tick(&mut app, 0.01);
    tick(&mut app, 0.01);

    let layout = viewport_state_of(&app, root).last_layout;
    assert_eq!(layout.sections[0].geometry.paint_extent, 0.0);
    assert_eq!(item_positions(&mut app, 0)[0].main_extent_px, 50.0);
    // Container at 300 + childPos(-250) = 50: the 50px child
    // spans -250..-200 in viewport space — gone.
    assert_eq!(header_container_top(&app, root, 0), Val::Px(50.0));
}

#[test]
fn custom_scroll_view_builder_fields_match_scroll_view() {
    // WP-25-2/SCROLL-30: controller membership, primary marker,
    // bucketed restoration, keep-scroll-offset and the overscroll
    // spec wire onto the sliver root exactly like `ScrollView`'s
    // builder fields do.
    let mut app = scroll_test_app();
    app.world_mut()
        .resource_mut::<ScrollRestorationStore>()
        .save_bucketed("tab", "csv", Vec2::new(0.0, 250.0));

    let root = {
        let mut commands = app.world_mut().commands();
        CustomScrollView::new()
            .viewport_extent(Vec2::new(400.0, 400.0))
            .controller("csv-main")
            .primary(true)
            .restoration_id("csv")
            .restoration_bucket("tab")
            .keep_scroll_offset(true)
            .overscroll_indicator(OverscrollIndicatorMode::Glow)
            .overscroll_glow_color(Color::srgb(1.0, 0.0, 0.0))
            .sliver(SliverSection::fixed_extent_list(50.0, 20, text_item))
            .spawn_into(&mut commands, None)
    };
    app.world_mut().flush();
    tick(&mut app, 0.01);
    tick(&mut app, 0.01);

    let state = state_of(&app, root);
    assert_eq!(state.restoration_id.as_deref(), Some("csv"));
    assert_eq!(state.restoration_bucket.as_deref(), Some("tab"));
    assert!(state.keep_scroll_offset);
    assert_eq!(state.offset.y, 250.0, "bucketed saved offset restored");

    let entity = app.world().entity(root);
    assert!(entity.contains::<PrimaryScrollView>(), "primary marker");
    assert_eq!(
        entity.get::<ScrollControllerMembership>().unwrap().id,
        ControllerId::new("csv-main")
    );
    let spec = entity.get::<OverscrollIndicator>().unwrap();
    assert_eq!(spec.mode, OverscrollIndicatorMode::Glow);
    assert_eq!(spec.color, Color::srgb(1.0, 0.0, 0.0));

    let registry = app.world().resource::<ScrollControllerRegistry>();
    assert!(
        registry
            .clients(&ControllerId::new("csv-main"))
            .contains(&root),
        "membership reconciled into the registry"
    );

    app.world_mut().write_message(ScrollToController::jump(
        ControllerId::new("csv-main"),
        Vec2::new(0.0, 100.0),
    ));
    tick(&mut app, 0.01);
    assert_eq!(
        state_of(&app, root).offset.y,
        100.0,
        "controller drives the view"
    );

    app.world_mut().write_message(ScrollToTop::all());
    tick(&mut app, 0.1);
    let midway = state_of(&app, root).offset.y;
    assert!(
        midway > 0.0 && midway < 100.0,
        "primary view animates to top, got {midway}"
    );
    for _ in 0..5 {
        tick(&mut app, 0.1);
    }
    assert_eq!(state_of(&app, root).offset.y, 0.0);
}

#[test]
fn custom_scroll_view_keep_scroll_offset_false_skips_restoration() {
    // WP-25-2/SCROLL-30: `keep_scroll_offset(false)` neither
    // restores the saved offset nor writes back on end — the
    // same WP-4 gate `ScrollView` applies.
    let mut app = scroll_test_app();
    app.world_mut()
        .resource_mut::<ScrollRestorationStore>()
        .save("csv-keep", Vec2::new(0.0, 250.0));

    let root = {
        let mut commands = app.world_mut().commands();
        CustomScrollView::new()
            .viewport_extent(Vec2::new(400.0, 400.0))
            .offset_px(10.0)
            .restoration_id("csv-keep")
            .keep_scroll_offset(false)
            .sliver(SliverSection::fixed_extent_list(50.0, 20, text_item))
            .spawn_into(&mut commands, None)
    };
    app.world_mut().flush();
    tick(&mut app, 0.01);
    tick(&mut app, 0.01);
    assert_eq!(
        state_of(&app, root).offset.y,
        10.0,
        "no restore with keep=false"
    );

    app.world_mut()
        .write_message(ScrollTo::jump(root, Vec2::new(0.0, 80.0)));
    tick(&mut app, 0.01);
    tick(&mut app, 0.01);
    assert_eq!(state_of(&app, root).offset.y, 80.0);
    assert_eq!(
        app.world()
            .resource::<ScrollRestorationStore>()
            .saved_offset("csv-keep"),
        Some(Vec2::new(0.0, 250.0)),
        "no save with keep=false"
    );
}

#[test]
fn sliver_root_scroll_props_survive_properties_rewrite() {
    // WP-25-9/SEM-04 (sliver roots): the `CustomScrollView` root
    // shares the `ScrollView` a11y node + scroll sync, so a
    // properties-carrying sliver root must keep its scroll
    // properties/actions across a properties rewrite exactly like a
    // plain scroll view.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        CustomScrollView::new()
            .viewport_extent(Vec2::new(400.0, 400.0))
            .sliver(SliverSection::fixed_extent_list(50.0, 20, text_item))
            .spawn_into(&mut commands, None)
    };
    app.world_mut().flush();
    tick(&mut app, 0.01);
    tick(&mut app, 0.01);
    // Total extent 20 * 50 = 1000 in a 400 px viewport: max offset 600.
    assert_eq!(state_of(&app, root).finite_max_offset().y, 600.0);

    app.world_mut()
        .entity_mut(root)
        .insert(SemanticsProperties::new(accesskit::Role::ScrollView).label("Sliver list"));
    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .offset = Vec2::new(0.0, 80.0);
    tick(&mut app, 0.01);

    let node = app
        .world()
        .entity(root)
        .get::<bevy_a11y::AccessibilityNode>()
        .unwrap();
    assert_eq!(node.0.label(), Some("Sliver list"));
    assert_eq!(node.0.scroll_y(), Some(80.0));
    assert_eq!(node.0.scroll_y_max(), Some(600.0));
    assert!(node.0.supports_action(accesskit::Action::SetScrollOffset));
    assert!(node.0.supports_action(accesskit::Action::ScrollDown));

    app.world_mut()
        .entity_mut(root)
        .get_mut::<SemanticsProperties>()
        .unwrap()
        .label = Some("Renamed sliver".to_owned());
    tick(&mut app, 0.01);

    let node = app
        .world()
        .entity(root)
        .get::<bevy_a11y::AccessibilityNode>()
        .unwrap();
    assert_eq!(node.0.label(), Some("Renamed sliver"));
    assert_eq!(node.0.scroll_y(), Some(80.0), "offset survives the rewrite");
    assert_eq!(
        node.0.scroll_y_max(),
        Some(600.0),
        "extent survives the rewrite"
    );
    assert!(
        node.0.supports_action(accesskit::Action::SetScrollOffset),
        "scroll actions survive the rewrite"
    );
    assert!(node.0.supports_action(accesskit::Action::ScrollToPoint));
}
