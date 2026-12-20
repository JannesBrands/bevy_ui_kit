//! Directional/Positioned spawn sharpening tests (WP-3: L13, L17, L19, F09).
//!
//! Flutter references are the `rendering/wrap.dart`, `rendering/flex.dart`,
//! `rendering/stack.dart`, and `widgets/basic.dart` sources noted per test.
//! The wrap matrix and baseline/positioned precedence are spawn-time
//! mappings, so most assertions read the spawned `Node` directly; one
//! layout test checks the resolved directions geometrically.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::drop_non_drop,
    clippy::assert_is_empty,
    clippy::too_many_lines,
    clippy::panic
)]

use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::resource::Resource;
use bevy::math::Rect;
use bevy::ui::{AlignItems, FlexDirection, FlexWrap, InlineDirection, JustifyContent, Val};
use bevy_ui_foundation::current_spawn_direction;
use bevy_ui_foundation::layout::{
    Axis, CrossAxisAlignment, LayoutBuilder, LayoutBuilderNode, OverflowBarNode, TextBaseline,
};
use bevy_ui_foundation::prelude::*;

use super::common::{
    assert_close, children_of, component_of, global_centre, node, spawn_root, test_app,
    test_app_with_ui,
};

#[derive(Resource, Default)]
struct DirectionalProbeResource;

#[test]
fn wrap_direction_matrix_resolves_at_spawn() {
    let mut app = test_app();

    // Flutter `_areAxesFlipped` (`rendering/wrap.dart:594`): the main axis
    // flips for RTL (horizontal) / up (vertical), the cross axis for up
    // (horizontal) / RTL (vertical). A flipped main axis reverses the flex
    // direction; a flipped cross axis selects `WrapReverse`, which Taffy
    // applies to run order, run distribution, and within-run cross
    // alignment — the alignments themselves are not mirrored.
    let cases: [(
        Axis,
        TextDirection,
        VerticalDirection,
        FlexDirection,
        FlexWrap,
    ); 8] = [
        (
            Axis::Horizontal,
            TextDirection::Ltr,
            VerticalDirection::Down,
            FlexDirection::Row,
            FlexWrap::Wrap,
        ),
        (
            Axis::Horizontal,
            TextDirection::Ltr,
            VerticalDirection::Up,
            FlexDirection::Row,
            FlexWrap::WrapReverse,
        ),
        (
            Axis::Horizontal,
            TextDirection::Rtl,
            VerticalDirection::Down,
            FlexDirection::RowReverse,
            FlexWrap::Wrap,
        ),
        (
            Axis::Horizontal,
            TextDirection::Rtl,
            VerticalDirection::Up,
            FlexDirection::RowReverse,
            FlexWrap::WrapReverse,
        ),
        (
            Axis::Vertical,
            TextDirection::Ltr,
            VerticalDirection::Down,
            FlexDirection::Column,
            FlexWrap::Wrap,
        ),
        (
            Axis::Vertical,
            TextDirection::Ltr,
            VerticalDirection::Up,
            FlexDirection::ColumnReverse,
            FlexWrap::Wrap,
        ),
        (
            Axis::Vertical,
            TextDirection::Rtl,
            VerticalDirection::Down,
            FlexDirection::Column,
            FlexWrap::WrapReverse,
        ),
        (
            Axis::Vertical,
            TextDirection::Rtl,
            VerticalDirection::Up,
            FlexDirection::ColumnReverse,
            FlexWrap::WrapReverse,
        ),
    ];
    for (axis, text, vertical, want_direction, want_wrap) in cases {
        let wrap = spawn_root(
            &mut app,
            Wrap::new()
                .direction(axis)
                .text_direction(text)
                .vertical_direction(vertical),
        );
        let wrap_node = node(&app, wrap);
        assert_eq!(
            wrap_node.flex_direction, want_direction,
            "{axis:?} {text:?} {vertical:?} flex direction"
        );
        assert_eq!(
            wrap_node.flex_wrap, want_wrap,
            "{axis:?} {text:?} {vertical:?} flex wrap"
        );
        assert_eq!(wrap_node.align_items, AlignItems::FlexStart);
        assert_eq!(wrap_node.justify_content, JustifyContent::FlexStart);
    }

    // Builder order does not matter: the directions resolve at spawn from
    // the stored fields, not from setter call order.
    let reordered = spawn_root(
        &mut app,
        Wrap::new()
            .text_direction(TextDirection::Rtl)
            .vertical_direction(VerticalDirection::Up)
            .direction(Axis::Horizontal),
    );
    let reordered_node = node(&app, reordered);
    assert_eq!(reordered_node.flex_direction, FlexDirection::RowReverse);
    assert_eq!(reordered_node.flex_wrap, FlexWrap::WrapReverse);
}

#[test]
fn wrap_directions_place_children_like_flutter() {
    let mut app = test_app_with_ui();

    // Horizontal RTL: the first child packs at the right (RowReverse
    // flex-start), like Flutter's flipped main axis.
    let rtl = spawn_root(
        &mut app,
        SizedBox::from_size(100.0, 100.0).child(
            Wrap::new()
                .size_px(100.0, 100.0)
                .text_direction(TextDirection::Rtl)
                .child(Container::new().size_px(60.0, 10.0))
                .child(Container::new().size_px(60.0, 30.0)),
        ),
    );
    let rtl_wrap = children_of(&app, rtl)[0];
    let rtl_children = children_of(&app, rtl_wrap);

    // Horizontal up: runs stack from the bottom (WrapReverse).
    let up = spawn_root(
        &mut app,
        SizedBox::from_size(100.0, 100.0).child(
            Wrap::new()
                .size_px(100.0, 100.0)
                .vertical_direction(VerticalDirection::Up)
                .child(Container::new().size_px(60.0, 10.0))
                .child(Container::new().size_px(60.0, 30.0)),
        ),
    );
    let up_wrap = children_of(&app, up)[0];
    let up_children = children_of(&app, up_wrap);

    // Vertical RTL: runs stack from the right (WrapReverse cross axis).
    let vertical_rtl = spawn_root(
        &mut app,
        SizedBox::from_size(100.0, 100.0).child(
            Wrap::new()
                .size_px(100.0, 100.0)
                .direction(Axis::Vertical)
                .text_direction(TextDirection::Rtl)
                .child(Container::new().size_px(10.0, 60.0))
                .child(Container::new().size_px(30.0, 60.0)),
        ),
    );
    let vertical_rtl_wrap = children_of(&app, vertical_rtl)[0];
    let vertical_rtl_children = children_of(&app, vertical_rtl_wrap);

    // Vertical up: the first child packs at the bottom (ColumnReverse).
    let vertical_up = spawn_root(
        &mut app,
        SizedBox::from_size(100.0, 100.0).child(
            Wrap::new()
                .size_px(100.0, 100.0)
                .direction(Axis::Vertical)
                .vertical_direction(VerticalDirection::Up)
                .child(Container::new().size_px(10.0, 60.0))
                .child(Container::new().size_px(30.0, 60.0)),
        ),
    );
    let vertical_up_wrap = children_of(&app, vertical_up)[0];
    let vertical_up_children = children_of(&app, vertical_up_wrap);

    app.update();
    app.update();

    assert_close(
        global_centre(&app, rtl_children[0]).x,
        70.0,
        1.0,
        "RTL first child centre x",
    );
    assert_close(
        global_centre(&app, up_children[0]).y,
        95.0,
        1.0,
        "up first run centre y",
    );
    assert_close(
        global_centre(&app, vertical_rtl_children[0]).x,
        95.0,
        1.0,
        "vertical RTL first run centre x",
    );
    assert_close(
        global_centre(&app, vertical_up_children[0]).y,
        70.0,
        1.0,
        "vertical up first child centre y",
    );
}

#[test]
fn baseline_alignment_requires_text_baseline_and_is_horizontal_only() {
    let mut app = test_app();

    // Flutter asserts `textBaseline != null` for baseline alignment
    // (`rendering/flex.dart` › `textBaseline` setter); the engine mapping
    // stays `AlignItems::Baseline` for both baseline kinds (Bevy exposes
    // the alphabetic baseline only).
    let row = spawn_root(
        &mut app,
        Row::new()
            .text_baseline(TextBaseline::Alphabetic)
            .cross_axis_alignment(CrossAxisAlignment::Baseline),
    );
    assert_eq!(node(&app, row).align_items, AlignItems::Baseline);

    let flex_row = spawn_root(
        &mut app,
        Flex::row()
            .cross_axis_alignment(CrossAxisAlignment::Baseline)
            .text_baseline(TextBaseline::Alphabetic),
    );
    assert_eq!(node(&app, flex_row).align_items, AlignItems::Baseline);

    // A vertical flex has no baseline alignment (`_isBaselineAligned` is
    // horizontal-only, `rendering/flex.dart:816`): baseline maps to start.
    let column = spawn_root(
        &mut app,
        Column::new().cross_axis_alignment(CrossAxisAlignment::Baseline),
    );
    assert_eq!(node(&app, column).align_items, AlignItems::FlexStart);

    let flex_column = spawn_root(
        &mut app,
        Flex::column().cross_axis_alignment(CrossAxisAlignment::Baseline),
    );
    assert_eq!(node(&app, flex_column).align_items, AlignItems::FlexStart);
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "CrossAxisAlignment::Baseline requires text_baseline")]
fn row_baseline_without_text_baseline_asserts_in_debug() {
    let mut app = test_app();
    let _ = spawn_root(
        &mut app,
        Row::new().cross_axis_alignment(CrossAxisAlignment::Baseline),
    );
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "CrossAxisAlignment::Baseline requires text_baseline")]
fn flex_row_baseline_without_text_baseline_asserts_in_debug() {
    let mut app = test_app();
    let _ = spawn_root(
        &mut app,
        Flex::row().cross_axis_alignment(CrossAxisAlignment::Baseline),
    );
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "TextBaseline::Ideographic is unsupported")]
fn ideographic_baseline_asserts_in_debug() {
    // WP-4/C21: Bevy 0.20 aligns on the alphabetic baseline only
    // (`painting/text_painter.dart` keeps alphabetic/ideographic
    // separate), so the ideographic selection asserts at spawn in
    // debug instead of silently mapping to alphabetic.
    let mut app = test_app();
    let _ = spawn_root(
        &mut app,
        Row::new()
            .cross_axis_alignment(CrossAxisAlignment::Baseline)
            .text_baseline(TextBaseline::Ideographic),
    );
}

#[test]
fn positioned_single_edge_keeps_explicit_size_and_from_rect_maps_pixels() {
    let mut app = test_app();

    // Only one horizontal edge set: the explicit width is respected
    // (`rendering/stack.dart:254` › `positionedChildConstraints` falls
    // back to `width` unless both edges are given).
    let left_only = spawn_root(
        &mut app,
        Positioned::new().left(Val::Px(4.0)).width(Val::Px(50.0)),
    );
    let left_node = node(&app, left_only);
    assert_eq!(left_node.left, Val::Px(4.0));
    assert_eq!(left_node.width, Val::Px(50.0));

    // The `Styled` size path feeds the same spawn rule.
    let styled = spawn_root(
        &mut app,
        Positioned::new().right(Val::Px(6.0)).w_px(40.0).h_px(30.0),
    );
    let styled_node = node(&app, styled);
    assert_eq!(styled_node.right, Val::Px(6.0));
    assert_eq!(styled_node.width, Val::Px(40.0));
    assert_eq!(styled_node.height, Val::Px(30.0));

    // `Positioned.fromRect` (`widgets/basic.dart:4968`): left/top insets
    // plus the rect size as explicit pixel width/height.
    let from_rect = spawn_root(
        &mut app,
        Positioned::from_rect(Rect::new(10.0, 20.0, 60.0, 80.0)),
    );
    let rect_node = node(&app, from_rect);
    assert_eq!(rect_node.left, Val::Px(10.0));
    assert_eq!(rect_node.top, Val::Px(20.0));
    assert_eq!(rect_node.right, Val::Auto);
    assert_eq!(rect_node.bottom, Val::Auto);
    assert_eq!(rect_node.width, Val::Px(50.0));
    assert_eq!(rect_node.height, Val::Px(60.0));
}

#[cfg(not(debug_assertions))]
#[test]
fn positioned_both_edges_discard_explicit_size_in_release() {
    // Release counterpart of the 2-of-3 debug assert below: with all three
    // values set, both edges win and the explicit size is discarded at
    // spawn, for the field setter, the `Styled` setter, and the resolved
    // start/end pair alike (`rendering/stack.dart:254`).
    let mut app = test_app();

    let both_horizontal = spawn_root(
        &mut app,
        Positioned::new()
            .left(Val::Px(4.0))
            .right(Val::Px(6.0))
            .width(Val::Px(50.0)),
    );
    let horizontal_node = node(&app, both_horizontal);
    assert_eq!(horizontal_node.left, Val::Px(4.0));
    assert_eq!(horizontal_node.right, Val::Px(6.0));
    assert_eq!(horizontal_node.width, Val::Auto);

    let both_vertical = spawn_root(
        &mut app,
        Positioned::new()
            .top(Val::Px(4.0))
            .bottom(Val::Px(6.0))
            .h_px(50.0),
    );
    let vertical_node = node(&app, both_vertical);
    assert_eq!(vertical_node.top, Val::Px(4.0));
    assert_eq!(vertical_node.bottom, Val::Px(6.0));
    assert_eq!(vertical_node.height, Val::Auto);

    // Start/end resolve to both physical edges first (RTL: start is the
    // right edge), so the same precedence discards the width.
    let directional = spawn_root(
        &mut app,
        Positioned::new()
            .start(Val::Px(4.0))
            .end(Val::Px(6.0))
            .width(Val::Px(50.0))
            .text_direction(TextDirection::Rtl),
    );
    let directional_node = node(&app, directional);
    assert_eq!(directional_node.right, Val::Px(4.0));
    assert_eq!(directional_node.left, Val::Px(6.0));
    assert_eq!(directional_node.width, Val::Auto);
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "Positioned sets at most two of left/right/width")]
fn positioned_three_of_three_asserts_in_debug() {
    // Flutter asserts at most two of left/right/width per axis
    // (`widgets/basic.dart:4960`); the release behaviour (edges win) is
    // covered by `positioned_both_edges_discard_explicit_size_in_release`.
    let mut app = test_app();
    let _ = spawn_root(
        &mut app,
        Positioned::new()
            .left(Val::Px(4.0))
            .right(Val::Px(6.0))
            .width(Val::Px(50.0)),
    );
}

#[test]
fn directionality_ambient_rtl_resolves_all_direction_sensitive_widgets() {
    // WP-3/C01: Flutter's `Directionality` (`widgets/basic.dart:177-180`)
    // is inherited once and read by every direction-sensitive descendant
    // (`Directionality.of`/`maybeOf`, `basic.dart:202,224`); here the same
    // ambient value is the spawn-stack direction pushed by
    // `Directionality::spawn_into`. Each widget below resolves exactly the
    // values its explicit-`text_direction` twin resolves in the suites
    // above (flex_layout, stack_and_table, constraint_algebra).
    let mut app = test_app();

    // Row/Column/Flex: RTL rides on `Node.direction` (Taffy flips
    // flex-start/-end itself, `rendering/flex.dart:850`).
    let row = spawn_root(
        &mut app,
        Directionality::new(TextDirection::Rtl)
            .child(Row::new().main_axis_alignment(MainAxisAlignment::Start)),
    );
    assert_eq!(node(&app, row).direction, InlineDirection::Rtl);
    assert_eq!(node(&app, row).flex_direction, FlexDirection::Row);

    let column = spawn_root(
        &mut app,
        Directionality::rtl().child(Flex::column().text_baseline(TextBaseline::Alphabetic)),
    );
    assert_eq!(node(&app, column).direction, InlineDirection::Rtl);

    // Wrap: a horizontal RTL wrap reverses its main axis
    // (`rendering/wrap.dart:594` `_areAxesFlipped`).
    let wrap = spawn_root(&mut app, Directionality::rtl().child(Wrap::new()));
    assert_eq!(node(&app, wrap).flex_direction, FlexDirection::RowReverse);
    assert_eq!(node(&app, wrap).flex_wrap, FlexWrap::Wrap);

    // Padding::directional: start (10) lands on the physical right in RTL
    // (`rendering/shifted_box.dart` › `EdgeInsetsDirectional` resolution).
    let padding = spawn_root(
        &mut app,
        Directionality::rtl().child(Padding::directional(10.0, 1.0, 20.0, 2.0)),
    );
    assert_eq!(node(&app, padding).padding.left, Val::Px(20.0));
    assert_eq!(node(&app, padding).padding.right, Val::Px(10.0));

    // Stack default `AlignmentDirectional.topStart` mirrors to top-right
    // in RTL (`rendering/stack.dart` › directional alignment resolution).
    let stack = spawn_root(&mut app, Directionality::rtl().child(Stack::new()));
    assert_eq!(node(&app, stack).justify_content, JustifyContent::End);
    assert_eq!(node(&app, stack).align_items, AlignItems::Start);

    let indexed = spawn_root(&mut app, Directionality::rtl().child(IndexedStack::new(0)));
    assert_eq!(node(&app, indexed).justify_content, JustifyContent::End);
    assert_eq!(node(&app, indexed).align_items, AlignItems::Start);

    // Positioned start/end: start is the right edge in RTL.
    let positioned = spawn_root(
        &mut app,
        Directionality::rtl().child(Positioned::new().start(Val::Px(4.0)).end(Val::Px(6.0))),
    );
    assert_eq!(node(&app, positioned).right, Val::Px(4.0));
    assert_eq!(node(&app, positioned).left, Val::Px(6.0));

    // Table: tracks and cells mirror so logical column 0 stays at the
    // right edge with its own width (same numbers as the explicit case).
    let table = spawn_root(
        &mut app,
        Directionality::rtl().child(
            Table::new()
                .column_width(TableColumnWidth::Fixed(100.0))
                .row(
                    TableRow::new()
                        .child(Container::new().w_px(10.0))
                        .child(Container::new().w_px(20.0)),
                ),
        ),
    );
    let table_node = node(&app, table);
    assert_eq!(
        table_node.grid_template_columns[0],
        bevy::ui::RepeatedGridTrack::flex(1_u16, 1.0)
    );
    assert_eq!(
        table_node.grid_template_columns[1],
        bevy::ui::RepeatedGridTrack::px(1_u16, 100.0)
    );
    let cells = children_of(&app, table);
    assert_eq!(node(&app, cells[0]).width, Val::Px(20.0));
    assert_eq!(node(&app, cells[1]).width, Val::Px(10.0));

    // OverflowBar: the resolved direction lands in the live marker and
    // the spawn style (`widgets/overflow_bar.dart` start/end resolution).
    let bar = spawn_root(&mut app, Directionality::rtl().child(OverflowBar::new()));
    assert_eq!(
        component_of::<OverflowBarNode>(&app, bar).text_direction,
        TextDirection::Rtl
    );
    assert_eq!(node(&app, bar).flex_direction, FlexDirection::RowReverse);
}

#[test]
fn directionality_explicit_direction_wins_and_nested_scopes_shadow() {
    // Flutter: the closest `Directionality` wins, and a widget's own
    // explicit `textDirection` (e.g. `Flex.textDirection`) overrides the
    // inherited one for that widget only.
    let mut app = test_app();

    let explicit_ltr = spawn_root(
        &mut app,
        Directionality::rtl().child(Row::new().text_direction(TextDirection::Ltr)),
    );
    assert_eq!(node(&app, explicit_ltr).direction, InlineDirection::Ltr);

    let explicit_padding = spawn_root(
        &mut app,
        Directionality::rtl()
            .child(Padding::directional(10.0, 1.0, 20.0, 2.0).text_direction(TextDirection::Ltr)),
    );
    assert_eq!(node(&app, explicit_padding).padding.left, Val::Px(10.0));
    assert_eq!(node(&app, explicit_padding).padding.right, Val::Px(20.0));

    // Nested scope shadows the outer one for its subtree only: the inner
    // row resolves LTR, its outer sibling still resolves the RTL ambient.
    let host = spawn_root(
        &mut app,
        SizedBox::from_size(100.0, 100.0).child(
            Directionality::rtl()
                .child(Directionality::ltr().child(Row::new()))
                .child(Row::new()),
        ),
    );
    let siblings = children_of(&app, host);
    assert_eq!(siblings.len(), 2);
    assert_eq!(node(&app, siblings[0]).direction, InlineDirection::Ltr);
    assert_eq!(node(&app, siblings[1]).direction, InlineDirection::Rtl);

    // Without any `Directionality` the documented LTR fallback applies
    // (no assert: standalone spawns stay legal, as before WP-3).
    let plain = spawn_root(&mut app, Row::new());
    assert_eq!(node(&app, plain).direction, InlineDirection::Ltr);
    assert_eq!(current_spawn_direction(), None);
    assert_eq!(Directionality::current(), None);
}

#[test]
fn directionality_is_transparent_and_childless_scope_spawns_plain_node() {
    // No node of its own (like `TableCell`): children keep the given
    // parent, the return value is the first child's root, and an empty
    // scope returns a plain node carrying the scope direction.
    let mut app = test_app();

    let host = spawn_root(
        &mut app,
        SizedBox::from_size(100.0, 100.0)
            .child(Directionality::rtl().child(Row::new()).child(Column::new())),
    );
    let children = children_of(&app, host);
    assert_eq!(children.len(), 2);
    assert_eq!(node(&app, children[0]).direction, InlineDirection::Rtl);
    assert_eq!(node(&app, children[1]).direction, InlineDirection::Rtl);

    let empty = spawn_root(&mut app, Directionality::rtl());
    assert_eq!(node(&app, empty).direction, InlineDirection::Rtl);
    assert!(children_of(&app, empty).is_empty());

    let empty_ltr = spawn_root(&mut app, Directionality::new(TextDirection::Ltr));
    assert_eq!(node(&app, empty_ltr).direction, InlineDirection::Ltr);
}

#[test]
fn directionality_rtl_row_geometry_matches_flutter() {
    // Geometric parity through the ambient path: an RTL row packs its
    // first (start) child at the right edge (`rendering/flex.dart:850`),
    // the same centre the explicit-`text_direction` geometry test in
    // `flex_layout` asserts (20 px child in a 100 px row: centre x = 90).
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        SizedBox::from_size(100.0, 100.0).child(
            Directionality::rtl().child(
                Row::new()
                    .size_px(100.0, 100.0)
                    .main_axis_alignment(MainAxisAlignment::Start)
                    .child(Container::new().size_px(20.0, 10.0)),
            ),
        ),
    );
    app.update();
    app.update();
    let row = children_of(&app, root)[0];
    let child = children_of(&app, row)[0];
    assert_close(
        global_centre(&app, child).x,
        90.0,
        1.0,
        "ambient RTL Start first x",
    );
}

#[test]
fn layout_builder_under_rtl_captures_and_repushes_direction() {
    // WP-3 deferred spawn path: `LayoutBuilder::spawn_into` captures the
    // ambient direction into `LayoutBuilderNode::direction`, and
    // `update_layout_builders_system` re-pushes it around the closure, so
    // the rebuilt subtree resolves RTL like the original spawn subtree
    // (Flutter rebuilds under the same inherited `Directionality`).
    let mut app = test_app();
    let root = spawn_root(
        &mut app,
        Directionality::rtl().child(LayoutBuilder::new(|_constraints, root, commands| {
            let _ = Row::new().spawn_into(commands, Some(root));
        })),
    );
    assert_eq!(
        component_of::<LayoutBuilderNode>(&app, root).direction,
        Some(TextDirection::Rtl)
    );

    app.update();
    let rebuilt = children_of(&app, root);
    assert_eq!(rebuilt.len(), 1);
    assert_eq!(node(&app, rebuilt[0]).direction, InlineDirection::Rtl);
    // The system run must not leak the captured direction into the
    // surrounding (system) context.
    assert_eq!(current_spawn_direction(), None);
}

#[test]
fn reactive_builder_captures_direction_at_construction_and_repushes_on_spawn() {
    // WP-3 deferred spawn path (`reactive.rs` builders system): a
    // `ReactiveBuilder` constructed inside a `Directionality` recursion
    // captures the ambient direction, and the system re-pushes it around
    // the deferred `spawn_into` (the `reactive.rs:571` capture point).
    let mut app = test_app();
    let probe = spawn_root(
        &mut app,
        Directionality::rtl().child(AnyUiElement::from_fn(|commands, parent| {
            let mut entity = commands.spawn((
                bevy::ui::Node::default(),
                ReactiveBuilder::<DirectionalProbeResource>::new(|_res, _previous| {
                    ReactiveOutput::Keep
                }),
            ));
            if let Some(parent) = parent {
                entity.insert(ChildOf(parent));
            }
            entity.id()
        })),
    );
    assert_eq!(
        app.world()
            .entity(probe)
            .get::<ReactiveBuilder<DirectionalProbeResource>>()
            .expect("reactive builder component")
            .direction,
        Some(TextDirection::Rtl)
    );

    // Re-push path: a binding carrying RTL spawns its element under RTL
    // even though the system itself runs outside any spawn recursion.
    let mut app = test_app();
    app.insert_resource(DirectionalProbeResource);
    let _ = app.register_reactive_resource::<DirectionalProbeResource>();
    let binding = app
        .world_mut()
        .spawn((
            bevy::ui::Node::default(),
            ReactiveBuilder::<DirectionalProbeResource>::new(|_res, _previous| {
                ReactiveOutput::spawn(Row::new())
            })
            .with_direction(Some(TextDirection::Rtl)),
        ))
        .id();
    app.update();
    let spawned = children_of(&app, binding);
    assert_eq!(spawned.len(), 1);
    assert_eq!(node(&app, spawned[0]).direction, InlineDirection::Rtl);
    assert_eq!(current_spawn_direction(), None);
}

#[test]
fn directionality_guard_pops_even_when_a_child_spawn_panics() {
    // The RAII guard pops during unwinding: a panicking child spawn must
    // not leak its direction into later spawns on this thread.
    let mut app = test_app();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = spawn_root(
            &mut app,
            Directionality::rtl().child(AnyUiElement::from_fn(|_commands, _parent| {
                panic!("simulated child spawn failure");
            })),
        );
    }));
    assert!(result.is_err());
    assert_eq!(current_spawn_direction(), None);

    // And a subsequent plain spawn still resolves the LTR fallback.
    let row = spawn_root(&mut app, Row::new());
    assert_eq!(node(&app, row).direction, InlineDirection::Ltr);
}
