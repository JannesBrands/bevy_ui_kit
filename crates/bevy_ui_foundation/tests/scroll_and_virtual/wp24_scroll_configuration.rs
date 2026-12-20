//! WP-24-8 scroll-configuration inheritance tests (found-scroll-sliver
//! SCROLL-04): `ScrollConfiguration.of` ancestor resolution — a
//! `ScrollBehaviorComponent` pane shadows the app-wide resource for
//! its subtree, nearer ancestors win, and ancestor/resource edits
//! propagate live.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_precision_loss,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::excessive_precision,
    clippy::suboptimal_flops,
    clippy::doc_markdown,
    clippy::field_reassign_with_default,
    clippy::items_after_statements,
    clippy::explicit_iter_loop,
    clippy::too_many_lines,
    clippy::redundant_clone,
    clippy::assert_is_empty
)]

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy_ui_foundation::ScrollViewState;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::scroll::{
    AxisDirection, ScrollBehaviorResource, ScrollConfig, ScrollDecelerationRate, ScrollDragDevices,
    ScrollPhysics, ScrollPlatform,
};

use super::common::scroll_test_app;

// ---------------------------------------------------------------------------
// WP-24-8 (found-scroll-sliver SCROLL-04): `ScrollConfiguration.of`
// ancestor inheritance — a `ScrollBehaviorComponent` pane shadows the
// app-wide resource for its subtree, nearer ancestors win, and edits
// (ancestor mutation/removal, resource swap) propagate live.
// ---------------------------------------------------------------------------

fn vertical_view_under(app: &mut App, parent: Option<Entity>) -> Entity {
    let mut commands = app.world_mut().commands();
    let entity = ScrollView::vertical()
        .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
        .spawn_into(&mut commands, parent);
    app.world_mut().flush();
    entity
}

fn ios_touch_behavior() -> ScrollBehaviorResource {
    ScrollBehaviorResource::platform(ScrollPlatform::Ios).with_config(
        ScrollConfig::platform(ScrollPlatform::Ios).with_drag_devices(ScrollDragDevices::TOUCH),
    )
}

#[test]
fn ancestor_scroll_behavior_shadows_resource_and_propagates_live() {
    // SCROLL-04 (`scroll_configuration.dart:396-417`): `of(context)`
    // resolves the *nearest* `ScrollConfiguration`; the app-wide
    // resource is only the fallback. iOS preset values: bouncing
    // physics (`getScrollPhysics`, `:227-257`), here with touch-only
    // drag devices stamped on the ancestor.
    let mut app = scroll_test_app();
    app.insert_resource(ScrollBehaviorResource::platform(ScrollPlatform::Android));
    let pane = app
        .world_mut()
        .spawn(ScrollBehaviorComponent::new(ios_touch_behavior()))
        .id();
    let inside = vertical_view_under(&mut app, Some(pane));
    let outside = vertical_view_under(&mut app, None);
    app.update();

    let inside_config = app.world().entity(inside).get::<ScrollConfig>().unwrap();
    assert_eq!(inside_config.physics, ScrollPhysics::Bouncing);
    assert_eq!(inside_config.platform, Some(ScrollPlatform::Ios));
    assert_eq!(inside_config.drag_devices, ScrollDragDevices::TOUCH);
    let inside_state = app.world().entity(inside).get::<ScrollViewState>().unwrap();
    assert_eq!(inside_state.physics, ScrollPhysics::Bouncing);
    let outside_config = app.world().entity(outside).get::<ScrollConfig>().unwrap();
    assert_eq!(outside_config.physics, ScrollPhysics::Clamping);
    assert_eq!(outside_config.platform, Some(ScrollPlatform::Android));

    // Live ancestor edit: the component under the pane is replaced
    // (Android preset) — the descendant follows, the outsider (on the
    // Android resource) is unchanged in kind.
    app.world_mut()
        .entity_mut(pane)
        .insert(ScrollBehaviorComponent::platform(ScrollPlatform::Android));
    app.update();
    let inside_config = app.world().entity(inside).get::<ScrollConfig>().unwrap();
    assert_eq!(inside_config.physics, ScrollPhysics::Clamping);
    assert_eq!(inside_config.platform, Some(ScrollPlatform::Android));
    assert_eq!(inside_config.drag_devices, ScrollDragDevices::ALL);

    // Live resource edit: the outsider follows the resource; the
    // ancestor-backed descendant does not (the nearer configuration
    // shadows it wholesale).
    app.insert_resource(ios_touch_behavior());
    app.update();
    let outside_config = app.world().entity(outside).get::<ScrollConfig>().unwrap();
    assert_eq!(outside_config.physics, ScrollPhysics::Bouncing);
    assert_eq!(outside_config.drag_devices, ScrollDragDevices::TOUCH);
    let inside_config = app.world().entity(inside).get::<ScrollConfig>().unwrap();
    assert_eq!(inside_config.physics, ScrollPhysics::Clamping);
    assert_eq!(inside_config.platform, Some(ScrollPlatform::Android));

    // Removing the ancestor component falls back to the resource
    // (Flutter without an in-scope `ScrollConfiguration` reads the
    // default behavior, `scroll_configuration.dart:407-412`).
    app.world_mut()
        .entity_mut(pane)
        .remove::<ScrollBehaviorComponent>();
    app.update();
    let inside_config = app.world().entity(inside).get::<ScrollConfig>().unwrap();
    assert_eq!(inside_config.physics, ScrollPhysics::Bouncing);
    assert_eq!(inside_config.platform, Some(ScrollPlatform::Ios));
    assert_eq!(inside_config.drag_devices, ScrollDragDevices::TOUCH);
}

#[test]
fn nearer_ancestor_scroll_behavior_wins_over_farther() {
    // Nested `ScrollConfiguration`s: the innermost ancestor is the
    // one `of(context)` finds. macOS preset values: bouncing + fast
    // deceleration (`scroll_configuration.dart:227-257`).
    let mut app = scroll_test_app();
    let outer = app
        .world_mut()
        .spawn(ScrollBehaviorComponent::platform(ScrollPlatform::Ios))
        .id();
    let inner = app
        .world_mut()
        .spawn((
            ScrollBehaviorComponent::platform(ScrollPlatform::MacOs),
            bevy::ecs::hierarchy::ChildOf(outer),
        ))
        .id();
    let deep = vertical_view_under(&mut app, Some(inner));
    let shallow = vertical_view_under(&mut app, Some(outer));
    app.update();

    let deep_config = app.world().entity(deep).get::<ScrollConfig>().unwrap();
    assert_eq!(deep_config.platform, Some(ScrollPlatform::MacOs));
    assert_eq!(deep_config.physics, ScrollPhysics::Bouncing);
    assert_eq!(deep_config.deceleration_rate, ScrollDecelerationRate::Fast);

    let shallow_config = app.world().entity(shallow).get::<ScrollConfig>().unwrap();
    assert_eq!(shallow_config.platform, Some(ScrollPlatform::Ios));
    assert_eq!(
        shallow_config.deceleration_rate,
        ScrollDecelerationRate::Normal
    );
}

#[test]
fn builder_explicit_and_host_divergence_block_live_inheritance() {
    // Resolution order stays: builder-explicit > ancestor > resource.
    // A direct edit of the live `ScrollConfig` component (the Bevy
    // live-edit path) owns its field group against later ancestor
    // edits, while untouched groups keep inheriting.
    let mut app = scroll_test_app();
    let reversed_ios = ScrollBehaviorResource::platform(ScrollPlatform::Ios)
        .with_config(ScrollConfig::platform(ScrollPlatform::Ios).with_reverse(true));
    let pane = app
        .world_mut()
        .spawn(ScrollBehaviorComponent::new(reversed_ios))
        .id();
    let plain = vertical_view_under(&mut app, Some(pane));
    let explicit = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .physics(ScrollPhysics::Clamping)
            .spawn_into(&mut commands, Some(pane));
        app.world_mut().flush();
        entity
    };
    app.update();

    // Inherited reverse flips the plain root's direction.
    let plain_config = app.world().entity(plain).get::<ScrollConfig>().unwrap();
    assert!(plain_config.reverse, "ancestor reverse inherited");
    assert_eq!(
        app.world()
            .entity(plain)
            .get::<ScrollViewState>()
            .unwrap()
            .axis_direction,
        AxisDirection::Up
    );
    // Builder-explicit physics blocks the ancestor's bouncing; the
    // platform stamp still inherits.
    let explicit_config = app.world().entity(explicit).get::<ScrollConfig>().unwrap();
    assert_eq!(explicit_config.physics, ScrollPhysics::Clamping);
    assert_eq!(explicit_config.platform, Some(ScrollPlatform::Ios));

    // Host divergence: flipping `reverse` directly on the component
    // wins over the (still reversed) ancestor from now on.
    app.world_mut()
        .entity_mut(plain)
        .get_mut::<ScrollConfig>()
        .unwrap()
        .reverse = false;
    app.update();
    let plain_config = app.world().entity(plain).get::<ScrollConfig>().unwrap();
    assert!(!plain_config.reverse, "host edit owns the direction group");

    // A later ancestor edit still propagates to the groups the host
    // left alone (physics follows Android) but not to the owned one.
    app.world_mut()
        .entity_mut(pane)
        .insert(ScrollBehaviorComponent::new(
            ScrollBehaviorResource::platform(ScrollPlatform::Android)
                .with_config(ScrollConfig::platform(ScrollPlatform::Android).with_reverse(true)),
        ));
    app.update();
    let plain_config = app.world().entity(plain).get::<ScrollConfig>().unwrap();
    assert_eq!(plain_config.physics, ScrollPhysics::Clamping);
    assert_eq!(plain_config.platform, Some(ScrollPlatform::Android));
    assert!(!plain_config.reverse, "owned direction survives the edit");
}

#[test]
fn ancestor_scrollbars_switch_toggles_overlay_live() {
    // The `scrollbars` switch (`ScrollBehavior.copyWith(scrollbars:)`,
    // `scroll_configuration.dart:85-105`) reconciles live from the
    // ancestor: on spawns the default overlay, off despawns it.
    use bevy::ecs::hierarchy::ChildOf;
    use bevy::ecs::query::With;

    let mut app = scroll_test_app();
    let pane = app
        .world_mut()
        .spawn(ScrollBehaviorComponent::new(
            ScrollBehaviorResource::platform(ScrollPlatform::MacOs).with_scrollbars(true),
        ))
        .id();
    let root = vertical_view_under(&mut app, Some(pane));
    app.update();

    let track_count = |app: &mut App, root: Entity| {
        let mut tracks = app
            .world_mut()
            .query_filtered::<&ChildOf, With<bevy_ui_foundation::ScrollViewScrollbarTrack>>();
        tracks
            .iter(app.world())
            .filter(|child_of| child_of.parent() == root)
            .count()
    };
    assert_eq!(track_count(&mut app, root), 1, "ancestor switch spawns");

    app.world_mut()
        .entity_mut(pane)
        .insert(ScrollBehaviorComponent::new(
            ScrollBehaviorResource::platform(ScrollPlatform::MacOs).with_scrollbars(false),
        ));
    app.update();
    app.update();
    assert_eq!(track_count(&mut app, root), 0, "ancestor switch removes");
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(!state.show_scrollbar, "state mirrors the removed overlay");
}
