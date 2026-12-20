//! Runtime flex/stack systems (WP-5: L09, L10-refinement, L11, L14, L15,
//! L18).
//!
//! Flutter references are the `rendering/flex.dart` / `rendering/stack.dart`
//! sources noted per test. The systems run in `UiSystems::PostLayout`
//! (WP-13) against this frame's fresh `ComputedNode` sizes, so every
//! assertion below updates the app until the runtime write and the
//! following layout pass have settled.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::drop_non_drop,
    clippy::assert_is_empty,
    clippy::too_many_lines,
    clippy::panic
)]

use bevy::a11y::AccessibilityNode;
use bevy::camera::visibility::Visibility;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::picking::Pickable;
use bevy::ui::{AlignItems, Display, Node, Overflow, PositionType, Val};
use bevy_ui_foundation::EffectiveOpacity;
use bevy_ui_foundation::layout::{
    FocusExcluded, MainAxisAlignment, MainAxisSize, PositionedNode, StackChildNode, StackFit,
    StackNode,
};
use bevy_ui_foundation::prelude::*;

use super::common::{
    assert_close, children_of, computed_size, global_centre, node, spawn_root, test_app_with_ui,
};

fn only_child(app: &bevy::app::App, parent: Entity) -> Entity {
    let children = children_of(app, parent);
    assert_eq!(children.len(), 1, "expected exactly one child");
    children[0]
}

#[test]
fn column_max_spreads_children_over_a_definite_parent() {
    let mut app = test_app_with_ui();

    // Flutter `MainAxisSize.max` with a finite incoming maximum takes the
    // whole extent (`rendering/flex.dart:1290` › `idealMainSize`), so a
    // default column inside a 400px parent spreads `spaceBetween` children
    // over the full height instead of collapsing to the top.
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(200.0, 400.0)
            // Cross-start so the parent does not stretch the column: the
            // fill below must come from the runtime `Max` policy alone.
            .align_items(AlignItems::FlexStart)
            .child(
                Column::new()
                    .main_axis_alignment(MainAxisAlignment::SpaceBetween)
                    .child(Container::new().size_px(50.0, 50.0))
                    .child(Container::new().size_px(50.0, 50.0)),
            ),
    );
    let column = only_child(&app, root);
    // The spawn style stays `auto` (the unbounded fallback); the marker
    // default is `Max`, so the runtime system fills after the first layout.
    assert_eq!(node(&app, column).height, Val::Auto);

    app.update();
    app.update();
    app.update();

    assert_close(computed_size(&app, column).y, 400.0, 1.0, "column height");
    let children = children_of(&app, column);
    assert_eq!(children.len(), 2);
    let spread = global_centre(&app, children[1]).y - global_centre(&app, children[0]).y;
    assert_close(spread, 350.0, 2.0, "spaceBetween child spread");
}

#[test]
fn column_min_and_auto_parent_keep_content_height() {
    let mut app = test_app_with_ui();

    // Explicit `MainAxisSize.min` is the opt-out: content height even in a
    // definite parent.
    let min_parent = spawn_root(
        &mut app,
        Container::new()
            .size_px(200.0, 400.0)
            .align_items(AlignItems::FlexStart)
            .child(
                Column::new()
                    .main_axis_size(MainAxisSize::Min)
                    .child(Container::new().size_px(50.0, 50.0))
                    .child(Container::new().size_px(50.0, 50.0)),
            ),
    );
    let min_column = only_child(&app, min_parent);

    // A default column under an `auto` parent shrink-wraps, exactly like
    // Flutter's unbounded `MainAxisSize.max` fallback (the Wave-8 case).
    let auto_parent = spawn_root(
        &mut app,
        Container::new().child(
            Column::new()
                .child(Container::new().size_px(50.0, 50.0))
                .child(Container::new().size_px(50.0, 50.0)),
        ),
    );
    let auto_column = only_child(&app, auto_parent);

    app.update();
    app.update();
    app.update();

    assert_close(
        computed_size(&app, min_column).y,
        100.0,
        1.0,
        "min column height",
    );
    assert_eq!(node(&app, min_column).height, Val::Auto);
    assert_close(
        computed_size(&app, auto_column).y,
        100.0,
        1.0,
        "auto-parent column height",
    );
    assert_eq!(node(&app, auto_column).height, Val::Auto);
}

#[test]
fn row_children_are_not_shrunk_below_their_content() {
    let mut app = test_app_with_ui();

    // Flutter lays non-flex children out with an unbounded main maximum
    // (`rendering/flex.dart:873` › `_constraintsForNonFlexChild`): they
    // overflow instead of shrinking. Taffy's default `flex_shrink: 1.0`
    // would squeeze both children to 50px in a 100px row, so the runtime
    // system pins default-shrink direct children to 0.
    let root = spawn_root(
        &mut app,
        Container::new().size_px(100.0, 50.0).child(
            Row::new()
                .child(Container::new().size_px(80.0, 20.0))
                .child(Container::new().size_px(80.0, 20.0)),
        ),
    );
    let row = only_child(&app, root);
    let children = children_of(&app, row);

    // An explicit non-default shrink factor stays respected.
    let mut explicit = Container::new().size_px(80.0, 20.0);
    explicit.style_mut().flex_shrink = 0.5;
    let explicit_root = spawn_root(
        &mut app,
        Container::new()
            .size_px(100.0, 50.0)
            .child(Row::new().child(explicit)),
    );
    let explicit_row = only_child(&app, explicit_root);
    let explicit_child = children_of(&app, explicit_row)[0];

    app.update();
    app.update();

    for child in &children {
        assert_close(
            computed_size(&app, *child).x,
            80.0,
            1.0,
            "unshrunk row child width",
        );
        assert_eq!(node(&app, *child).flex_shrink, 0.0);
    }
    assert_eq!(node(&app, explicit_child).flex_shrink, 0.5);
}

#[test]
fn expanded_fills_only_the_main_axis_and_loose_flexible_shrink_wraps() {
    let mut app = test_app_with_ui();

    // Flutter `_constraintsForFlexChild` (`rendering/flex.dart:893`) gives
    // tight children a tight *main* axis only; the cross axis follows the
    // cross alignment. In a row the Expanded child fills width, not height.
    let row_root = spawn_root(
        &mut app,
        Container::new().size_px(300.0, 100.0).child(
            Row::new()
                .child(Expanded::new().child(Container::new()))
                .child(Container::new().size_px(10.0, 30.0)),
        ),
    );
    let row = only_child(&app, row_root);
    let expanded = children_of(&app, row)[0];
    let expanded_child = only_child(&app, expanded);

    // In a column the same wrapper fills height, not width.
    let column_root = spawn_root(
        &mut app,
        Container::new()
            .size_px(100.0, 300.0)
            .child(Column::new().child(Expanded::new().child(Container::new()))),
    );
    let column = only_child(&app, column_root);
    let column_expanded = children_of(&app, column)[0];
    let column_child = only_child(&app, column_expanded);

    app.update();
    app.update();

    // WP-7/C24: the naked child containers additionally take the
    // childless-container fill on the cross axis at spawn; the flex
    // runtime itself still only owns the main axis.
    assert_eq!(node(&app, expanded_child).width, Val::Percent(100.0));
    assert_eq!(node(&app, expanded_child).height, Val::Percent(100.0));
    assert_eq!(node(&app, column_child).height, Val::Percent(100.0));
    assert_eq!(node(&app, column_child).width, Val::Percent(100.0));

    // Loose `Flexible` (`rendering/flex.dart:900` › loose minimum is 0):
    // the child may be at most its allocation, and the wrapper consumes
    // only the child's 60px instead of the whole 360px share.
    let loose_root = spawn_root(
        &mut app,
        Container::new().size_px(400.0, 50.0).child(
            Row::new()
                .child(Flexible::new(1.0).child(Container::new().size_px(60.0, 20.0)))
                .child(Container::new().size_px(40.0, 20.0)),
        ),
    );
    let loose_row = only_child(&app, loose_root);
    let wrapper = children_of(&app, loose_row)[0];
    let loose_child = only_child(&app, wrapper);

    app.update();
    app.update();

    assert_eq!(node(&app, loose_child).max_width, Val::Percent(100.0));
    assert_close(
        computed_size(&app, wrapper).x,
        60.0,
        1.0,
        "loose wrapper width after shrink-wrap",
    );
    let wrapper_node = node(&app, wrapper);
    assert_eq!(wrapper_node.flex_grow, 0.0);
    match wrapper_node.flex_basis {
        Val::Px(basis) => assert_close(basis, 60.0, 1.0, "loose wrapper flex basis"),
        other => panic!("expected Px flex basis, got {other:?}"),
    }
}

#[test]
fn expanded_under_constrained_box_inner_fills_column_main_axis() {
    // C-L01 (WP-24-2): Flutter's flex parent data sits on the flex child
    // through transparent proxy boxes (`rendering/flex.dart:893-924`
    // `_constraintsForFlexChild` tightens the *column's* main axis). The
    // inner pass-through node `ConstrainedBox` spawns between its root
    // and the `Expanded` wrapper carries the `Display::Flex`/`Row`
    // defaults, so classifying that inner node as the flex parent filled
    // the *width* (and overwrote the explicit 10px width) instead of the
    // height. The qualification must follow the pass-through pair up to
    // the real `Column` and fill its main (height) axis only.
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new().size_px(800.0, 600.0).child(
            Column::new().child(
                ConstrainedBox::new(BoxConstraints::new(0.0, 1000.0, 0.0, 1000.0))
                    .child(Expanded::new().child(Container::new().size_px(10.0, 20.0))),
            ),
        ),
    );
    let column = only_child(&app, root);
    let constrained_outer = only_child(&app, column);
    let constrained_inner = only_child(&app, constrained_outer);
    let wrapper = only_child(&app, constrained_inner);
    let leaf = only_child(&app, wrapper);

    app.update();
    app.update();
    app.update();

    // Tight fit on the real (column) main axis: the explicit height is
    // enforced into the allocation (`flex.dart:893`), the explicit width
    // on the cross axis keeps its 10px.
    assert_eq!(node(&app, leaf).height, Val::Percent(100.0));
    assert_eq!(node(&app, leaf).width, Val::Px(10.0));
}

#[test]
fn loose_flexible_under_constrained_box_inner_caps_column_main_axis() {
    // C-L01 (WP-24-2), loose fit: `_constraintsForFlexChild`
    // (`rendering/flex.dart:900-903`) caps a loose child at the flex
    // allocation on the *main* axis (`min 0 / max allocation`). Under a
    // `ConstrainedBox` inner in a column the cap must land on
    // `max_height`, not on the inner node's default row `max_width`.
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new().size_px(800.0, 600.0).child(
            Column::new().child(
                ConstrainedBox::new(BoxConstraints::new(0.0, 1000.0, 0.0, 1000.0))
                    .child(Flexible::new(1.0).child(Container::new().size_px(60.0, 20.0))),
            ),
        ),
    );
    let column = only_child(&app, root);
    let constrained_outer = only_child(&app, column);
    let constrained_inner = only_child(&app, constrained_outer);
    let wrapper = only_child(&app, constrained_inner);
    let leaf = only_child(&app, wrapper);

    app.update();
    app.update();
    app.update();

    assert_eq!(node(&app, leaf).max_height, Val::Percent(100.0));
    assert_eq!(node(&app, leaf).max_width, Val::Auto);
}

#[test]
fn expanded_under_overflow_box_inner_fills_column_main_axis() {
    // C-L01 (WP-24-2), escape inner: `OverflowBox` spawns the same
    // outer+inner pass-through pair (its inner node carries the
    // `Row`-default flex direction), so an `Expanded` below it must
    // qualify against the enclosing `Column` exactly like the
    // `ConstrainedBox` case above.
    let mut app = test_app_with_ui();
    let root =
        spawn_root(
            &mut app,
            Container::new().size_px(800.0, 600.0).child(
                Column::new().child(
                    OverflowBox::new()
                        .child(Expanded::new().child(Container::new().size_px(10.0, 20.0))),
                ),
            ),
        );
    let column = only_child(&app, root);
    let overflow_outer = only_child(&app, column);
    let overflow_inner = only_child(&app, overflow_outer);
    let wrapper = only_child(&app, overflow_inner);
    let leaf = only_child(&app, wrapper);

    app.update();
    app.update();
    app.update();

    assert_eq!(node(&app, leaf).height, Val::Percent(100.0));
    assert_eq!(node(&app, leaf).width, Val::Px(10.0));
}

#[test]
fn stack_sizes_to_largest_non_positioned_child_or_definite_parent() {
    let mut app = test_app_with_ui();

    // `_computeSize` (`rendering/stack.dart:622`): with non-positioned
    // children the stack encloses the largest one (120x90 here), ignoring
    // the positioned child.
    let stack = spawn_root(
        &mut app,
        Stack::new()
            .child(Container::new().size_px(120.0, 40.0))
            .child(Container::new().size_px(80.0, 90.0))
            .child(
                Positioned::new()
                    .right(Val::Px(8.0))
                    .child(Container::new().size_px(10.0, 10.0)),
            ),
    );

    // Without any non-positioned child the stack takes the biggest size
    // the definite parent allows (`stack.dart:659`). The child carries
    // an inset, so it is positioned under WP-8/C17 (`stack.dart:242`) —
    // a naked `Positioned::new()` would count toward the size instead.
    let parented = spawn_root(
        &mut app,
        Container::new().size_px(300.0, 200.0).child(
            Stack::new().child(
                Positioned::new()
                    .left(Val::Px(8.0))
                    .child(Container::new().size_px(10.0, 10.0)),
            ),
        ),
    );
    let parented_stack = only_child(&app, parented);

    app.update();
    app.update();
    app.update();

    let size = computed_size(&app, stack);
    assert_close(size.x, 120.0, 1.0, "stack width from largest child");
    assert_close(size.y, 90.0, 1.0, "stack height from largest child");

    let parented_size = computed_size(&app, parented_stack);
    assert_close(parented_size.x, 300.0, 1.0, "positioned-only stack width");
    assert_close(parented_size.y, 200.0, 1.0, "positioned-only stack height");
}

#[test]
fn stack_expand_and_passthrough_take_the_parent_biggest_size() {
    let mut app = test_app_with_ui();

    // `StackFit.expand` tightens children to `constraints.biggest`
    // (`rendering/stack.dart:633`); in a definite parent the stack itself
    // is the biggest size, so the expand child fills it.
    let expand_parent = spawn_root(
        &mut app,
        Container::new()
            .size_px(200.0, 120.0)
            .child(Stack::new().fit(StackFit::Expand).child(Container::new())),
    );
    let expand_stack = only_child(&app, expand_parent);
    let expand_child = only_child(&app, expand_stack);

    // `StackFit.passthrough` passes the incoming constraints through
    // (`stack.dart:634`); under the simplified runtime rule the stack is
    // parent-biggest in a definite parent and an `auto` passthrough child
    // would fill it, while an explicit child size still wins.
    let pass_parent = spawn_root(
        &mut app,
        Container::new().size_px(180.0, 90.0).child(
            Stack::new()
                .fit(StackFit::Passthrough)
                .child(Container::new().size_px(30.0, 20.0)),
        ),
    );
    let pass_stack = only_child(&app, pass_parent);
    let pass_child = only_child(&app, pass_stack);

    app.update();
    app.update();
    app.update();

    let expand_size = computed_size(&app, expand_stack);
    assert_close(expand_size.x, 200.0, 1.0, "expand stack width");
    assert_close(expand_size.y, 120.0, 1.0, "expand stack height");
    assert_close(
        computed_size(&app, expand_child).x,
        200.0,
        1.0,
        "expand child width",
    );

    let pass_size = computed_size(&app, pass_stack);
    assert_close(pass_size.x, 180.0, 1.0, "passthrough stack width");
    assert_close(pass_size.y, 90.0, 1.0, "passthrough stack height");
    assert_eq!(node(&app, pass_child).width, Val::Px(30.0));
    assert_eq!(node(&app, pass_child).height, Val::Px(20.0));
}

#[test]
fn indexed_stack_lays_out_all_children_but_hides_non_selected() {
    let mut app = test_app_with_ui();

    // `RenderIndexedStack` lays out O(N) children and sizes to the largest
    // (`rendering/stack.dart:765`, `:622`), but only the display child
    // paints, picks, and announces (`:779` › `visitChildrenForSemantics`).
    let stack = spawn_root(
        &mut app,
        IndexedStack::new(1)
            .child(Container::new().size_px(80.0, 30.0))
            .child(Container::new().size_px(50.0, 20.0))
            .child(Container::new().size_px(70.0, 10.0)),
    );
    let children = children_of(&app, stack);
    assert_eq!(children.len(), 3);

    app.update();
    app.update();
    app.update();

    // Every child keeps its laid-out size, hidden or not.
    let expected = [(80.0, 30.0), (50.0, 20.0), (70.0, 10.0)];
    for (child, (width, height)) in children.iter().zip(expected) {
        let size = computed_size(&app, *child);
        assert_close(size.x, width, 1.0, "indexed child width");
        assert_close(size.y, height, 1.0, "indexed child height");
        assert_eq!(node(&app, *child).display, Display::Flex);
    }
    // The stack measures the largest child overall, not the selected one.
    let stack_size = computed_size(&app, stack);
    assert_close(stack_size.x, 80.0, 1.0, "indexed stack width");
    assert_close(stack_size.y, 30.0, 1.0, "indexed stack height");

    for child in [&children[0], &children[2]] {
        assert_eq!(
            app.world().entity(*child).get::<Visibility>(),
            Some(&Visibility::Hidden)
        );
        assert_eq!(
            app.world()
                .entity(*child)
                .get::<UiOpacity>()
                .map(|opacity| opacity.0),
            Some(0.0)
        );
        assert_eq!(
            app.world().entity(*child).get::<Pickable>(),
            Some(&Pickable::IGNORE)
        );
        assert!(
            app.world()
                .entity(*child)
                .get::<AccessibilityNode>()
                .is_some_and(|node| node.is_hidden()),
            "non-selected indexed child must be a11y-hidden"
        );
        assert_eq!(
            app.world()
                .entity(*child)
                .get::<StackChildNode>()
                .map(|marker| marker.selected),
            Some(false)
        );
    }

    let selected = children[1];
    assert_ne!(
        app.world().entity(selected).get::<Visibility>(),
        Some(&Visibility::Hidden)
    );
    assert!(app.world().entity(selected).get::<UiOpacity>().is_none());
    assert_eq!(
        app.world()
            .entity(selected)
            .get::<StackChildNode>()
            .map(|marker| marker.selected),
        Some(true)
    );
}

#[test]
fn stack_and_flex_markers_are_spawned() {
    let mut app = test_app_with_ui();

    let stack = spawn_root(
        &mut app,
        Stack::new().fit(StackFit::Loose).child(Container::new()),
    );
    let marker = app
        .world()
        .entity(stack)
        .get::<StackNode>()
        .expect("stack root marker");
    assert_eq!(marker.fit, StackFit::Loose);
    assert!(!marker.indexed);

    let column = spawn_root(&mut app, Column::new());
    let column_marker = app
        .world()
        .entity(column)
        .get::<bevy_ui_foundation::layout::FlexContainerNode>()
        .expect("flex container marker");
    assert_eq!(column_marker.main_axis_size, MainAxisSize::Max);
}

#[test]
fn flex_container_marker_records_runtime_ownership() {
    // WP-4/C04: the marker records whether the spawn-time main extent
    // (`auto` column default, `100%` row default / explicit `Max`) is
    // runtime-owned; `Min` and explicit pixel main sizes are not.
    let mut app = test_app_with_ui();

    let owns = |app: &bevy::app::App, entity: Entity| {
        app.world()
            .entity(entity)
            .get::<bevy_ui_foundation::layout::FlexContainerNode>()
            .expect("flex container marker")
            .runtime_owns_main_extent
    };

    let row = spawn_root(&mut app, Row::new());
    assert!(owns(&app, row), "row default 100% width is runtime-owned");

    let column_max = spawn_root(&mut app, Column::new().main_axis_size(MainAxisSize::Max));
    assert!(owns(&app, column_max), "explicit Max 100% is runtime-owned");

    let column_min = spawn_root(&mut app, Column::new().main_axis_size(MainAxisSize::Min));
    assert!(!owns(&app, column_min), "Min is never runtime-owned");

    let pixel_row = spawn_root(&mut app, Row::new().w_px(120.0));
    assert!(!owns(&app, pixel_row), "explicit pixel main size wins");
}

#[test]
fn explicit_main_axis_max_releases_under_a_scroll_ancestor() {
    let mut app = test_app_with_ui();

    // WP-4/C04 (+ re-audit C01): Flutter `MainAxisSize.max` fills only a
    // bounded main axis and shrink-wraps an unbounded one
    // (`rendering/flex.dart:1290` › `idealMainSize`); a scroll viewport
    // hands infinite maxima. The explicit `Max` setter used to bake a
    // static `Percent(100)` that resolved against the scroll ancestor's
    // final size; the runtime-owned extent now releases to `auto`.
    // Cross-start so the container does not stretch the column: the
    // shrink-wrap below must come from the release alone.
    let mut scroll_y = Container::new()
        .size_px(200.0, 400.0)
        .align_items(AlignItems::FlexStart);
    scroll_y.style_mut().overflow = Overflow::scroll_y();
    let column_root = spawn_root(
        &mut app,
        scroll_y.child(
            Column::new()
                .main_axis_size(MainAxisSize::Max)
                .child(Container::new().size_px(50.0, 50.0))
                .child(Container::new().size_px(50.0, 50.0)),
        ),
    );
    let column = only_child(&app, column_root);
    assert_eq!(node(&app, column).height, Val::Percent(100.0));

    // The row default (`100%` width) is runtime-owned the same way
    // under a horizontally scrolling ancestor.
    let mut scroll_x = Container::new()
        .size_px(400.0, 200.0)
        .align_items(AlignItems::FlexStart);
    scroll_x.style_mut().overflow = Overflow::scroll_x();
    let row_root = spawn_root(
        &mut app,
        scroll_x.child(
            Row::new()
                .child(Container::new().size_px(50.0, 20.0))
                .child(Container::new().size_px(30.0, 20.0)),
        ),
    );
    let row = only_child(&app, row_root);
    assert_eq!(node(&app, row).width, Val::Percent(100.0));

    app.update();
    app.update();
    app.update();

    assert_eq!(node(&app, column).height, Val::Auto);
    assert_close(
        computed_size(&app, column).y,
        100.0,
        1.0,
        "scroll-parent column height is its content height",
    );
    assert_eq!(node(&app, row).width, Val::Auto);
    assert_close(
        computed_size(&app, row).x,
        80.0,
        1.0,
        "scroll-parent row width is its content width",
    );
}

#[test]
fn explicit_main_axis_max_fills_a_definite_parent_minus_margins() {
    let mut app = test_app_with_ui();

    // Same explicit `Max` spawn extent, bounded parent: the runtime
    // fills the reconstructed interval maximum in pixels, minus the
    // container's own margins (`flex.dart:1290`).
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(200.0, 400.0)
            .align_items(AlignItems::FlexStart)
            .child(
                Column::new()
                    .main_axis_size(MainAxisSize::Max)
                    .margin(10.0)
                    .child(Container::new().size_px(50.0, 50.0))
                    .child(Container::new().size_px(50.0, 50.0)),
            ),
    );
    let column = only_child(&app, root);
    assert_eq!(node(&app, column).height, Val::Percent(100.0));

    app.update();
    app.update();
    app.update();

    assert_eq!(node(&app, column).height, Val::Px(380.0));
    assert_close(
        computed_size(&app, column).y,
        380.0,
        1.0,
        "definite-parent column height fills interval minus margins",
    );
}

#[test]
fn zero_expanded_keeps_own_size_and_tight_child_overrides_explicit_main_size() {
    let mut app = test_app_with_ui();

    // WP-4/C27: `Expanded(flex: 0)` is inflexible in Flutter
    // (`widgets/basic.dart:6000`): the wrapper takes the child's own
    // 60px instead of collapsing on a `Px(0)` basis or growing.
    let zero_root = spawn_root(
        &mut app,
        Container::new().size_px(300.0, 100.0).child(
            Row::new()
                .child(Expanded::with_flex(0.0).child(Container::new().size_px(60.0, 20.0)))
                .child(Container::new().size_px(40.0, 20.0)),
        ),
    );
    let zero_row = only_child(&app, zero_root);
    let zero_wrapper = children_of(&app, zero_row)[0];
    assert!(
        app.world()
            .entity(zero_wrapper)
            .get::<bevy_ui_foundation::layout::FlexChildKind>()
            .is_none(),
        "zero-flex Expanded carries no flex-child marker"
    );

    // Re-audit C04 (tight fit, same pass): an explicit main-axis size
    // on the child root is overridden by the tight allocation
    // (`flex.dart:893` › `_constraintsForFlexChild` + `enforce`), while
    // the explicit cross-axis height still wins.
    let tight_root = spawn_root(
        &mut app,
        Container::new().size_px(300.0, 100.0).child(
            Row::new()
                .child(Expanded::new().child(Container::new().size_px(10.0, 20.0)))
                .child(Container::new().size_px(40.0, 20.0)),
        ),
    );
    let tight_row = only_child(&app, tight_root);
    let tight_wrapper = children_of(&app, tight_row)[0];
    let tight_child = only_child(&app, tight_wrapper);

    app.update();
    app.update();
    app.update();

    assert_close(
        computed_size(&app, zero_wrapper).x,
        60.0,
        1.0,
        "zero-flex wrapper width is the child extent",
    );
    assert_eq!(node(&app, tight_child).width, Val::Percent(100.0));
    assert_eq!(node(&app, tight_child).height, Val::Px(20.0));
    assert_close(
        computed_size(&app, tight_child).x,
        260.0,
        1.0,
        "tight child fills its 300-40 allocation",
    );
}

/// WP-8/C17: `isPositioned` is "any inset or explicit size"
/// (`rendering/stack.dart:242`). A naked `Positioned::new()` (all
/// null) is a normal non-positioned child and drives the stack size;
/// a size-only `Positioned` — widget-spawned or imperatively attached
/// absolute — is positioned and must not.
#[test]
fn naked_positioned_counts_toward_stack_size_but_size_only_does_not() {
    let mut app = test_app_with_ui();

    // Naked Positioned around an 80x30 leaf: the stack encloses it.
    let naked_stack = spawn_root(
        &mut app,
        Stack::new().child(Positioned::new().child(Container::new().size_px(80.0, 30.0))),
    );
    let naked_child = only_child(&app, naked_stack);
    assert!(
        app.world()
            .entity(naked_child)
            .get::<PositionedNode>()
            .is_none(),
        "naked Positioned carries no positioned marker"
    );

    // Size-only Positioned (120x90) next to a 40x20 non-positioned
    // child: the stack stays at the non-positioned child's size.
    let sized_stack = spawn_root(
        &mut app,
        Stack::new()
            .child(Container::new().size_px(40.0, 20.0))
            .child(
                Positioned::new()
                    .width(Val::Px(120.0))
                    .height(Val::Px(90.0))
                    .child(Container::new().size_px(120.0, 90.0)),
            ),
    );
    let sized_positioned = children_of(&app, sized_stack)[1];
    assert!(
        app.world()
            .entity(sized_positioned)
            .get::<PositionedNode>()
            .is_some(),
        "size-only Positioned is positioned (stack.dart:242 includes width/height)"
    );

    // Imperatively attached absolute child carrying only a size (no
    // insets, no markers): the runtime fallback classifies it as
    // positioned too, so the 40x20 size stands.
    {
        let mut commands = app.world_mut().commands();
        let _imperative = commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Px(120.0),
                    height: Val::Px(90.0),
                    ..Default::default()
                },
                ChildOf(sized_stack),
            ))
            .id();
        app.world_mut().flush();
    }

    app.update();
    app.update();
    app.update();

    let naked_size = computed_size(&app, naked_stack);
    assert_close(
        naked_size.x,
        80.0,
        1.0,
        "naked positioned drives stack width",
    );
    assert_close(
        naked_size.y,
        30.0,
        1.0,
        "naked positioned drives stack height",
    );

    let sized_size = computed_size(&app, sized_stack);
    assert_close(
        sized_size.x,
        40.0,
        1.0,
        "size-only positioned excluded from width",
    );
    assert_close(
        sized_size.y,
        20.0,
        1.0,
        "size-only positioned excluded from height",
    );
}

/// WP-8/C16: a passthrough child fills a stack whose size is definite
/// from its own extent (pixel, then percentage), per axis independently
/// — not only a runtime parent-biggest stack (`rendering/stack.dart:631`
/// passes the incoming constraints through unchanged).
#[test]
fn passthrough_child_fills_definite_sized_stack_per_axis() {
    let mut app = test_app_with_ui();

    // Pixel-sized stack: the wrapping (auto) child fills both axes.
    let px_stack = spawn_root(
        &mut app,
        Stack::new()
            .size_px(200.0, 120.0)
            .fit(StackFit::Passthrough)
            .child(Container::new().child(Container::new().size_px(30.0, 20.0))),
    );
    let px_child = only_child(&app, px_stack);

    // Width-only definite: only the width axis fills; the height keeps
    // following the child's own 20px content.
    let strip_stack = spawn_root(
        &mut app,
        Stack::new()
            .w_px(200.0)
            .fit(StackFit::Passthrough)
            .child(Container::new().child(Container::new().size_px(30.0, 20.0))),
    );
    let strip_child = only_child(&app, strip_stack);

    // Percentage-sized stack in a definite parent fills both axes too.
    let pct_parent = spawn_root(
        &mut app,
        Container::new()
            .size_px(240.0, 140.0)
            .align_items(AlignItems::FlexStart)
            .child(
                Stack::new()
                    .size_full()
                    .fit(StackFit::Passthrough)
                    .child(Container::new().child(Container::new().size_px(30.0, 20.0))),
            ),
    );
    let pct_stack = only_child(&app, pct_parent);
    let pct_child = only_child(&app, pct_stack);

    app.update();
    app.update();
    app.update();

    assert_eq!(node(&app, px_child).width, Val::Percent(100.0));
    assert_eq!(node(&app, px_child).height, Val::Percent(100.0));
    assert_close(
        computed_size(&app, px_child).x,
        200.0,
        1.0,
        "passthrough child fills pixel stack width",
    );
    assert_close(
        computed_size(&app, px_child).y,
        120.0,
        1.0,
        "passthrough child fills pixel stack height",
    );

    assert_eq!(node(&app, strip_child).width, Val::Percent(100.0));
    assert_eq!(node(&app, strip_child).height, Val::Auto);
    assert_close(
        computed_size(&app, strip_child).x,
        200.0,
        1.0,
        "passthrough child fills the definite width axis",
    );
    assert_close(
        computed_size(&app, strip_child).y,
        20.0,
        1.0,
        "indefinite passthrough axis keeps the child height",
    );

    assert_eq!(node(&app, pct_child).width, Val::Percent(100.0));
    assert_close(
        computed_size(&app, pct_child).x,
        240.0,
        1.0,
        "passthrough child fills percent stack width",
    );
    assert_close(
        computed_size(&app, pct_child).y,
        140.0,
        1.0,
        "passthrough child fills percent stack height",
    );
}

/// WP-8/C16: the measured stack target starts at the incoming minima
/// (`rendering/stack.dart:628` › `width = constraints.minWidth`) and is
/// clamped by `constraints.constrain` (`stack.dart:651`). The stack's
/// own `min_*` bound is that minimum in Bevy's model — pixel directly,
/// percentage against the reconstructed interval maximum.
#[test]
fn stack_min_bounds_floor_and_definite_maximum_clamps_the_target() {
    let mut app = test_app_with_ui();

    // Pixel minimum: an 80px child in a stack with min_width 150 makes
    // a 150px stack.
    let floored = spawn_root(
        &mut app,
        Stack::new()
            .min_size_px(150.0, 0.0)
            .child(Container::new().size_px(80.0, 30.0)),
    );

    // Percentage minimum: 50% of the definite 300px interval maximum,
    // resolved through an auto card (WP-2 propagation) — Taffy's own
    // percentage base here would be the card's content width, which
    // derives from the stack itself, so only the interval floor lands
    // at 150px.
    let mut pct_stack = Stack::new().child(Container::new().size_px(80.0, 30.0));
    pct_stack.style_mut().min_width = Val::Percent(50.0);
    let pct_root = spawn_root(
        &mut app,
        Container::new()
            .size_px(300.0, 200.0)
            .align_items(AlignItems::FlexStart)
            .child(Container::new().child(pct_stack)),
    );
    let pct_card = only_child(&app, pct_root);
    let pct_stack = only_child(&app, pct_card);

    // Oversized child in a definite 150px parent: the stack clamps to
    // the incoming maximum while the child overflows it.
    let clamped_parent = spawn_root(
        &mut app,
        Container::new()
            .size_px(150.0, 100.0)
            .align_items(AlignItems::FlexStart)
            .child(Stack::new().child(Container::new().size_px(300.0, 40.0))),
    );
    let clamped_stack = only_child(&app, clamped_parent);

    app.update();
    app.update();
    app.update();

    assert_close(
        computed_size(&app, floored).x,
        150.0,
        1.0,
        "pixel min_width floors the stack width",
    );
    assert_close(
        computed_size(&app, pct_stack).x,
        150.0,
        1.0,
        "percent min_width resolves against the parent interval",
    );
    assert_close(
        computed_size(&app, clamped_stack).x,
        150.0,
        1.0,
        "definite incoming maximum clamps the stack width",
    );
}

fn assert_indexed_hidden(app: &bevy::app::App, child: Entity) {
    let world = app.world().entity(child);
    assert_eq!(world.get::<Visibility>(), Some(&Visibility::Hidden));
    assert_eq!(world.get::<UiOpacity>().map(|opacity| opacity.0), Some(0.0));
    assert_eq!(
        world.get::<EffectiveOpacity>().map(|opacity| opacity.0),
        Some(0.0)
    );
    assert_eq!(world.get::<Pickable>(), Some(&Pickable::IGNORE));
    assert!(
        world.contains::<FocusExcluded>(),
        "deselected child is focus-excluded"
    );
    assert!(
        world
            .get::<AccessibilityNode>()
            .is_some_and(|node| node.is_hidden()),
        "deselected child must be a11y-hidden"
    );
    assert_eq!(
        world.get::<StackChildNode>().map(|marker| marker.selected),
        Some(false)
    );
}

fn assert_indexed_shown(app: &bevy::app::App, child: Entity) {
    let world = app.world().entity(child);
    assert_ne!(
        world.get::<Visibility>(),
        Some(&Visibility::Hidden),
        "selected child must not stay visibility-hidden"
    );
    assert!(
        world.get::<UiOpacity>().is_none(),
        "selected child carries no zero local opacity residue"
    );
    assert!(
        world
            .get::<EffectiveOpacity>()
            .is_none_or(|opacity| opacity.0 > 0.99),
        "selected child must not keep a zero effective opacity"
    );
    assert!(
        world.get::<Pickable>().is_none(),
        "selected child carries no Pickable::IGNORE residue"
    );
    assert!(
        !world.contains::<FocusExcluded>(),
        "selected child is not focus-excluded"
    );
    assert!(
        world
            .get::<AccessibilityNode>()
            .is_none_or(|node| !node.is_hidden()),
        "selected child must not stay a11y-hidden"
    );
    assert_eq!(
        world.get::<StackChildNode>().map(|marker| marker.selected),
        Some(true)
    );
}

fn set_indexed_index(app: &mut bevy::app::App, stack: Entity, index: Option<usize>) {
    let mut stack_entity = app.world_mut().entity_mut(stack);
    let mut marker = stack_entity
        .get_mut::<StackNode>()
        .expect("indexed stack marker");
    marker.index = index;
}

/// WP-8/C18: the index is live component state. Mutating
/// `StackNode::index` flips visibility/opacity/picking/a11y-hidden and
/// the focus-exclusion marker to the new selection — and back again
/// with no residue, which is the regression case for toggle code that
/// only ever hides.
#[test]
fn indexed_stack_live_index_flips_selection_and_restores_it() {
    let mut app = test_app_with_ui();

    // Flutter's index setter relayouts (`rendering/stack.dart:785`);
    // here the post-layout pass flips the selection state instead.
    let stack = spawn_root(
        &mut app,
        IndexedStack::new(0)
            .child(Container::new().size_px(80.0, 30.0))
            .child(Container::new().size_px(50.0, 20.0))
            .child(Container::new().size_px(70.0, 10.0)),
    );
    let children = children_of(&app, stack);
    assert_eq!(children.len(), 3);
    assert_eq!(
        app.world()
            .entity(stack)
            .get::<StackNode>()
            .map(|marker| marker.index),
        Some(Some(0))
    );

    app.update();
    app.update();

    assert_indexed_shown(&app, children[0]);
    assert_indexed_hidden(&app, children[1]);
    assert_indexed_hidden(&app, children[2]);

    // Switch the display child 0 -> 2 by component mutation only.
    set_indexed_index(&mut app, stack, Some(2));
    app.update();
    app.update();

    assert_indexed_hidden(&app, children[0]);
    assert_indexed_hidden(&app, children[1]);
    assert_indexed_shown(&app, children[2]);

    // Switch back 2 -> 0: the second switch is the residue regression
    // test — child 0 must come back clean, child 2 must hide again.
    set_indexed_index(&mut app, stack, Some(0));
    app.update();
    app.update();

    assert_indexed_shown(&app, children[0]);
    assert_indexed_hidden(&app, children[1]);
    assert_indexed_hidden(&app, children[2]);

    // `index: null` hides everything (Flutter), then selecting again
    // restores exactly the newly selected child.
    set_indexed_index(&mut app, stack, None);
    app.update();
    app.update();

    for child in &children {
        assert_indexed_hidden(&app, *child);
    }

    set_indexed_index(&mut app, stack, Some(1));
    app.update();
    app.update();

    assert_indexed_hidden(&app, children[0]);
    assert_indexed_shown(&app, children[1]);
    assert_indexed_hidden(&app, children[2]);
}

/// WP-8/C18: `IndexedStack::clip` mirrors `Stack::clip` (Flutter's
/// `clipBehavior` parameter, `widgets/basic.dart:4762`); the default
/// stays hard-clipped.
#[test]
fn indexed_stack_clip_builder_controls_overflow() {
    let mut app = test_app_with_ui();

    let clipped = spawn_root(&mut app, IndexedStack::new(0).child(Container::new()));
    assert_eq!(node(&app, clipped).overflow, Overflow::clip());

    let unclipped = spawn_root(
        &mut app,
        IndexedStack::new(0).clip(false).child(Container::new()),
    );
    assert_eq!(
        node(&app, unclipped).overflow,
        Overflow::DEFAULT,
        "clip(false) lets indexed children overflow visibly"
    );

    let reclipped = spawn_root(
        &mut app,
        IndexedStack::new(0)
            .clip(false)
            .clip(true)
            .child(Container::new()),
    );
    assert_eq!(node(&app, reclipped).overflow, Overflow::clip());
}
