//! Overflow escape hatches and grid delegate parameters
//! (found-layout-constraints WP-7, WP-21-2/C-03..C-05): `OverflowBox`
//! inner bounds (authored bounds plus inherited unset bounds),
//! `UnconstrainedBox` axis transforms, `SizedOverflowBox` clamping,
//! `ConstraintsTransformBox`, and the `Grid` aspect/extent parameters.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::drop_non_drop,
    clippy::assert_is_empty,
    clippy::too_many_lines
)]

use bevy::ui::{AlignItems, Display, Node, Overflow, RepeatedGridTrack, Val};
use bevy_ui_foundation::prelude::*;

use bevy_ui_foundation::layout::{
    ConstraintsTransformBoxNode, GridNode, OverflowBoxNode, UnconstrainedBoxNode,
};

use super::common::{
    assert_close, children_of, component_of, computed_size, node, spawn_root, test_app,
    test_app_with_ui,
};

#[test]
fn overflow_box_inner_bounds_let_child_exceed_the_parent() {
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new().size_px(100.0, 100.0).child(
            OverflowBox::new()
                .max_width(1000.0)
                .max_height(1000.0)
                .child(Container::new().size_px(200.0, 50.0)),
        ),
    );
    let outer = children_of(&app, root)[0];
    let inner = children_of(&app, outer)[0];
    let child = children_of(&app, inner)[0];
    let inner_node = node(&app, inner);
    assert_eq!(inner_node.max_width, Val::Px(1000.0));
    assert_eq!(inner_node.max_height, Val::Px(1000.0));
    assert_eq!(inner_node.flex_shrink, 0.0);

    for _ in 0..3 {
        app.update();
    }
    assert!(
        computed_size(&app, outer).x <= 100.0,
        "the outer box reports the parent size, got {:?}",
        computed_size(&app, outer)
    );
    assert!(
        computed_size(&app, child).x > 100.0,
        "the child overflows past the 100px parent, got {:?}",
        computed_size(&app, child)
    );
}

#[test]
fn sized_overflow_box_keeps_requested_size_and_unbounded_child() {
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(300.0, 300.0)
            .child(SizedOverflowBox::new(50.0, 50.0).child(Container::new().size_px(200.0, 200.0))),
    );
    let outer = children_of(&app, root)[0];
    let inner = children_of(&app, outer)[0];
    let child = children_of(&app, inner)[0];
    assert_eq!(node(&app, outer).width, Val::Px(50.0));
    assert_eq!(node(&app, outer).height, Val::Px(50.0));
    assert_eq!(node(&app, inner).flex_shrink, 0.0);
    assert_eq!(node(&app, inner).max_width, Val::Auto);

    for _ in 0..3 {
        app.update();
    }
    assert_eq!(
        computed_size(&app, outer),
        bevy::math::Vec2::new(50.0, 50.0)
    );
    assert_eq!(
        computed_size(&app, child),
        bevy::math::Vec2::new(200.0, 200.0)
    );
}

#[test]
fn unconstrained_box_child_is_not_shrunk_by_a_narrow_row() {
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(100.0, 100.0)
            .child(UnconstrainedBox::new().child(Container::new().size_px(200.0, 40.0))),
    );
    let outer = children_of(&app, root)[0];
    // WP-21-2: the transformed constraints live on a new inner node
    // (the `OverflowBox` pattern), so the child is one level down.
    let inner = children_of(&app, outer)[0];
    let child = children_of(&app, inner)[0];
    let outer_node = node(&app, outer);
    assert_eq!(outer_node.width, Val::Auto);
    assert_eq!(outer_node.flex_shrink, 0.0);
    assert_eq!(outer_node.min_width, Val::Px(0.0));
    assert_eq!(outer_node.min_height, Val::Px(0.0));
    assert_eq!(node(&app, inner).flex_shrink, 0.0);
    assert_eq!(node(&app, child).flex_shrink, 0.0);

    for _ in 0..3 {
        app.update();
    }
    assert!(
        computed_size(&app, child).x > 100.0,
        "natural size wins over the narrow parent, got {:?}",
        computed_size(&app, child)
    );
}

#[test]
fn unconstrained_box_constrained_axis_is_a_runtime_marker_not_a_spawn_fill() {
    // WP-21-2/C-05: the retained axis is priced at runtime onto the
    // inner node (Flutter's `_axisToTransform`,
    // `widgets/basic.dart:3218-3233`), so neither outer axis carries
    // the former static `100%` fill at spawn; the marker records the
    // retained axis for the pass.
    let mut app = test_app();
    let horizontal = spawn_root(
        &mut app,
        UnconstrainedBox::new().constrained_axis(Some(Axis::Horizontal)),
    );
    assert_eq!(node(&app, horizontal).width, Val::Auto);
    assert_eq!(node(&app, horizontal).height, Val::Auto);
    assert_eq!(
        component_of::<UnconstrainedBoxNode>(&app, horizontal).constrained_axis,
        Some(Axis::Horizontal)
    );

    let vertical = spawn_root(
        &mut app,
        UnconstrainedBox::new().constrained_axis(Some(Axis::Vertical)),
    );
    assert_eq!(node(&app, vertical).width, Val::Auto);
    assert_eq!(node(&app, vertical).height, Val::Auto);
    assert_eq!(
        component_of::<UnconstrainedBoxNode>(&app, vertical).constrained_axis,
        Some(Axis::Vertical)
    );
}

#[test]
fn overflow_box_unset_bounds_inherit_the_parent_bounds() {
    // WP-21-2/C-03: every unset bound falls back to the incoming
    // parent bound (`_minWidth ?? constraints.minWidth` etc.,
    // `rendering/shifted_box.dart:708-714`), while an authored bound
    // (`max_height(1000)`) still wins over the parent's 100 px.
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(100.0, 100.0)
            .align_items(AlignItems::FlexStart)
            .child(
                OverflowBox::new()
                    .max_height(1000.0)
                    .child(Container::new().size_px(200.0, 50.0)),
            ),
    );
    let outer = children_of(&app, root)[0];
    let inner = children_of(&app, outer)[0];
    for _ in 0..4 {
        app.update();
    }
    let inner_node = node(&app, inner);
    assert_eq!(
        inner_node.min_width,
        Val::Px(0.0),
        "inherited parent minimum"
    );
    assert_eq!(
        inner_node.max_width,
        Val::Px(100.0),
        "unset max_width inherits the 100px parent extent"
    );
    assert_eq!(inner_node.min_height, Val::Px(0.0));
    assert_eq!(
        inner_node.max_height,
        Val::Px(1000.0),
        "the authored bound still wins"
    );
    let marker = component_of::<OverflowBoxNode>(&app, outer);
    assert_eq!(marker.max_width, None);
    assert_eq!(marker.max_height, Some(1000.0));
}

#[test]
fn overflow_box_unset_width_bound_wraps_text_at_the_parent_width() {
    // WP-21-2/C-03 (the re-audit example): a text child of a bare
    // `OverflowBox` in a 100 px parent wraps at 100 px instead of
    // being laid out at its natural single-line width.
    let mut app = test_app_with_ui();
    // Headless shaping needs an explicit font (as in `text_limits`).
    let font = app
        .world_mut()
        .resource_mut::<bevy::asset::Assets<bevy::text::Font>>()
        .add(bevy::text::Font::from_bytes(
            include_bytes!("../../../../assets/fonts/Roboto-Regular.ttf").to_vec(),
        ));
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(100.0, 100.0)
            .align_items(AlignItems::FlexStart)
            .child(
                OverflowBox::new().child(
                    UiText::new("escape hatch text that is far wider than one hundred pixels")
                        .font(font)
                        .size(16.0),
                ),
            ),
    );
    let outer = children_of(&app, root)[0];
    let inner = children_of(&app, outer)[0];
    let text = children_of(&app, inner)[0];
    for _ in 0..5 {
        app.update();
    }
    let text_size = computed_size(&app, text);
    assert!(
        text_size.x <= 101.0,
        "text wraps inside the inherited 100px bound, got {text_size:?}"
    );
    assert!(
        text_size.y > 20.0,
        "wrapped text grows past one line, got {text_size:?}"
    );
}

#[test]
fn overflow_box_defer_to_child_outer_is_clamped_into_the_parent() {
    // WP-21-2/C-03: `fit: deferToChild` sizes the outer box to
    // `constraints.constrain(child.size)`
    // (`rendering/shifted_box.dart:760`). The authored inner minimum
    // (500 px) inflates the child past the 100 px parent, and the
    // outer box — pinned against flex shrinking here so Taffy alone
    // would report the inflated size — is clamped back to 100 px.
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(100.0, 100.0)
            .align_items(AlignItems::FlexStart)
            .child(
                OverflowBox::new()
                    .fit(OverflowBoxFit::DeferToChild)
                    .min_width(500.0)
                    .child(Container::new().size_px(200.0, 50.0)),
            ),
    );
    let outer = children_of(&app, root)[0];
    app.world_mut()
        .entity_mut(outer)
        .get_mut::<Node>()
        .expect("outer node")
        .flex_shrink = 0.0;
    for _ in 0..5 {
        app.update();
    }
    assert_eq!(node(&app, outer).width, Val::Px(100.0));
    assert_close(
        computed_size(&app, outer).x,
        100.0,
        1.0,
        "defer-to-child outer clamped to the parent extent",
    );
}

#[test]
fn sized_overflow_box_requested_size_is_constrained_to_the_parent() {
    // WP-21-2/C-04: `size = constraints.constrain(requestedSize)` and
    // the child receives the full incoming constraints
    // (`rendering/shifted_box.dart:1113-1116`). An 800 px request in a
    // 100 px parent reports 100 px; growing the parent restores the
    // requested 800 px (the clamp is recomputed, not latched).
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(100.0, 100.0)
            .child(SizedOverflowBox::new(800.0, 50.0).child(Container::new().size_px(200.0, 20.0))),
    );
    let outer = children_of(&app, root)[0];
    let inner = children_of(&app, outer)[0];
    let child = children_of(&app, inner)[0];
    for _ in 0..5 {
        app.update();
    }
    assert_eq!(node(&app, outer).width, Val::Px(100.0));
    assert_eq!(node(&app, outer).height, Val::Px(50.0));
    assert_close(
        computed_size(&app, outer).x,
        100.0,
        1.0,
        "requested 800px clamped to the 100px parent",
    );
    // The inner node carries the full incoming interval (100x100),
    // not the requested 800x50 and not unbounded.
    assert_eq!(node(&app, inner).max_width, Val::Px(100.0));
    assert_eq!(node(&app, inner).max_height, Val::Px(100.0));
    assert_eq!(node(&app, inner).min_width, Val::Px(0.0));
    assert!(
        computed_size(&app, child).x > 100.0,
        "the explicit child still overflows visibly, got {:?}",
        computed_size(&app, child)
    );

    app.world_mut()
        .entity_mut(root)
        .get_mut::<Node>()
        .expect("root node")
        .width = Val::Px(1000.0);
    for _ in 0..5 {
        app.update();
    }
    assert_eq!(node(&app, outer).width, Val::Px(800.0));
    assert_close(
        computed_size(&app, outer).x,
        800.0,
        1.0,
        "growing the parent restores the requested size",
    );
    assert_eq!(node(&app, inner).max_width, Val::Px(1000.0));
}

#[test]
fn unconstrained_box_constrained_axis_bounds_the_inner_and_caps_the_outer() {
    // WP-21-2/C-05: `constrainedAxis: horizontal` retains the width
    // interval on the inner node and frees the height
    // (`_axisToTransform`, `widgets/basic.dart:3218-3233`); the outer
    // extent is `constrain(child)` (`rendering/shifted_box.dart:937`).
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(100.0, 100.0)
            .align_items(AlignItems::FlexStart)
            .child(
                UnconstrainedBox::new()
                    .constrained_axis(Some(Axis::Horizontal))
                    .child(Container::new().size_px(200.0, 40.0)),
            ),
    );
    let outer = children_of(&app, root)[0];
    let inner = children_of(&app, outer)[0];
    let child = children_of(&app, inner)[0];
    for _ in 0..5 {
        app.update();
    }
    let inner_node = node(&app, inner);
    assert_eq!(inner_node.max_width, Val::Px(100.0), "retained width bound");
    assert_eq!(inner_node.min_width, Val::Px(0.0), "retained width minimum");
    assert_eq!(inner_node.max_height, Val::Auto, "height is freed");
    assert_eq!(inner_node.min_height, Val::Px(0.0));
    assert!(
        computed_size(&app, outer).x <= 101.0,
        "outer reports at most the parent width, got {:?}",
        computed_size(&app, outer)
    );
    assert!(
        computed_size(&app, child).x > 100.0,
        "the explicit child keeps its pixels and overflows, got {:?}",
        computed_size(&app, child)
    );
}

#[test]
fn unconstrained_box_without_axis_frees_both_axes_and_caps_the_outer() {
    // WP-21-2/C-05: with no constrained axis the inner node is
    // unbounded on both axes, but the outer box still reports
    // `constrain(child)` — 100 px in a 100 px parent, not the child's
    // natural 200 px.
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(100.0, 100.0)
            .align_items(AlignItems::FlexStart)
            .child(UnconstrainedBox::new().child(Container::new().size_px(200.0, 40.0))),
    );
    let outer = children_of(&app, root)[0];
    let inner = children_of(&app, outer)[0];
    for _ in 0..5 {
        app.update();
    }
    assert_eq!(node(&app, inner).max_width, Val::Auto);
    assert_eq!(node(&app, inner).max_height, Val::Auto);
    assert_close(
        computed_size(&app, outer).x,
        100.0,
        1.0,
        "outer clamped to the parent extent while the child overflows",
    );
}

#[test]
fn unconstrained_box_clip_builder_clips_the_root() {
    // WP-21-2/C-05: Flutter's `clipBehavior` (default `Clip.none`);
    // `clip(true)` is the hard-edge clip Bevy can express.
    let mut app = test_app();
    let clipped = spawn_root(&mut app, UnconstrainedBox::new().clip(true));
    assert_eq!(node(&app, clipped).overflow, Overflow::clip());
    let visible = spawn_root(&mut app, UnconstrainedBox::new());
    assert_eq!(node(&app, visible).overflow, Overflow::visible());
}

#[test]
fn constraints_transform_box_width_unconstrained_preset() {
    // WP-21-2/C-05: Flutter's `widthUnconstrained` preset
    // (`widgets/basic.dart:3012`) removes the width constraints and
    // retains the height interval on the inner node.
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(100.0, 100.0)
            .align_items(AlignItems::FlexStart)
            .child(
                ConstraintsTransformBox::width_unconstrained()
                    .child(Container::new().size_px(200.0, 40.0)),
            ),
    );
    let outer = children_of(&app, root)[0];
    let inner = children_of(&app, outer)[0];
    let marker = component_of::<ConstraintsTransformBoxNode>(&app, outer);
    assert_eq!(
        (marker.transform)(BoxConstraints::new(10.0, 100.0, 20.0, 200.0)),
        BoxConstraints::new(0.0, f32::INFINITY, 20.0, 200.0),
        "widthUnconstrained keeps only the height bounds (`widgets/basic.dart:3012`)"
    );
    for _ in 0..5 {
        app.update();
    }
    let inner_node = node(&app, inner);
    assert_eq!(inner_node.max_width, Val::Auto, "width constraints removed");
    assert_eq!(inner_node.min_width, Val::Px(0.0));
    assert_eq!(inner_node.max_height, Val::Px(100.0), "height retained");
    assert!(
        computed_size(&app, outer).x <= 101.0,
        "outer reports at most the parent width, got {:?}",
        computed_size(&app, outer)
    );
}

#[test]
fn constraints_transform_box_custom_transform_and_clip() {
    // WP-21-2/C-05: a custom closure (`minWidth: 50`) prices the
    // inner node, and `clip(true)` hard-clips the root like Flutter's
    // `Clip.hardEdge` (`rendering/shifted_box.dart:929-937`).
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(100.0, 100.0)
            .align_items(AlignItems::FlexStart)
            .child(
                ConstraintsTransformBox::new(|constraints| {
                    constraints.copy_with(Some(50.0), None, None, None)
                })
                .clip(true)
                .child(Container::new().size_px(10.0, 10.0)),
            ),
    );
    let outer = children_of(&app, root)[0];
    let inner = children_of(&app, outer)[0];
    assert_eq!(node(&app, outer).overflow, Overflow::clip());
    for _ in 0..5 {
        app.update();
    }
    assert_eq!(node(&app, inner).min_width, Val::Px(50.0));
    assert_eq!(
        node(&app, inner).max_width,
        Val::Px(100.0),
        "the untouched maximum still comes from the incoming interval"
    );
}

#[test]
fn grid_child_aspect_ratio_stamps_only_unstamped_children() {
    let mut app = test_app();
    let grid = spawn_root(
        &mut app,
        Grid::new(2)
            .child_aspect_ratio(2.0)
            .child(Container::new().size_px(10.0, 10.0))
            .child(AspectRatio::new(1.5).child(Container::new())),
    );
    let cells = children_of(&app, grid);
    assert_eq!(cells.len(), 2);
    assert_eq!(node(&app, cells[0]).aspect_ratio, Some(2.0));
    assert_eq!(
        node(&app, cells[1]).aspect_ratio,
        Some(1.5),
        "an explicit child ratio is preserved"
    );
}

#[test]
fn grid_main_axis_extent_spawns_fixed_pixel_rows() {
    let mut app = test_app();
    let grid = spawn_root(
        &mut app,
        Grid::new(2)
            .main_axis_extent(40.0)
            .child(Container::new())
            .child(Container::new())
            .child(Container::new())
            .child(Container::new()),
    );
    assert_eq!(
        node(&app, grid).grid_template_rows,
        vec![RepeatedGridTrack::px(2_u16, 40.0)]
    );
    assert_eq!(node(&app, grid).display, Display::Grid);
}

#[test]
fn grid_max_cross_axis_extent_recounts_columns_after_resize() {
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new().size_px(300.0, 200.0).child(
            Grid::new(1)
                .max_cross_axis_extent(100.0)
                .w_full()
                .child(Container::new().h_px(10.0))
                .child(Container::new().h_px(10.0))
                .child(Container::new().h_px(10.0))
                .child(Container::new().h_px(10.0))
                .child(Container::new().h_px(10.0))
                .child(Container::new().h_px(10.0)),
        ),
    );
    let grid = children_of(&app, root)[0];
    for _ in 0..4 {
        app.update();
    }
    assert_eq!(
        node(&app, grid).grid_template_columns,
        vec![RepeatedGridTrack::flex(3_u16, 1.0)],
        "300px at 100px max extent is three columns"
    );

    app.world_mut()
        .entity_mut(root)
        .get_mut::<Node>()
        .expect("root node")
        .width = Val::Px(210.0);
    for _ in 0..4 {
        app.update();
    }
    assert_eq!(
        node(&app, grid).grid_template_columns,
        vec![RepeatedGridTrack::flex(3_u16, 1.0)],
        "210px at 100px max extent is three columns (ceil, \
         `rendering/sliver_grid.dart:504-508`): two 105px tiles would \
         violate the 100px maximum"
    );
}

#[test]
fn grid_default_ratio_is_one_and_main_axis_extent_suppresses_the_stamp() {
    // Flutter's `childAspectRatio` defaults to `1.0`
    // (`rendering/sliver_grid.dart:353`): `Grid::new` stamps the
    // default onto children without a ratio of their own, and a set
    // `mainAxisExtent` suppresses the stamp entirely because the
    // tile height is `mainAxisExtent ?? cross / ratio`
    // (`sliver_grid.dart:399`, WP-11/C20, re-audit C12).
    let mut app = test_app();
    let grid = spawn_root(
        &mut app,
        Grid::new(2)
            .child(Container::new())
            .child(AspectRatio::new(1.5).child(Container::new())),
    );
    let cells = children_of(&app, grid);
    assert_eq!(cells.len(), 2);
    assert_eq!(
        node(&app, cells[0]).aspect_ratio,
        Some(1.0),
        "the Flutter default ratio is stamped"
    );
    assert_eq!(
        node(&app, cells[1]).aspect_ratio,
        Some(1.5),
        "an explicit child ratio is preserved"
    );
    assert_eq!(
        component_of::<GridNode>(&app, grid).child_aspect_ratio,
        None,
        "no explicit ratio is recorded for the default stamp"
    );

    let mut app = test_app();
    let grid = spawn_root(
        &mut app,
        Grid::new(2)
            .main_axis_extent(40.0)
            .child_aspect_ratio(2.0)
            .child(Container::new()),
    );
    let cells = children_of(&app, grid);
    assert_eq!(
        node(&app, cells[0]).aspect_ratio,
        None,
        "main_axis_extent takes precedence: no ratio stamp at all"
    );
    let marker = component_of::<GridNode>(&app, grid);
    assert_eq!(marker.child_aspect_ratio, Some(2.0));
    assert_eq!(marker.main_axis_extent, Some(40.0));
}

#[test]
fn grid_spacing_builders_write_the_axis_gaps() {
    // `mainAxisSpacing` is the between-rows gap and
    // `crossAxisSpacing` the between-columns gap
    // (`rendering/sliver_grid.dart:349-351`).
    let mut app = test_app();
    let grid = spawn_root(
        &mut app,
        Grid::new(2)
            .main_axis_spacing(10.0)
            .cross_axis_spacing(20.0),
    );
    assert_eq!(node(&app, grid).row_gap, Val::Px(10.0));
    assert_eq!(node(&app, grid).column_gap, Val::Px(20.0));
}

#[test]
fn grid_explicit_ratio_writes_tight_pixel_rows_real_layout() {
    // WP-11/C20: with an explicit ratio the runtime derives pixel row
    // tracks from the measured width — 400px over 2 columns at ratio
    // 2.0 gives 200px tiles 100px high (`sliver_grid.dart:396-403`) —
    // and tightens the child height to the tile, overriding the
    // explicit 10px child height like Flutter's tight tile constraints.
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new().size_px(400.0, 600.0).child(
            Grid::new(2)
                .w_full()
                .child_aspect_ratio(2.0)
                .child(Container::new().h_px(10.0))
                .child(Container::new().h_px(10.0))
                .child(Container::new().h_px(10.0))
                .child(Container::new().h_px(10.0)),
        ),
    );
    let grid = children_of(&app, root)[0];
    let cells = children_of(&app, grid);
    for _ in 0..5 {
        app.update();
    }
    assert_eq!(
        node(&app, grid).grid_template_rows,
        vec![RepeatedGridTrack::px(2_u16, 100.0)],
        "two rows of 100px tiles derived from width and ratio"
    );
    for cell in &cells {
        assert_close(computed_size(&app, *cell).x, 200.0, 1.0, "tile width");
        assert_close(
            computed_size(&app, *cell).y,
            100.0,
            1.0,
            "explicit 10px child height overridden by the tight tile height",
        );
    }
}

#[test]
fn grid_explicit_ratio_tracks_account_for_the_cross_axis_gap_real_layout() {
    // WP-11/C20: the tile cross extent subtracts the column gaps
    // before splitting — (400 - 20) / 2 / 2 = 95px row tracks
    // (`sliver_grid.dart:396-399`).
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new().size_px(400.0, 600.0).child(
            Grid::new(2)
                .w_full()
                .cross_axis_spacing(20.0)
                .child_aspect_ratio(2.0)
                .child(Container::new())
                .child(Container::new()),
        ),
    );
    let grid = children_of(&app, root)[0];
    for _ in 0..5 {
        app.update();
    }
    assert_eq!(
        node(&app, grid).grid_template_rows,
        vec![RepeatedGridTrack::px(1_u16, 95.0)],
        "one row of 95px tiles after the 20px cross-axis gap"
    );
}

#[test]
fn grid_default_ratio_makes_auto_children_square_real_layout() {
    // WP-11/C20: the Flutter default ratio `1.0` (`sliver_grid.dart:353`)
    // stamps onto auto children at spawn, so a 400px/2-column grid
    // yields 200x200 tiles without any explicit ratio setter.
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(400.0, 600.0)
            // Keep the grid at its natural height: the default cross
            // stretch would stretch it (and its auto row) to the
            // parent's full 600px instead of the square tile row.
            .align_items(AlignItems::FlexStart)
            .child(
                Grid::new(2)
                    .w_full()
                    .child(Container::new())
                    .child(Container::new()),
            ),
    );
    let grid = children_of(&app, root)[0];
    let cells = children_of(&app, grid);
    for _ in 0..5 {
        app.update();
    }
    for cell in &cells {
        assert_close(computed_size(&app, *cell).x, 200.0, 1.0, "tile width");
        assert_close(
            computed_size(&app, *cell).y,
            200.0,
            1.0,
            "square tile from the default 1.0 ratio stamp",
        );
    }
}
