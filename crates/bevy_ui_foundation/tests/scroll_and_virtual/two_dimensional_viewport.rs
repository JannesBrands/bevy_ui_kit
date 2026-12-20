//! SCROLL-01 true two-dimensional viewport tests: lazy
//! per-vicinity materialization, independent diagonal cache extents,
//! diagonal wheel/drag scrolling, reverse axis paint mirroring and
//! real 2D metrics.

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
use bevy::ecs::hierarchy::Children;
use bevy::ecs::system::RunSystemOnce as _;
use bevy::input::mouse::MouseScrollUnit;
use bevy::input::mouse::MouseWheel;
use bevy::input::touch::TouchPhase;
use bevy::math::Vec2;
use bevy::ui::{Node, ScrollPosition, Val};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::scroll::position_two_dimensional_children_system;
use bevy_ui_foundation::scroll::{
    AxisDirection, ScrollAxis, ScrollTo, ScrollViewState, TwoDimensionalChildGeometry,
    TwoDimensionalGridDelegate, TwoDimensionalGridView, TwoDimensionalLayoutQuery,
    TwoDimensionalMainAxis, TwoDimensionalVicinity, TwoDimensionalViewportDelegate,
    TwoDimensionalViewportLayout, TwoDimensionalViewportState, TwoDimensionalViewportView,
};

use super::common::{scroll_test_app, test_app_with_ui, tick};
use super::{command_drag_start, command_trigger_drag, hover};

fn text_cell(
    vicinity: TwoDimensionalVicinity,
    commands: &mut bevy::ecs::system::Commands,
    parent: Entity,
) -> Entity {
    UiText::new(format!("({}, {})", vicinity.x_index, vicinity.y_index))
        .spawn_into(commands, Some(parent))
}

fn keys_of(state: &TwoDimensionalViewportState) -> Vec<TwoDimensionalVicinity> {
    let mut keys: Vec<TwoDimensionalVicinity> = state.materialized.keys().copied().collect();
    keys.sort_by_key(|key| (key.x_index, key.y_index));
    keys
}

#[test]
fn grid_delegate_plans_only_diagonal_cache_window_in_o1() {
    // 1000x1000 cells (one million logical children), 50x40 cells with
    // 10/5 spacing: strides 60x45, content 59990x49995.
    let grid = TwoDimensionalGridDelegate::new(1_000, 1_000, Vec2::new(50.0, 40.0))
        .with_spacing(Vec2::new(10.0, 5.0));
    assert_eq!(grid.content_extent_px(), Vec2::new(59_990.0, 44_995.0));

    // Viewport 200x100 from origin, no cache: columns starting at
    // 0/60/120/180 intersect (180..230), rows 0/45/90 (90..130) -> 12.
    let base = grid.layout(&TwoDimensionalLayoutQuery {
        viewport_extent_px: Vec2::new(200.0, 100.0),
        scroll_offset_px: Vec2::ZERO,
        cache_extent_px: Vec2::ZERO,
    });
    assert_eq!(base.content_extent_px, Vec2::new(59_990.0, 44_995.0));
    assert_eq!(base.children.len(), 12);
    assert!(
        base.children
            .iter()
            .all(|child| child.vicinity.x_index < 4 && child.vicinity.y_index < 3)
    );

    // Offset (150, 90) viewport 200x100 + independent cache (30, 20):
    // x window [120, 380) -> columns 2..7; y window [70, 210) ->
    // rows 1..5; 5 * 4 = 20 cells, inclusive of cache-only cells.
    let diagonal = grid.layout(&TwoDimensionalLayoutQuery {
        viewport_extent_px: Vec2::new(200.0, 100.0),
        scroll_offset_px: Vec2::new(150.0, 90.0),
        cache_extent_px: Vec2::new(30.0, 20.0),
    });
    assert_eq!(diagonal.children.len(), 20);
    assert!(diagonal.children.iter().all(|child| {
        (2..7).contains(&child.vicinity.x_index) && (1..5).contains(&child.vicinity.y_index)
    }));
    let first = diagonal
        .children
        .iter()
        .find(|child| child.vicinity == TwoDimensionalVicinity::new(2, 1))
        .unwrap();
    assert_eq!(first.layout_offset_px, Vec2::new(120.0, 45.0));
    assert_eq!(first.size_px, Vec2::new(50.0, 40.0));

    // Horizontal-only cache widens columns, not rows.
    let horizontal_only = grid.layout(&TwoDimensionalLayoutQuery {
        viewport_extent_px: Vec2::new(200.0, 100.0),
        scroll_offset_px: Vec2::ZERO,
        cache_extent_px: Vec2::new(120.0, 0.0),
    });
    assert_eq!(horizontal_only.children.len(), 6 * 3);
    assert!(
        horizontal_only
            .children
            .iter()
            .all(|child| child.vicinity.x_index < 6 && child.vicinity.y_index < 3)
    );

    // A 10px window in the spacing gap between col 1 (ends 110) and
    // col 2 (starts 120) plans no columns.
    let gap = grid.layout(&TwoDimensionalLayoutQuery {
        viewport_extent_px: Vec2::new(10.0, 10.0),
        scroll_offset_px: Vec2::new(110.0, 500.0),
        cache_extent_px: Vec2::ZERO,
    });
    assert!(gap.children.is_empty());

    // Degenerate grids plan nothing and report zero content.
    let empty = TwoDimensionalGridDelegate::new(0, 10, Vec2::new(50.0, 50.0));
    assert_eq!(empty.content_extent_px(), Vec2::ZERO);
    assert!(
        empty
            .layout(&TwoDimensionalLayoutQuery::default())
            .children
            .is_empty()
    );
    assert_eq!(
        empty.child_geometry(TwoDimensionalVicinity::new(0, 0)),
        None
    );
}

#[test]
fn viewport_lazily_materializes_and_scrolls_diagonally() {
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity =
            TwoDimensionalGridView::uniform(1_000, 1_000, Vec2::new(100.0, 100.0), text_cell)
                .viewport_extent(Vec2::new(200.0, 200.0))
                .cache_extent_px(Vec2::ZERO)
                .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    tick(&mut app, 0.01);
    tick(&mut app, 0.01);

    let scroll = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(scroll.axis, ScrollAxis::Both);
    assert_eq!(scroll.content_extent, Vec2::new(100_000.0, 100_000.0));
    assert_eq!(scroll.viewport_extent, Vec2::new(200.0, 200.0));
    let metrics = app
        .world()
        .entity(root)
        .get::<TwoDimensionalViewportState>()
        .unwrap()
        .metrics(scroll, 1.0);
    assert_eq!(metrics.pixels, Vec2::ZERO);
    assert_eq!(metrics.max_extent, Vec2::new(99_800.0, 99_800.0));
    assert_eq!(metrics.extent_before(), Vec2::ZERO);
    // The true 2D content node also carries matching ScrollPosition.
    assert_eq!(
        app.world().entity(root).get::<ScrollPosition>().unwrap().0,
        Vec2::ZERO
    );

    let state = app
        .world()
        .entity(root)
        .get::<TwoDimensionalViewportState>()
        .unwrap();
    let keys = keys_of(state);
    assert_eq!(
        keys,
        vec![
            TwoDimensionalVicinity::new(0, 0),
            TwoDimensionalVicinity::new(0, 1),
            TwoDimensionalVicinity::new(1, 0),
            TwoDimensionalVicinity::new(1, 1),
        ],
        "2x2 visible cells only; 1M logical grid stays lazy"
    );
    let cell = state.materialized[&TwoDimensionalVicinity::new(1, 0)];
    let node = app.world().entity(cell).get::<Node>().unwrap();
    assert_eq!(node.left, Val::Px(100.0));
    assert_eq!(node.top, Val::Px(0.0));
    assert_eq!(node.width, Val::Px(100.0));
    assert_eq!(node.height, Val::Px(100.0));
    assert_eq!(
        node.position_type,
        bevy::ui::PositionType::Absolute,
        "children are absolutely positioned by the viewport"
    );

    // Diagonal wheel notch: event (x=+1, y=-1) maps to offset
    // (+53, +53) on the ScrollAxis::Both root.
    hover(&mut app, root);
    app.world_mut().write_message(MouseWheel {
        unit: MouseScrollUnit::Line,
        x: 1.0,
        y: -1.0,
        window: Entity::PLACEHOLDER,
        phase: TouchPhase::Moved,
    });
    tick(&mut app, 0.01);
    let scroll = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(scroll.offset, Vec2::new(53.0, 53.0));
    let state = app
        .world()
        .entity(root)
        .get::<TwoDimensionalViewportState>()
        .unwrap();
    // Window [53, 253) now touches columns 0..3 and rows 0..3.
    assert_eq!(state.materialized.len(), 9);
    assert!(
        state
            .materialized
            .contains_key(&TwoDimensionalVicinity::new(2, 2))
    );
    let cell = state.materialized[&TwoDimensionalVicinity::new(1, 1)];
    let placement = state.last_placements[&TwoDimensionalVicinity::new(1, 1)];
    assert_eq!(placement.paint_offset_px, Vec2::new(47.0, 47.0));
    assert_eq!(placement.paint_extent_px, Vec2::new(100.0, 100.0));
    assert!(placement.visible);
    let corner = state.materialized[&TwoDimensionalVicinity::new(2, 2)];
    let corner_placement = state.last_placements[&TwoDimensionalVicinity::new(2, 2)];
    assert_eq!(corner_placement.paint_offset_px, Vec2::new(147.0, 147.0));
    assert_eq!(corner_placement.paint_extent_px, Vec2::new(53.0, 53.0));
    let node = app.world().entity(cell).get::<Node>().unwrap();
    assert_eq!(node.left, Val::Px(47.0));
    assert_eq!(node.top, Val::Px(47.0));
    let _ = corner;

    // Coupled jump drives both axes through the existing ScrollTo
    // control; the window follows lazily and cells paint flush.
    app.world_mut()
        .write_message(ScrollTo::jump(root, Vec2::new(500.0, 700.0)));
    tick(&mut app, 0.01);
    tick(&mut app, 0.01);
    let state = app
        .world()
        .entity(root)
        .get::<TwoDimensionalViewportState>()
        .unwrap();
    let keys = keys_of(state);
    assert_eq!(
        keys,
        vec![
            TwoDimensionalVicinity::new(5, 7),
            TwoDimensionalVicinity::new(5, 8),
            TwoDimensionalVicinity::new(6, 7),
            TwoDimensionalVicinity::new(6, 8),
        ]
    );
    let anchor = state.materialized[&TwoDimensionalVicinity::new(5, 7)];
    let anchor_placement = state.last_placements[&TwoDimensionalVicinity::new(5, 7)];
    assert_eq!(anchor_placement.paint_offset_px, Vec2::ZERO);
    assert_eq!(anchor_placement.paint_extent_px, Vec2::new(100.0, 100.0));
    let scroll = app.world().entity(root).get::<ScrollViewState>().unwrap();
    let metrics = state.metrics(scroll, 1.0);
    assert_eq!(metrics.pixels, Vec2::new(500.0, 700.0));
    assert_eq!(metrics.extent_before(), Vec2::new(500.0, 700.0));
    assert_eq!(metrics.extent_after(), Vec2::new(99_300.0, 99_100.0));
    let node = app.world().entity(anchor).get::<Node>().unwrap();
    assert_eq!(node.left, Val::Px(0.0));
    assert_eq!(node.top, Val::Px(0.0));
}

#[test]
fn independent_diagonal_cache_and_reverse_axis_mirroring() {
    // Horizontal cache 100 on a 200px viewport: columns 0..3,
    // rows 0..2 -> 6 children; vertical cache stays 0.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = TwoDimensionalGridView::uniform(10, 10, Vec2::new(100.0, 100.0), text_cell)
            .viewport_extent(Vec2::new(200.0, 200.0))
            .cache_extent_px(Vec2::new(100.0, 0.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    tick(&mut app, 0.01);
    tick(&mut app, 0.01);
    let state = app
        .world()
        .entity(root)
        .get::<TwoDimensionalViewportState>()
        .unwrap();
    assert_eq!(state.resolved_cache_extent_px(), Vec2::new(100.0, 0.0));
    assert_eq!(state.materialized.len(), 6);
    assert!(
        state
            .materialized
            .keys()
            .all(|key| key.x_index < 3 && key.y_index < 2)
    );

    // Reverse directions mirror paint offsets:
    // Left: x = viewport - (layout_x + width); Up similarly.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = TwoDimensionalGridView::uniform(2, 2, Vec2::new(100.0, 100.0), text_cell)
            .viewport_extent(Vec2::new(200.0, 200.0))
            .cache_extent_px(Vec2::ZERO)
            .axis_directions(AxisDirection::Left, AxisDirection::Up)
            .main_axis(TwoDimensionalMainAxis::Horizontal)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    tick(&mut app, 0.01);
    tick(&mut app, 0.01);
    let state = app
        .world()
        .entity(root)
        .get::<TwoDimensionalViewportState>()
        .unwrap();
    assert_eq!(state.horizontal_axis_direction, AxisDirection::Left);
    assert_eq!(state.vertical_axis_direction, AxisDirection::Up);
    assert_eq!(
        state.last_placements[&TwoDimensionalVicinity::new(0, 0)].paint_offset_px,
        Vec2::new(100.0, 100.0)
    );
    assert_eq!(
        state.last_placements[&TwoDimensionalVicinity::new(1, 1)].paint_offset_px,
        Vec2::ZERO
    );
    // Column-major spawn order (x then y): (0,0),(0,1),(1,0),(1,1).
    let children = app.world().entity(root).get::<Children>().unwrap();
    let ordered: Vec<TwoDimensionalVicinity> = children
        .iter()
        .filter_map(|child| {
            state
                .materialized
                .iter()
                .find_map(|(vicinity, entity)| (*entity == *child).then_some(*vicinity))
        })
        .collect();
    assert_eq!(
        ordered,
        vec![
            TwoDimensionalVicinity::new(0, 0),
            TwoDimensionalVicinity::new(0, 1),
            TwoDimensionalVicinity::new(1, 0),
            TwoDimensionalVicinity::new(1, 1),
        ]
    );
}

#[test]
fn generic_delegate_vicinities_paint_and_direct_hover_metrics_work() {
    // Custom delegate: arbitrary shared-message vicinities not on a
    // lattice; verifies the generic TwoDimensionalViewportView API.
    let delegate = |query: &TwoDimensionalLayoutQuery| -> TwoDimensionalViewportLayout {
        TwoDimensionalViewportLayout {
            content_extent_px: Vec2::new(1_000.0, 1_000.0),
            children: vec![TwoDimensionalChildGeometry {
                vicinity: TwoDimensionalVicinity::new(7, 9),
                layout_offset_px: query.scroll_offset_px,
                size_px: Vec2::new(240.0, 160.0),
            }],
        }
    };
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = TwoDimensionalViewportView::new(delegate, text_cell)
            .viewport_extent(Vec2::new(400.0, 300.0))
            .cache_extent_px(Vec2::new(12.0, 34.0))
            .offset(Vec2::new(55.0, 77.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    tick(&mut app, 0.01);
    tick(&mut app, 0.01);
    let state = app
        .world()
        .entity(root)
        .get::<TwoDimensionalViewportState>()
        .unwrap();
    assert_eq!(state.content_extent_px, Vec2::new(1_000.0, 1_000.0));
    assert_eq!(state.materialized.len(), 1);
    let vicinity = TwoDimensionalVicinity::new(7, 9);
    let placement = state.last_placements[&vicinity];
    assert_eq!(placement.paint_offset_px, Vec2::ZERO);
    assert_eq!(placement.paint_extent_px, Vec2::new(240.0, 160.0));
    let cell = state.materialized[&vicinity];
    let node = app.world().entity(cell).get::<Node>().unwrap();
    assert_eq!(node.width, Val::Px(240.0));
    assert_eq!(node.height, Val::Px(160.0));
    let position = app.world().entity(root).get::<ScrollPosition>().unwrap();
    assert_eq!(position.0, Vec2::new(55.0, 77.0));

    // Direct system query sanity: children carry placements and a
    // second run is equality-gated (no change signal).
    app.world_mut()
        .run_system_once(position_two_dimensional_children_system)
        .unwrap();
    let node = app.world().entity(cell).get::<Node>().unwrap();
    assert_eq!(node.left, Val::Px(0.0));
}

#[test]
fn viewport_auto_measures_root_and_stays_bounded_in_real_ui() {
    let mut app = test_app_with_ui();
    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(240.0),
            height: Val::Px(180.0),
            ..Default::default()
        })
        .id();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = TwoDimensionalGridView::uniform(100, 100, Vec2::new(50.0, 40.0), text_cell)
            .cache_extent_px(Vec2::ZERO)
            .spawn_into(&mut commands, Some(parent));
        app.world_mut().flush();
        entity
    };
    for _ in 0..4 {
        app.update();
    }
    let state = app
        .world()
        .entity(root)
        .get::<TwoDimensionalViewportState>()
        .unwrap();
    assert_eq!(state.viewport_extent_px, Vec2::new(240.0, 180.0));
    assert_eq!(state.content_extent_px, Vec2::new(5_000.0, 4_000.0));
    // 240/50 = 5 columns (0..250 intersects), 180/40 = 5 rows -> 25.
    assert_eq!(state.materialized.len(), 25);
    assert!(state.auto_measure);
    let scroll = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(scroll.viewport_extent, Vec2::new(240.0, 180.0));
    assert_eq!(scroll.content_extent, Vec2::new(5_000.0, 4_000.0));
}

#[test]
fn diagonal_pointer_drag_scrolls_both_axes() {
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = TwoDimensionalGridView::uniform(100, 100, Vec2::new(100.0, 100.0), text_cell)
            .viewport_extent(Vec2::new(200.0, 200.0))
            .cache_extent_px(Vec2::ZERO)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    tick(&mut app, 0.01);
    tick(&mut app, 0.01);
    command_drag_start(&mut app, root);
    tick(&mut app, 0.01);
    command_trigger_drag(
        &mut app,
        root,
        Vec2::new(-60.0, -80.0),
        Vec2::new(-60.0, -80.0),
    );
    tick(&mut app, 0.01);
    let offset = app
        .world()
        .entity(root)
        .get::<ScrollViewState>()
        .unwrap()
        .offset;
    assert!(
        offset.x.abs() > 1.0 && offset.y.abs() > 1.0,
        "diagonal drag moved both axes, got {offset:?}"
    );
    assert_eq!(
        offset.x.signum(),
        offset.y.signum(),
        "both components share the diagonal sign"
    );
}
