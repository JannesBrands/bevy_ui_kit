//! Table border / row decoration tests (LAYOUT-01).
//!
//! Flutter references: `rendering/table_border.dart` (`TableBorder`,
//! `BorderSide`), `widgets/table.dart` (`Table.border`,
//! `Table.textBaseline`, `TableRow.decoration`,
//! `TableCell.verticalAlignment`) and `rendering/table.dart` paint
//! order (row decorations, cells, then borders).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::drop_non_drop,
    clippy::assert_is_empty,
    clippy::too_many_lines
)]

use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::picking::Pickable;
use bevy::ui::{BackgroundColor, BorderColor, BorderRadius, PositionType, RepeatedGridTrack, Val};
use bevy_ui_foundation::layout::{
    Table, TableBorder, TableBorderSide, TableCellVerticalAlignment, TableColumnWidth, TableNode,
    TableOverlayNode, TableRow, TableRowDecoration, TextBaseline, TextDirection,
};
use bevy_ui_foundation::prelude::*;

use super::common::{children_of, computed_size, node, spawn_root, test_app, test_app_with_ui};

fn settle(app: &mut bevy::app::App) {
    for _ in 0..8 {
        app.update();
    }
}

fn px(value: Val) -> f32 {
    match value {
        Val::Px(px) => px,
        other => {
            assert_eq!(other, Val::Px(0.0), "expected a pixel value");
            0.0
        }
    }
}

fn assert_px(actual: Val, expected: f32) {
    assert!(
        (px(actual) - expected).abs() <= 0.5,
        "expected {expected}px, got {actual:?}"
    );
}

fn overlays(app: &bevy::app::App, table: Entity) -> Vec<(Entity, TableOverlayNode)> {
    children_of(app, table)
        .into_iter()
        .filter_map(|child| {
            app.world()
                .entity(child)
                .get::<TableOverlayNode>()
                .copied()
                .map(|kind| (child, kind))
        })
        .collect()
}

fn overlay_entity(app: &bevy::app::App, table: Entity, kind: TableOverlayNode) -> Entity {
    overlays(app, table)
        .into_iter()
        .find(|(_, found)| *found == kind)
        .map(|(entity, _)| entity)
        .expect("overlay kind spawned")
}

fn cell_entities(app: &bevy::app::App, table: Entity) -> Vec<Entity> {
    children_of(app, table)
        .into_iter()
        .filter(|child| {
            app.world()
                .entity(*child)
                .get::<TableOverlayNode>()
                .is_none()
        })
        .collect()
}

fn background(app: &bevy::app::App, entity: Entity) -> Color {
    app.world()
        .entity(entity)
        .get::<BackgroundColor>()
        .expect("overlay carries BackgroundColor")
        .0
}

#[test]
fn table_border_data_api_matches_flutter() {
    // BorderSide sanitization + NONE (Flutter BorderSide.none).
    assert_eq!(TableBorderSide::NONE.width, 0.0);
    assert!(!TableBorderSide::NONE.is_visible());
    assert_eq!(
        TableBorderSide::new(-3.0, Color::BLACK).width,
        0.0,
        "negative widths sanitize to zero"
    );
    assert_eq!(TableBorderSide::new(f32::NAN, Color::BLACK).width, 0.0);
    let side = TableBorderSide::new(2.0, Color::srgb(1.0, 0.0, 0.0));
    assert!(side.is_visible());
    assert_eq!(side.scale(0.5).width, 1.0);
    assert_eq!(side.scale(-1.0).width, 0.0, "negative scale collapses");
    assert!(!side.scale(0.0).is_visible());

    // all(): every side identical, uniform, dimensions from outer widths.
    let all = TableBorder::all(1.5, Color::srgb(0.0, 0.0, 1.0));
    assert!(all.is_uniform());
    assert!(all.outer_is_uniform());
    let dims = all.dimensions();
    assert_eq!(
        (dims.left, dims.right, dims.top, dims.bottom),
        (1.5, 1.5, 1.5, 1.5)
    );

    // new()/Default: no visible sides.
    let none = TableBorder::new();
    assert_eq!(none, TableBorder::default());
    assert!(!none.top.is_visible() && !none.horizontal_inside.is_visible());
    assert_eq!(none.border_radius, BorderRadius::ZERO);

    // symmetric(inside, outside).
    let inside = TableBorderSide::new(2.0, Color::srgb(1.0, 0.0, 0.0));
    let outside = TableBorderSide::new(3.0, Color::srgb(0.0, 0.0, 1.0));
    let symmetric = TableBorder::symmetric(inside, outside);
    assert_eq!(symmetric.horizontal_inside, inside);
    assert_eq!(symmetric.vertical_inside, inside);
    assert_eq!(symmetric.top, outside);
    assert_eq!(symmetric.left, outside);
    assert!(symmetric.outer_is_uniform());
    assert!(!symmetric.is_uniform());
    let dims = symmetric.dimensions();
    assert_eq!(
        (dims.left, dims.right, dims.top, dims.bottom),
        (3.0, 3.0, 3.0, 3.0),
        "dimensions read only the outer sides"
    );

    // Builders + non-uniform detection.
    let custom = all.with_top(TableBorderSide::new(9.0, Color::BLACK));
    assert!(!custom.outer_is_uniform());
    assert!(!custom.is_uniform());

    // scale(): widths and radius scale together.
    let radius = BorderRadius::all(Val::Px(4.0));
    let scaled = TableBorder::all(2.0, Color::BLACK)
        .with_border_radius(radius)
        .scale(0.5);
    assert_eq!(scaled.top.width, 1.0);
    assert_eq!(scaled.border_radius, BorderRadius::all(Val::Px(2.0)));
    assert_eq!(scaled.scale(-2.0).top.width, 0.0);

    // lerp(): widths, colours and radius interpolate.
    let a = TableBorder::new();
    let b = TableBorder::all(2.0, Color::WHITE).with_border_radius(BorderRadius::all(Val::Px(4.0)));
    let mid = TableBorder::lerp(a, b, 0.5);
    assert_eq!(mid.top.width, 1.0);
    let grey = mid.top.color.to_srgba();
    assert!((grey.red - 0.5).abs() <= 1e-6, "colour midpoint: {grey:?}");
    assert!((grey.green - 0.5).abs() <= 1e-6);
    assert_eq!(mid.border_radius, BorderRadius::all(Val::Px(2.0)));
    assert_eq!(TableBorder::lerp(a, b, 0.0).top.width, 0.0);
    assert_eq!(TableBorder::lerp(a, b, 1.0), b);

    // Side lerp follows the same rules.
    let side_mid = TableBorderSide::lerp(
        TableBorderSide::NONE,
        TableBorderSide::new(4.0, Color::WHITE),
        0.5,
    );
    assert_eq!(side_mid.width, 2.0);
}

#[test]
fn table_row_decoration_and_text_baseline_land_on_table_node() {
    let radius = BorderRadius::all(Val::Px(6.0));
    let decor = TableRowDecoration::new()
        .background_color(Color::srgb(1.0, 0.0, 0.0))
        .border_radius(radius);
    assert_eq!(decor.background_color, Some(Color::srgb(1.0, 0.0, 0.0)));
    assert_eq!(decor.border_radius, radius);
    assert_eq!(
        TableRowDecoration::color(Color::srgb(0.0, 0.0, 1.0)).background_color,
        Some(Color::srgb(0.0, 0.0, 1.0))
    );
    assert_eq!(TableRowDecoration::new().background_color, None);

    let mut app = test_app();
    let row0_decor = decor;
    let table = spawn_root(
        &mut app,
        Table::new()
            .border(TableBorder::all(1.0, Color::BLACK))
            .text_baseline(TextBaseline::Alphabetic)
            .row(
                TableRow::new()
                    .decoration(row0_decor)
                    .child(Container::new())
                    .child(Container::new()),
            )
            .row(
                TableRow::new()
                    .child(Container::new())
                    .child(Container::new()),
            ),
    );
    let node = app
        .world()
        .entity(table)
        .get::<TableNode>()
        .expect("table root carries TableNode");
    assert_eq!(node.border, Some(TableBorder::all(1.0, Color::BLACK)));
    assert_eq!(node.text_baseline, Some(TextBaseline::Alphabetic));
    assert_eq!(node.row_decorations, vec![Some(row0_decor), None]);
}

#[test]
fn bordered_table_spawns_overlays_in_paint_order() {
    let mut app = test_app();
    let red = Color::srgb(1.0, 0.0, 0.0);
    let blue = Color::srgb(0.0, 0.0, 1.0);
    let radius = BorderRadius::all(Val::Px(6.0));
    let table = spawn_root(
        &mut app,
        Table::new()
            .border(TableBorder::all(2.0, red))
            .row(
                TableRow::new()
                    .child(Container::new())
                    .child(Container::new()),
            )
            .row(
                TableRow::new()
                    .decoration(TableRowDecoration::color(blue).border_radius(radius))
                    .child(Container::new())
                    .child(Container::new()),
            ),
    );

    let kids = children_of(&app, table);
    assert_eq!(kids.len(), 11, "1 row band + 4 cells + 6 border segments");
    // Row decoration first (behind the cells), then the cells, then
    // the border segments: vertical inside, horizontal inside, and
    // the outer sides right/bottom/top/left (left last, Flutter).
    let roles: Vec<Option<TableOverlayNode>> = kids
        .iter()
        .map(|child| {
            app.world()
                .entity(*child)
                .get::<TableOverlayNode>()
                .copied()
        })
        .collect();
    assert_eq!(roles[0], Some(TableOverlayNode::RowDecoration { row: 1 }));
    assert_eq!(roles[1..5], [None, None, None, None], "cells follow");
    assert_eq!(
        roles[5],
        Some(TableOverlayNode::VerticalInside { boundary: 0 })
    );
    assert_eq!(
        roles[6],
        Some(TableOverlayNode::HorizontalInside { boundary: 0 })
    );
    assert_eq!(roles[7], Some(TableOverlayNode::BorderRight));
    assert_eq!(roles[8], Some(TableOverlayNode::BorderBottom));
    assert_eq!(roles[9], Some(TableOverlayNode::BorderTop));
    assert_eq!(roles[10], Some(TableOverlayNode::BorderLeft));
    let overlay_list = overlays(&app, table);

    for (entity, _) in &overlay_list {
        assert_eq!(
            app.world().entity(*entity).get::<Pickable>(),
            Some(&Pickable::IGNORE),
            "overlays never pick"
        );
        assert_eq!(
            node(&app, *entity).position_type,
            PositionType::Absolute,
            "overlays are absolutely positioned"
        );
    }
    let row_band = overlay_entity(&app, table, TableOverlayNode::RowDecoration { row: 1 });
    assert_eq!(background(&app, row_band), blue);
    assert_eq!(node(&app, row_band).border_radius, radius);

    let vertical = overlay_entity(
        &app,
        table,
        TableOverlayNode::VerticalInside { boundary: 0 },
    );
    assert_eq!(background(&app, vertical), red);
    assert_px(node(&app, vertical).width, 2.0);
    assert_px(node(&app, vertical).height, 0.0);
    let horizontal = overlay_entity(
        &app,
        table,
        TableOverlayNode::HorizontalInside { boundary: 0 },
    );
    assert_eq!(background(&app, horizontal), red);
    assert_px(node(&app, horizontal).height, 2.0);
    let top = overlay_entity(&app, table, TableOverlayNode::BorderTop);
    assert_px(node(&app, top).height, 2.0);
    let right = overlay_entity(&app, table, TableOverlayNode::BorderRight);
    assert_px(node(&app, right).width, 2.0);
}

#[test]
fn plain_table_spawns_no_overlays() {
    let mut app = test_app();
    let plain = spawn_root(
        &mut app,
        Table::new().row(
            TableRow::new()
                .child(Container::new())
                .child(Container::new()),
        ),
    );
    assert_eq!(children_of(&app, plain).len(), 2);
    assert!(overlays(&app, plain).is_empty());

    let none_border = spawn_root(
        &mut app,
        Table::new().border(TableBorder::new()).row(
            TableRow::new()
                .child(Container::new())
                .child(Container::new()),
        ),
    );
    assert_eq!(children_of(&app, none_border).len(), 2);
    assert!(
        overlays(&app, none_border).is_empty(),
        "an all-none border paints nothing and spawns nothing"
    );
}

fn bordered_2x2_table() -> Table {
    let red = Color::srgb(1.0, 0.0, 0.0);
    let blue = Color::srgb(0.0, 0.0, 1.0);
    Table::new()
        .size_px(200.0, 100.0)
        .border(TableBorder::all(2.0, red))
        .row(
            TableRow::new()
                .child(TableCell::new().child(Container::new().h_px(50.0)))
                .child(TableCell::new().child(Container::new().h_px(50.0))),
        )
        .row(
            TableRow::new()
                .decoration(
                    TableRowDecoration::color(blue).border_radius(BorderRadius::all(Val::Px(6.0))),
                )
                .child(TableCell::new().child(Container::new().h_px(50.0)))
                .child(TableCell::new().child(Container::new().h_px(50.0))),
        )
}

#[test]
fn post_layout_geometry_sizes_overlays() {
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(200.0, 100.0)
            .child(bordered_2x2_table()),
    );
    settle(&mut app);
    let table = children_of(&app, root)[0];
    assert_eq!(cell_entities(&app, table).len(), 4, "cells stay cells");

    // Row decoration: full table width over the second row band.
    let band = overlay_entity(&app, table, TableOverlayNode::RowDecoration { row: 1 });
    let band_node = node(&app, band);
    assert_px(band_node.left, 0.0);
    assert_px(band_node.top, 50.0);
    assert_px(band_node.width, 200.0);
    assert_px(band_node.height, 50.0);
    assert_eq!(band_node.border_radius, BorderRadius::all(Val::Px(6.0)));
    assert!(
        (computed_size(&app, band).x - 200.0).abs() <= 0.5
            && (computed_size(&app, band).y - 50.0).abs() <= 0.5,
        "row band lays out at 200x50, got {:?}",
        computed_size(&app, band)
    );

    // Inner vertical line centred on the column boundary (x=100).
    let vertical = overlay_entity(
        &app,
        table,
        TableOverlayNode::VerticalInside { boundary: 0 },
    );
    let line_x = node(&app, vertical);
    assert_px(line_x.left, 99.0);
    assert_px(line_x.top, 0.0);
    assert_px(line_x.width, 2.0);
    assert_px(line_x.height, 100.0);

    // Inner horizontal line centred on the row boundary (y=50).
    let horizontal = overlay_entity(
        &app,
        table,
        TableOverlayNode::HorizontalInside { boundary: 0 },
    );
    let line_y = node(&app, horizontal);
    assert_px(line_y.left, 0.0);
    assert_px(line_y.top, 49.0);
    assert_px(line_y.width, 200.0);
    assert_px(line_y.height, 2.0);

    // Outer lines on the four edges.
    let top = overlay_entity(&app, table, TableOverlayNode::BorderTop);
    let edge_north = node(&app, top);
    assert_px(edge_north.top, 0.0);
    assert_px(edge_north.height, 2.0);
    assert_px(edge_north.width, 200.0);
    let bottom = overlay_entity(&app, table, TableOverlayNode::BorderBottom);
    let edge_south = node(&app, bottom);
    assert_px(edge_south.top, 98.0);
    assert_px(edge_south.height, 2.0);
    let left = overlay_entity(&app, table, TableOverlayNode::BorderLeft);
    let edge_west = node(&app, left);
    assert_px(edge_west.left, 0.0);
    assert_px(edge_west.width, 2.0);
    assert_px(edge_west.height, 100.0);
    let right = overlay_entity(&app, table, TableOverlayNode::BorderRight);
    let edge_east = node(&app, right);
    assert_px(edge_east.left, 198.0);
    assert_px(edge_east.width, 2.0);
    assert_px(edge_east.height, 100.0);
}

#[test]
fn uniform_rounded_border_spawns_one_rounded_overlay() {
    let mut app = test_app_with_ui();
    let blue = Color::srgb(0.0, 0.0, 1.0);
    let radius = BorderRadius::all(Val::Px(8.0));
    let red = Color::srgb(1.0, 0.0, 0.0);
    let root = spawn_root(
        &mut app,
        Container::new().size_px(200.0, 100.0).child(
            Table::new()
                .size_px(200.0, 100.0)
                .border(
                    TableBorder::all(3.0, blue)
                        .with_border_radius(radius)
                        .with_horizontal_inside(TableBorderSide::new(2.0, red)),
                )
                .row(TableRow::new().child(TableCell::new().child(Container::new().h_px(50.0))))
                .row(TableRow::new().child(TableCell::new().child(Container::new().h_px(50.0)))),
        ),
    );
    settle(&mut app);
    let table = children_of(&app, root)[0];

    let kinds: Vec<TableOverlayNode> = overlays(&app, table)
        .into_iter()
        .map(|(_, kind)| kind)
        .collect();
    assert!(
        !kinds.contains(&TableOverlayNode::BorderTop)
            && !kinds.contains(&TableOverlayNode::BorderRight)
            && !kinds.contains(&TableOverlayNode::BorderBottom)
            && !kinds.contains(&TableOverlayNode::BorderLeft),
        "uniform rounded outer border replaces the four side lines: {kinds:?}"
    );
    assert_eq!(
        kinds
            .iter()
            .filter(|kind| **kind == TableOverlayNode::BorderOuterRounded)
            .count(),
        1
    );
    assert!(
        kinds.contains(&TableOverlayNode::HorizontalInside { boundary: 0 }),
        "inner lines still spawn"
    );

    let rounded = overlay_entity(&app, table, TableOverlayNode::BorderOuterRounded);
    let node = node(&app, rounded);
    assert_eq!(
        node.border,
        bevy::ui::UiRect::all(Val::Px(3.0)),
        "rounded overlay carries the real border width"
    );
    assert_eq!(node.border_radius, radius);
    assert_eq!(
        app.world().entity(rounded).get::<BorderColor>().copied(),
        Some(BorderColor::all(blue))
    );
    assert_px(node.left, 0.0);
    assert_px(node.top, 0.0);
    assert_px(node.width, 200.0);
    assert_px(node.height, 100.0);
}

#[test]
fn rtl_table_paints_borders_at_physical_edges() {
    let mut app = test_app_with_ui();
    let red = Color::srgb(1.0, 0.0, 0.0);
    let root = spawn_root(
        &mut app,
        Container::new().size_px(200.0, 100.0).child(
            Table::new()
                .size_px(200.0, 100.0)
                .text_direction(TextDirection::Rtl)
                .column_width(TableColumnWidth::Fixed(60.0))
                .border(TableBorder::all(2.0, red))
                .row(
                    TableRow::new()
                        .child(TableCell::new().child(Container::new().h_px(50.0)))
                        .child(TableCell::new().child(Container::new().h_px(50.0))),
                )
                .row(
                    TableRow::new()
                        .decoration(TableRowDecoration::color(Color::srgb(0.0, 0.0, 1.0)))
                        .child(TableCell::new().child(Container::new().h_px(50.0)))
                        .child(TableCell::new().child(Container::new().h_px(50.0))),
                ),
        ),
    );
    settle(&mut app);
    let table = children_of(&app, root)[0];
    assert_eq!(cell_entities(&app, table).len(), 4);
    // Native tracks stay native through the runtime pass (physical
    // order after the RTL reversal: flex first, then the fixed 60px).
    assert_eq!(
        node(&app, table).grid_template_columns,
        vec![
            RepeatedGridTrack::flex(1_u16, 1.0),
            RepeatedGridTrack::px(1_u16, 60.0)
        ]
    );

    // The interior boundary sits at the physical x=140 edge between
    // the 140px flex track (left) and the 60px fixed track (right).
    let vertical = overlay_entity(
        &app,
        table,
        TableOverlayNode::VerticalInside { boundary: 0 },
    );
    assert_px(node(&app, vertical).left, 139.0);
    assert_px(node(&app, vertical).width, 2.0);
    assert_px(node(&app, vertical).height, 100.0);

    let left = overlay_entity(&app, table, TableOverlayNode::BorderLeft);
    assert_px(node(&app, left).left, 0.0);
    let right = overlay_entity(&app, table, TableOverlayNode::BorderRight);
    assert_px(node(&app, right).left, 198.0);
    let band = overlay_entity(&app, table, TableOverlayNode::RowDecoration { row: 1 });
    assert_px(node(&app, band).top, 50.0);
    assert_px(node(&app, band).width, 200.0);
    assert_px(node(&app, band).height, 50.0);
}

#[test]
fn stored_border_mutation_rederives_overlay_visuals() {
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(200.0, 100.0)
            .child(bordered_2x2_table()),
    );
    settle(&mut app);
    let table = children_of(&app, root)[0];

    let green = Color::srgb(0.0, 1.0, 0.0);
    let yellow = Color::srgb(1.0, 1.0, 0.0);
    let mut stored = app
        .world_mut()
        .get_mut::<TableNode>(table)
        .expect("table node");
    let border = stored.border.expect("border stored");
    stored.border = Some(
        border
            .with_top(TableBorderSide::new(6.0, yellow))
            .with_vertical_inside(TableBorderSide::new(4.0, green)),
    );
    settle(&mut app);

    let top = overlay_entity(&app, table, TableOverlayNode::BorderTop);
    assert_px(node(&app, top).height, 6.0);
    assert_eq!(background(&app, top), yellow);
    let vertical = overlay_entity(
        &app,
        table,
        TableOverlayNode::VerticalInside { boundary: 0 },
    );
    // Wider line recentres on the same boundary (x=100).
    assert_px(node(&app, vertical).width, 4.0);
    assert_px(node(&app, vertical).left, 98.0);
    assert_eq!(background(&app, vertical), green);
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "textBaseline is required if you specify the defaultVerticalAlignment")]
fn table_baseline_alignment_without_text_baseline_asserts() {
    let mut app = test_app();
    let _ = spawn_root(
        &mut app,
        Table::new()
            .vertical_alignment(TableCellVerticalAlignment::Baseline)
            .row(TableRow::new().child(Container::new())),
    );
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "textBaseline is required when a TableCell specifies")]
fn cell_baseline_alignment_without_text_baseline_asserts_on_pass() {
    let mut app = test_app();
    let _ = spawn_root(
        &mut app,
        Table::new().row(
            TableRow::new().child(
                TableCell::new()
                    .vertical_alignment(TableCellVerticalAlignment::Baseline)
                    .child(Container::new()),
            ),
        ),
    );
    app.update();
}
