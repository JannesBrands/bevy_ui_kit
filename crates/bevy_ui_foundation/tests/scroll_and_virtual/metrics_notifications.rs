//! WP-7 scroll-notification metrics tests (found-scroll-sliver WP-7:
//! SCROLL-13 metrics snapshot + user flag + depth, FEHL-08 depth
//! filtering, S-14 ballistic/driven overscroll and edge-drag direction).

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

use super::helpers::offset_of;
use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::message::Messages;
use bevy::math::Vec2;
use bevy::ui::ComputedNode;
use bevy_ui_foundation::ScrollViewState;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::scroll::{
    AxisDirection, ScrollAxis, ScrollDirection, ScrollMetricsSnapshot, ScrollNotification,
    ScrollRestorationStore, ScrollTo,
};

use super::common::{scroll_test_app, tick};
use super::{send_wheel, spawn_vertical_view, trigger_drag, trigger_drag_end, trigger_drag_start};

fn drain_notifications(app: &mut App) -> Vec<ScrollNotification> {
    app.world_mut()
        .resource_mut::<Messages<ScrollNotification>>()
        .drain()
        .collect()
}

#[test]
fn external_jump_snapshot_without_user_scroll() {
    // SCROLL-13: a programmatic jump carries a full metrics snapshot
    // (Flutter `ScrollUpdateNotification.metrics`, a `FixedScrollMetrics`
    // copy of pixels/range/viewport/axisDirection/devicePixelRatio,
    // `widgets/scroll_metrics.dart:175-220`) but no UserScroll direction:
    // Flutter dispatches `UserScrollNotification` only from
    // `applyUserOffset`/`pointerScroll`
    // (`scroll_position_with_single_context.dart:124-168,210-231`).
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 1_000.0),
        false,
    );
    tick(&mut app, 0.01);
    let _ = drain_notifications(&mut app);

    app.world_mut()
        .write_message(ScrollTo::jump(root, Vec2::new(0.0, 250.0)));
    tick(&mut app, 0.01);
    let got = drain_notifications(&mut app);

    let updated = got.iter().find_map(|n| match n {
        ScrollNotification::Updated { .. } => Some(*n),
        _ => None,
    });
    let updated = updated.expect("jump emits Updated");
    assert_eq!(updated.entity(), root);
    assert!(!updated.user_initiated(), "a jump is not user-driven");
    assert_eq!(updated.depth(), 0, "top-level view has depth 0");
    let metrics = updated.metrics();
    assert_eq!(metrics.pixels, Vec2::new(0.0, 250.0));
    assert_eq!(metrics.min_extent, Vec2::ZERO);
    assert_eq!(
        metrics.max_extent,
        Vec2::new(0.0, 800.0),
        "max offset per axis: content fits horizontally (400 - 400)"
    );
    assert_eq!(metrics.viewport, Vec2::new(400.0, 200.0));
    assert_eq!(metrics.axis_direction, AxisDirection::Down);
    assert_eq!(metrics.scale_factor, 1.0, "headless fallback DPR");
    assert!(
        !got.iter().any(|n| matches!(
            n,
            ScrollNotification::UserScroll {
                direction: ScrollDirection::Reverse,
                ..
            }
        )),
        "programmatic jump must not emit UserScroll(Reverse), got {got:?}"
    );
}

#[test]
fn snapshot_scale_factor_follows_computed_node() {
    // The snapshot scale comes from the node's `inverse_scale_factor`
    // (DPR 2 <-> 0.5), like the tolerance refresh in
    // `measure_from_computed` (S-02).
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 1_000.0),
        false,
    );
    app.world_mut().entity_mut(root).insert(ComputedNode {
        inverse_scale_factor: 0.5,
        ..ComputedNode::default()
    });
    app.world_mut()
        .write_message(ScrollTo::jump(root, Vec2::new(0.0, 100.0)));
    tick(&mut app, 0.01);
    let got = drain_notifications(&mut app);
    let updated = got
        .iter()
        .find(|n| matches!(n, ScrollNotification::Updated { .. }));
    assert!(
        updated.is_some_and(|n| n.metrics().scale_factor == 2.0),
        "snapshot scale is 1 / inverse_scale_factor, got {got:?}"
    );
}

#[test]
fn drag_emits_user_scroll_with_user_flag_and_snapshot() {
    // SCROLL-13: a drag is user-driven (tracker + applyUserOffset), so
    // its Started/Updated/UserScroll/Ended all carry
    // `user_initiated == true`, latched until the activity ends.
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 1_000.0),
        false,
    );
    tick(&mut app, 0.01);
    let _ = drain_notifications(&mut app);

    trigger_drag_start(&mut app, root);
    tick(&mut app, 0.01);
    trigger_drag(&mut app, root, Vec2::new(0.0, -50.0), Vec2::new(0.0, -50.0));
    app.update();
    let during = drain_notifications(&mut app);

    let user_scroll = during.iter().find(|n| {
        matches!(
            n,
            ScrollNotification::UserScroll {
                direction: ScrollDirection::Reverse,
                ..
            }
        )
    });
    let user_scroll = user_scroll.expect("drag emits UserScroll(Reverse)");
    assert!(user_scroll.user_initiated());
    assert_eq!(user_scroll.depth(), 0);
    assert_eq!(user_scroll.metrics().max_extent, Vec2::new(0.0, 800.0));
    assert_eq!(user_scroll.metrics().viewport, Vec2::new(400.0, 200.0));
    assert!(
        during
            .iter()
            .filter(|n| matches!(n, ScrollNotification::Started { .. }))
            .all(|n| n.user_initiated()),
        "Started of a drag activity is user-initiated, got {during:?}"
    );

    tick(&mut app, 0.05);
    trigger_drag_end(&mut app, root, Vec2::new(0.0, -50.0));
    app.update();
    tick(&mut app, 0.01);
    let after = drain_notifications(&mut app);
    let ended = after.last().expect("Ended after drag");
    assert!(matches!(ended, ScrollNotification::Ended { .. }));
    assert!(
        ended.user_initiated(),
        "Ended keeps the latched user flag of its drag activity"
    );
    assert!(
        after.iter().any(|n| matches!(
            n,
            ScrollNotification::UserScroll {
                direction: ScrollDirection::Idle,
                ..
            }
        )),
        "stopping emits UserScroll(Idle), got {after:?}"
    );
}

#[test]
fn wheel_instant_counts_as_user() {
    // Flutter `pointerScroll` updates the user direction like a drag
    // (`scroll_position_with_single_context.dart:210-231`): an instant
    // wheel step is user-driven even though no tracker is active.
    let mut app = scroll_test_app();
    let _root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 1_000.0),
        false,
    );
    tick(&mut app, 0.01);
    let _ = drain_notifications(&mut app);

    send_wheel(&mut app, -1.0);
    app.update();
    let got = drain_notifications(&mut app);
    assert!(
        got.iter().any(|n| matches!(
            n,
            ScrollNotification::UserScroll {
                direction: ScrollDirection::Reverse,
                user_initiated: true,
                ..
            }
        )),
        "wheel step emits user UserScroll(Reverse), got {got:?}"
    );
    assert!(
        got.iter()
            .filter(|n| matches!(n, ScrollNotification::Updated { .. }))
            .all(|n| n.user_initiated()),
        "wheel Updated is user-initiated, got {got:?}"
    );

    tick(&mut app, 0.01);
    let after = drain_notifications(&mut app);
    assert!(
        after
            .iter()
            .any(|n| matches!(n, ScrollNotification::Ended { .. }) && n.user_initiated()),
        "wheel activity ends user-initiated, got {after:?}"
    );
}

#[test]
fn animate_to_emits_updates_without_user_direction() {
    // A driven animation moves the offset (Started/Updated/Ended) but
    // never becomes user scroll: Flutter's `animateTo` installs a
    // driven activity without `updateUserScrollDirection`
    // (`scroll_position_with_single_context.dart:177-194`).
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 1_000.0),
        false,
    );
    tick(&mut app, 0.01);
    let _ = drain_notifications(&mut app);

    app.world_mut().write_message(ScrollTo::animate(
        root,
        Vec2::new(0.0, 300.0),
        0.2,
        EasingCurve::Linear,
    ));
    let mut all = Vec::new();
    for _ in 0..4 {
        tick(&mut app, 0.1);
        all.extend(drain_notifications(&mut app));
    }
    assert!(
        all.iter()
            .any(|n| matches!(n, ScrollNotification::Updated { .. })),
        "animation emits Updated, got {all:?}"
    );
    assert!(
        all.iter()
            .filter(|n| matches!(n, ScrollNotification::Updated { .. }))
            .all(|n| !n.user_initiated()),
        "animation Updated is not user-initiated, got {all:?}"
    );
    assert!(
        !all.iter().any(|n| matches!(
            n,
            ScrollNotification::UserScroll {
                direction: ScrollDirection::Reverse,
                ..
            }
        )),
        "animation must not emit UserScroll(Reverse), got {all:?}"
    );
    assert_eq!(offset_of(&app, root), Vec2::new(0.0, 300.0));
}

#[test]
fn nested_view_notifications_carry_depth_one() {
    // FEHL-08/SCROLL-13: depth counts the scroll roots enclosing the
    // source — an inner view nested in an outer one reports depth 1
    // (Flutter listeners filter `depth == 0` for their own scrollable,
    // `scroll_notification.dart:31-56,365-373`).
    let mut app = scroll_test_app();
    let spawn_at = |app: &mut App, parent: Option<Entity>| {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .spawn_into(&mut commands, parent);
        app.world_mut().flush();
        entity
    };
    let outer = spawn_at(&mut app, None);
    let inner = spawn_at(&mut app, Some(outer));
    tick(&mut app, 0.01);
    let _ = drain_notifications(&mut app);

    trigger_drag_start(&mut app, inner);
    tick(&mut app, 0.01);
    trigger_drag(
        &mut app,
        inner,
        Vec2::new(0.0, -50.0),
        Vec2::new(0.0, -50.0),
    );
    // First sample is the contested acceptance sample and discards
    // its travel (#384) without emitting; the next increment scrolls.
    trigger_drag(
        &mut app,
        inner,
        Vec2::new(0.0, -100.0),
        Vec2::new(0.0, -50.0),
    );
    app.update();
    let got = drain_notifications(&mut app);

    let inner_user = got.iter().find(|n| {
        n.entity() == inner
            && matches!(
                n,
                ScrollNotification::UserScroll {
                    direction: ScrollDirection::Reverse,
                    ..
                }
            )
    });
    let inner_user = inner_user.expect("inner drag emits UserScroll(Reverse)");
    assert_eq!(inner_user.depth(), 1, "one enclosing scroll root");
    assert!(
        got.iter()
            .filter(|n| n.entity() == inner)
            .all(|n| n.depth() == 1),
        "every inner notification carries depth 1, got {got:?}"
    );
    assert!(
        got.iter()
            .filter(|n| n.entity() == outer)
            .all(|n| n.depth() == 0),
        "outer notifications stay at depth 0, got {got:?}"
    );

    tick(&mut app, 0.05);
    trigger_drag_end(&mut app, inner, Vec2::new(0.0, -50.0));
    app.update();
}

#[test]
fn ballistic_fling_to_edge_emits_overscroll_with_velocity() {
    // S-14/SCROLL-13: a ballistic edge hit reports its rejected
    // overscroll with the hit velocity (Flutter `setPixels` ->
    // `didOverscrollBy` for every activity,
    // `widgets/scroll_position.dart:366-401,1065-1071`; the velocity is
    // the ballistic one, `scroll_notification.dart:226-237`), and is
    // not user-initiated work.
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 1_000.0),
        false,
    );
    {
        let mut entity = app.world_mut().entity_mut(root);
        let mut state = entity.get_mut::<ScrollViewState>().unwrap();
        state.offset = Vec2::new(0.0, 790.0);
        state.scroll_velocity = Vec2::new(0.0, 2_000.0);
    }
    app.update();
    let _ = drain_notifications(&mut app);

    let mut all = Vec::new();
    for _ in 0..10 {
        tick(&mut app, 0.05);
        all.extend(drain_notifications(&mut app));
    }
    let overscroll = all
        .iter()
        .find(|n| matches!(n, ScrollNotification::Overscroll { .. }));
    let overscroll = overscroll.expect("ballistic edge hit emits Overscroll");
    match overscroll {
        ScrollNotification::Overscroll {
            amount, velocity, ..
        } => {
            assert!(
                amount.y > 0.0,
                "past the end edge is positive, got {amount:?}"
            );
            assert!(
                velocity.y > 0.0,
                "fling hit carries its velocity, got {velocity:?}"
            );
        }
        _ => unreachable!(),
    }
    assert!(
        !overscroll.user_initiated(),
        "a seeded coast is not itself user input"
    );
    assert_eq!(overscroll.metrics().pixels.y, 800.0, "lands on the edge");
}

#[test]
fn animation_abort_emits_overscroll_with_velocity() {
    // S-14: a driven (`animateTo`) boundary abort reports the rejected
    // excess at the driven velocity, like Flutter's driven activity
    // ending on `setPixels` overflow (`scroll_activity.dart:747-770`).
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 1_000.0),
        false,
    );
    tick(&mut app, 0.01);
    let _ = drain_notifications(&mut app);
    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .animate_to(Vec2::new(0.0, 5_000.0), 10.0, EasingCurve::Linear);

    let mut all = Vec::new();
    for _ in 0..40 {
        tick(&mut app, 0.1);
        all.extend(drain_notifications(&mut app));
    }
    let overscroll = all
        .iter()
        .find(|n| matches!(n, ScrollNotification::Overscroll { .. }));
    let overscroll = overscroll.expect("driven abort emits Overscroll");
    match overscroll {
        ScrollNotification::Overscroll {
            amount, velocity, ..
        } => {
            assert!(
                amount.y > 0.0,
                "rejected excess past the edge, got {amount:?}"
            );
            assert!(velocity.y > 0.0, "driven hit velocity, got {velocity:?}");
        }
        _ => unreachable!(),
    }
    assert!(!overscroll.user_initiated());
}

#[test]
fn drag_against_edge_emits_direction_without_movement() {
    // S-14(3): a drag against the edge cannot move the offset, but
    // Flutter still reports the user direction (from `applyUserOffset`)
    // plus the overscroll — clamping at the max (800) with a 50 px drag.
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 1_000.0),
        false,
    );
    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .offset = Vec2::new(0.0, 800.0);
    app.update();
    let _ = drain_notifications(&mut app);

    trigger_drag_start(&mut app, root);
    tick(&mut app, 0.01);
    trigger_drag(&mut app, root, Vec2::new(0.0, -50.0), Vec2::new(0.0, -50.0));
    app.update();
    let got = drain_notifications(&mut app);

    assert!(
        got.iter().any(|n| matches!(
            n,
            ScrollNotification::UserScroll {
                direction: ScrollDirection::Reverse,
                user_initiated: true,
                ..
            }
        )),
        "edge drag emits UserScroll(Reverse) without movement, got {got:?}"
    );
    assert!(
        !got.iter().any(|n| matches!(
            n,
            ScrollNotification::Updated { delta, .. } if *delta != Vec2::ZERO
        )),
        "the offset never moved, got {got:?}"
    );
    assert!(
        got.iter().any(|n| matches!(
            n,
            ScrollNotification::Overscroll { amount, velocity, .. }
                if amount.y > 40.0 && *velocity == Vec2::ZERO
        )),
        "touch overscroll carries zero velocity, got {got:?}"
    );
    assert_eq!(offset_of(&app, root), Vec2::new(0.0, 800.0));

    trigger_drag_end(&mut app, root, Vec2::new(0.0, -50.0));
    app.update();
}

#[test]
fn metrics_notification_fires_on_extent_change() {
    // S-14(1): dimension changes without scrolling dispatch a metrics
    // notification (Flutter `ScrollMetricsNotification` from
    // `applyContentDimensions`/`applyViewportDimension`,
    // `widgets/scroll_position.dart:1085-1098,1161-1180`); steady
    // frames stay silent after the spawn baseline.
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 1_000.0),
        false,
    );
    tick(&mut app, 0.01);
    let _ = drain_notifications(&mut app);
    tick(&mut app, 0.01);
    let steady = drain_notifications(&mut app);
    assert!(
        !steady
            .iter()
            .any(|n| matches!(n, ScrollNotification::Metrics { .. })),
        "no Metrics without a dimension change, got {steady:?}"
    );

    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .set_extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_400.0));
    tick(&mut app, 0.01);
    let got = drain_notifications(&mut app);
    let metrics_note = got
        .iter()
        .find(|n| matches!(n, ScrollNotification::Metrics { .. }))
        .expect("extent change emits Metrics");
    assert_eq!(metrics_note.entity(), root);
    assert_eq!(metrics_note.depth(), 0);
    assert_eq!(
        metrics_note.metrics().max_extent,
        Vec2::new(0.0, 1_200.0),
        "new max = 1400 content - 200 viewport (x fits: 400 - 400)"
    );
    assert_eq!(metrics_note.metrics().viewport, Vec2::new(400.0, 200.0));
}

#[test]
fn keep_scroll_offset_false_neither_saves_nor_restores() {
    // WP-4 gate consumed by WP-7: with `keep_scroll_offset == false`
    // the Ended save is skipped and the spawn restore is skipped
    // (Flutter `ScrollPosition.keepScrollOffset`).
    let mut app = scroll_test_app();
    app.world_mut()
        .resource_mut::<ScrollRestorationStore>()
        .save("list", Vec2::new(0.0, 300.0));

    let mut commands = app.world_mut().commands();
    let root = ScrollView::vertical()
        .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
        .offset(Vec2::new(0.0, 10.0))
        .restoration_id("list")
        .keep_scroll_offset(false)
        .spawn_into(&mut commands, None);
    app.world_mut().flush();
    tick(&mut app, 0.01);
    assert_eq!(
        offset_of(&app, root),
        Vec2::new(0.0, 10.0),
        "keep=false does not restore the saved 300"
    );

    app.world_mut()
        .write_message(ScrollTo::jump(root, Vec2::new(0.0, 400.0)));
    tick(&mut app, 0.01);
    tick(&mut app, 0.01);
    assert_eq!(
        app.world()
            .resource::<ScrollRestorationStore>()
            .saved_offset("list"),
        Some(Vec2::new(0.0, 300.0)),
        "keep=false does not overwrite the saved entry at Ended"
    );
}

#[test]
fn snapshot_helpers_match_flutter_metrics() {
    // Flutter `ScrollMetrics` derived extents (`scroll_metrics.dart:129-176`):
    // extentBefore = pixels - min, extentAfter = max - pixels,
    // extentInside shrinks by past-edge overscroll, extentTotal =
    // max - min + viewport.
    let in_range = ScrollMetricsSnapshot::new(
        Vec2::new(0.0, 250.0),
        Vec2::ZERO,
        Vec2::new(0.0, 800.0),
        Vec2::new(400.0, 200.0),
        AxisDirection::Down,
        2.0,
    );
    assert_eq!(in_range.axis(), ScrollAxis::Vertical);
    assert_eq!(in_range.scale_factor, 2.0);
    assert_eq!(in_range.extent_before(), Vec2::new(0.0, 250.0));
    assert_eq!(in_range.extent_inside(), Vec2::new(400.0, 200.0));
    assert_eq!(in_range.extent_after(), Vec2::new(0.0, 550.0));
    assert_eq!(in_range.extent_total(), Vec2::new(400.0, 1_000.0));
    assert!(!in_range.at_edge());
    assert!(!in_range.out_of_range());

    let overscrolled = ScrollMetricsSnapshot::new(
        Vec2::new(0.0, 850.0),
        Vec2::ZERO,
        Vec2::new(0.0, 800.0),
        Vec2::new(400.0, 200.0),
        AxisDirection::Down,
        0.0,
    );
    assert_eq!(
        overscrolled.scale_factor, 1.0,
        "bad scale falls back to DPR 1"
    );
    assert!(overscrolled.out_of_range());
    assert_eq!(overscrolled.extent_inside(), Vec2::new(400.0, 150.0));
    assert_eq!(overscrolled.extent_after(), Vec2::ZERO);
    assert_eq!(overscrolled.extent_before(), Vec2::new(0.0, 850.0));
}
