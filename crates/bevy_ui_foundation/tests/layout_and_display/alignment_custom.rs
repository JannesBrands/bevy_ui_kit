//! Continuous alignment, `Align` expand, and `Container` branch tests
//! (WP-7: C02/C15/C24).
//!
//! Flutter references are the `painting/alignment.dart`,
//! `rendering/shifted_box.dart`, and `widgets/container.dart` sources
//! noted per test. The align runtime pass runs in
//! `UiSystems::PostLayout`, so every app assertion updates until the
//! runtime write and the following layout pass have settled.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::drop_non_drop,
    clippy::assert_is_empty,
    clippy::too_many_lines,
    clippy::panic
)]

use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy::ui::{AlignItems, JustifyContent, Overflow, PositionType, Val};
use bevy_ui_foundation::layout::BoxConstraints;
use bevy_ui_foundation::prelude::*;

use super::common::{
    assert_close, assert_point_close, children_of, computed_size, global_centre, node, px,
    spawn_root, test_app, test_app_with_ui,
};

fn only_child(app: &bevy::app::App, parent: Entity) -> Entity {
    let children = children_of(app, parent);
    assert_eq!(children.len(), 1, "expected exactly one child");
    children[0]
}

#[test]
fn alignment_factors_match_flutter_constants() {
    // `painting/alignment.dart:346-370`: the nine named alignments are
    // the (±1, ±1) corners/edges and the center; `Alignment(x, y)`
    // carries arbitrary factors (line 317).
    assert_eq!(Alignment::TopLeft.factors(), Vec2::new(-1.0, -1.0));
    assert_eq!(Alignment::TopCenter.factors(), Vec2::new(0.0, -1.0));
    assert_eq!(Alignment::CenterLeft.factors(), Vec2::new(-1.0, 0.0));
    assert_eq!(Alignment::Center.factors(), Vec2::new(0.0, 0.0));
    assert_eq!(Alignment::CenterRight.factors(), Vec2::new(1.0, 0.0));
    assert_eq!(Alignment::BottomRight.factors(), Vec2::new(1.0, 1.0));
    assert_eq!(
        Alignment::custom(0.2, 0.6).factors(),
        Vec2::new(0.2, 0.6),
        "continuous factors pass through unchanged"
    );
}

#[test]
fn along_offset_interpolates_and_extrapolates() {
    // `RenderAligningShiftedBox.alignChild`
    // (`rendering/shifted_box.dart:370`) places the child at
    // `resolvedAlignment.alongOffset(size - child.size)`, and
    // `alongOffset` (`painting/alignment.dart:421-425`) is
    // `delta * (factor + 1) / 2` per axis.
    let container = Vec2::new(200.0, 100.0);
    let child = Vec2::new(50.0, 50.0);

    let offset = Alignment::custom(0.2, 0.6).along_offset(container, child);
    assert_close(offset.x, 90.0, 0.01, "custom x offset = 150 * 1.2 / 2");
    assert_close(offset.y, 40.0, 0.01, "custom y offset = 50 * 1.6 / 2");

    assert_eq!(
        Alignment::TopLeft.along_offset(container, child),
        Vec2::new(0.0, 0.0)
    );
    assert_eq!(
        Alignment::Center.along_offset(container, child),
        Vec2::new(75.0, 25.0)
    );
    assert_eq!(
        Alignment::BottomRight.along_offset(container, child),
        Vec2::new(150.0, 50.0)
    );

    // Extrapolation outside -1..=1 (documented on `Alignment.x/y`,
    // `painting/alignment.dart:321-333`).
    assert_eq!(
        Alignment::custom(2.0, -2.0).along_offset(container, child),
        Vec2::new(225.0, -25.0)
    );
}

#[test]
fn directional_custom_mirrors_x_under_rtl() {
    // `AlignmentDirectional(x, y)` measures x from the start edge, so
    // resolving under RTL mirrors it (`resolve` in
    // `painting/alignment.dart`).
    let directional = AlignmentDirectional::custom(0.2, 0.6);
    assert_eq!(
        directional.resolve(TextDirection::Ltr),
        Alignment::custom(0.2, 0.6)
    );
    assert_eq!(
        directional.resolve(TextDirection::Rtl),
        Alignment::custom(-0.2, 0.6)
    );
}

#[test]
fn discrete_alignments_map_to_physical_start_end() {
    // WP-7/C02: the discrete nine map to physical `Start`/`End`, not
    // flex-relative `FlexStart`/`FlexEnd`, so a reversed flex direction
    // cannot flip a physical alignment (Flutter's `Alignment` never
    // flips; compare `stack_align_items` in `layout/mod.rs`).
    assert_eq!(Alignment::TopLeft.align_items(), AlignItems::Start);
    assert_eq!(Alignment::BottomCenter.align_items(), AlignItems::End);
    assert_eq!(Alignment::Center.align_items(), AlignItems::Center);
    assert_eq!(Alignment::TopLeft.justify_content(), JustifyContent::Start);
    assert_eq!(
        Alignment::BottomRight.justify_content(),
        JustifyContent::End
    );

    // Continuous factors snap to the nearest discrete keyword where a
    // widget maps through Taffy alignment instead of the runtime pass.
    assert_eq!(
        Alignment::custom(0.9, -0.9).align_items(),
        AlignItems::Start
    );
    assert_eq!(
        Alignment::custom(0.9, -0.9).justify_content(),
        JustifyContent::End
    );
    assert_eq!(
        Alignment::custom(0.1, 0.1).align_items(),
        AlignItems::Center
    );
    assert_eq!(
        Alignment::custom(0.1, 0.1).justify_content(),
        JustifyContent::Center
    );
}

#[test]
fn custom_align_positions_child_fractionally() {
    let mut app = test_app_with_ui();

    // `RenderAlign.alignChild` (`rendering/shifted_box.dart:364-371`):
    // `Alignment(0.2, 0.6)` in a 200x100 box around a 50x50 child
    // offsets it by ((200-50) * 1.2 / 2, (100-50) * 1.6 / 2) = (90, 40).
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(200.0, 100.0)
            .align_items(AlignItems::FlexStart)
            .child(
                Align::new(Alignment::custom(0.2, 0.6)).child(Container::new().size_px(50.0, 50.0)),
            ),
    );
    let align = only_child(&app, root);
    let child = only_child(&app, align);

    app.update();
    app.update();
    app.update();
    app.update();

    let align_size = computed_size(&app, align);
    assert_close(align_size.x, 200.0, 1.0, "custom align width fills parent");
    assert_close(align_size.y, 100.0, 1.0, "custom align height fills parent");

    let child_node = node(&app, child);
    assert_eq!(child_node.position_type, PositionType::Absolute);
    assert_close(px(child_node.left), 90.0, 1.0, "custom child left inset");
    assert_close(px(child_node.top), 40.0, 1.0, "custom child top inset");
    assert_eq!(child_node.right, Val::Auto);
    assert_eq!(child_node.bottom, Val::Auto);

    let child_size = computed_size(&app, child);
    assert_close(child_size.x, 50.0, 1.0, "custom child keeps its width");
    assert_close(child_size.y, 50.0, 1.0, "custom child keeps its height");
}

#[test]
fn align_shrink_wraps_a_scrolling_axis() {
    let mut app = test_app_with_ui();

    // `RenderPositionedBox.computeDryLayout`
    // (`rendering/shifted_box.dart:454-456`): an unfactored axis whose
    // incoming maximum is infinite shrink-wraps to the child — a
    // scroll viewport hands infinite maxima (WP-7/C15).
    let mut scroll_y = Container::new()
        .size_px(200.0, 400.0)
        .align_items(AlignItems::FlexStart);
    scroll_y.style_mut().overflow = Overflow::scroll_y();
    let root = spawn_root(
        &mut app,
        scroll_y.child(Align::new(Alignment::TopLeft).child(Container::new().size_px(50.0, 50.0))),
    );
    let align = only_child(&app, root);
    assert_eq!(node(&app, align).height, Val::Percent(100.0));

    app.update();
    app.update();
    app.update();
    app.update();

    assert_eq!(
        node(&app, align).height,
        Val::Auto,
        "the owned 100% height releases under the scroll axis"
    );
    let align_size = computed_size(&app, align);
    assert_close(
        align_size.y,
        50.0,
        1.0,
        "scroll-axis align height is its child",
    );
    assert_close(
        align_size.x,
        200.0,
        1.0,
        "definite width still fills the parent",
    );
}

#[test]
fn center_shrink_wraps_the_flex_parent_main_axis() {
    let mut app = test_app_with_ui();

    // WP-25-8/C-L02: Flutter lays non-flex children out unbounded on
    // the flex parent's main axis (`_constraintsForNonFlexChild`,
    // `rendering/flex.dart:873-891`), so an unfactored `Center` there
    // shrink-wraps its main axis to the child (`RenderAlign`,
    // `rendering/shifted_box.dart:454-456`) while still expanding on
    // the bounded cross axis — even though the `Column` itself fills
    // the definite 600px parent (`MainAxisSize.max`, `flex.dart:1290`).
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(AlignItems::FlexStart)
            .child(
                Column::new()
                    .w_px(800.0)
                    .child(Center::new().child(Container::new().size_px(50.0, 40.0))),
            ),
    );
    let column = only_child(&app, root);
    let center = only_child(&app, column);
    assert_eq!(
        node(&app, center).height,
        Val::Percent(100.0),
        "spawn height is the owned expand fill"
    );

    app.update();
    app.update();
    app.update();

    assert_eq!(
        node(&app, center).height,
        Val::Auto,
        "the owned 100% height releases on the flex main axis"
    );
    let center_size = computed_size(&app, center);
    assert_close(center_size.x, 800.0, 1.0, "cross axis still expands");
    assert_close(center_size.y, 40.0, 1.0, "main axis shrink-wraps the child");

    // The row mirror: width is the unbounded main axis, height the
    // bounded cross axis.
    let row_root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(AlignItems::FlexStart)
            .child(
                Row::new()
                    .h_px(600.0)
                    .child(Center::new().child(Container::new().size_px(50.0, 40.0))),
            ),
    );
    let row = only_child(&app, row_root);
    let row_center = only_child(&app, row);
    app.update();
    app.update();
    app.update();

    assert_eq!(
        node(&app, row_center).width,
        Val::Auto,
        "the owned 100% width releases on the row main axis"
    );
    let row_center_size = computed_size(&app, row_center);
    assert_close(row_center_size.x, 50.0, 1.0, "row main axis shrink-wraps");
    assert_close(
        row_center_size.y,
        600.0,
        1.0,
        "row cross axis still expands",
    );
}

#[test]
fn center_shrink_wraps_flex_main_axis_without_a_definite_parent() {
    let mut app = test_app_with_ui();

    // WP-25-8/C-L02, the report's headline case: no definite ancestor
    // at all, so `parent_probe` yields no effective maximum on either
    // axis and the static spawn `100%` used to stand against the
    // auto-sized `Column`. On the column's main axis the owned fill
    // now releases to `auto` (the height is the child's 40px); the
    // cross axis keeps its `100%`, which Taffy resolves against the
    // auto column's content width — the child's 50px.
    let root = spawn_root(
        &mut app,
        Container::new()
            .child(Column::new().child(Center::new().child(Container::new().size_px(50.0, 40.0)))),
    );
    let column = only_child(&app, root);
    let center = only_child(&app, column);

    app.update();
    app.update();
    app.update();

    assert_eq!(
        node(&app, center).height,
        Val::Auto,
        "main-axis fill released"
    );
    assert_eq!(
        node(&app, center).width,
        Val::Percent(100.0),
        "cross-axis fill is not released"
    );
    let center_size = computed_size(&app, center);
    assert_close(
        center_size.x,
        50.0,
        1.0,
        "cross width is the column content width",
    );
    assert_close(
        center_size.y,
        40.0,
        1.0,
        "main height shrink-wraps the child",
    );
}

#[test]
fn expanded_center_still_fills_the_flex_allocation() {
    let mut app = test_app_with_ui();

    // WP-25-8/C-L02 guard: inside `Expanded` the `Center` is a flex
    // child and receives the tight allocation (`_constraintsForFlexChild`,
    // `rendering/flex.dart:893-924`), not the non-flex unbounded main
    // axis — it keeps expanding to the column's full 800x600.
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(AlignItems::FlexStart)
            .child(Column::new().w_px(800.0).child(
                Expanded::new().child(Center::new().child(Container::new().size_px(50.0, 40.0))),
            )),
    );
    let column = only_child(&app, root);
    let expanded = only_child(&app, column);
    let center = only_child(&app, expanded);

    app.update();
    app.update();
    app.update();
    app.update();

    assert_ne!(
        node(&app, center).height,
        Val::Auto,
        "a tight flex allocation is not released to shrink-wrap"
    );
    let center_size = computed_size(&app, center);
    assert_close(center_size.x, 800.0, 1.0, "expanded center width fills");
    assert_close(center_size.y, 600.0, 1.0, "expanded center height fills");
}

#[test]
fn center_shrink_wraps_through_constrained_box_pass_through() {
    let mut app = test_app_with_ui();

    // WP-25-8/C-L02 + WP-24-2: the `ConstrainedBox` outer/inner pair
    // is a known pass-through (`PassThroughNode`), transparent to
    // flex parent data like Flutter's proxy boxes
    // (`rendering/flex.dart:893-924`), so the column main axis is
    // still unbounded for the `Center` below it — its loose
    // `maxWidth: 800` caps the cross axis, the height shrink-wraps.
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(AlignItems::FlexStart)
            .child(
                Column::new().w_px(800.0).child(
                    ConstrainedBox::new(BoxConstraints::new(0.0, 800.0, 0.0, f32::INFINITY))
                        .child(Center::new().child(Container::new().size_px(50.0, 40.0))),
                ),
            ),
    );
    let column = only_child(&app, root);
    let outer = only_child(&app, column);
    let inner = only_child(&app, outer);
    let center = only_child(&app, inner);

    app.update();
    app.update();
    app.update();
    app.update();

    assert_eq!(
        node(&app, center).height,
        Val::Auto,
        "main-axis fill releases through the pass-through pair"
    );
    let center_size = computed_size(&app, center);
    assert_close(
        center_size.x,
        800.0,
        1.0,
        "cross axis expands to the capped width",
    );
    assert_close(center_size.y, 40.0, 1.0, "main axis shrink-wraps the child");
}

#[test]
fn center_fills_definite_parent_and_centers_child() {
    let mut app = test_app_with_ui();

    // `Center` is `Align` with `Alignment.center`: bounded axes expand
    // to the incoming maximum (WP-7/C15 runtime fill in pixels).
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(200.0, 100.0)
            .align_items(AlignItems::FlexStart)
            .child(Center::new().child(Container::new().size_px(50.0, 50.0))),
    );
    let center = only_child(&app, root);
    let child = only_child(&app, center);

    app.update();
    app.update();
    app.update();

    let center_size = computed_size(&app, center);
    assert_close(center_size.x, 200.0, 1.0, "center width fills parent");
    assert_close(center_size.y, 100.0, 1.0, "center height fills parent");
    assert_point_close(
        global_centre(&app, child),
        global_centre(&app, root),
        1.0,
        "centered child shares the parent centre",
    );
}

#[test]
fn naked_container_expands_in_definite_parent() {
    let mut app = test_app_with_ui();

    // WP-7/C24 (`widgets/container.dart:390-395`): a childless
    // container takes the expand branch regardless of decoration.
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(200.0, 100.0)
            .align_items(AlignItems::FlexStart)
            .child(Container::new()),
    );
    let naked = only_child(&app, root);
    assert_eq!(node(&app, naked).width, Val::Percent(100.0));
    assert_eq!(node(&app, naked).height, Val::Percent(100.0));

    app.update();
    app.update();

    let size = computed_size(&app, naked);
    assert_close(size.x, 200.0, 1.0, "naked container width");
    assert_close(size.y, 100.0, 1.0, "naked container height");
}

#[test]
fn aligned_childless_container_shrink_wraps_unbounded_axis() {
    let mut app = test_app_with_ui();

    // `widgets/container.dart:390-397`: the childless branch wins over
    // the alignment branch, and inside `LimitedBox(0)` an unbounded
    // axis collapses to zero instead of expanding.
    let root = spawn_root(
        &mut app,
        Container::new().child(Container::new().alignment(Alignment::Center)),
    );
    let childless = only_child(&app, root);

    app.update();
    app.update();

    let size = computed_size(&app, childless);
    assert_close(size.y, 0.0, 1.0, "childless aligned container height");
}

#[test]
fn container_constraints_fold_pixel_extent_in_any_order() {
    let mut app = test_app();

    // `widgets/container.dart:282-285`: `width`/`height` fold into the
    // constraints via `tighten`, clamped into the stored interval —
    // builder order must not matter (WP-7/C24).
    let constraints_first = spawn_root(
        &mut app,
        Container::new()
            .constraints(BoxConstraints::loose(100.0, 100.0))
            .w_px(150.0),
    );
    let extent_first = spawn_root(
        &mut app,
        Container::new()
            .w_px(150.0)
            .constraints(BoxConstraints::loose(100.0, 100.0)),
    );

    for entity in [constraints_first, extent_first] {
        let node = node(&app, entity);
        assert_eq!(
            node.width,
            Val::Auto,
            "tightened width extent drops to auto"
        );
        assert_eq!(
            node.min_width,
            Val::Px(100.0),
            "150px tightens to the 100 cap"
        );
        assert_eq!(
            node.max_width,
            Val::Px(100.0),
            "150px tightens to the 100 cap"
        );
        assert_eq!(node.min_height, Val::Px(0.0));
        assert_eq!(node.max_height, Val::Px(100.0));
    }
}
