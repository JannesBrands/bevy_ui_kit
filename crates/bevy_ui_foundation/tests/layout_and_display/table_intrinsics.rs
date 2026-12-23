//! Table intrinsic probe tests (WP-28-2/C-L06, F-42).
//!
//! Flutter references: `rendering/table.dart:1086-1103` (separate
//! `maxIntrinsicWidth` ideal and `minIntrinsicWidth` shrink floor per
//! column), `rendering/table.dart:1160-1229` (deficit shed clamped to
//! minima), `rendering/paragraph.dart:804-829` (wrapped min vs single-line
//! max of text), `rendering/proxy_box.dart:491-506` (`AspectRatio`
//! intrinsics delegate to the child when the height is unbounded),
//! `rendering/wrap.dart:505-525` (`Wrap` max sums children, min is the
//! largest child minimum), and `rendering/proxy_box.dart:2794-2935`
//! (`FittedBox` measures its unconstrained child).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::drop_non_drop,
    clippy::assert_is_empty,
    clippy::too_many_lines
)]

use bevy::app::App;
use bevy::asset::Handle;
use bevy::ecs::entity::Entity;
use bevy::text::Font;
use bevy::ui::Val;
use bevy_ui_foundation::layout::{
    Alignment, AspectRatio, FittedBox, FittedBoxFit, Table, TableCell, TableColumnWidth, TableRow,
    Wrap,
};
use bevy_ui_foundation::prelude::*;

use super::common::{
    assert_close, children_of, computed_size, node, px, spawn_root, test_app_with_ui,
};

fn load_font(app: &mut App) -> Handle<Font> {
    app.world_mut()
        .resource_mut::<bevy::asset::Assets<Font>>()
        .add(Font::from_bytes(
            include_bytes!("../../../../assets/fonts/Roboto-Regular.ttf").to_vec(),
        ))
}

fn settle(app: &mut App) {
    for _ in 0..8 {
        app.update();
    }
}

fn table_cell_max_width_px(app: &App, cell: Entity) -> f32 {
    match node(app, cell).max_width {
        Val::Px(value) => value,
        other => {
            assert_eq!(other, Val::Px(0.0), "expected a priced pixel max_width");
            0.0
        }
    }
}

/// Spawns a one-row table in a tight definite-width parent and returns
/// `(table, cells)`. A flexible filler column can be appended by the
/// caller so priced columns are not grown to a tight parent minimum.
fn spawn_table(
    app: &mut App,
    parent_width: f32,
    columns: Vec<TableColumnWidth>,
    cells: Vec<TableCell>,
) -> (Entity, Vec<Entity>) {
    let mut table = Table::new();
    for column in columns {
        table = table.column_width(column);
    }
    let mut row = TableRow::new();
    for cell in cells {
        row = row.child(cell);
    }
    let table = table.row(row);
    let root = spawn_root(
        app,
        Container::new()
            .size_px(parent_width, 400.0)
            .align_items(bevy::ui::AlignItems::FlexStart)
            .child(table),
    );
    settle(app);
    let table = children_of(app, root)[0];
    let cells = children_of(app, table);
    (table, cells)
}

/// Spawns a table with `policy` in column 0 plus a flex filler column
/// (so a tight 600px parent does not grow the priced column) and
/// returns the priced column's pixel width (read from its cell stamp).
fn priced_column_with_flex(
    app: &mut App,
    policy: TableColumnWidth,
    cell: impl FnOnce() -> TableCell,
) -> f32 {
    let (_table, cells) = spawn_table(
        app,
        600.0,
        vec![policy, TableColumnWidth::Flex(1.0)],
        vec![cell(), TableCell::new().child(Container::new().h_px(20.0))],
    );
    table_cell_max_width_px(app, cells[0])
}

fn text_cell(font: &Handle<Font>) -> TableCell {
    TableCell::new().child(
        UiText::new("alphabet alphabet")
            .font(font.clone())
            .size(16.0),
    )
}

#[test]
fn text_min_max_and_wrap_probe_price_distinctly() {
    // Flutter's paragraph intrinsics: "alphabet alphabet" is two
    // words, so the single-line max is wider than the longest word's
    // wrapped min (`paragraph.dart:804-829`, used separately by
    // `table.dart:1086-1103`).
    let mut app = test_app_with_ui();
    let font = load_font(&mut app);
    let min_px =
        priced_column_with_flex(&mut app, TableColumnWidth::MinContent, || text_cell(&font));
    let max_px =
        priced_column_with_flex(&mut app, TableColumnWidth::MaxContent, || text_cell(&font));
    let intrinsic_px =
        priced_column_with_flex(&mut app, TableColumnWidth::Intrinsic { flex: None }, || {
            text_cell(&font)
        });
    assert!(min_px > 0.0, "wrapped min content is positive");
    assert!(
        max_px > min_px + 10.0,
        "min and max probes must be distinct: min={min_px}, max={max_px}"
    );
    assert_close(
        intrinsic_px,
        max_px,
        0.5,
        "the ideal intrinsic width is the single-line max probe",
    );
}

#[test]
fn wrappable_cell_sheds_below_single_line_width_in_deficit_pricing() {
    // Flutter `_computeColumnWidths` step 4 (`table.dart:1160-1229`):
    // a wrappable intrinsic cell shrinks in the deficit shed only down
    // to its wrapped min-content width, not below its single-line
    // ideal. Pick a target between the min and max probes and verify
    // the priced column lands there (strictly below the single-line
    // width).
    let mut probe_app = test_app_with_ui();
    let font = load_font(&mut probe_app);
    let min_px = priced_column_with_flex(&mut probe_app, TableColumnWidth::MinContent, || {
        text_cell(&font)
    });
    let max_px = priced_column_with_flex(&mut probe_app, TableColumnWidth::MaxContent, || {
        text_cell(&font)
    });
    let target = (max_px - min_px).mul_add(0.65, min_px);
    let fixed_px = 100.0;
    let parent_width = fixed_px + target;
    let mut app = test_app_with_ui();
    let local_font = load_font(&mut app);
    let (table, cells) = spawn_table(
        &mut app,
        parent_width,
        vec![
            TableColumnWidth::Fixed(fixed_px),
            TableColumnWidth::Intrinsic { flex: None },
        ],
        vec![
            TableCell::new().child(Container::new().w_px(10.0).h_px(20.0)),
            text_cell(&local_font),
        ],
    );
    let intrinsic_cell = cells[1];
    let priced = table_cell_max_width_px(&app, intrinsic_cell);
    assert!(
        priced < max_px - 1.0,
        "deficit pricing must shrink below the single-line width: \
         priced={priced}, max={max_px}, min={min_px}"
    );
    assert!(
        priced >= min_px - 1.0,
        "the wrapped min-content bound floors the column: priced={priced}, min={min_px}"
    );
    assert_close(priced, target, 1.5, "deficit target width");
    assert_close(
        computed_size(&app, intrinsic_cell).x,
        target,
        1.5,
        "wrappable cell lays out below its single-line width",
    );
    assert_eq!(node(&app, table).grid_template_columns.len(), 2);
    assert!(px(node(&app, cells[0]).max_width) > 0.0);
}

#[test]
fn table_proxy_intrinsics_mirror_aspect_ratio_wrap_and_fitted_box() {
    // Runtime markers inside a cell must be mirrored into the intrinsic
    // proxies: the real cells are priced from their unbounded intrinsic
    // behavior, not from their tightened layout extents.
    //
    // AspectRatio(0.5) around a 40x20 child: Flutter intrinsic width
    // delegates to the child when the height is unbounded
    // (`proxy_box.dart:499-503`) -> 40, independent of the ratio.
    let mut app = test_app_with_ui();
    let priced =
        priced_column_with_flex(&mut app, TableColumnWidth::Intrinsic { flex: None }, || {
            TableCell::new()
                .child(AspectRatio::new(0.5).child(Container::new().size_px(40.0, 20.0)))
        });
    assert_close(priced, 40.0, 1.5, "AspectRatio cell intrinsic width");

    // Wrap: horizontal RenderWrap max intrinsic width sums its children
    // (50 + 70 = 120), min intrinsic width is the largest child
    // minimum (70) (`wrap.dart:505-525`).
    let mut app = test_app_with_ui();
    let (_table, cells) = spawn_table(
        &mut app,
        600.0,
        vec![
            TableColumnWidth::MinContent,
            TableColumnWidth::MaxContent,
            TableColumnWidth::Flex(1.0),
        ],
        vec![
            TableCell::new().child(
                Wrap::new()
                    .child(Container::new().size_px(50.0, 20.0))
                    .child(Container::new().size_px(70.0, 20.0)),
            ),
            TableCell::new().child(
                Wrap::new()
                    .child(Container::new().size_px(50.0, 20.0))
                    .child(Container::new().size_px(70.0, 20.0)),
            ),
            TableCell::new().child(Container::new().h_px(20.0)),
        ],
    );
    assert_close(
        table_cell_max_width_px(&app, cells[0]),
        70.0,
        1.5,
        "Wrap min intrinsic width is the largest child minimum",
    );
    assert_close(
        table_cell_max_width_px(&app, cells[1]),
        120.0,
        1.5,
        "Wrap max intrinsic width sums the children",
    );

    // FittedBox: the intrinsic width is the unconstrained child's width
    // (`proxy_box.dart:2794-2935`), not a stretched outer pixel fill.
    let mut app = test_app_with_ui();
    let priced =
        priced_column_with_flex(&mut app, TableColumnWidth::Intrinsic { flex: None }, || {
            TableCell::new().child(
                FittedBox::new()
                    .fit(FittedBoxFit::Contain)
                    .child(Container::new().size_px(60.0, 30.0)),
            )
        });
    assert_close(priced, 60.0, 1.5, "FittedBox cell intrinsic width");

    // Custom-aligned Align keeps its child in flow for intrinsic width
    // (RenderPositionedBox intrinsics ignore the alignment offset);
    // the real cell's custom align materializes absolute child insets.
    let mut app = test_app_with_ui();
    let priced =
        priced_column_with_flex(&mut app, TableColumnWidth::Intrinsic { flex: None }, || {
            TableCell::new().child(
                Align::new(Alignment::custom(0.2, 0.6)).child(Container::new().size_px(80.0, 20.0)),
            )
        });
    assert_close(priced, 80.0, 1.5, "custom Align cell intrinsic width");
}

#[test]
fn stack_custom_alignment_cell_prices_max_child_intrinsic() {
    use bevy_ui_foundation::layout::Stack;

    // Flutter `RenderStack.computeMaxIntrinsicWidth` measures the widest
    // non-positioned child (`rendering/stack.dart:622-650`) regardless of
    // the stack's continuous alignment; the proxy clone must mirror the
    // custom-alignment state and keep the child contributing (WP-29-1/C-L22).
    let mut app = test_app_with_ui();
    let priced =
        priced_column_with_flex(&mut app, TableColumnWidth::Intrinsic { flex: None }, || {
            TableCell::new().child(
                Stack::new()
                    .alignment(Alignment::custom(0.2, 0.6))
                    .child(Container::new().size_px(80.0, 20.0)),
            )
        });
    assert_close(
        priced,
        80.0,
        1.5,
        "Stack custom alignment cell intrinsic width",
    );
}

#[test]
fn overflow_bar_cell_prices_single_line_row_intrinsic() {
    use bevy_ui_foundation::layout::{MainAxisAlignment, OverflowBar, OverflowBarAlignment};

    // Flutter `RenderOverflowBar.computeMaxIntrinsicWidth`
    // (`overflow_bar.dart:392-415`) sums the child intrinsic widths plus
    // spacing: 60 + 60 + 8 = 128, even when the real cell is narrow enough
    // to overflow; the proxy clone resets the Node to the horizontal row
    // layout (WP-29-1/C-L24).
    let mut app = test_app_with_ui();
    let priced =
        priced_column_with_flex(&mut app, TableColumnWidth::Intrinsic { flex: None }, || {
            TableCell::new().child(
                OverflowBar::new()
                    .alignment(MainAxisAlignment::End)
                    .spacing(8.0)
                    .overflow_alignment(OverflowBarAlignment::Start)
                    .child(Container::new().size_px(60.0, 24.0))
                    .child(Container::new().size_px(60.0, 24.0)),
            )
        });
    assert_close(
        priced,
        128.0,
        1.5,
        "OverflowBar cell intrinsic is the single-line row width",
    );
}

// --- Idle-write regression (issue #57): intrinsic table proxies must
// not be rewritten on frames where nothing changed. ---

use bevy::ecs::query::Changed;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, ResMut, SystemParam};
use bevy::text::{FontSize, LetterSpacing, LineHeight, TextFont, TextLayout};
use bevy::ui::Node;
use bevy::ui::widget::{ImageNode, Text};
use bevy_ui_foundation::layout::{TableCellNode, TableNode};

#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
struct ChangedCounts {
    node: usize,
    text: usize,
    font: usize,
    image: usize,
    layout: usize,
    spacing: usize,
    line_height: usize,
    table_node: usize,
    cell_node: usize,
}

#[derive(Resource, Default)]
struct ChangedLog {
    frames: Vec<ChangedCounts>,
}

#[derive(SystemParam)]
struct ChangedQueries<'w, 's> {
    nodes: Query<'w, 's, (), Changed<Node>>,
    texts: Query<'w, 's, (), Changed<Text>>,
    fonts: Query<'w, 's, (), Changed<TextFont>>,
    images: Query<'w, 's, (), Changed<ImageNode>>,
    layouts: Query<'w, 's, (), Changed<TextLayout>>,
    spacings: Query<'w, 's, (), Changed<LetterSpacing>>,
    line_heights: Query<'w, 's, (), Changed<LineHeight>>,
    table_nodes: Query<'w, 's, (), Changed<TableNode>>,
    cell_nodes: Query<'w, 's, (), Changed<TableCellNode>>,
}

fn count_changed_in_last(queries: ChangedQueries, mut log: ResMut<ChangedLog>) {
    log.frames.push(ChangedCounts {
        node: queries.nodes.iter().count(),
        text: queries.texts.iter().count(),
        font: queries.fonts.iter().count(),
        image: queries.images.iter().count(),
        layout: queries.layouts.iter().count(),
        spacing: queries.spacings.iter().count(),
        line_height: queries.line_heights.iter().count(),
        table_node: queries.table_nodes.iter().count(),
        cell_node: queries.cell_nodes.iter().count(),
    });
}

/// Spawns the issue table (one intrinsic column, ten text rows) in a
/// definite-width root and returns the table entity.
fn spawn_issue_table(app: &mut App, font: &Handle<Font>) -> Entity {
    // A flex filler column keeps the definite parent from growing the
    // priced intrinsic column to the full parent width.
    let mut table = Table::new()
        .column_width(TableColumnWidth::Intrinsic { flex: None })
        .column_width(TableColumnWidth::Flex(1.0));
    for r in 0..10 {
        table = table.row(
            TableRow::new()
                .child(
                    TableCell::new().child(
                        UiText::new(format!("cell {r}"))
                            .font(font.clone())
                            .size(16.0),
                    ),
                )
                .child(TableCell::new().child(Container::new().h_px(20.0))),
        );
    }
    let root = spawn_root(
        app,
        Container::new()
            .size_px(600.0, 400.0)
            .align_items(bevy::ui::AlignItems::FlexStart)
            .child(table),
    );
    settle(app);
    children_of(app, root)[0]
}

fn updates(app: &mut App, count: usize) {
    for _ in 0..count {
        app.update();
    }
}

#[test]
fn intrinsic_table_idle_frames_do_not_rewrite_proxies() {
    // Issue #57: after settling, idle frames must not mark any
    // component changed (the measuring copies included).
    let mut app = test_app_with_ui();
    let font = load_font(&mut app);
    app.init_resource::<ChangedLog>();
    app.add_systems(bevy::app::Last, count_changed_in_last);
    let _table = spawn_issue_table(&mut app, &font);
    settle(&mut app);
    updates(&mut app, 8);
    app.world_mut().resource_mut::<ChangedLog>().frames.clear();
    updates(&mut app, 3);
    let frames = app.world().resource::<ChangedLog>().frames.clone();
    assert_eq!(frames.len(), 3, "one count record per idle frame");
    for frame in &frames {
        assert_eq!(frame.node, 0, "idle Node writes: {frame:?}");
        assert_eq!(frame.text, 0, "idle Text writes: {frame:?}");
        assert_eq!(frame.font, 0, "idle TextFont writes: {frame:?}");
        assert_eq!(frame.image, 0, "idle ImageNode writes: {frame:?}");
        assert_eq!(frame.layout, 0, "idle TextLayout writes: {frame:?}");
        assert_eq!(frame.spacing, 0, "idle LetterSpacing writes: {frame:?}");
        assert_eq!(frame.line_height, 0, "idle LineHeight writes: {frame:?}");
        assert_eq!(frame.table_node, 0, "idle TableNode writes: {frame:?}");
        assert_eq!(frame.cell_node, 0, "idle TableCellNode writes: {frame:?}");
    }
}

#[test]
fn intrinsic_table_proxy_follows_text_and_font_size_changes() {
    let mut app = test_app_with_ui();
    let font = load_font(&mut app);
    let table = spawn_issue_table(&mut app, &font);
    let cell = children_of(&app, table)[0];
    let before = table_cell_max_width_px(&app, cell);
    assert!(before > 0.0, "column priced before the edit");

    app.world_mut()
        .entity_mut(cell)
        .get_mut::<Text>()
        .unwrap()
        .0 = "a considerably longer piece of cell text".to_owned();
    updates(&mut app, 6);
    let after_text = table_cell_max_width_px(&app, cell);
    assert!(
        after_text > before + 30.0,
        "longer text must widen the priced column: before={before}, after={after_text}"
    );

    app.world_mut()
        .entity_mut(cell)
        .get_mut::<TextFont>()
        .unwrap()
        .font_size = FontSize::Px(32.0);
    updates(&mut app, 6);
    let after_font = table_cell_max_width_px(&app, cell);
    assert!(
        after_font > after_text + 20.0,
        "larger font must widen the priced column: after_text={after_text}, after_font={after_font}"
    );
}

#[test]
fn intrinsic_table_proxy_follows_node_style_and_added_child() {
    // Node style: an explicit cell width prices the column at once.
    let mut app = test_app_with_ui();
    let font = load_font(&mut app);
    let table = spawn_issue_table(&mut app, &font);
    let cell = children_of(&app, table)[0];
    app.world_mut()
        .entity_mut(cell)
        .get_mut::<Node>()
        .unwrap()
        .width = Val::Px(180.0);
    updates(&mut app, 6);
    assert_close(
        table_cell_max_width_px(&app, cell),
        180.0,
        1.5,
        "explicit cell width re-prices the intrinsic column",
    );

    // Added child: a second 90px child joins the 40px first child in
    // the row cell, so the intrinsic width becomes 40 + 90.
    let mut app = test_app_with_ui();
    let (_table, cells) = spawn_table(
        &mut app,
        600.0,
        vec![
            TableColumnWidth::Intrinsic { flex: None },
            TableColumnWidth::Flex(1.0),
        ],
        vec![
            TableCell::new().child(Container::new().child(Container::new().size_px(40.0, 20.0))),
            TableCell::new().child(Container::new().h_px(20.0)),
        ],
    );
    let cell = cells[0];
    assert_close(
        table_cell_max_width_px(&app, cell),
        40.0,
        1.5,
        "single-child cell intrinsic width before the edit",
    );
    let extra = {
        let mut commands = app.world_mut().commands();
        let entity = Container::new()
            .size_px(90.0, 20.0)
            .spawn_into(&mut commands, None);
        drop(commands);
        app.world_mut().flush();
        entity
    };
    app.world_mut().entity_mut(cell).add_child(extra);
    updates(&mut app, 6);
    assert_close(
        table_cell_max_width_px(&app, cell),
        130.0,
        1.5,
        "added child widens the intrinsic column",
    );
}

fn image_handle(app: &mut App) -> Handle<bevy::image::Image> {
    let mut image = bevy::image::Image {
        data: Some(vec![255; 40 * 20 * 4]),
        ..Default::default()
    };
    image.texture_descriptor.size.width = 40;
    image.texture_descriptor.size.height = 20;
    app.world_mut()
        .resource_mut::<bevy::asset::Assets<bevy::image::Image>>()
        .add(image)
}

#[test]
fn image_cells_price_the_image_width() {
    // Flutter's `RenderImage` reports the image width for both queries
    // (`rendering/image.dart`, `computeMinIntrinsicWidth`).
    let mut found = Vec::new();
    for policy in [
        TableColumnWidth::MinContent,
        TableColumnWidth::MaxContent,
        TableColumnWidth::Intrinsic { flex: None },
    ] {
        for fill in [false, true] {
            let mut app = test_app_with_ui();
            let handle = image_handle(&mut app);
            let width = priced_column_with_flex(&mut app, policy.clone(), || {
                let image = UiImage::new(handle.clone());
                TableCell::new().child(if fill { image.fill() } else { image })
            });
            found.push((policy.clone(), fill, width));
        }
    }
    assert!(
        found.iter().all(|(_, _, width)| (width - 40.0).abs() < 0.5),
        "{found:?}"
    );
}

#[test]
fn text_spans_count_towards_the_column_width() {
    let price = |spans: &[&str]| {
        let mut app = test_app_with_ui();
        let font = load_font(&mut app);
        let spans: Vec<_> = spans.iter().map(|text| UiTextSpan::new(*text)).collect();
        priced_column_with_flex(&mut app, TableColumnWidth::MaxContent, || {
            TableCell::new().child(UiText::new("Total").font(font.clone()).spans(spans.clone()))
        })
    };
    let plain = price(&[]);
    let with_span = price(&[" including all taxes"]);
    assert!(plain > 10.0, "the text is shaped: {plain}");
    assert!(with_span > plain * 2.0, "{with_span} instead of {plain}");
}

/// Follows the first children of `entity` to a text.
fn first_text(app: &App, mut entity: Entity) -> Entity {
    while app.world().get::<Text>(entity).is_none() {
        entity = children_of(app, entity)[0];
    }
    entity
}

#[test]
fn idle_tables_keep_the_layout_of_copied_sizing_widgets() {
    type Build = fn(UiText) -> TableCell;
    let cells: [(&str, Build); 4] = [
        ("aspect ratio", |text| {
            TableCell::new().child(AspectRatio::new(1.5).child(text))
        }),
        ("intrinsic width", |text| {
            TableCell::new().child(IntrinsicWidth::new().child(text))
        }),
        ("intrinsic height", |text| {
            TableCell::new().child(IntrinsicHeight::new().child(text))
        }),
        ("nested", |text| {
            TableCell::new().child(IntrinsicWidth::new().child(AspectRatio::new(1.5).child(text)))
        }),
    ];
    for (name, cell) in cells {
        let mut app = test_app_with_ui();
        let font = load_font(&mut app);
        app.init_resource::<ChangedLog>();
        app.add_systems(bevy::app::Last, count_changed_in_last);
        let text = UiText::new("alphabet").font(font).size(16.0);
        let (_, cells) = spawn_table(
            &mut app,
            600.0,
            vec![
                TableColumnWidth::Intrinsic { flex: None },
                TableColumnWidth::Flex(1.0),
            ],
            vec![
                cell(text),
                TableCell::new().child(Container::new().h_px(20.0)),
            ],
        );
        updates(&mut app, 8);
        app.world_mut().resource_mut::<ChangedLog>().frames.clear();
        updates(&mut app, 3);
        let writes: Vec<usize> = app
            .world()
            .resource::<ChangedLog>()
            .frames
            .iter()
            .map(|frame| frame.node)
            .collect();
        assert_eq!(writes, [0, 0, 0], "{name}: idle Node writes");

        // The copies still follow their cell.
        let before = table_cell_max_width_px(&app, cells[0]);
        let label = first_text(&app, cells[0]);
        app.world_mut().get_mut::<Text>(label).unwrap().0 = "alphabet alphabet".to_owned();
        updates(&mut app, 3);
        let after = table_cell_max_width_px(&app, cells[0]);
        assert!(after > before + 30.0, "{name}: {after} after {before}");
    }
}

#[test]
fn intrinsic_width_cells_do_not_shrink_below_their_content() {
    // `RenderIntrinsicWidth.computeMinIntrinsicWidth` returns the maximum
    // width, so the column keeps it in a table that is too narrow.
    let mut app = test_app_with_ui();
    let font = load_font(&mut app);
    let text = UiText::new("alphabet").font(font).size(16.0);
    let (_, cells) = spawn_table(
        &mut app,
        90.0,
        vec![TableColumnWidth::Intrinsic { flex: None }],
        vec![TableCell::new().child(IntrinsicWidth::new().child(text))],
    );
    let label = first_text(&app, cells[0]);
    app.world_mut().get_mut::<Text>(label).unwrap().0 = "alphabet alphabet".to_owned();
    app.update();
    for frame in 1..5 {
        app.update();
        let width = table_cell_max_width_px(&app, cells[0]);
        assert!(width > 120.0, "frame {frame}: {width}");
    }
}
