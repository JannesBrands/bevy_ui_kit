//! Stack and table tests, split from `layout_and_display`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::drop_non_drop,
    clippy::assert_is_empty,
    clippy::too_many_lines
)]

use bevy::camera::visibility::Visibility;
use bevy::ecs::hierarchy::ChildOf;
use bevy::picking::Pickable;
use bevy::ui::{
    AlignItems, AlignSelf, Display, JustifyContent, JustifySelf, Node, Overflow, PositionType,
    RepeatedGridTrack, Val,
};
use bevy_ui_foundation::layout::{
    AlignmentDirectional, IndexedStack, StackFit, Table, TableCell, TableCellNode,
    TableCellVerticalAlignment, TableColumnWidth, TableRow, TextDirection,
};
use bevy_ui_foundation::prelude::*;

use super::common::{
    children_of, computed_size, global_centre, node, spawn_root, test_app, test_app_with_ui,
};

#[test]
fn stack_positions_children_absolutely_and_indexed_stack_shows_one() {
    let mut app = test_app();

    let stack = spawn_root(
        &mut app,
        Stack::new()
            .size_px(200.0, 100.0)
            .fit(StackFit::Expand)
            .child(Container::new().size_px(50.0, 50.0))
            .child(
                Positioned::new()
                    .right(Val::Px(8.0))
                    .child(Container::new().size_px(22.0, 22.0)),
            ),
    );
    assert_eq!(node(&app, stack).overflow, Overflow::clip());
    assert_eq!(node(&app, stack).justify_content, JustifyContent::Start);
    assert_eq!(node(&app, stack).align_items, AlignItems::Start);

    let stack_children = children_of(&app, stack);
    assert_eq!(stack_children.len(), 2);
    let fitted = node(&app, stack_children[0]);
    assert_eq!(fitted.position_type, PositionType::Absolute);
    // Auto insets let the stack's alignment place the child; the default
    // alignment is top-start.
    assert_eq!(fitted.left, Val::Auto);
    assert_eq!(fitted.top, Val::Auto);
    assert_eq!(fitted.align_self, AlignSelf::Auto);
    assert_eq!(fitted.width, Val::Percent(100.0));
    assert_eq!(fitted.height, Val::Percent(100.0));

    let positioned = node(&app, stack_children[1]);
    assert_eq!(positioned.position_type, PositionType::Absolute);
    assert_eq!(positioned.right, Val::Px(8.0));
    assert_eq!(positioned.left, Val::Auto);

    let indexed = spawn_root(
        &mut app,
        IndexedStack::new(1)
            .size_px(200.0, 100.0)
            .child(UiText::new("zero"))
            .child(UiText::new("one"))
            .child(UiText::new("two")),
    );
    assert_eq!(node(&app, indexed).overflow, Overflow::clip());
    let indexed_children = children_of(&app, indexed);
    assert_eq!(indexed_children.len(), 3);
    for child in &indexed_children {
        assert_eq!(node(&app, *child).position_type, PositionType::Absolute);
    }
    assert_eq!(
        node(&app, indexed_children[1]).display,
        Display::Flex,
        "selected child must stay in layout"
    );
    // WP-5 (L18): non-selected children stay laid out (Flutter's
    // RenderIndexedStack measures every child) and are hidden through
    // Visibility/opacity/picking instead of Display::None.
    for child in [&indexed_children[0], &indexed_children[2]] {
        assert_eq!(
            node(&app, *child).display,
            Display::Flex,
            "non-selected child must stay in layout"
        );
        assert_eq!(
            app.world().entity(*child).get::<Visibility>(),
            Some(&Visibility::Hidden)
        );
        assert_eq!(
            app.world().entity(*child).get::<Pickable>(),
            Some(&Pickable::IGNORE)
        );
    }

    let none = spawn_root(
        &mut app,
        IndexedStack::hidden()
            .child(UiText::new("a"))
            .child(UiText::new("b")),
    );
    for child in children_of(&app, none) {
        assert_eq!(node(&app, child).display, Display::Flex);
        assert_eq!(
            app.world().entity(child).get::<Visibility>(),
            Some(&Visibility::Hidden)
        );
    }
}

#[test]
fn table_flattens_rows_into_a_flexible_grid() {
    let mut app = test_app();

    let table = spawn_root(
        &mut app,
        Table::new()
            .column_width(TableColumnWidth::Fixed(100.0))
            .row(
                TableRow::new()
                    .child(UiText::new("a1"))
                    .child(UiText::new("a2")),
            )
            .row(
                TableRow::new()
                    .child(UiText::new("b1"))
                    .child(UiText::new("b2")),
            ),
    );

    let table_node = node(&app, table);
    assert_eq!(table_node.display, Display::Grid);
    assert_eq!(table_node.align_items, AlignItems::Start);
    assert_eq!(table_node.grid_template_columns.len(), 2);
    assert_eq!(
        table_node.grid_template_columns[0],
        RepeatedGridTrack::px(1_u16, 100.0)
    );
    assert_eq!(
        table_node.grid_template_columns[1],
        RepeatedGridTrack::flex(1_u16, 1.0)
    );

    let cells = children_of(&app, table);
    assert_eq!(cells.len(), 4);
    for cell in cells {
        assert_eq!(
            app.world().entity(cell).get::<ChildOf>().unwrap().parent(),
            table
        );
    }

    let inferred = spawn_root(
        &mut app,
        Table::new().column_width(TableColumnWidth::Flex(2.0)).row(
            TableRow::new()
                .child(UiText::new("1"))
                .child(UiText::new("2"))
                .child(UiText::new("3")),
        ),
    );
    assert_eq!(node(&app, inferred).grid_template_columns.len(), 3);
}

#[test]
fn stack_alignment_and_text_direction_position_children() {
    let mut app = test_app();

    let stack = spawn_root(
        &mut app,
        Stack::new()
            .size_px(200.0, 100.0)
            .alignment(Alignment::Center)
            .child(Container::new().size_px(40.0, 20.0))
            .child(
                Positioned::new()
                    .right(Val::Px(8.0))
                    .child(Container::new().size_px(10.0, 10.0)),
            ),
    );
    let stack_node = node(&app, stack);
    assert_eq!(stack_node.justify_content, JustifyContent::Center);
    assert_eq!(stack_node.align_items, AlignItems::Center);
    let children = children_of(&app, stack);
    let child = node(&app, children[0]);
    assert_eq!(child.position_type, PositionType::Absolute);
    assert_eq!(child.left, Val::Auto);
    assert_eq!(child.top, Val::Auto);
    assert_eq!(child.align_self, AlignSelf::Auto);
    // A positioned child keeps its explicit insets.
    let positioned = node(&app, children[1]);
    assert_eq!(positioned.right, Val::Px(8.0));
    assert_eq!(positioned.left, Val::Auto);

    // Flutter's default alignment is AlignmentDirectional.topStart, which
    // mirrors to top-right in RTL.
    let rtl = spawn_root(&mut app, Stack::new().text_direction(TextDirection::Rtl));
    let rtl_node = node(&app, rtl);
    assert_eq!(rtl_node.justify_content, JustifyContent::End);
    assert_eq!(rtl_node.align_items, AlignItems::Start);

    // A physical alignment never mirrors.
    let physical = spawn_root(
        &mut app,
        Stack::new()
            .alignment(Alignment::TopLeft)
            .text_direction(TextDirection::Rtl),
    );
    assert_eq!(node(&app, physical).justify_content, JustifyContent::Start);
    assert_eq!(node(&app, physical).align_items, AlignItems::Start);

    // Directional bottom/end resolves to bottom-left under RTL.
    let directional = spawn_root(
        &mut app,
        Stack::new()
            .alignment_directional(AlignmentDirectional::BottomEnd)
            .text_direction(TextDirection::Rtl),
    );
    assert_eq!(
        node(&app, directional).justify_content,
        JustifyContent::Start
    );
    assert_eq!(node(&app, directional).align_items, AlignItems::End);
}

#[test]
fn indexed_stack_alignment_and_text_direction_apply_to_children() {
    let mut app = test_app();

    let indexed = spawn_root(
        &mut app,
        IndexedStack::new(0)
            .alignment(Alignment::BottomRight)
            .child(UiText::new("a"))
            .child(UiText::new("b")),
    );
    let indexed_node = node(&app, indexed);
    assert_eq!(indexed_node.justify_content, JustifyContent::End);
    assert_eq!(indexed_node.align_items, AlignItems::End);
    let children = children_of(&app, indexed);
    assert_eq!(node(&app, children[0]).left, Val::Auto);
    assert_eq!(node(&app, children[0]).top, Val::Auto);
    // Non-selected child stays laid out but hidden (WP-5, L18).
    assert_eq!(node(&app, children[1]).display, Display::Flex);
    assert_eq!(
        app.world().entity(children[1]).get::<Visibility>(),
        Some(&Visibility::Hidden)
    );

    let rtl = spawn_root(
        &mut app,
        IndexedStack::new(0).text_direction(TextDirection::Rtl),
    );
    assert_eq!(node(&app, rtl).justify_content, JustifyContent::End);
    assert_eq!(node(&app, rtl).align_items, AlignItems::Start);
}

#[test]
fn positioned_start_and_end_resolve_against_text_direction() {
    let mut app = test_app();

    let ltr = spawn_root(
        &mut app,
        Positioned::new().start(Val::Px(4.0)).end(Val::Px(6.0)),
    );
    let ltr_node = node(&app, ltr);
    assert_eq!(ltr_node.left, Val::Px(4.0));
    assert_eq!(ltr_node.right, Val::Px(6.0));

    let rtl = spawn_root(
        &mut app,
        Positioned::new()
            .start(Val::Px(4.0))
            .end(Val::Px(6.0))
            .text_direction(TextDirection::Rtl),
    );
    let rtl_node = node(&app, rtl);
    assert_eq!(rtl_node.right, Val::Px(4.0));
    assert_eq!(rtl_node.left, Val::Px(6.0));
}

#[test]
fn table_vertical_alignment_and_text_direction_follow_flutter() {
    let mut app = test_app();

    let default = spawn_root(&mut app, Table::new());
    assert_eq!(node(&app, default).align_items, AlignItems::Start);

    let middle = spawn_root(
        &mut app,
        Table::new().vertical_alignment(TableCellVerticalAlignment::Middle),
    );
    assert_eq!(node(&app, middle).align_items, AlignItems::Center);

    let fill = spawn_root(
        &mut app,
        Table::new().vertical_alignment(TableCellVerticalAlignment::Fill),
    );
    assert_eq!(node(&app, fill).align_items, AlignItems::Stretch);

    // RTL mirrors both the tracks and the cells so logical column 0 stays at
    // the right edge with its own width.
    let rtl = spawn_root(
        &mut app,
        Table::new()
            .column_width(TableColumnWidth::Fixed(100.0))
            .text_direction(TextDirection::Rtl)
            .row(
                TableRow::new()
                    .child(Container::new().w_px(10.0))
                    .child(Container::new().w_px(20.0)),
            ),
    );
    let rtl_node = node(&app, rtl);
    assert_eq!(
        rtl_node.grid_template_columns[0],
        RepeatedGridTrack::flex(1_u16, 1.0)
    );
    assert_eq!(
        rtl_node.grid_template_columns[1],
        RepeatedGridTrack::px(1_u16, 100.0)
    );
    let cells = children_of(&app, rtl);
    assert_eq!(node(&app, cells[0]).width, Val::Px(20.0));
    assert_eq!(node(&app, cells[1]).width, Val::Px(10.0));
}

#[test]
fn table_default_column_width_and_content_tracks_apply() {
    let mut app = test_app();

    // Without explicit widths every column takes the default width.
    let defaulted = spawn_root(
        &mut app,
        Table::new()
            .default_column_width(TableColumnWidth::Fixed(50.0))
            .row(
                TableRow::new()
                    .child(UiText::new("a"))
                    .child(UiText::new("b")),
            ),
    );
    assert_eq!(
        node(&app, defaulted).grid_template_columns,
        vec![
            RepeatedGridTrack::px(1_u16, 50.0),
            RepeatedGridTrack::px(1_u16, 50.0)
        ]
    );

    // An explicit width overrides only its own column.
    let mixed = spawn_root(
        &mut app,
        Table::new()
            .column_width(TableColumnWidth::Flex(2.0))
            .default_column_width(TableColumnWidth::Fixed(50.0))
            .row(
                TableRow::new()
                    .child(UiText::new("a"))
                    .child(UiText::new("b"))
                    .child(UiText::new("c")),
            ),
    );
    assert_eq!(
        node(&app, mixed).grid_template_columns,
        vec![
            RepeatedGridTrack::flex(1_u16, 2.0),
            RepeatedGridTrack::px(1_u16, 50.0),
            RepeatedGridTrack::px(1_u16, 50.0)
        ]
    );

    // Content-sized tracks map onto the Bevy track kinds.
    let content = spawn_root(
        &mut app,
        Table::new()
            .column_width(TableColumnWidth::MinContent)
            .column_width(TableColumnWidth::MaxContent)
            .column_width(TableColumnWidth::Auto)
            .row(
                TableRow::new()
                    .child(UiText::new("a"))
                    .child(UiText::new("b"))
                    .child(UiText::new("c")),
            ),
    );
    assert_eq!(
        node(&app, content).grid_template_columns,
        vec![
            RepeatedGridTrack::min_content(1_u16),
            RepeatedGridTrack::max_content(1_u16),
            RepeatedGridTrack::auto(1_u16)
        ]
    );
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "Table rows must all have the same number of cells")]
fn table_uneven_rows_assert_in_debug() {
    let mut app = test_app();
    let _ = spawn_root(
        &mut app,
        Table::new()
            .row(
                TableRow::new()
                    .child(UiText::new("a1"))
                    .child(UiText::new("a2")),
            )
            .row(TableRow::new().child(UiText::new("b1"))),
    );
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "Table rows must be non-empty")]
fn table_empty_row_asserts_in_debug() {
    let mut app = test_app();
    let _ = spawn_root(
        &mut app,
        Table::new()
            .row(TableRow::new())
            .row(TableRow::new().child(UiText::new("b1"))),
    );
}

#[test]
fn table_cell_alignment_lands_on_the_child_root() {
    let mut app = test_app();
    let table = spawn_root(
        &mut app,
        Table::new().row(
            TableRow::new()
                .child(
                    TableCell::new()
                        .vertical_alignment(TableCellVerticalAlignment::Middle)
                        .horizontal_alignment(Alignment::BottomRight)
                        .child(Container::new().w_px(10.0)),
                )
                .child(Container::new().w_px(20.0)),
        ),
    );
    let cells = children_of(&app, table);
    assert_eq!(cells.len(), 2, "TableCell is transparent: no wrapper node");

    let aligned = node(&app, cells[0]);
    assert_eq!(aligned.align_self, AlignSelf::Center);
    // Only the horizontal component of BottomRight is read.
    assert_eq!(aligned.justify_self, JustifySelf::End);

    let plain = node(&app, cells[1]);
    assert_eq!(plain.align_self, AlignSelf::Auto);
    assert_eq!(plain.justify_self, JustifySelf::Auto);
}

#[test]
fn table_fraction_spawns_as_percent_track() {
    // WP-21-3/C-07 first-frame approximation: `Fraction(0.5)` spawns the
    // same share as a 50% track (the runtime pass prices pixels).
    let mut app = test_app();
    let table = spawn_root(
        &mut app,
        Table::new()
            .column_width(TableColumnWidth::Fraction(0.5))
            .row(
                TableRow::new()
                    .child(UiText::new("a"))
                    .child(UiText::new("b")),
            ),
    );
    assert_eq!(
        node(&app, table).grid_template_columns[0],
        RepeatedGridTrack::percent(1_u16, 50.0)
    );
}

#[test]
fn table_bare_cell_stretches_and_defers_vertical_to_the_table_default() {
    // WP-21-3/C-08: a `TableCell` without explicit alignments stamps no
    // vertical alignment (the container's `align_items` governs) and
    // stretches horizontally across its track.
    let mut app = test_app();
    let table = spawn_root(
        &mut app,
        Table::new()
            .vertical_alignment(TableCellVerticalAlignment::Middle)
            .row(
                TableRow::new()
                    .child(TableCell::new().child(Container::new().w_px(10.0)))
                    .child(TableCell::new()),
            ),
    );
    assert_eq!(node(&app, table).align_items, AlignItems::Center);
    let cells = children_of(&app, table);
    assert_eq!(cells.len(), 2);
    let wrapped = node(&app, cells[0]);
    assert_eq!(
        wrapped.align_self,
        AlignSelf::Auto,
        "no vertical stamp: the table default applies"
    );
    assert_eq!(wrapped.justify_self, JustifySelf::Stretch);
    assert!(
        app.world().entity(cells[0]).contains::<TableCellNode>(),
        "TableCell children are marked for the runtime tight pass"
    );
    // Childless cell: plain node with the same contract.
    let bare = node(&app, cells[1]);
    assert_eq!(bare.align_self, AlignSelf::Auto);
    assert_eq!(bare.justify_self, JustifySelf::Stretch);
    assert!(app.world().entity(cells[1]).contains::<TableCellNode>());
}

#[test]
fn table_runtime_keeps_native_tracks_and_stamps_cells() {
    // WP-22-6/F-06 end-to-end (Flutter numbers): in a definite 600px
    // parent, `Fraction(0.5)` + default flex keep their native
    // percentage/flex tracks (Taffy resolves 300px for each), and the
    // `TableCell` child keeps its authored 10px `width` while the
    // priced 300px column lands as a tight `min_width`/`max_width`
    // stamp pair — the lay-out size is still the full column width.
    // A plain sibling keeps its own width and stays unstamped.
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new().size_px(600.0, 200.0).child(
            Table::new()
                .column_width(TableColumnWidth::Fraction(0.5))
                .row(
                    TableRow::new()
                        .child(TableCell::new().child(Container::new().w_px(10.0).h_px(20.0)))
                        .child(Container::new().w_px(80.0).h_px(20.0)),
                ),
        ),
    );
    for _ in 0..4 {
        app.update();
    }
    let table = children_of(&app, root)[0];
    assert_eq!(
        node(&app, table).grid_template_columns,
        vec![
            RepeatedGridTrack::percent(1_u16, 50.0),
            RepeatedGridTrack::flex(1_u16, 1.0)
        ],
        "Fraction(0.5) stays a 50% track and the flex column stays flex; \
         Taffy resolves both to 300px in the 600px parent"
    );
    let cells = children_of(&app, table);
    let stamped = node(&app, cells[0]);
    assert_eq!(
        stamped.width,
        Val::Px(10.0),
        "the authored cell width is never rewritten by the runtime pass"
    );
    assert_eq!(stamped.min_width, Val::Px(300.0), "tight min stamp");
    assert_eq!(stamped.max_width, Val::Px(300.0), "tight max stamp");
    assert!(
        (computed_size(&app, cells[0]).x - 300.0).abs() <= 0.5,
        "the stamped cell still lays out at its full 300px column width, got {:?}",
        computed_size(&app, cells[0])
    );
    let plain = node(&app, cells[1]);
    assert_eq!(
        plain.width,
        Val::Px(80.0),
        "plain children keep their width"
    );
    assert_eq!(plain.min_width, Val::Auto, "plain children are not stamped");
    assert_eq!(plain.max_width, Val::Auto, "plain children are not stamped");
}

#[test]
fn table_runtime_default_flex_fills_and_max_combinator_prices() {
    let mut app = test_app_with_ui();
    // Default table: two flex columns fill the definite 600px parent.
    let defaulted = spawn_root(
        &mut app,
        Container::new().size_px(600.0, 200.0).child(
            Table::new().row(
                TableRow::new()
                    .child(Container::new().h_px(20.0))
                    .child(Container::new().h_px(20.0)),
            ),
        ),
    );
    for _ in 0..4 {
        app.update();
    }
    let table = children_of(&app, defaulted)[0];
    // WP-22-6/F-06: default flex columns keep their native flex
    // tracks (Taffy splits the definite 600px parent 300/300).
    assert_eq!(
        node(&app, table).grid_template_columns,
        vec![
            RepeatedGridTrack::flex(1_u16, 1.0),
            RepeatedGridTrack::flex(1_u16, 1.0)
        ]
    );

    // Max(Fixed(100), Fraction(0.25)) of 600 = max(100, 150) = 150.
    let maximised = spawn_root(
        &mut app,
        Container::new().size_px(600.0, 200.0).child(
            Table::new()
                .column_width(TableColumnWidth::Max(
                    Box::new(TableColumnWidth::Fixed(100.0)),
                    Box::new(TableColumnWidth::Fraction(0.25)),
                ))
                .row(
                    TableRow::new()
                        .child(Container::new().h_px(20.0))
                        .child(Container::new().h_px(20.0)),
                ),
        ),
    );
    for _ in 0..4 {
        app.update();
    }
    let table = children_of(&app, maximised)[0];
    // The `Max` combinator has no single native track, so it stays
    // priced (WP-21-3): max(100, 25% of 600) = 150px as a pixel
    // track. The plain flex sibling keeps its native flex track
    // (WP-22-6/F-06), which Taffy sizes to the remaining 450px.
    assert_eq!(
        node(&app, table).grid_template_columns,
        vec![
            RepeatedGridTrack::px(1_u16, 150.0),
            RepeatedGridTrack::flex(1_u16, 1.0)
        ]
    );
}

#[test]
fn table_intrinsic_column_reprices_when_cell_content_changes() {
    // WP-22-6/F-06 freeze regression: an intrinsic column prices
    // from the untightened proxy clone, so changing the cell's
    // authored width *after* the column (and the cell stamp) has
    // settled re-prices the column in both directions. WP-21-3 read
    // the tightened cell back (`min == max == measured`) and froze
    // the first width forever.
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new().size_px(600.0, 200.0).child(
            Table::new()
                .column_width(TableColumnWidth::Intrinsic { flex: None })
                .row(
                    TableRow::new()
                        .child(TableCell::new().child(Container::new().w_px(40.0).h_px(20.0)))
                        .child(Container::new().w_px(80.0).h_px(20.0)),
                ),
        ),
    );
    for _ in 0..6 {
        app.update();
    }
    let table = children_of(&app, root)[0];
    let cell = children_of(&app, table)[0];
    assert_eq!(
        node(&app, table).grid_template_columns[0],
        RepeatedGridTrack::px(1_u16, 40.0),
        "the intrinsic column prices to the cell content width"
    );
    assert_eq!(
        node(&app, table).grid_template_columns[1],
        RepeatedGridTrack::flex(1_u16, 1.0),
        "the default flex sibling keeps its native track"
    );
    assert_eq!(node(&app, cell).min_width, Val::Px(40.0));
    assert_eq!(node(&app, cell).max_width, Val::Px(40.0));

    // Grow the content under the settled 40px stamp: the column
    // must follow to 140px instead of staying frozen at 40px.
    app.world_mut()
        .get_mut::<Node>(cell)
        .expect("cell node")
        .width = Val::Px(140.0);
    for _ in 0..6 {
        app.update();
    }
    assert_eq!(
        node(&app, table).grid_template_columns[0],
        RepeatedGridTrack::px(1_u16, 140.0),
        "content growth re-prices the intrinsic column"
    );
    assert_eq!(node(&app, cell).width, Val::Px(140.0), "authored width");
    assert_eq!(
        node(&app, cell).min_width,
        Val::Px(140.0),
        "min stamp follows"
    );
    assert_eq!(
        node(&app, cell).max_width,
        Val::Px(140.0),
        "max stamp follows"
    );

    // Shrinking re-prices the same way (no one-way freeze).
    app.world_mut()
        .get_mut::<Node>(cell)
        .expect("cell node")
        .width = Val::Px(70.0);
    for _ in 0..6 {
        app.update();
    }
    assert_eq!(
        node(&app, table).grid_template_columns[0],
        RepeatedGridTrack::px(1_u16, 70.0),
        "content shrink re-prices the intrinsic column"
    );
}

#[test]
fn table_intrinsic_column_reprices_when_text_changes() {
    // WP-22-6/F-06 with real text content: the proxy clone shapes
    // the text `NoWrap`/unbounded, so replacing the string with a
    // longer one grows the intrinsic column even though the real
    // cell sits under a tight stamp pair at the old width.
    // (Explicit font asset, like the escape-hatch text tests:
    // headless shaping needs a loaded font.)
    let mut app = test_app_with_ui();
    let font = app
        .world_mut()
        .resource_mut::<bevy::asset::Assets<bevy::text::Font>>()
        .add(bevy::text::Font::from_bytes(
            include_bytes!("../../../../assets/fonts/Roboto-Regular.ttf").to_vec(),
        ));
    let root = spawn_root(
        &mut app,
        Container::new().size_px(600.0, 200.0).child(
            Table::new()
                .column_width(TableColumnWidth::Intrinsic { flex: None })
                .row(
                    TableRow::new()
                        .child(TableCell::new().child(UiText::new("short").font(font).size(16.0)))
                        .child(Container::new().w_px(80.0).h_px(20.0)),
                ),
        ),
    );
    for _ in 0..6 {
        app.update();
    }
    let table = children_of(&app, root)[0];
    let cell = children_of(&app, table)[0];
    // The priced width is readable from the cell's max stamp.
    let short_px = match node(&app, cell).max_width {
        Val::Px(px) => px,
        other => {
            assert_eq!(
                other,
                Val::Px(0.0),
                "intrinsic column must stamp a pixel cap"
            );
            0.0
        }
    };
    assert!(short_px > 0.0, "short text has a positive intrinsic width");
    assert_eq!(
        node(&app, table).grid_template_columns[0],
        RepeatedGridTrack::px(1_u16, short_px),
        "the intrinsic column prices to a pixel track at the stamped width"
    );

    app.world_mut()
        .get_mut::<bevy::ui::widget::Text>(cell)
        .expect("text cell")
        .0 = "a considerably longer sentence than before".to_owned();
    for _ in 0..6 {
        app.update();
    }
    let long_px = match node(&app, cell).max_width {
        Val::Px(px) => px,
        other => {
            assert_eq!(
                other,
                Val::Px(0.0),
                "intrinsic column must keep a pixel cap"
            );
            0.0
        }
    };
    assert!(
        long_px > short_px + 50.0,
        "longer text re-prices the column wider: short={short_px}, long={long_px}"
    );
    assert_eq!(
        node(&app, table).grid_template_columns[0],
        RepeatedGridTrack::px(1_u16, long_px),
        "the pixel track follows the re-priced width"
    );
}

#[test]
fn table_cell_horizontal_alignment_survives_the_runtime_pass() {
    // WP-22-6/F-06 (WP-21-3/C-08 must not regress): a `TableCell`
    // with an explicit end alignment keeps its authored 10px width
    // and its `justify_self` across runtime passes — only the
    // `max_width` cap is stamped — so the cell stays a narrow box
    // positioned at the end of its 300px (`Fraction(0.5)` of 600)
    // track instead of being stretched to fill it.
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new().size_px(600.0, 200.0).child(
            Table::new()
                .column_width(TableColumnWidth::Fraction(0.5))
                .row(
                    TableRow::new()
                        .child(
                            TableCell::new()
                                .horizontal_alignment(Alignment::BottomRight)
                                .child(Container::new().w_px(10.0).h_px(20.0)),
                        )
                        .child(Container::new().w_px(80.0).h_px(20.0)),
                ),
        ),
    );
    for _ in 0..5 {
        app.update();
    }
    let table = children_of(&app, root)[0];
    let cell = children_of(&app, table)[0];
    let stamped = node(&app, cell);
    assert_eq!(
        stamped.justify_self,
        JustifySelf::End,
        "alignment stamp kept"
    );
    assert_eq!(
        stamped.width,
        Val::Px(10.0),
        "authored width survives (no tight Px rewrite)"
    );
    assert_eq!(
        stamped.min_width,
        Val::Auto,
        "aligned cells get no tight min stamp"
    );
    assert_eq!(
        stamped.max_width,
        Val::Px(300.0),
        "aligned cells are capped at the priced column width"
    );
    assert!(
        (computed_size(&app, cell).x - 10.0).abs() <= 0.5,
        "the aligned cell lays out at its authored 10px, got {:?}",
        computed_size(&app, cell)
    );
    // Positioned at the track's end edge: the cell centre sits just
    // left of the table centre (300px), not at the start (5px).
    let cell_centre = global_centre(&app, cell).x;
    let table_centre = global_centre(&app, table).x;
    assert!(
        cell_centre > table_centre - 20.0,
        "end-aligned cell sits at the track's end edge: cell={cell_centre}, table={table_centre}"
    );
}
