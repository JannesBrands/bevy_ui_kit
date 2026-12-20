//! `LayoutBuilder` rebuild-policy & orientation builders (WP-8:
//! A3/A4/F2, re-audit ADAPT-06/ADAPT-07).
//!
//! Flutter references: `widgets/layout_builder.dart` (builder receives
//! the real incoming constraints `:341,446-449`; the child element is
//! updated in place `:247`; `updateShouldRebuild`/`_needsBuild`
//! `:52-72,176-198,267-270`; the render object sizes to its child
//! `performLayout` `:444-454`) and `widgets/orientation_builder.dart`
//! (orientation from constraint maxima, unbounded ⇒ portrait
//! `:44-51`; device orientation from the media query `:107-111`).
//! Bevy/Taffy runs these builders in `PostLayout`, so every resize is
//! observed in the resize frame and the rebuilt subtree lays out in
//! the next pass (the documented one-pass lag).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::ui::{AlignItems, Node, Val};
use bevy_ui_foundation::layout::{
    BoxConstraints, LayoutBuilder, LayoutBuilderNode, OrientationBuilder, RebuildFilter,
};
use bevy_ui_foundation::prelude::*;

use super::common::{assert_close, children_of, computed_size, spawn_root, test_app_with_ui};

fn only_child_via(app: &bevy::app::App, parent: Entity) -> Entity {
    let children = children_of(app, parent);
    assert_eq!(children.len(), 1, "expected exactly one child");
    children[0]
}

#[derive(Component)]
struct KeepMarker;

fn resize(app: &mut bevy::app::App, entity: Entity, width: f32, height: f32) {
    if let Some(mut style) = app.world_mut().entity_mut(entity).get_mut::<Node>() {
        style.width = Val::Px(width);
        style.height = Val::Px(height);
    }
}

#[test]
fn quantized_filter_suppresses_sub_step_resize_and_keeps_child() {
    let mut app = test_app_with_ui();
    let builds = Arc::new(AtomicUsize::new(0));
    let builds_in_builder = Arc::clone(&builds);

    // WP-8/A4: `Quantized(8dp)` — a resize inside one 8px bucket must
    // not respawn the subtree (Flutter rebuilds only when the layout
    // info changes, `layout_builder.dart:267-270`).
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(200.0, 100.0)
            .align_items(AlignItems::FlexStart)
            .child(
                LayoutBuilder::new(move |_constraints, root, commands| {
                    builds_in_builder.fetch_add(1, Ordering::SeqCst);
                    commands.spawn((bevy::ecs::hierarchy::ChildOf(root), Node::default()));
                })
                .rebuild_filter(RebuildFilter::Quantized(8.0)),
            ),
    );
    let builder_root = only_child_via(&app, root);
    app.update();
    app.update();
    assert_eq!(builds.load(Ordering::SeqCst), 1);
    let child = only_child_via(&app, builder_root);

    // 200 -> 203 stays in bucket floor(/8) = 25: no rebuild, same child.
    resize(&mut app, root, 203.0, 100.0);
    app.update();
    app.update();
    assert_eq!(
        builds.load(Ordering::SeqCst),
        1,
        "sub-step resize must not rebuild"
    );
    assert_eq!(
        only_child_via(&app, builder_root),
        child,
        "child entity survives a sub-step resize"
    );

    // 203 -> 208 crosses into bucket 26: exactly one rebuild, and the
    // legacy callback despawns the previous child (entity changes).
    resize(&mut app, root, 208.0, 100.0);
    app.update();
    assert_eq!(builds.load(Ordering::SeqCst), 2);
    assert_ne!(
        only_child_via(&app, builder_root),
        child,
        "crossing the step rebuilds (legacy despawn)"
    );
}

#[test]
fn every_change_legacy_replaces_child_on_resize() {
    // Counter-probe for the quantized test: the default legacy builder
    // (`EveryChange`) reproduces the pre-WP-8 full-despawn behaviour.
    let mut app = test_app_with_ui();
    let builds = Arc::new(AtomicUsize::new(0));
    let builds_in_builder = Arc::clone(&builds);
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
    let builder_root = only_child_via(&app, root);
    app.update();
    app.update();
    assert_eq!(builds.load(Ordering::SeqCst), 1);
    let child = only_child_via(&app, builder_root);

    resize(&mut app, root, 201.0, 100.0);
    app.update();
    assert_eq!(builds.load(Ordering::SeqCst), 2, "1px resize rebuilds");
    assert_ne!(
        only_child_via(&app, builder_root),
        child,
        "legacy builder despawns the previous child"
    );
}

#[test]
fn reusing_builder_preserves_child_entity_marker_and_focus() {
    // WP-8/A4 acceptance: a reusing builder that leaves its child
    // untouched keeps the entity — marker component and Bevy
    // `InputFocus` included — across an extent change (Flutter's
    // `updateChild` element retention, `layout_builder.dart:247`).
    let mut app = test_app_with_ui();
    let builds = Arc::new(AtomicUsize::new(0));
    let builds_in_builder = Arc::clone(&builds);
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(200.0, 100.0)
            .align_items(AlignItems::FlexStart)
            .child(LayoutBuilder::reusing(move |ctx, commands| {
                builds_in_builder.fetch_add(1, Ordering::SeqCst);
                if ctx.previous_children.is_empty() {
                    commands.spawn((
                        bevy::ecs::hierarchy::ChildOf(ctx.root),
                        Node::default(),
                        KeepMarker,
                    ));
                }
                // Otherwise: keep the previous generation as-is.
            })),
    );
    let builder_root = only_child_via(&app, root);
    app.update();
    app.update();
    assert_eq!(builds.load(Ordering::SeqCst), 1);
    let child = only_child_via(&app, builder_root);
    assert!(app.world().get::<KeepMarker>(child).is_some());
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(child, FocusCause::Navigated);

    resize(&mut app, root, 320.0, 100.0);
    app.update();
    app.update();
    assert_eq!(
        builds.load(Ordering::SeqCst),
        2,
        "the reusing builder re-ran for the new extent"
    );
    assert_eq!(
        only_child_via(&app, builder_root),
        child,
        "child entity is stable across the rebuild"
    );
    assert!(
        app.world().get::<KeepMarker>(child).is_some(),
        "marker component survived (no despawn)"
    );
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(child),
        "InputFocus survived the extent change"
    );
}

#[test]
fn force_rebuild_reruns_at_unchanged_extent() {
    // ADAPT-07: `force_rebuild()` is the ECS spelling of Flutter's
    // `_needsBuild` (`layout_builder.dart:263-270`) — the builder
    // re-runs even though the constraints are bit-identical.
    let mut app = test_app_with_ui();
    let builds = Arc::new(AtomicUsize::new(0));
    let builds_in_builder = Arc::clone(&builds);
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(200.0, 100.0)
            .align_items(AlignItems::FlexStart)
            .child(LayoutBuilder::new(move |_constraints, _root, _commands| {
                builds_in_builder.fetch_add(1, Ordering::SeqCst);
            })),
    );
    let builder_root = only_child_via(&app, root);
    app.update();
    app.update();
    assert_eq!(builds.load(Ordering::SeqCst), 1);
    app.update();
    assert_eq!(builds.load(Ordering::SeqCst), 1, "steady state is idle");

    if let Some(mut node) = app
        .world_mut()
        .entity_mut(builder_root)
        .get_mut::<LayoutBuilderNode>()
    {
        node.force_rebuild();
    }
    app.update();
    assert_eq!(builds.load(Ordering::SeqCst), 2, "forced rebuild ran");
    let _ = root;
}

#[test]
fn own_pixel_width_is_tight_for_the_builder_in_real_layout() {
    // WP-8/A3 with real Taffy layout: the builder root's own pixel
    // width (200) is tight inside the definite 800px parent.
    let mut app = test_app_with_ui();
    let captured: Arc<Mutex<Option<BoxConstraints>>> = Arc::new(Mutex::new(None));
    let captured_in_builder = Arc::clone(&captured);
    let mut builder = LayoutBuilder::new(move |constraints, _root, _commands| {
        *captured_in_builder.lock().expect("capture lock") = Some(*constraints);
    });
    builder.style_mut().width = Val::Px(200.0);
    let _root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(AlignItems::FlexStart)
            .child(builder),
    );
    app.update();
    app.update();
    let constraints = captured
        .lock()
        .expect("capture lock")
        .expect("layout builder ran");
    assert!(constraints.has_tight_width(), "own Px width is tight");
    assert_close(constraints.max_width, 200.0, 0.01, "builder tight width");
}

#[test]
fn orientation_builder_rebuilds_only_on_flip_in_real_layout() {
    // `orientation_builder.dart:44-51`: 400x300 is landscape; growing
    // the height past the width flips exactly once; same-orientation
    // resizes never rebuild.
    let mut app = test_app_with_ui();
    let seen: Arc<Mutex<Vec<MediaQueryOrientation>>> = Arc::new(Mutex::new(Vec::new()));
    let seen_in_builder = Arc::clone(&seen);
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(400.0, 300.0)
            .align_items(AlignItems::FlexStart)
            .child(OrientationBuilder::new(
                move |orientation, root, commands| {
                    seen_in_builder
                        .lock()
                        .expect("orientation log lock")
                        .push(orientation);
                    commands.spawn((bevy::ecs::hierarchy::ChildOf(root), Node::default()));
                },
            )),
    );
    app.update();
    app.update();
    assert_eq!(
        seen.lock().expect("orientation log lock").as_slice(),
        [MediaQueryOrientation::Landscape]
    );

    resize(&mut app, root, 420.0, 300.0);
    app.update();
    app.update();
    assert_eq!(
        seen.lock().expect("orientation log lock").len(),
        1,
        "landscape-to-landscape resize does not rebuild"
    );

    resize(&mut app, root, 420.0, 500.0);
    app.update();
    app.update();
    assert_eq!(
        seen.lock().expect("orientation log lock").as_slice(),
        [
            MediaQueryOrientation::Landscape,
            MediaQueryOrientation::Portrait
        ],
        "the flip rebuilds exactly once with the new orientation"
    );
}

#[test]
fn builder_root_sizes_from_its_built_child() {
    // ADAPT-06/`layout_builder.dart:444-454`: with the default auto
    // style the builder root takes the child's size
    // (`size = constrain(child)`) instead of a fixed extent.
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(400.0, 300.0)
            .align_items(AlignItems::FlexStart)
            .child(LayoutBuilder::new(|_constraints, root, commands| {
                Container::new()
                    .size_px(120.0, 80.0)
                    .spawn_into(commands, Some(root));
            })),
    );
    let builder_root = only_child_via(&app, root);
    app.update();
    app.update();
    app.update();
    let size = computed_size(&app, builder_root);
    assert_close(size.x, 120.0, 1.0, "builder root width from child");
    assert_close(size.y, 80.0, 1.0, "builder root height from child");
    let _ = children_of(&app, builder_root);
}
