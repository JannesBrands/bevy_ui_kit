//! Flex layout tests, split from `layout_and_display`.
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

use bevy::color::Color;
use bevy::ecs::hierarchy::Children;
use bevy::picking::Pickable;
use bevy::ui::{
    AlignItems, FlexDirection, InlineDirection, JustifyContent, Node, PositionType, Val,
};
use bevy_ui_foundation::layout::{
    CrossAxisAlignment, Flex, FlexChildKind, FlexFit, MainAxisAlignment, MainAxisSize,
    TextDirection,
};
use bevy_ui_foundation::prelude::*;

use super::common::{
    assert_close, children_of, global_centre, node, spawn_root, test_app, test_app_with_ui,
};

#[test]
fn layout_composition_row_column_stack_positioned_and_safe_area() {
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<SafeAreaInsets>()
        .set(24.0, 12.0, 16.0, 8.0);

    let root = {
        let mut commands = app.world_mut().commands();
        let entity = SafeArea::new()
            .child(
                Stack::new()
                    .size_full()
                    .child(
                        Column::new()
                            .gap(12.0)
                            .padding(16.0)
                            .child(
                                Row::new()
                                    .gap(8.0)
                                    .child(UiText::new("Header"))
                                    .child(Spacer::new()),
                            )
                            .child(
                                Expanded::new().child(
                                    Grid::new(2)
                                        .gap(8.0)
                                        .child(Placeholder::new(120.0, 60.0, Color::WHITE))
                                        .child(Placeholder::new(120.0, 60.0, Color::WHITE)),
                                ),
                            ),
                    )
                    .child(
                        Positioned::new()
                            .top(Val::Px(12.0))
                            .right(Val::Px(16.0))
                            .pickable_ignore()
                            .child(
                                Container::new()
                                    .padding(8.0)
                                    .rounded(12.0)
                                    .bg(Color::srgb(0.2, 0.3, 0.4)),
                            ),
                    ),
            )
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    app.update();

    let safe_node = app
        .world()
        .entity(root)
        .get::<Node>()
        .expect("SafeArea node");
    assert_eq!(safe_node.padding.top, Val::Px(24.0));
    assert_eq!(safe_node.padding.right, Val::Px(12.0));
    assert_eq!(safe_node.padding.bottom, Val::Px(16.0));
    assert_eq!(safe_node.padding.left, Val::Px(8.0));

    // Verify Positioned overlay child is absolute & Pickable::IGNORE
    let stack = app.world().entity(root).get::<Children>().unwrap()[0];
    let stack_children = app.world().entity(stack).get::<Children>().unwrap();
    let overlay = stack_children[1];
    let overlay_node = app.world().entity(overlay).get::<Node>().unwrap();
    assert_eq!(overlay_node.position_type, PositionType::Absolute);
    assert_eq!(overlay_node.top, Val::Px(12.0));
    assert_eq!(overlay_node.right, Val::Px(16.0));
    assert_eq!(
        app.world().entity(overlay).get::<Pickable>(),
        Some(&Pickable::IGNORE)
    );
}

#[test]
fn flutter_flex_align_and_main_axis_defaults_match_sources() {
    let mut app = test_app();

    let row = spawn_root(&mut app, Row::new());
    let row_node = node(&app, row);
    assert_eq!(row_node.flex_direction, FlexDirection::Row);
    assert_eq!(row_node.align_items, AlignItems::Center);
    assert_eq!(row_node.justify_content, JustifyContent::Default);
    assert_eq!(row_node.width, Val::Percent(100.0));
    assert_eq!(row_node.height, Val::Auto);

    // A `Column` defaults to Flutter's *unbounded* `MainAxisSize.max`
    // fallback: content height. Taffy resolves a percentage against the
    // parent's final height, so `100%` here would stretch the column to every
    // auto-sized ancestor and push its following siblings out of the parent
    // (the Wave-8 control-bar/catalog overflow).
    let column = spawn_root(&mut app, Column::new());
    let column_node = node(&app, column);
    assert_eq!(column_node.flex_direction, FlexDirection::Column);
    assert_eq!(column_node.align_items, AlignItems::Center);
    assert_eq!(column_node.width, Val::Auto);
    assert_eq!(column_node.height, Val::Auto);

    // `MainAxisSize::Max` remains available as an explicit opt-in for bounded
    // parents, and `Min` keeps shrink-wrapping.
    let filling = spawn_root(&mut app, Column::new().main_axis_size(MainAxisSize::Max));
    assert_eq!(node(&app, filling).height, Val::Percent(100.0));

    let minimized = spawn_root(&mut app, Column::new().main_axis_size(MainAxisSize::Min));
    assert_eq!(node(&app, minimized).height, Val::Auto);

    let aligned = spawn_root(
        &mut app,
        Row::new()
            .main_axis_alignment(MainAxisAlignment::SpaceBetween)
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .spacing(9.0),
    );
    let aligned_node = node(&app, aligned);
    assert_eq!(aligned_node.justify_content, JustifyContent::SpaceBetween);
    assert_eq!(aligned_node.align_items, AlignItems::FlexStart);
    assert_eq!(aligned_node.column_gap, Val::Px(9.0));

    // Flutter's `Align` defaults to `Alignment.center` and expands when the
    // incoming constraints are bounded.
    let align = spawn_root(&mut app, Align::default());
    let align_node = node(&app, align);
    assert_eq!(align_node.align_items, AlignItems::Center);
    assert_eq!(align_node.justify_content, JustifyContent::Center);
    assert_eq!(align_node.width, Val::Percent(100.0));

    let flex = spawn_root(&mut app, Flex::column().main_axis_size(MainAxisSize::Min));
    assert_eq!(node(&app, flex).flex_direction, FlexDirection::Column);
    assert_eq!(node(&app, flex).height, Val::Auto);
}

#[test]
fn column_inside_an_auto_sized_run_does_not_stretch_over_its_following_siblings() {
    let mut app = test_app();

    // The gallery control bar follows Flutter's
    // `Column(title block, Wrap(controls))` with a wrapping row. A percentage
    // height on the title column would resolve against the final run height in
    // Taffy and push the controls out of the card (the Wave-8 `+8 px` bleed).
    let wrap = spawn_root(
        &mut app,
        Wrap::new()
            .child(
                Column::new()
                    .spacing(2.0)
                    .child(UiText::new("title"))
                    .child(UiText::new("subtitle")),
            )
            .child(Row::new().spacing(6.0).child(UiText::new("controls"))),
    );
    let children = children_of(&app, wrap);
    assert_eq!(children.len(), 2);

    let title = node(&app, children[0]);
    assert_eq!(title.height, Val::Auto);
    assert_eq!(title.width, Val::Auto);

    // The controls row spans the bounded run width (`MainAxisSize.max`) and
    // keeps its content height.
    let controls = node(&app, children[1]);
    assert_eq!(controls.width, Val::Percent(100.0));
    assert_eq!(controls.height, Val::Auto);
}

#[test]
fn flexible_expanded_and_spacer_expose_flutter_flex_factors() {
    let mut app = test_app();

    let loose = spawn_root(&mut app, Flexible::new(2.0));
    let loose_node = node(&app, loose);
    assert_eq!(loose_node.flex_grow, 2.0);
    assert_eq!(loose_node.flex_basis, Val::Auto);

    let tight = spawn_root(&mut app, Flexible::with_fit(2.0, FlexFit::Tight));
    let tight_node = node(&app, tight);
    assert_eq!(tight_node.flex_grow, 2.0);
    assert_eq!(tight_node.flex_basis, Val::Px(0.0));

    let changed = spawn_root(&mut app, Flexible::new(1.0).fit(FlexFit::Tight));
    assert_eq!(node(&app, changed).flex_basis, Val::Px(0.0));

    let expanded = spawn_root(&mut app, Expanded::with_flex(3.0));
    assert_eq!(node(&app, expanded).flex_grow, 3.0);
    assert_eq!(node(&app, expanded).flex_basis, Val::Px(0.0));

    let spacer = spawn_root(&mut app, Spacer::flex(4.0));
    assert_eq!(node(&app, spacer).flex_grow, 4.0);
    let default_spacer = spawn_root(&mut app, Spacer::new());
    assert_eq!(node(&app, default_spacer).flex_grow, 1.0);

    // Negative spacer factors clamp to 0.0 in release (asserted in debug);
    // that path is covered by the release-only test in `constraint_algebra`.
}

#[test]
fn flex_spacing_writes_only_the_main_axis_gap() {
    // WP-4/C28: Flutter `Flex.spacing` applies only between children in
    // the main axis (`widgets/basic.dart:5383`,
    // `rendering/flex.dart:633`); the cross-axis gap stays untouched
    // instead of becoming run spacing under a later wrap.
    let mut app = test_app();

    let row = spawn_root(&mut app, Flex::row().spacing(8.0));
    let row_node = node(&app, row);
    assert_eq!(row_node.column_gap, Val::Px(8.0));
    assert_eq!(row_node.row_gap, Val::Px(0.0), "row cross gap untouched");

    let column = spawn_root(&mut app, Flex::column().spacing(8.0));
    let column_node = node(&app, column);
    assert_eq!(column_node.row_gap, Val::Px(8.0));
    assert_eq!(
        column_node.column_gap,
        Val::Px(0.0),
        "column cross gap untouched"
    );

    // A cross gap set through `Styled::gap` before `spacing` survives:
    // `spacing` overwrites only its own axis.
    let preserved = spawn_root(&mut app, Flex::column().gap(3.0).spacing(8.0));
    let preserved_node = node(&app, preserved);
    assert_eq!(preserved_node.row_gap, Val::Px(8.0));
    assert_eq!(preserved_node.column_gap, Val::Px(3.0));
}

#[test]
fn zero_flex_children_spawn_inflexible_without_marker() {
    // WP-4/C27: Flutter `Flexible.flex` 0 means "the child is
    // inflexible and determines its own size" (`widgets/basic.dart:6000`,
    // only `flex > 0` takes the flex path, `rendering/flex.dart:1224`).
    // The wrapper therefore spawns with an `auto` basis and no
    // `FlexChildKind` marker instead of a collapsed `Px(0)` basis.
    let mut app = test_app();

    for entity in [
        spawn_root(&mut app, Expanded::with_flex(0.0)),
        spawn_root(&mut app, Expanded::new().flex(0.0)),
        spawn_root(&mut app, Flexible::new(0.0)),
        spawn_root(&mut app, Flexible::with_fit(0.0, FlexFit::Tight)),
        spawn_root(&mut app, Flexible::new(1.0).flex_grow(0.0)),
    ] {
        let wrapper = node(&app, entity);
        assert_eq!(wrapper.flex_grow, 0.0);
        assert_eq!(wrapper.flex_basis, Val::Auto);
        assert!(
            app.world().entity(entity).get::<FlexChildKind>().is_none(),
            "zero-flex wrapper must not carry a flex-child marker"
        );
    }

    // Driving the factor back above zero (in any order) restores the
    // tight zero basis and the marker.
    let revived = spawn_root(&mut app, Expanded::with_flex(0.0).flex(2.0));
    let revived_node = node(&app, revived);
    assert_eq!(revived_node.flex_grow, 2.0);
    assert_eq!(revived_node.flex_basis, Val::Px(0.0));
    assert_eq!(
        app.world().entity(revived).get::<FlexChildKind>(),
        Some(&FlexChildKind::Expanded)
    );
}

#[test]
fn flex_text_direction_uses_inline_direction_rtl() {
    // Flutter resolves `textDirection` in `_flipMainAxis`/`_flipCrossAxis`
    // (`rendering/flex.dart:850,863`); Bevy/Taffy does the same flip for
    // `FlexStart`/`FlexEnd` when the node's inline direction is RTL, so
    // the flex direction and alignment keywords stay unmirrored and only
    // `Node.direction` carries the RTL resolution.
    let mut app = test_app();

    let row = spawn_root(&mut app, Flex::row().text_direction(TextDirection::Rtl));
    let row_node = node(&app, row);
    assert_eq!(row_node.flex_direction, FlexDirection::Row);
    assert_eq!(row_node.direction, InlineDirection::Rtl);

    let row_end = spawn_root(
        &mut app,
        Flex::row()
            .main_axis_alignment(MainAxisAlignment::End)
            .text_direction(TextDirection::Rtl),
    );
    assert_eq!(node(&app, row_end).flex_direction, FlexDirection::Row);
    assert_eq!(node(&app, row_end).direction, InlineDirection::Rtl);
    assert_eq!(node(&app, row_end).justify_content, JustifyContent::FlexEnd);

    let column_start = spawn_root(
        &mut app,
        Flex::column()
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .text_direction(TextDirection::Rtl),
    );
    assert_eq!(node(&app, column_start).align_items, AlignItems::FlexStart);
    assert_eq!(node(&app, column_start).direction, InlineDirection::Rtl);

    let column_end = spawn_root(
        &mut app,
        Flex::column()
            .cross_axis_alignment(CrossAxisAlignment::End)
            .text_direction(TextDirection::Rtl),
    );
    assert_eq!(node(&app, column_end).align_items, AlignItems::FlexEnd);
    assert_eq!(node(&app, column_end).direction, InlineDirection::Rtl);

    let ltr = spawn_root(&mut app, Flex::row().text_direction(TextDirection::Ltr));
    assert_eq!(node(&app, ltr).flex_direction, FlexDirection::Row);
    assert_eq!(node(&app, ltr).direction, InlineDirection::Ltr);

    // Row and Column expose the same direction hook as Flex.
    let row_widget = spawn_root(&mut app, Row::new().text_direction(TextDirection::Rtl));
    assert_eq!(node(&app, row_widget).flex_direction, FlexDirection::Row);
    assert_eq!(node(&app, row_widget).direction, InlineDirection::Rtl);
    let column_widget = spawn_root(
        &mut app,
        Column::new()
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .text_direction(TextDirection::Rtl),
    );
    assert_eq!(node(&app, column_widget).align_items, AlignItems::FlexStart);
    assert_eq!(node(&app, column_widget).direction, InlineDirection::Rtl);
}

#[test]
fn rtl_flex_geometry_matches_flutter_and_the_old_mirror() {
    // Geometric parity for the `InlineDirection::Rtl` resolution: the
    // centres below are the ones the previous `RowReverse`/align-mirror
    // produced (and Flutter's `_flipMainAxis`/`_flipCrossAxis` packs an
    // RTL row from the right, `rendering/flex.dart:850`). Children are
    // 20x10 and 30x10 inside a 100x100 box at the origin.
    let mut app = test_app_with_ui();

    let row_case = |app: &mut bevy::app::App, alignment: MainAxisAlignment| {
        let root = spawn_root(
            app,
            SizedBox::from_size(100.0, 100.0).child(
                Row::new()
                    .size_px(100.0, 100.0)
                    .main_axis_alignment(alignment)
                    .text_direction(TextDirection::Rtl)
                    .child(Container::new().size_px(20.0, 10.0))
                    .child(Container::new().size_px(30.0, 10.0)),
            ),
        );
        let row = children_of(app, root)[0];
        children_of(app, row)
    };

    // Start packs at the right edge in RTL: first child flush right.
    let start = row_case(&mut app, MainAxisAlignment::Start);
    // End packs at the left edge, child order reversed along the axis.
    let end = row_case(&mut app, MainAxisAlignment::End);
    // Center/SpaceBetween keep their distributions; only the packing
    // side (and with it the visual child order) flips.
    let centre = row_case(&mut app, MainAxisAlignment::Center);
    let between = row_case(&mut app, MainAxisAlignment::SpaceBetween);

    // Column cross-axis start in RTL packs at the right edge.
    let column_root = spawn_root(
        &mut app,
        SizedBox::from_size(100.0, 100.0).child(
            Column::new()
                .size_px(100.0, 100.0)
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .text_direction(TextDirection::Rtl)
                .child(Container::new().size_px(20.0, 10.0))
                .child(Container::new().size_px(30.0, 10.0)),
        ),
    );
    let column = children_of(&app, column_root)[0];
    let column_children = children_of(&app, column);

    // Direction-independent cross alignments must be unaffected by RTL:
    // a centered column child stays centered.
    let centred_root = spawn_root(
        &mut app,
        SizedBox::from_size(100.0, 100.0).child(
            Column::new()
                .size_px(100.0, 100.0)
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .text_direction(TextDirection::Rtl)
                .child(Container::new().size_px(20.0, 10.0)),
        ),
    );
    let centred = children_of(&app, children_of(&app, centred_root)[0])[0];

    app.update();
    app.update();

    // Row Start: spans 80..100 and 50..80.
    assert_close(
        global_centre(&app, start[0]).x,
        90.0,
        1.0,
        "RTL Start first x",
    );
    assert_close(
        global_centre(&app, start[1]).x,
        65.0,
        1.0,
        "RTL Start second x",
    );
    // Row End: spans 30..50 and 0..30.
    assert_close(global_centre(&app, end[0]).x, 40.0, 1.0, "RTL End first x");
    assert_close(global_centre(&app, end[1]).x, 15.0, 1.0, "RTL End second x");
    // Row Center: spans 55..75 and 25..55.
    assert_close(
        global_centre(&app, centre[0]).x,
        65.0,
        1.0,
        "RTL Center first x",
    );
    assert_close(
        global_centre(&app, centre[1]).x,
        40.0,
        1.0,
        "RTL Center second x",
    );
    // Row SpaceBetween: first flush right, second flush left.
    assert_close(
        global_centre(&app, between[0]).x,
        90.0,
        1.0,
        "RTL SpaceBetween first x",
    );
    assert_close(
        global_centre(&app, between[1]).x,
        15.0,
        1.0,
        "RTL SpaceBetween second x",
    );
    // Column Start (cross axis): right-packed, stacked from the top.
    assert_close(
        global_centre(&app, column_children[0]).x,
        90.0,
        1.0,
        "RTL Column Start first x",
    );
    assert_close(
        global_centre(&app, column_children[0]).y,
        5.0,
        1.0,
        "RTL Column Start first y",
    );
    assert_close(
        global_centre(&app, column_children[1]).x,
        85.0,
        1.0,
        "RTL Column Start second x",
    );
    // Column Center: unchanged by RTL.
    assert_close(
        global_centre(&app, centred).x,
        50.0,
        1.0,
        "RTL Column Center x",
    );
}
