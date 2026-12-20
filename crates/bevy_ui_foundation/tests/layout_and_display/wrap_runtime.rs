//! `Wrap` runtime constraint pass tests (found-layout-constraints
//! WP-11/C30, `rendering/wrap.dart:687-690`; WP-22-4/F-07 bound
//! stamps instead of pixel-extent fills).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::drop_non_drop,
    clippy::assert_is_empty,
    clippy::too_many_lines
)]

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ui::{AlignItems, FlexDirection, Node, Overflow, OverflowAxis, Val};
use bevy_ui_foundation::layout::WrapNode;
use bevy_ui_foundation::prelude::*;

use super::common::{
    assert_close, children_of, component_of, computed_size, node, test_app_with_ui,
};

fn settle(app: &mut App) {
    for _ in 0..5 {
        app.update();
    }
}

fn mutate_node(app: &mut App, entity: Entity, edit: impl FnOnce(&mut Node)) {
    let mut entity_mut = app.world_mut().entity_mut(entity);
    let mut node = entity_mut
        .get_mut::<Node>()
        .expect("test entity carries a Node");
    edit(&mut node);
}

/// A 400x600 definite column parent holding a wrap around one
/// shrink-pinned 1000x50 child (the oversize scenario): returns
/// `(parent, wrap, child)`.
fn spawn_oversize_wrap(app: &mut App) -> (Entity, Entity, Entity) {
    let mut commands = app.world_mut().commands();
    let parent = commands
        .spawn(Node {
            width: Val::Px(400.0),
            height: Val::Px(600.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            ..Default::default()
        })
        .id();
    let mut oversize_child = Container::new().size_px(1000.0, 50.0);
    // Pin the shrink factor so Taffy cannot fit the child into the
    // clamped wrap: it must keep its 1000px and overflow visibly,
    // like Flutter's loosely laid-out wrap child.
    oversize_child.style_mut().flex_shrink = 0.0;
    let wrap = Wrap::new()
        .child(oversize_child)
        .spawn_into(&mut commands, Some(parent));
    drop(commands);
    app.world_mut().flush();
    let child = children_of(app, wrap)[0];
    (parent, wrap, child)
}

#[test]
fn wrap_oversize_is_clamped_to_the_definite_parent_interval() {
    // Flutter finishes wrap layout with `constraints.constrain(...)`
    // (`rendering/wrap.dart:687-690`): a single 1000px child in a
    // 400px parent overflows visibly, but the wrap itself is capped
    // at the incoming maximum. Since WP-22-4 the cap is a
    // `max_width` bound stamp on the still-`auto` wrap root, not a
    // pixel extent fill (F-07).
    let mut app = test_app_with_ui();
    let (_parent, wrap, child) = spawn_oversize_wrap(&mut app);

    settle(&mut app);

    assert_eq!(
        node(&app, wrap).width,
        Val::Auto,
        "extent ownership is never taken (WP-22-4)"
    );
    assert_eq!(node(&app, wrap).max_width, Val::Px(400.0));
    assert_close(
        computed_size(&app, wrap).x,
        400.0,
        1.0,
        "clamped wrap width",
    );
    assert_eq!(
        component_of::<WrapNode>(&app, wrap).applied_max_width,
        Some(400.0),
        "the cap is recorded as a runtime stamp"
    );
    assert_eq!(
        component_of::<WrapNode>(&app, wrap).applied_min_width,
        None,
        "a tight point interval prescribes no minimum"
    );
    assert_close(
        computed_size(&app, child).x,
        1000.0,
        1.0,
        "the shrink-pinned child keeps its size and overflows visibly",
    );
    assert_eq!(
        node(&app, wrap).height,
        Val::Auto,
        "height extent untouched"
    );
}

#[test]
fn wrap_percent_child_resolves_against_the_minimum_prescription() {
    // A loose incoming interval floored by an ancestor minimum is a
    // genuine prescription: the wrap's measured 50px height is raised
    // to the 600px floor (`constrain`, `rendering/wrap.dart:687-690`),
    // so its `Percent(100)`-height child resolves against the
    // interval instead of the wrap's content height (WP-11/C30).
    // Since WP-22-4 the floor is a `min_height` stamp on the
    // still-`auto` wrap root (F-07).
    let mut app = test_app_with_ui();
    let mut commands = app.world_mut().commands();
    let root = commands
        .spawn(Node {
            width: Val::Px(800.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            ..Default::default()
        })
        .id();
    let floored = commands
        .spawn(Node {
            width: Val::Px(800.0),
            min_height: Val::Px(600.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            ..Default::default()
        })
        .id();
    commands.entity(root).add_child(floored);
    let wrap = Wrap::new()
        .child(
            Container::new()
                .w_px(120.0)
                .h_full()
                .child(Container::new().size_px(120.0, 50.0)),
        )
        .spawn_into(&mut commands, Some(floored));
    drop(commands);
    app.world_mut().flush();

    settle(&mut app);

    assert_eq!(
        node(&app, wrap).height,
        Val::Auto,
        "extent ownership is never taken (WP-22-4)"
    );
    assert_eq!(node(&app, wrap).min_height, Val::Px(600.0));
    assert_eq!(
        component_of::<WrapNode>(&app, wrap).applied_min_height,
        Some(600.0)
    );
    let child = children_of(&app, wrap)[0];
    assert_close(
        computed_size(&app, child).y,
        600.0,
        1.0,
        "the 100%-height child resolves against the prescribed interval",
    );
    assert_eq!(
        node(&app, wrap).width,
        Val::Auto,
        "the fitting width extent is never rewritten"
    );
}

#[test]
fn wrap_in_a_scrolling_height_stays_auto() {
    // Under a scrolling ancestor the height axis is unbounded
    // (Flutter hands cross-axis children an infinite maximum,
    // `rendering/wrap.dart:653-656`): no stamp is written there and
    // the wrap keeps its `auto` extents; the percent-height child
    // resolves against the content height, the documented Bevy
    // divergence (WP-11/C30).
    let mut app = test_app_with_ui();
    let mut commands = app.world_mut().commands();
    let parent = commands
        .spawn(Node {
            width: Val::Px(400.0),
            height: Val::Px(600.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            overflow: Overflow {
                x: OverflowAxis::Visible,
                y: OverflowAxis::Scroll,
            },
            ..Default::default()
        })
        .id();
    let wrap = Wrap::new()
        .child(
            Container::new()
                .w_px(120.0)
                .h_full()
                .child(Container::new().size_px(120.0, 50.0)),
        )
        .spawn_into(&mut commands, Some(parent));
    drop(commands);
    app.world_mut().flush();

    settle(&mut app);

    assert_eq!(node(&app, wrap).height, Val::Auto);
    assert_eq!(node(&app, wrap).min_height, Val::Auto);
    assert_eq!(node(&app, wrap).max_height, Val::Auto);
    let marker = component_of::<WrapNode>(&app, wrap);
    assert_eq!(marker.applied_min_height, None);
    assert_eq!(marker.applied_max_height, None);
    assert_close(
        computed_size(&app, wrap).y,
        50.0,
        1.0,
        "scroll-height wrap shrink-wraps to its content",
    );
    let child = children_of(&app, wrap)[0];
    assert_close(
        computed_size(&app, child).y,
        50.0,
        1.0,
        "child keeps content height",
    );
}

#[test]
fn wrap_inside_the_interval_keeps_shrink_wrapping() {
    // A wrap whose measured size already satisfies a definite
    // interval keeps shrink-wrapping to its runs (WP-11/C30): the
    // maximum stamps are upper bounds only and never inflate a
    // fitting wrap, and the tight 400x600 point interval must not be
    // mistaken for a minimum prescription.
    let mut app = test_app_with_ui();
    let mut commands = app.world_mut().commands();
    let parent = commands
        .spawn(Node {
            width: Val::Px(400.0),
            height: Val::Px(600.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            ..Default::default()
        })
        .id();
    let wrap = Wrap::new()
        .child(Container::new().size_px(100.0, 50.0))
        .child(Container::new().size_px(100.0, 50.0))
        .spawn_into(&mut commands, Some(parent));
    drop(commands);
    app.world_mut().flush();

    settle(&mut app);

    assert_eq!(node(&app, wrap).width, Val::Auto);
    assert_eq!(node(&app, wrap).height, Val::Auto);
    let marker = component_of::<WrapNode>(&app, wrap);
    assert_eq!(marker.applied_min_width, None);
    assert_eq!(marker.applied_min_height, None);
    assert_eq!(marker.applied_max_width, Some(400.0));
    assert_eq!(marker.applied_max_height, Some(600.0));
    let size = computed_size(&app, wrap);
    assert_close(size.x, 200.0, 1.0, "shrink-wrapped width");
    assert_close(size.y, 50.0, 1.0, "shrink-wrapped height");
}

#[test]
fn wrap_clamp_follows_content_shrink_and_regrowth_without_freezing() {
    // F-07 regression: Flutter re-derives `constrain` from the
    // incoming constraints on every layout (`wrap.dart:687-690`).
    // The old pixel fill froze at the first clamp: once
    // `measured == Px(fill)` it sat inside the interval forever, so
    // neither the child shrinking nor regrowing ever moved the wrap.
    let mut app = test_app_with_ui();
    let (_parent, wrap, child) = spawn_oversize_wrap(&mut app);
    settle(&mut app);
    assert_close(computed_size(&app, wrap).x, 400.0, 1.0, "initially capped");

    // Content shrinks inside the interval: the wrap shrink-wraps
    // again even though the 400px cap stamp is unchanged.
    mutate_node(&mut app, child, |node| node.width = Val::Px(100.0));
    settle(&mut app);
    assert_eq!(node(&app, wrap).width, Val::Auto);
    assert_eq!(node(&app, wrap).max_width, Val::Px(400.0));
    assert_close(
        computed_size(&app, wrap).x,
        100.0,
        1.0,
        "shrunk content shrink-wraps the wrap",
    );

    // Content regrows past the cap: capped again, and stable across
    // frames (no release/re-clamp oscillation).
    mutate_node(&mut app, child, |node| node.width = Val::Px(1000.0));
    settle(&mut app);
    assert_close(
        computed_size(&app, wrap).x,
        400.0,
        1.0,
        "regrown content is capped at the interval again",
    );
    settle(&mut app);
    assert_close(
        computed_size(&app, wrap).x,
        400.0,
        1.0,
        "the capped size is stable, not oscillating",
    );
}

#[test]
fn wrap_clamp_follows_parent_growth() {
    // F-07 regression (parent side): widening the definite parent
    // from 400px to 800px re-derives the cap; the previously frozen
    // 400px pixel fill would have kept the wrap at 400px forever
    // because the fill itself satisfies the widened interval.
    let mut app = test_app_with_ui();
    let (parent, wrap, child) = spawn_oversize_wrap(&mut app);
    settle(&mut app);
    assert_close(computed_size(&app, wrap).x, 400.0, 1.0, "initially capped");

    mutate_node(&mut app, parent, |node| node.width = Val::Px(800.0));
    settle(&mut app);

    assert_eq!(node(&app, wrap).max_width, Val::Px(800.0));
    assert_eq!(
        component_of::<WrapNode>(&app, wrap).applied_max_width,
        Some(800.0)
    );
    assert_close(
        computed_size(&app, wrap).x,
        800.0,
        1.0,
        "the wrap grows with its definite parent, capped at the new maximum",
    );
    assert_close(
        computed_size(&app, child).x,
        1000.0,
        1.0,
        "the shrink-pinned child still overflows visibly",
    );
}

#[test]
fn wrap_minimum_stamp_is_released_when_the_prescription_goes_away() {
    // The minimum side of F-07: removing the ancestor `min_height`
    // floor releases the recorded stamp back to `auto`, so the wrap
    // and its percent-height child shrink-wrap to content again
    // instead of staying pinned at the first clamped pixel size.
    let mut app = test_app_with_ui();
    let mut commands = app.world_mut().commands();
    let root = commands
        .spawn(Node {
            width: Val::Px(800.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            ..Default::default()
        })
        .id();
    let floored = commands
        .spawn(Node {
            width: Val::Px(800.0),
            min_height: Val::Px(600.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            ..Default::default()
        })
        .id();
    commands.entity(root).add_child(floored);
    let wrap = Wrap::new()
        .child(
            Container::new()
                .w_px(120.0)
                .h_full()
                .child(Container::new().size_px(120.0, 50.0)),
        )
        .spawn_into(&mut commands, Some(floored));
    drop(commands);
    app.world_mut().flush();
    settle(&mut app);
    let child = children_of(&app, wrap)[0];
    assert_eq!(node(&app, wrap).min_height, Val::Px(600.0));
    assert_close(
        computed_size(&app, child).y,
        600.0,
        1.0,
        "percent child raised by the floor",
    );

    mutate_node(&mut app, floored, |node| node.min_height = Val::Auto);
    settle(&mut app);

    assert_eq!(node(&app, wrap).min_height, Val::Auto);
    assert_eq!(
        component_of::<WrapNode>(&app, wrap).applied_min_height,
        None,
        "the released stamp is no longer recorded"
    );
    assert_close(
        computed_size(&app, wrap).y,
        50.0,
        1.0,
        "wrap shrink-wraps after the floor is removed",
    );
    assert_close(
        computed_size(&app, child).y,
        50.0,
        1.0,
        "percent child falls back to the content height",
    );
}

#[test]
fn wrap_host_max_width_bound_wins_over_the_stamp() {
    // Stamp ownership: a host-authored `max_width` is never
    // overwritten — the pass records nothing on that bound and the
    // host cap (250px, tighter than the 400px interval) governs.
    let mut app = test_app_with_ui();
    let (_parent, wrap, _child) = spawn_oversize_wrap(&mut app);
    mutate_node(&mut app, wrap, |node| node.max_width = Val::Px(250.0));

    settle(&mut app);

    assert_eq!(node(&app, wrap).max_width, Val::Px(250.0));
    assert_eq!(
        component_of::<WrapNode>(&app, wrap).applied_max_width,
        None,
        "a host bound is not adopted as a runtime stamp"
    );
    assert_close(
        computed_size(&app, wrap).x,
        250.0,
        1.0,
        "the host cap governs the wrap width",
    );
}

#[test]
fn wrap_explicit_extent_releases_recorded_stamps() {
    // Giving the wrap an explicit pixel width after a stamp was
    // recorded releases the stamp: the explicit extent owns the axis
    // and must not be silently capped by the stale interval stamp.
    let mut app = test_app_with_ui();
    let (_parent, wrap, _child) = spawn_oversize_wrap(&mut app);
    settle(&mut app);
    assert_eq!(node(&app, wrap).max_width, Val::Px(400.0));

    mutate_node(&mut app, wrap, |node| node.width = Val::Px(333.0));
    settle(&mut app);

    assert_eq!(node(&app, wrap).width, Val::Px(333.0));
    assert_eq!(node(&app, wrap).max_width, Val::Auto);
    let marker = component_of::<WrapNode>(&app, wrap);
    assert_eq!(marker.applied_max_width, None);
    assert_eq!(marker.applied_min_width, None);
    assert_close(
        computed_size(&app, wrap).x,
        333.0,
        1.0,
        "the explicit host extent wins",
    );
}
