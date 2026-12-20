//! `PostLayout` runtime sizing (WP-13/A-18): the flex/stack/sizing/
//! layout-builder syncs run in `UiSystems::PostLayout`, so they
//! measure *this* frame's fresh `ComputedNode` layout and their
//! `Node` writes land in the first following layout pass.
//!
//! Flutter references are the `rendering/flex.dart:1290` (`idealMainSize`
//! takes a finite maximum in the same `performLayout`,
//! `rendering/flex.dart:1308`), `rendering/stack.dart:622`
//! (`_computeSize`), `rendering/shifted_box.dart`
//! (`RenderFractionallySizedOverflowBox`), and
//! `widgets/layout_builder.dart` sources noted per test. Each test
//! resizes a definite parent and asserts the runtime `Node` write
//! happened in the *same* frame as the resize's layout pass (which
//! the old `Update` registration could not do: it read the previous
//! frame's measurements), then that the settled size lands in the
//! next layout pass.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::drop_non_drop,
    clippy::assert_is_empty,
    clippy::too_many_lines,
    clippy::panic
)]

use bevy::ecs::entity::Entity;
use bevy::ui::{AlignItems, Node, Val};
use bevy_ui_foundation::layout::LayoutBuilder;
use bevy_ui_foundation::prelude::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::common::{
    assert_close, children_of, computed_size, node, px, spawn_root, test_app_with_ui,
};

fn only_child(app: &bevy::app::App, parent: Entity) -> Entity {
    let children = children_of(app, parent);
    assert_eq!(children.len(), 1, "expected exactly one child");
    children[0]
}

/// Resizes `entity`'s style extent (the definite-parent resize the
/// runtime systems measure).
fn resize(app: &mut bevy::app::App, entity: Entity, width: f32, height: f32) {
    if let Some(mut style) = app.world_mut().entity_mut(entity).get_mut::<Node>() {
        style.width = Val::Px(width);
        style.height = Val::Px(height);
    }
}

#[test]
fn flex_fill_writes_in_the_resize_frame_and_settles_next_pass() {
    let mut app = test_app_with_ui();

    // `MainAxisSize.max` under a finite maximum takes the whole extent
    // (`rendering/flex.dart:1290` › `idealMainSize`).
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(200.0, 400.0)
            .align_items(AlignItems::FlexStart)
            .child(Column::new().child(Container::new().size_px(50.0, 50.0))),
    );
    let column = only_child(&app, root);

    app.update();
    app.update();
    app.update();
    assert_close(
        computed_size(&app, column).y,
        400.0,
        1.0,
        "settled column height",
    );
    assert_eq!(node(&app, column).height, Val::Px(400.0));

    // Resize the definite parent 400 -> 500. The flex system runs in
    // PostLayout, so it measures the fresh 500px parent in the same
    // frame and the fill write is already on the node; the settled
    // computed size follows in the next layout pass.
    resize(&mut app, root, 200.0, 500.0);
    app.update();
    assert_eq!(
        node(&app, column).height,
        Val::Px(500.0),
        "PostLayout fill write lands in the resize frame"
    );

    app.update();
    assert_close(
        computed_size(&app, column).y,
        500.0,
        1.0,
        "column height one layout pass after the PostLayout write",
    );
}

#[test]
fn flex_fill_releases_to_auto_when_parent_becomes_indefinite() {
    let mut app = test_app_with_ui();

    // A definite parent fills the column (see the resize test above);
    // making the parent indefinite afterwards releases the recorded
    // fill instead of freezing the stale pixel height, matching
    // Flutter's unbounded `MainAxisSize.max` shrink-wrap fallback
    // (`rendering/flex.dart:1290`).
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(200.0, 400.0)
            .align_items(AlignItems::FlexStart)
            .child(Column::new().child(Container::new().size_px(50.0, 50.0))),
    );
    let column = only_child(&app, root);

    app.update();
    app.update();
    app.update();
    assert_eq!(node(&app, column).height, Val::Px(400.0));

    if let Some(mut style) = app.world_mut().entity_mut(root).get_mut::<Node>() {
        style.height = Val::Auto;
    }
    app.update();
    assert_eq!(
        node(&app, column).height,
        Val::Auto,
        "recorded fill releases in the same PostLayout pass"
    );

    app.update();
    assert_close(
        computed_size(&app, column).y,
        50.0,
        1.0,
        "released column shrink-wraps its child",
    );
}

#[test]
fn fractional_sizing_writes_in_the_resize_frame_and_settles_next_pass() {
    let mut app = test_app_with_ui();

    // `RenderFractionallySizedOverflowBox` sizes its child to
    // `factor * max` and itself to the child
    // (`rendering/shifted_box.dart` › `performLayout`).
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(AlignItems::FlexStart)
            .child(FractionallySizedBox::uniform(0.5).child(Container::new())),
    );
    let outer = only_child(&app, root);
    let inner = only_child(&app, outer);

    app.update();
    app.update();
    app.update();
    assert_eq!(node(&app, inner).width, Val::Px(400.0));
    assert_close(
        computed_size(&app, outer).x,
        400.0,
        1.0,
        "settled outer width",
    );

    resize(&mut app, root, 400.0, 300.0);
    app.update();
    assert_eq!(
        node(&app, inner).width,
        Val::Px(200.0),
        "sizing pass measures the fresh parent in the resize frame"
    );
    assert_eq!(node(&app, inner).height, Val::Px(150.0));

    app.update();
    assert_close(
        computed_size(&app, outer).x,
        200.0,
        1.0,
        "outer width one layout pass after the PostLayout write",
    );
    assert_close(
        px(node(&app, inner).width),
        200.0,
        1.0,
        "inner width style after resize",
    );
}

#[test]
fn stack_biggest_writes_in_the_resize_frame_and_settles_next_pass() {
    let mut app = test_app_with_ui();

    // A positioned-only stack takes the biggest definite size
    // (`rendering/stack.dart:659`).
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(300.0, 200.0)
            .align_items(AlignItems::FlexStart)
            .child(
                Stack::new().child(
                    Positioned::new()
                        .left(Val::Px(8.0))
                        .child(Container::new().size_px(10.0, 10.0)),
                ),
            ),
    );
    let stack = only_child(&app, root);

    app.update();
    app.update();
    app.update();
    assert_eq!(node(&app, stack).width, Val::Px(300.0));

    resize(&mut app, root, 200.0, 120.0);
    app.update();
    assert_eq!(
        node(&app, stack).width,
        Val::Px(200.0),
        "stack sizing measures the fresh parent in the resize frame"
    );
    assert_eq!(node(&app, stack).height, Val::Px(120.0));

    app.update();
    assert_close(
        computed_size(&app, stack).x,
        200.0,
        1.0,
        "stack width one layout pass after the PostLayout write",
    );
}

#[test]
fn layout_builder_rebuilds_in_the_resize_frame_postlayout_pass() {
    let mut app = test_app_with_ui();
    let builds = Arc::new(AtomicUsize::new(0));
    let builds_in_builder = Arc::clone(&builds);

    // Flutter runs the builder during layout with the incoming
    // constraints (`widgets/layout_builder.dart` › `performLayout`);
    // the Bevy equivalent observes the fresh parent extent in
    // PostLayout and rebuilds in that same frame.
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(200.0, 100.0)
            .align_items(AlignItems::FlexStart)
            .child(LayoutBuilder::new(move |_constraints, root, commands| {
                builds_in_builder.fetch_add(1, Ordering::SeqCst);
                commands.spawn((bevy::ecs::hierarchy::ChildOf(root), Node::default()));
            })),
    );
    let _builder = only_child(&app, root);

    app.update();
    app.update();
    let settled = builds.load(Ordering::SeqCst);
    assert_eq!(settled, 1, "builder ran once for the spawn extent");

    resize(&mut app, root, 200.0, 180.0);
    app.update();
    assert_eq!(
        builds.load(Ordering::SeqCst),
        settled + 1,
        "builder observes the fresh parent extent in the resize frame's PostLayout pass"
    );

    app.update();
    assert_eq!(
        builds.load(Ordering::SeqCst),
        settled + 1,
        "unchanged extent never re-runs the builder"
    );
}
