//! Continuous alignment placement tests (WP-28-1/C-L04).
//!
//! Flutter places aligned children at `Alignment.alongOffset(size - childSize)`
//! everywhere (`painting/alignment.dart:421-425`,
//! `rendering/shifted_box.dart:364-371`, `rendering/stack.dart:680-690`).
//! `Alignment(0.2, 0.6)` in a 200x100 container around a 50x50 child is
//! `((200 - 50) * 1.2 / 2, (100 - 50) * 1.6 / 2) = (90, 40)`. The runtime
//! pass runs in `PostLayout`, so assertions update until the placement
//! write and following layout pass have settled.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::drop_non_drop,
    clippy::assert_is_empty,
    clippy::too_many_lines,
    clippy::panic
)]

use bevy::math::Vec2;
use bevy::ui::{Node, PositionType, Val};
use bevy_ui_foundation::prelude::*;

use super::common::{
    assert_close, assert_point_close, children_of, computed_size, global_centre, node, px,
    spawn_root, test_app_with_ui,
};

fn settle(app: &mut bevy::app::App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

fn only_child(
    app: &bevy::app::App,
    parent: bevy::ecs::entity::Entity,
) -> bevy::ecs::entity::Entity {
    let children = children_of(app, parent);
    assert_eq!(children.len(), 1, "expected exactly one child");
    children[0]
}

#[test]
fn stack_custom_alignment_positions_non_positioned_children_fractionally() {
    let mut app = test_app_with_ui();

    // Flutter `RenderStack.performLayout` (`rendering/stack.dart:680-690`)
    // positions every non-positioned child at
    // `alignment.alongOffset(size - child.size)`:
    // (200x100 stack, 50x50 child, Alignment(0.2, 0.6)) -> (90, 40).
    let stack = spawn_root(
        &mut app,
        Stack::new()
            .size_px(200.0, 100.0)
            .alignment(Alignment::custom(0.2, 0.6))
            .child(Container::new().size_px(50.0, 50.0)),
    );
    let child = only_child(&app, stack);

    settle(&mut app, 4);

    let child_node = node(&app, child);
    assert_eq!(child_node.position_type, PositionType::Absolute);
    assert_close(px(child_node.left), 90.0, 1.0, "stack custom left inset");
    assert_close(px(child_node.top), 40.0, 1.0, "stack custom top inset");
    assert_eq!(child_node.right, Val::Auto);
    assert_eq!(child_node.bottom, Val::Auto);
    assert_point_close(
        computed_size(&app, child),
        Vec2::new(50.0, 50.0),
        1.0,
        "stack custom child keeps its size",
    );
    let delta = global_centre(&app, child) - global_centre(&app, stack);
    assert_point_close(
        delta,
        Vec2::new(15.0, 15.0),
        1.0,
        "stack custom child centre offset from stack centre",
    );
}

#[test]
fn stack_custom_alignment_skips_positioned_children_and_scales_each_child() {
    let mut app = test_app_with_ui();

    // A 30x20 child with `Alignment(0.2, 0.6)` in 200x100:
    // ((200-30)*0.6, (100-20)*0.8) = (102, 64). A `Positioned` sibling
    // keeps its explicit left/top and is not stamped by the pass.
    let stack = spawn_root(
        &mut app,
        Stack::new()
            .size_px(200.0, 100.0)
            .alignment(Alignment::custom(0.2, 0.6))
            .child(Container::new().size_px(30.0, 20.0))
            .child(
                Positioned::new()
                    .left(Val::Px(7.0))
                    .top(Val::Px(9.0))
                    .width(Val::Px(10.0))
                    .height(Val::Px(10.0)),
            ),
    );
    let children = children_of(&app, stack);
    assert_eq!(children.len(), 2);
    let regular = children[0];
    let positioned = children[1];

    settle(&mut app, 4);

    let regular_node = node(&app, regular);
    assert_close(
        px(regular_node.left),
        102.0,
        1.0,
        "second non-positioned child uses its own size",
    );
    assert_close(px(regular_node.top), 64.0, 1.0, "second child top inset");
    let positioned_node = node(&app, positioned);
    assert_eq!(positioned_node.left, Val::Px(7.0));
    assert_eq!(positioned_node.top, Val::Px(9.0));
}

#[test]
fn indexed_stack_custom_alignment_reaches_laid_out_children() {
    let mut app = test_app_with_ui();

    // `IndexedStack` shares `RenderStack`'s alignment placement, hidden
    // children included.
    let stack = spawn_root(
        &mut app,
        IndexedStack::new(0)
            .size_px(200.0, 100.0)
            .alignment(Alignment::custom(0.2, 0.6))
            .child(Container::new().size_px(50.0, 50.0))
            .child(Container::new().size_px(40.0, 30.0)),
    );
    let children = children_of(&app, stack);
    assert_eq!(children.len(), 2);

    settle(&mut app, 4);

    let first_node = node(&app, children[0]);
    assert_close(px(first_node.left), 90.0, 1.0, "selected child left");
    assert_close(px(first_node.top), 40.0, 1.0, "selected child top");
    let second_node = node(&app, children[1]);
    assert_close(
        px(second_node.left),
        96.0,
        1.0,
        "hidden indexed child (200-40)*0.6",
    );
    assert_close(
        px(second_node.top),
        56.0,
        1.0,
        "hidden indexed child (100-30)*0.8",
    );
}

#[test]
fn fractionally_sized_box_custom_alignment_positions_the_inner_box_fractionally() {
    let mut app = test_app_with_ui();

    // Explicit 200x100 outer with half factors: the inner node is
    // 100x50, aligned at `Alignment(0.2, 0.6)`:
    // ((200-100)*0.6, (100-50)*0.8) = (60, 40).
    let root = spawn_root(
        &mut app,
        FractionallySizedBox::new()
            .size_px(200.0, 100.0)
            .width_factor(0.5)
            .height_factor(0.5)
            .alignment(Alignment::custom(0.2, 0.6))
            .child(Container::new().size_px(50.0, 50.0)),
    );
    let inner = only_child(&app, root);
    let child = only_child(&app, inner);

    settle(&mut app, 5);

    assert_point_close(
        computed_size(&app, root),
        Vec2::new(200.0, 100.0),
        1.0,
        "fractional outer keeps its explicit size",
    );
    assert_point_close(
        computed_size(&app, inner),
        Vec2::new(100.0, 50.0),
        1.0,
        "fractional inner is half the outer",
    );
    let inner_node = node(&app, inner);
    assert_close(px(inner_node.left), 60.0, 1.0, "fractional inner left");
    assert_close(px(inner_node.top), 40.0, 1.0, "fractional inner top");
    let delta = global_centre(&app, child) - global_centre(&app, root);
    assert_point_close(
        delta,
        Vec2::new(10.0, 15.0),
        1.0,
        "fractional child centre relative to outer centre",
    );
}

#[test]
fn overflow_box_custom_alignment_positions_the_inner_node_fractionally() {
    let mut app = test_app_with_ui();

    let root = spawn_root(
        &mut app,
        OverflowBox::new()
            .size_px(200.0, 100.0)
            .alignment(Alignment::custom(0.2, 0.6))
            .child(Container::new().size_px(50.0, 50.0)),
    );
    let inner = only_child(&app, root);

    settle(&mut app, 4);

    let inner_node = node(&app, inner);
    assert_close(px(inner_node.left), 90.0, 1.0, "overflow inner left");
    assert_close(px(inner_node.top), 40.0, 1.0, "overflow inner top");
    let delta = global_centre(&app, inner) - global_centre(&app, root);
    assert_point_close(
        delta,
        Vec2::new(15.0, 15.0),
        1.0,
        "overflow inner centre relative to outer centre",
    );
}

#[test]
fn unconstrained_box_custom_alignment_positions_the_inner_node_fractionally() {
    let mut app = test_app_with_ui();

    let root = spawn_root(
        &mut app,
        UnconstrainedBox::new()
            .size_px(200.0, 100.0)
            .alignment(Alignment::custom(0.2, 0.6))
            .child(Container::new().size_px(50.0, 50.0)),
    );
    let inner = only_child(&app, root);
    let child = only_child(&app, inner);

    settle(&mut app, 4);

    let inner_node = node(&app, inner);
    assert_close(px(inner_node.left), 90.0, 1.0, "unconstrained inner left");
    assert_close(px(inner_node.top), 40.0, 1.0, "unconstrained inner top");
    let delta = global_centre(&app, child) - global_centre(&app, root);
    assert_point_close(
        delta,
        Vec2::new(15.0, 15.0),
        1.0,
        "unconstrained child centre relative to outer centre",
    );
}

#[test]
fn sized_overflow_box_custom_alignment_positions_the_inner_node_fractionally() {
    let mut app = test_app_with_ui();

    let root = spawn_root(
        &mut app,
        SizedOverflowBox::new(200.0, 100.0)
            .alignment(Alignment::custom(0.2, 0.6))
            .child(Container::new().size_px(50.0, 50.0)),
    );
    let inner = only_child(&app, root);

    settle(&mut app, 4);

    let inner_node = node(&app, inner);
    assert_close(px(inner_node.left), 90.0, 1.0, "sized inner left");
    assert_close(px(inner_node.top), 40.0, 1.0, "sized inner top");
    let delta = global_centre(&app, inner) - global_centre(&app, root);
    assert_point_close(
        delta,
        Vec2::new(15.0, 15.0),
        1.0,
        "sized overflow inner centre relative to outer centre",
    );
}

#[test]
fn constraints_transform_box_custom_alignment_positions_the_inner_node_fractionally() {
    let mut app = test_app_with_ui();

    let root = spawn_root(
        &mut app,
        ConstraintsTransformBox::unmodified()
            .size_px(200.0, 100.0)
            .alignment(Alignment::custom(0.2, 0.6))
            .child(Container::new().size_px(50.0, 50.0)),
    );
    let inner = only_child(&app, root);

    settle(&mut app, 4);

    let inner_node = node(&app, inner);
    assert_close(px(inner_node.left), 90.0, 1.0, "transform inner left");
    assert_close(px(inner_node.top), 40.0, 1.0, "transform inner top");
    let delta = global_centre(&app, inner) - global_centre(&app, root);
    assert_point_close(
        delta,
        Vec2::new(15.0, 15.0),
        1.0,
        "transform inner centre relative to outer centre",
    );
}

#[test]
fn container_custom_alignment_positions_child_fractionally() {
    let mut app = test_app_with_ui();

    // Flutter `Container.build` wraps an aligned container in
    // `Align(alignment: alignment!)` (`widgets/container.dart:390-397`),
    // whose `RenderPositionedBox.alignChild` offsets by
    // `alignment.alongOffset(size - child.size)` (`rendering/shifted_box.dart:364-371`):
    // 200x100 box, 50x50 child, Alignment(0.2, 0.6) -> (90, 40).
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(200.0, 100.0)
            .alignment(Alignment::custom(0.2, 0.6))
            .child(Container::new().size_px(50.0, 50.0)),
    );
    let child = only_child(&app, root);

    settle(&mut app, 4);

    assert_point_close(
        computed_size(&app, root),
        Vec2::new(200.0, 100.0),
        1.0,
        "container keeps its explicit size",
    );
    let child_node = node(&app, child);
    assert_eq!(child_node.position_type, PositionType::Relative);
    assert_close(
        px(child_node.left),
        90.0,
        1.0,
        "container custom left inset",
    );
    assert_close(px(child_node.top), 40.0, 1.0, "container custom top inset");
    assert_eq!(child_node.right, Val::Auto);
    assert_eq!(child_node.bottom, Val::Auto);
    assert_point_close(
        computed_size(&app, child),
        Vec2::new(50.0, 50.0),
        1.0,
        "container custom child keeps its size",
    );
    let delta = global_centre(&app, child) - global_centre(&app, root);
    assert_point_close(
        delta,
        Vec2::new(15.0, 15.0),
        1.0,
        "container custom child centre offset from container centre",
    );
}

#[test]
fn stack_custom_alignment_keeps_max_child_size_in_auto_layout() {
    use bevy::ui::AlignItems;

    let mut app = test_app_with_ui();

    // Flutter `RenderStack._computeSize` (`rendering/stack.dart:622-650`)
    // sizes an unconstrained stack to its largest non-positioned child
    // even when the alignment is continuous and positions every child at
    // `alongOffset` (`:680-690`). Children 50x50 and 80x30 therefore make
    // an 80x50 stack; Alignment(0.2, 0.6) offsets the small child by
    // ((80-50)*0.6, (50-50)*0.8) = (18, 0) and the large one by (0, 16).
    let root = spawn_root(
        &mut app,
        Container::new().child(
            Column::new().align_items(AlignItems::FlexStart).child(
                Stack::new()
                    .alignment(Alignment::custom(0.2, 0.6))
                    .child(Container::new().size_px(50.0, 50.0))
                    .child(Container::new().size_px(80.0, 30.0)),
            ),
        ),
    );
    let column = only_child(&app, root);
    let stack = only_child(&app, column);
    let children = children_of(&app, stack);
    assert_eq!(children.len(), 2);

    settle(&mut app, 5);

    assert_point_close(
        computed_size(&app, stack),
        Vec2::new(80.0, 50.0),
        1.0,
        "auto stack keeps the max child size under custom alignment",
    );
    let first_node = node(&app, children[0]);
    assert_close(px(first_node.left), 18.0, 1.0, "small child left offset");
    assert_close(px(first_node.top), 0.0, 1.0, "small child top offset");
    let second_node = node(&app, children[1]);
    assert_close(px(second_node.left), 0.0, 1.0, "large child left offset");
    assert_close(px(second_node.top), 16.0, 1.0, "large child top offset");
}

#[test]
fn indexed_stack_custom_alignment_keeps_max_child_size_in_auto_layout() {
    use bevy::ui::AlignItems;

    let mut app = test_app_with_ui();

    // `RenderIndexedStack` measures every child through the same
    // `RenderStack._computeSize` path (`rendering/stack.dart:765`),
    // so hidden children still drive the 50x50 auto stack size.
    let root = spawn_root(
        &mut app,
        Container::new().child(
            Column::new().align_items(AlignItems::FlexStart).child(
                IndexedStack::new(0)
                    .alignment(Alignment::custom(0.2, 0.6))
                    .child(Container::new().size_px(50.0, 50.0))
                    .child(Container::new().size_px(40.0, 30.0)),
            ),
        ),
    );
    let column = only_child(&app, root);
    let stack = only_child(&app, column);
    let children = children_of(&app, stack);
    assert_eq!(children.len(), 2);

    settle(&mut app, 5);

    assert_point_close(
        computed_size(&app, stack),
        Vec2::new(50.0, 50.0),
        1.0,
        "auto indexed stack keeps the max child size under custom alignment",
    );
    let hidden_node = node(&app, children[1]);
    assert_close(px(hidden_node.left), 6.0, 1.0, "hidden child left offset");
    assert_close(px(hidden_node.top), 16.0, 1.0, "hidden child top offset");
}

#[test]
fn stack_custom_alignment_keeps_imperative_relative_child_sized() {
    use bevy::ecs::hierarchy::ChildOf;

    let mut app = test_app_with_ui();
    let stack = spawn_root(
        &mut app,
        Stack::new().alignment(Alignment::custom(0.2, 0.6)),
    );
    let child = app
        .world_mut()
        .spawn((
            Node {
                width: Val::Px(50.0),
                height: Val::Px(40.0),
                ..Node::default()
            },
            ChildOf(stack),
        ))
        .id();

    settle(&mut app, 5);

    assert_point_close(
        computed_size(&app, stack),
        Vec2::new(50.0, 40.0),
        1.0,
        "imperative relative child keeps contributing to the stack size",
    );
    assert_point_close(
        computed_size(&app, child),
        Vec2::new(50.0, 40.0),
        1.0,
        "imperative child keeps its size",
    );
}
