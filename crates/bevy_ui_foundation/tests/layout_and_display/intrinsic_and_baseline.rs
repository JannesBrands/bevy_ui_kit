//! `IntrinsicWidth`/`IntrinsicHeight` and `Baseline`/`IgnoreBaseline`
//! layout tests (WP-27-1/C-L20).
//!
//! Flutter references: `widgets/intrinsic_width_test.dart`
//! (`Intrinsic stepWidth, stepHeight`: a 100x50 child stays 100x50
//! with no steps and with 0.0 steps), `rendering/proxy_box.dart`
//! (`RenderIntrinsicWidth`/`RenderIntrinsicHeight` tight
//! `min == max` child constraints and step snapping),
//! `widgets/baseline_test.dart` (`Baseline - position test`: a
//! 100x100 child with its baseline 75 below its top inside
//! `Baseline(baseline: 175)` makes a 100x200 box), and
//! `rendering/baseline_test.dart` (the flex baseline control numbers
//! and the `RenderIgnoreBaseline` case). The runtime passes run in
//! `UiSystems::PostLayout`, so every app assertion updates until
//! the stamps and the following layout passes have settled.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::drop_non_drop,
    clippy::assert_is_empty,
    clippy::too_many_lines,
    clippy::panic
)]

use bevy::app::App;
use bevy::asset::Handle;
use bevy::ecs::entity::Entity;
use bevy::text::TextLayoutInfo;
use bevy::ui::{AlignSelf, ComputedNode, Node, Overflow, Val};
use bevy_ui_foundation::layout::{BaselineNode, FlexBaselineNode, IntrinsicAxis, IntrinsicNode};
use bevy_ui_foundation::prelude::*;

use super::common::{
    assert_close, children_of, computed_size, global_centre, node, px, spawn_root, test_app_with_ui,
};

fn only_child(app: &App, parent: Entity) -> Entity {
    let children = children_of(app, parent);
    assert_eq!(children.len(), 1, "expected exactly one child");
    children[0]
}

fn settle(app: &mut App) {
    for _ in 0..6 {
        app.update();
    }
}

/// Real-layout app plus a loaded font handle (the foundation
/// feature set has no embedded default font — the same recipe as
/// the text-layout-metrics suite).
fn font_test_app() -> (App, Handle<bevy::text::Font>) {
    let mut app = test_app_with_ui();
    let font = app
        .world_mut()
        .resource_mut::<bevy::asset::Assets<bevy::text::Font>>()
        .add(bevy::text::Font::from_bytes(
            include_bytes!("../../../../assets/fonts/Roboto-Regular.ttf").to_vec(),
        ));
    (app, font)
}

/// The child's top edge relative to the parent's top edge, from
/// the real layout pass (global centres and border-box sizes).
fn top_offset(app: &App, parent: Entity, child: Entity) -> f32 {
    let centre_diff = global_centre(app, child).y - global_centre(app, parent).y;
    computed_size(app, parent)
        .y
        .mul_add(0.5, computed_size(app, child).y.mul_add(-0.5, centre_diff))
}

/// The global Y of the first text line's baseline on `text`,
/// extracted from the shaped glyphs the way the runtime pass does
/// (parley glyph origin = baseline point).
fn text_baseline_global_y(app: &App, text: Entity) -> f32 {
    let world = app.world();
    let layout = world
        .entity(text)
        .get::<TextLayoutInfo>()
        .expect("text layout");
    let glyph = layout
        .glyphs
        .iter()
        .min_by_key(|glyph| glyph.line_index)
        .expect("shaped glyph");
    let size = glyph.atlas_info.rect.size();
    let baseline_physical =
        f32::mul_add(size.y, -0.5, glyph.position.y) - glyph.atlas_info.offset.y;
    let scale = world
        .entity(text)
        .get::<ComputedNode>()
        .expect("laid-out text")
        .inverse_scale_factor();
    let top = computed_size(app, text)
        .y
        .mul_add(-0.5, global_centre(app, text).y);
    f32::mul_add(baseline_physical, scale, top)
}

#[test]
fn intrinsic_width_sizes_to_child_and_steps_up() {
    // `intrinsic_width_test.dart` › `Intrinsic stepWidth,
    // stepHeight`: a 100x50 child measures 100x50 with no steps
    // and with 0.0 steps; positive steps snap up (16 -> 112x64
    // here, `(100/16).ceil()*16` and `(50/16).ceil()*16`).
    for (step_width, step_height, expected_w, expected_h) in [
        (None, None, 100.0, 50.0),
        (Some(0.0), Some(0.0), 100.0, 50.0),
        (Some(16.0), None, 112.0, 50.0),
        (Some(16.0), Some(16.0), 112.0, 64.0),
    ] {
        let mut app = test_app_with_ui();
        let mut widget = IntrinsicWidth::new();
        if let Some(step) = step_width {
            widget = widget.step_width(step);
        }
        if let Some(step) = step_height {
            widget = widget.step_height(step);
        }
        let root = spawn_root(
            &mut app,
            Container::new()
                .size_px(800.0, 600.0)
                .align_items(bevy::ui::AlignItems::FlexStart)
                .child(widget.child(Container::new().size_px(100.0, 50.0))),
        );
        let outer = only_child(&app, root);
        let inner = only_child(&app, outer);
        settle(&mut app);

        let outer_size = computed_size(&app, outer);
        assert_close(outer_size.x, expected_w, 1.0, "intrinsic outer width");
        assert_close(outer_size.y, expected_h, 1.0, "intrinsic outer height");

        // The tight stamp: min == max on the tightened axes
        // (Flutter's `computeMinIntrinsicWidth` returns the max).
        let inner_node = node(&app, inner);
        assert_close(
            px(inner_node.min_width),
            expected_w,
            1.0,
            "probe tight min width",
        );
        assert_close(
            px(inner_node.max_width),
            expected_w,
            1.0,
            "probe tight max width",
        );
        let marker = app
            .world()
            .entity(outer)
            .get::<IntrinsicNode>()
            .expect("intrinsic marker");
        assert_eq!(marker.axis, IntrinsicAxis::Width);
    }
}

#[test]
fn intrinsic_width_tight_incoming_wins_and_explicit_outer_stands() {
    // A tight incoming width clamps the stepped target
    // (`tighten` into the incoming interval,
    // `proxy_box.dart:726-734`): `SizedBox(width: 80)` around the
    // intrinsic box keeps the outer width at 80.
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        SizedBox::from_size(80.0, 600.0)
            .child(IntrinsicWidth::new().child(Container::new().size_px(100.0, 50.0))),
    );
    let outer = only_child(&app, root);
    settle(&mut app);
    assert_close(
        computed_size(&app, outer).x,
        80.0,
        1.0,
        "tight incoming width wins",
    );

    // An explicit outer size is authoritative and never rewritten
    // (the runtime records no fill on that axis).
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(bevy::ui::AlignItems::FlexStart)
            .child(
                IntrinsicWidth::new()
                    .size_px(200.0, 50.0)
                    .child(Container::new().size_px(100.0, 50.0)),
            ),
    );
    let outer = only_child(&app, root);
    settle(&mut app);
    assert_close(
        computed_size(&app, outer).x,
        200.0,
        1.0,
        "explicit outer width stands",
    );
    let marker = app
        .world()
        .entity(outer)
        .get::<IntrinsicNode>()
        .expect("intrinsic marker");
    assert!(marker.applied_width.is_none(), "no runtime fill recorded");
    assert!(marker.applied_height.is_none(), "no runtime fill recorded");
}

#[test]
fn intrinsic_height_gives_row_children_the_tallest_height() {
    // `widgets/basic.dart` › `IntrinsicHeight`: putting a `Row`
    // inside an `IntrinsicHeight` allows all `Row` children to be
    // as tall as the tallest child — with `CrossAxisAlignment
    // .stretch` both children settle at the tallest height (70).
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(bevy::ui::AlignItems::FlexStart)
            .child(
                IntrinsicHeight::new().child(
                    Row::new()
                        .cross_axis_alignment(CrossAxisAlignment::Stretch)
                        .child(Container::new().child(Container::new().size_px(50.0, 30.0)))
                        .child(Container::new().child(Container::new().size_px(50.0, 70.0))),
                ),
            ),
    );
    let outer = only_child(&app, root);
    let inner = only_child(&app, outer);
    let row = only_child(&app, inner);
    let kids = children_of(&app, row);
    settle(&mut app);

    assert_close(
        computed_size(&app, outer).y,
        70.0,
        1.0,
        "intrinsic height outer height",
    );
    for kid in kids {
        assert_close(
            computed_size(&app, kid).y,
            70.0,
            1.0,
            "stretched row child height",
        );
    }
    let marker = app
        .world()
        .entity(outer)
        .get::<IntrinsicNode>()
        .expect("intrinsic marker");
    assert_eq!(marker.axis, IntrinsicAxis::Height);
}

#[test]
fn intrinsic_height_keeps_the_width_of_a_filling_row_stable() {
    // `IntrinsicHeight` passes the incoming width on to its child
    // (`proxy_box.dart:797-843`), so a `MainAxisSize.max` row fills it.
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Column::new()
            .size_px(300.0, 200.0)
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .child(
                IntrinsicHeight::new().padding(4.0).child(
                    Row::new()
                        .child(Container::new().size_px(70.0, 40.0))
                        .child(Container::new().size_px(70.0, 70.0)),
                ),
            ),
    );
    let outer = only_child(&app, root);
    let row = only_child(&app, only_child(&app, outer));
    settle(&mut app);
    for _ in 0..3 {
        app.update();
        assert_close(computed_size(&app, outer).x, 300.0, 1.0, "box width");
        assert_close(computed_size(&app, row).x, 292.0, 1.0, "row width");
    }
}

#[test]
fn intrinsic_height_shrink_wraps_expanding_column() {
    // The documented use case: under unbounded height a
    // `MainAxisSize.max` `Column` would expand forever; inside
    // `IntrinsicHeight` it sizes to its content height (40 + 30).
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new().child(
            IntrinsicHeight::new().child(
                Column::new()
                    .main_axis_size(MainAxisSize::Max)
                    .child(Container::new().size_px(60.0, 40.0))
                    .child(Container::new().size_px(60.0, 30.0)),
            ),
        ),
    );
    let outer = only_child(&app, root);
    settle(&mut app);
    assert_close(
        computed_size(&app, outer).y,
        70.0,
        1.0,
        "expanding column shrink-wraps to content height",
    );
}

#[test]
fn intrinsic_marker_retune_restepps_on_the_next_pass() {
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(bevy::ui::AlignItems::FlexStart)
            .child(
                IntrinsicWidth::new()
                    .step_width(16.0)
                    .child(Container::new().size_px(100.0, 50.0)),
            ),
    );
    let outer = only_child(&app, root);
    settle(&mut app);
    assert_close(computed_size(&app, outer).x, 112.0, 1.0, "stepped width");

    // RenderIntrinsicWidth.stepWidth is a live property
    // (`proxy_box.dart:655-662`): retuning re-prices without a
    // respawn.
    app.world_mut()
        .entity_mut(outer)
        .get_mut::<IntrinsicNode>()
        .expect("intrinsic marker")
        .step_width = Some(8.0);
    settle(&mut app);
    assert_close(
        computed_size(&app, outer).x,
        104.0,
        1.0,
        "retuned step width (100 -> 104 at step 8)",
    );
}

#[test]
fn baseline_without_text_uses_the_child_bottom() {
    // `RenderBaseline._computeSizes`: `childBaseline ?? childSize
    // .height` (`shifted_box.dart:1578`) — a 50-tall box at
    // baseline 80 shifts down 30 and the box is 80 tall.
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(bevy::ui::AlignItems::FlexStart)
            .child(
                Baseline::new(80.0, TextBaseline::Alphabetic)
                    .child(Container::new().size_px(100.0, 50.0)),
            ),
    );
    let outer = only_child(&app, root);
    let child = only_child(&app, outer);
    settle(&mut app);

    assert_close(
        computed_size(&app, outer).y,
        80.0,
        1.0,
        "baseline box height",
    );
    assert_close(top_offset(&app, outer, child), 30.0, 1.5, "child shift");
    assert_close(
        px(node(&app, child).margin.top),
        30.0,
        1.0,
        "margin-top stamp",
    );

    // A baseline above the child's bottom shifts it up past the
    // box top (negative top, `shifted_box.dart:1580`).
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(bevy::ui::AlignItems::FlexStart)
            .child(
                Baseline::new(10.0, TextBaseline::Alphabetic)
                    .child(Container::new().size_px(100.0, 100.0)),
            ),
    );
    let outer = only_child(&app, root);
    let child = only_child(&app, outer);
    settle(&mut app);
    assert_close(
        computed_size(&app, outer).y,
        10.0,
        1.5,
        "up-shifted baseline box height",
    );
    assert_close(
        top_offset(&app, outer, child),
        -90.0,
        1.5,
        "child overflows the top by 90",
    );
}

#[test]
fn baseline_stamp_preserves_the_host_base_margin() {
    // The stamp adopts the child's existing margin-top as its
    // base: a host 5px margin plus the 30px shift reads as a
    // 35px margin-top on the child.
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(bevy::ui::AlignItems::FlexStart)
            .child(
                Baseline::new(80.0, TextBaseline::Alphabetic)
                    .child(Container::new().size_px(100.0, 50.0)),
            ),
    );
    let outer = only_child(&app, root);
    let child = only_child(&app, outer);
    app.world_mut()
        .entity_mut(child)
        .get_mut::<Node>()
        .expect("child node")
        .margin
        .top = Val::Px(5.0);
    settle(&mut app);

    assert_close(
        px(node(&app, child).margin.top),
        35.0,
        1.0,
        "host base margin preserved under the stamp",
    );
    let marker = app
        .world()
        .entity(outer)
        .get::<BaselineNode>()
        .expect("baseline marker");
    assert_eq!(marker.base_margin_top, Some(5.0));
}

#[test]
fn baseline_aligns_two_text_sizes_in_a_row() {
    // `baseline_test.dart` › `Baseline - position test` shape:
    // both texts land with their baseline exactly `baseline`
    // below their `Baseline` box top, at two font sizes.
    let (mut app, font) = font_test_app();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(bevy::ui::AlignItems::FlexStart)
            .child(
                Row::new()
                    .cross_axis_alignment(CrossAxisAlignment::Start)
                    .child(
                        Baseline::new(40.0, TextBaseline::Alphabetic)
                            .child(UiText::new("Ag").font(font.clone()).size(16.0)),
                    )
                    .child(
                        Baseline::new(40.0, TextBaseline::Alphabetic)
                            .child(UiText::new("Ag").font(font).size(32.0)),
                    ),
            ),
    );
    let row = only_child(&app, root);
    let boxes = children_of(&app, row);
    let small_text = only_child(&app, boxes[0]);
    let big_text = only_child(&app, boxes[1]);
    settle(&mut app);

    for (baseline_box, text) in [(boxes[0], small_text), (boxes[1], big_text)] {
        let box_top = computed_size(&app, baseline_box)
            .y
            .mul_add(-0.5, global_centre(&app, baseline_box).y);
        let baseline_y = text_baseline_global_y(&app, text);
        assert_close(
            baseline_y - box_top,
            40.0,
            1.5,
            "text baseline sits 40px below the Baseline box top",
        );
    }
    // The larger text has the deeper baseline distance, so its
    // shift (margin-top stamp) is smaller.
    let small_margin = px(node(&app, small_text).margin.top);
    let big_margin = px(node(&app, big_text).margin.top);
    assert!(
        big_margin < small_margin,
        "bigger text needs the smaller shift ({big_margin} < {small_margin})"
    );
    assert_eq!(node(&app, boxes[0]).overflow, Overflow::visible());
}

#[test]
fn flex_baseline_row_aligns_text_baselines() {
    // `rendering/baseline_test.dart` control test: in a
    // baseline-aligned flex the 32pt child's baseline distance
    // (24 in the FlutterTest numbers) meets the 128pt child's
    // (96), shifting the small child down by the difference.
    let (mut app, font) = font_test_app();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(bevy::ui::AlignItems::FlexStart)
            .child(
                Row::new()
                    .cross_axis_alignment(CrossAxisAlignment::Baseline)
                    .text_baseline(TextBaseline::Alphabetic)
                    .child(UiText::new("Ag").font(font.clone()).size(32.0))
                    .child(UiText::new("Ag").font(font).size(16.0)),
            ),
    );
    let row = only_child(&app, root);
    let kids = children_of(&app, row);
    settle(&mut app);

    let big_y = text_baseline_global_y(&app, kids[0]);
    let small_y = text_baseline_global_y(&app, kids[1]);
    assert_close(small_y, big_y, 1.5, "shared flex baseline");
    assert!(
        top_offset(&app, row, kids[1]) > top_offset(&app, row, kids[0]) + 2.0,
        "the small text is shifted down to the shared baseline"
    );
    assert!(
        app.world()
            .entity(kids[1])
            .get::<FlexBaselineNode>()
            .is_some(),
        "the small child carries a baseline margin stamp"
    );
}

#[test]
fn ignore_baseline_pins_to_the_cross_start_in_a_baseline_row() {
    // `rendering/baseline_test.dart` › `RenderFlex and
    // RenderIgnoreBaseline (with ignored baseline)`: both
    // children sit at dy = 0 — the ignored one by the marker,
    // the other because nothing is left to align its baseline
    // to.
    let (mut app, font) = font_test_app();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(bevy::ui::AlignItems::FlexStart)
            .child(
                Row::new()
                    .cross_axis_alignment(CrossAxisAlignment::Baseline)
                    .text_baseline(TextBaseline::Alphabetic)
                    .child(
                        IgnoreBaseline::new()
                            .child(UiText::new("Ag").font(font.clone()).size(32.0)),
                    )
                    .child(UiText::new("Ag").font(font).size(16.0)),
            ),
    );
    let row = only_child(&app, root);
    let kids = children_of(&app, row);
    let ignored_text = only_child(&app, kids[0]);
    settle(&mut app);

    assert_eq!(
        node(&app, kids[0]).align_self,
        AlignSelf::FlexStart,
        "ignored item pinned to the cross start"
    );
    assert_close(
        top_offset(&app, row, kids[0]),
        0.0,
        1.5,
        "ignored item at the row top",
    );
    assert_close(
        top_offset(&app, row, ignored_text),
        0.0,
        1.5,
        "ignored text at the row top",
    );
    assert_close(
        top_offset(&app, row, kids[1]),
        0.0,
        1.5,
        "unmatched baseline child at the row top",
    );

    // Outside a baseline-aligned container the marker is inert:
    // no align_self pin is stamped.
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .child(IgnoreBaseline::new().child(Container::new().size_px(40.0, 40.0))),
    );
    let outer = only_child(&app, root);
    settle(&mut app);
    assert_eq!(
        node(&app, outer).align_self,
        AlignSelf::Auto,
        "no pin outside a baseline row"
    );
}
