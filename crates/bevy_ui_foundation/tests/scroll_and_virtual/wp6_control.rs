//! WP-6 programmatic control, notifications, and restoration tests
//! (found-scroll-sliver WP-6: S-17/F-16 jump & animate semantics, F-05
//! notifications, F-04 handle/ScrollTo, F-15 restoration).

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
use bevy::app::Update;
use bevy::ecs::message::MessageWriter;
use bevy::ecs::message::Messages;
use bevy::ecs::observer::On;
use bevy::math::Vec2;
use bevy_ui_foundation::ScrollViewState;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::scroll::{
    ControllerId, PageSnap, PrimaryScrollController, PrimaryScrollView, ScrollAnimationCompleted,
    ScrollControllerHandle, ScrollControllerMembership, ScrollControllerRegistry, ScrollDirection,
    ScrollHandle, ScrollNotification, ScrollPageTarget, ScrollPhysics, ScrollPhysicsPolicy,
    ScrollRestorationStore, ScrollTo, ScrollToController, ScrollToPage, ScrollToTop,
    animate_scroll_to_page, jump_scroll_to, jump_scroll_to_page,
};
use std::sync::{Arc, Mutex};

use super::common::{scroll_test_app, tick};
use super::{send_wheel, spawn_vertical_view, trigger_drag, trigger_drag_end, trigger_drag_start};

fn pure_state(physics: ScrollPhysics) -> ScrollViewState {
    let mut state = ScrollViewState::default();
    state.physics = physics;
    state.set_extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_400.0));
    state
}

#[test]
fn jump_to_is_unclamped_and_settles_through_ballistics() {
    // S-17: Flutter `jumpTo` is `forcePixels` unclamped followed by
    // `goBallistic(0)` (`scroll_position_with_single_context.dart:197-207`).
    for physics in [ScrollPhysics::Bouncing, ScrollPhysics::Clamping] {
        let mut state = pure_state(physics);
        let applied = state.jump_to(Vec2::new(0.0, 1_500.0));
        assert_eq!(applied.y, 1_500.0, "jump applies unclamped");
        assert_eq!(state.offset.y, 1_500.0);
        for _ in 0..400 {
            let _ = state.advance_momentum(0.05, false);
        }
        assert!(
            (state.offset.y - 1_200.0).abs() < 1.0,
            "{physics:?} settles at the trailing edge, got {}",
            state.offset.y
        );
    }
}

#[test]
fn jump_to_without_settling_keeps_raw_offset() {
    // F-16: Flutter `jumpToWithoutSettling` sets pixels with no
    // following `goBallistic(0)` (`..._single_context.dart:241-250`).
    let mut state = pure_state(ScrollPhysics::Bouncing);
    assert_eq!(
        state.jump_to_without_settling(Vec2::new(0.0, 1_500.0)).y,
        1_500.0
    );
    for _ in 0..20 {
        let _ = state.advance_momentum(0.05, false);
    }
    assert_eq!(state.offset.y, 1_500.0, "no settle runs while suppressed");
    // A fresh jump clears the suppression and settles normally.
    let _ = state.jump_to(Vec2::new(0.0, 1_500.0));
    for _ in 0..400 {
        let _ = state.advance_momentum(0.05, false);
    }
    assert!((state.offset.y - 1_200.0).abs() < 1.0);
}

#[test]
fn animate_to_clamping_aborts_at_boundary_with_incomplete_completion() {
    // S-17: a clamping driven activity ends when `setPixels` overflows
    // (`scroll_activity.dart:747-770`), long before the full duration.
    let mut state = pure_state(ScrollPhysics::Clamping);
    state.animate_to(Vec2::new(0.0, 5_000.0), 10.0, EasingCurve::Linear);
    let mut steps = 0;
    while state.is_animating() && steps < 100 {
        let _ = state.advance_animation(0.1, false);
        steps += 1;
    }
    assert!(steps < 100, "animation must abort, not run the full 10 s");
    assert_eq!(state.offset.y, 1_200.0, "lands on the trailing boundary");
    assert_eq!(
        state.take_animation_completion(),
        Some(Vec2::new(0.0, 1_200.0))
    );

    // Reduced motion snaps to the same boundary end state.
    let mut state = pure_state(ScrollPhysics::Clamping);
    state.animate_to(Vec2::new(0.0, 5_000.0), 10.0, EasingCurve::Linear);
    let _ = state.advance_animation(0.016, true);
    assert_eq!(state.offset.y, 1_200.0);
    assert!(!state.is_animating());
}

#[test]
fn animate_to_near_equal_jumps_and_zero_duration_jumps_unclamped() {
    // Flutter near-equal rule (`_single_context.dart:177-194`): within
    // the DPR-1 tolerance distance (1 px) the animation is skipped.
    let mut state = pure_state(ScrollPhysics::Clamping);
    state.offset = Vec2::new(0.0, 100.0);
    state.animate_to(Vec2::new(0.0, 100.4), 1.0, EasingCurve::Linear);
    assert!(!state.is_animating(), "near-equal target jumps immediately");
    assert_eq!(state.offset.y, 100.4);
    assert_eq!(
        state.take_animation_completion(),
        Some(Vec2::new(0.0, 100.4))
    );

    // Duration 0: documented deviation from Flutter's assert — jumps.
    let mut state = pure_state(ScrollPhysics::Bouncing);
    state.animate_to(Vec2::new(0.0, 1_500.0), 0.0, EasingCurve::Linear);
    assert!(!state.is_animating());
    assert_eq!(state.offset.y, 1_500.0, "zero-duration jump is unclamped");
}

#[test]
fn animate_to_bouncing_runs_to_out_of_range_target() {
    let mut state = pure_state(ScrollPhysics::Bouncing);
    state.animate_to(Vec2::new(0.0, 1_500.0), 0.2, EasingCurve::Linear);
    let _ = state.advance_animation(0.1, false);
    let _ = state.advance_animation(0.1, false);
    assert!(!state.is_animating());
    assert_eq!(state.offset.y, 1_500.0);
    assert_eq!(
        state.take_animation_completion(),
        Some(Vec2::new(0.0, 1_500.0))
    );
}

#[test]
fn is_scrolling_tracks_velocity_animation_and_settle() {
    // F-16 `isScrollingNotifier` (`scroll_position.dart:899`).
    let mut state = pure_state(ScrollPhysics::Clamping);
    assert!(!state.is_scrolling());
    state.scroll_velocity = Vec2::new(0.0, 500.0);
    assert!(state.is_scrolling());
    state.stop_momentum();
    state.animate_to(Vec2::new(0.0, 500.0), 1.0, EasingCurve::Linear);
    assert!(state.is_scrolling());
    state.stop_animation();
    assert!(!state.is_scrolling());
    let _ = state.jump_to(Vec2::new(0.0, 1_500.0));
    assert!(state.is_scrolling(), "an out-of-range offset still settles");
}

#[test]
fn clamping_abort_reports_completed_false_in_ecs() {
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 1_400.0),
        false,
    );
    let completions = Arc::new(Mutex::new(Vec::new()));
    {
        let completions = Arc::clone(&completions);
        app.world_mut()
            .entity_mut(root)
            .observe(move |event: On<ScrollAnimationCompleted>| {
                completions
                    .lock()
                    .unwrap()
                    .push((event.entity, event.target, event.completed));
            });
    }
    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .animate_to(Vec2::new(0.0, 99_999.0), 5.0, EasingCurve::Linear);
    for _ in 0..10 {
        tick(&mut app, 0.1);
    }
    let done = {
        let done = completions.lock().unwrap();
        assert_eq!(done.len(), 1, "exactly one completion");
        done[0]
    };
    assert_eq!(done.0, root);
    assert_eq!(done.1, Vec2::new(0.0, 1_200.0), "reached boundary");
    assert!(!done.2, "boundary abort reports completed == false");
}

fn drain_notifications(app: &mut App) -> Vec<ScrollNotification> {
    app.world_mut()
        .resource_mut::<Messages<ScrollNotification>>()
        .drain()
        .collect()
}

fn offset_y(app: &App, root: bevy::ecs::entity::Entity) -> f32 {
    app.world()
        .entity(root)
        .get::<ScrollViewState>()
        .unwrap()
        .offset
        .y
}

#[test]
fn drag_emits_started_updated_user_scroll_then_ended() {
    // F-05: Started -> Updated (+UserScroll) -> Ended over one drag.
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 1_000.0),
        false,
    );
    let _ = drain_notifications(&mut app);

    trigger_drag_start(&mut app, root);
    tick(&mut app, 0.01);
    trigger_drag(&mut app, root, Vec2::new(0.0, -50.0), Vec2::new(0.0, -50.0));
    app.update();
    let during = drain_notifications(&mut app);

    // Release after the tracker stop-gap so no fling is seeded.
    tick(&mut app, 0.05);
    trigger_drag_end(&mut app, root, Vec2::new(0.0, -50.0));
    app.update();
    tick(&mut app, 0.01);
    let after = drain_notifications(&mut app);
    let all: Vec<ScrollNotification> = during.into_iter().chain(after).collect();

    assert!(
        matches!(all.first(), Some(ScrollNotification::Started { entity, .. }) if *entity == root),
        "sequence starts with Started, got {all:?}"
    );
    assert!(
        all.iter().any(|n| matches!(
            n,
            ScrollNotification::Updated { delta, .. } if delta.y > 40.0
        )),
        "an Updated with the drag delta is emitted, got {all:?}"
    );
    // Positive offset delta is Flutter `ScrollDirection.reverse`
    // (`viewport_offset.dart:61-70`).
    assert!(
        all.iter().any(|n| matches!(
            n,
            ScrollNotification::UserScroll {
                direction: ScrollDirection::Reverse,
                ..
            }
        )),
        "UserScroll(Reverse) for a forward drag, got {all:?}"
    );
    assert!(
        matches!(all.last(), Some(ScrollNotification::Ended { entity, .. }) if *entity == root),
        "sequence ends with Ended, got {all:?}"
    );
}

#[test]
fn clamping_drag_at_edge_emits_overscroll() {
    // F-05 Overscroll: the rejected remainder is reported instead of
    // discarded (Flutter `OverscrollNotification.overscroll`, positive
    // past the end edge).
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
            ScrollNotification::Overscroll { amount, .. } if amount.y > 40.0
        )),
        "drag past the end emits Overscroll, got {got:?}"
    );
    trigger_drag_end(&mut app, root, Vec2::new(0.0, -50.0));
    app.update();
}

#[test]
fn restoration_roundtrips_across_despawn_and_respawn() {
    // F-15: saved at Ended, restored at spawn, wins over `.offset(...)`.
    let mut app = scroll_test_app();
    app.world_mut()
        .resource_mut::<ScrollRestorationStore>()
        .save("list", Vec2::new(0.0, 300.0));

    let spawn = |app: &mut App| {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .offset(Vec2::new(0.0, 10.0))
            .restoration_id("list")
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    let first = spawn(&mut app);
    tick(&mut app, 0.01);
    assert_eq!(offset_y(&app, first), 300.0, "saved offset applied");

    // Wheel once (53 px line notch; negative notch scrolls towards
    // larger offsets, as in the other wheel tests) and let the activity
    // end: the new offset is written back to the store.
    send_wheel(&mut app, -1.0);
    app.update();
    tick(&mut app, 0.01);
    assert_eq!(offset_y(&app, first), 353.0);
    assert_eq!(
        app.world()
            .resource::<ScrollRestorationStore>()
            .saved_offset("list"),
        Some(Vec2::new(0.0, 353.0)),
        "Ended writes the offset"
    );

    assert!(app.world_mut().despawn(first));
    let second = spawn(&mut app);
    tick(&mut app, 0.01);
    assert_eq!(offset_y(&app, second), 353.0, "respawn restores the offset");
}

#[test]
fn scroll_to_via_handle_jumps_and_animates() {
    // F-04: `ScrollHandle` + `ScrollTo` consumed by the sync pass.
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 1_000.0),
        false,
    );
    let handle = ScrollHandle::new(root);
    let sent = Arc::new(Mutex::new(false));
    {
        let sent = Arc::clone(&sent);
        app.add_systems(Update, move |mut writer: MessageWriter<ScrollTo>| {
            let should_send = {
                let mut sent = sent.lock().unwrap();
                let should_send = !*sent;
                *sent = true;
                should_send
            };
            if should_send {
                jump_scroll_to(&mut writer, handle, Vec2::new(0.0, 250.0));
            }
        });
    }
    tick(&mut app, 0.01);
    tick(&mut app, 0.01);
    assert_eq!(offset_y(&app, root), 250.0, "jump_scroll_to lands");

    app.world_mut().write_message(ScrollTo::animate(
        root,
        Vec2::new(0.0, 450.0),
        0.2,
        EasingCurve::Linear,
    ));
    tick(&mut app, 0.1);
    let midway = offset_y(&app, root);
    assert!(
        midway > 260.0 && midway < 440.0,
        "animated ScrollTo interpolates, got {midway}"
    );
    tick(&mut app, 0.1);
    assert_eq!(offset_y(&app, root), 450.0, "animated ScrollTo arrives");
}

#[test]
fn restoration_buckets_roundtrip_without_collision() {
    // WP-16/C58/F8 (SCROLL-08): the same restoration id in two buckets
    // restores independently, the Ended save writes back into the
    // view's own bucket only, and a bucket-less view never reads a
    // bucketed entry (Flutter's restoration bucket path scopes the
    // id, `widgets/scroll_position.dart:500-546`).
    let mut app = scroll_test_app();
    app.world_mut()
        .resource_mut::<ScrollRestorationStore>()
        .save_bucketed("tab-a", "list", Vec2::new(0.0, 300.0));
    app.world_mut()
        .resource_mut::<ScrollRestorationStore>()
        .save_bucketed("tab-b", "list", Vec2::new(0.0, 600.0));

    let spawn = |app: &mut App, bucket: Option<&str>| {
        let mut commands = app.world_mut().commands();
        let mut view = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .offset(Vec2::new(0.0, 10.0))
            .restoration_id("list");
        if let Some(bucket) = bucket {
            view = view.restoration_bucket(bucket);
        }
        let entity = view.spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    let tab_a = spawn(&mut app, Some("tab-a"));
    tick(&mut app, 0.01);
    assert_eq!(offset_y(&app, tab_a), 300.0, "tab-a bucket restores 300");
    let tab_b = spawn(&mut app, Some("tab-b"));
    tick(&mut app, 0.01);
    assert_eq!(offset_y(&app, tab_b), 600.0, "tab-b bucket restores 600");
    let plain = spawn(&mut app, None);
    tick(&mut app, 0.01);
    assert_eq!(
        offset_y(&app, plain),
        10.0,
        "default bucket stays empty (legacy keys only)"
    );

    // A jump on tab-a settles; the Ended save lands in tab-a only.
    app.world_mut()
        .write_message(ScrollTo::jump(tab_a, Vec2::new(0.0, 400.0)));
    tick(&mut app, 0.01);
    tick(&mut app, 0.01);
    let store = app.world().resource::<ScrollRestorationStore>();
    assert_eq!(
        store.saved_offset_bucketed("tab-a", "list"),
        Some(Vec2::new(0.0, 400.0)),
        "Ended writes the view's own bucket"
    );
    assert_eq!(
        store.saved_offset_bucketed("tab-b", "list"),
        Some(Vec2::new(0.0, 600.0)),
        "the other bucket is untouched"
    );
    assert_eq!(store.saved_offset("list"), None);
}

#[test]
fn scroll_to_top_animates_scoped_primary_views_only() {
    // WP-16/C58/F8: a scoped ScrollToTop (the scaffold's status-bar
    // tap forward) animates only PrimaryScrollView roots at or below
    // the scope to zero over the Flutter 500 ms linearToEaseOut
    // (`cupertino/page_scaffold.dart:114-134`); non-primary views and
    // primaries outside the scope keep their offsets. An unscoped tap
    // reaches every primary.
    let mut app = scroll_test_app();
    let spawn_at = |app: &mut App, parent: Option<bevy::ecs::entity::Entity>, primary: bool| {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .offset(Vec2::new(0.0, 400.0))
            .primary(primary)
            .spawn_into(&mut commands, parent);
        app.world_mut().flush();
        entity
    };
    let scope = app.world_mut().spawn(()).id();
    let in_scope = spawn_at(&mut app, Some(scope), true);
    let plain_in_scope = spawn_at(&mut app, Some(scope), false);
    let outside = spawn_at(&mut app, None, true);
    assert!(
        app.world().entity(in_scope).contains::<PrimaryScrollView>(),
        "the builder marked the primary view"
    );
    assert!(
        !app.world()
            .entity(plain_in_scope)
            .contains::<PrimaryScrollView>()
    );

    app.world_mut().write_message(ScrollToTop::scoped(scope));
    tick(&mut app, 0.1);
    let midway = offset_y(&app, in_scope);
    assert!(
        midway > 0.0 && midway < 400.0,
        "scoped tap starts the 500 ms animation, got {midway}"
    );
    assert_eq!(offset_y(&app, plain_in_scope), 400.0, "non-primary unmoved");
    assert_eq!(
        offset_y(&app, outside),
        400.0,
        "out-of-scope primary unmoved"
    );
    for _ in 0..5 {
        tick(&mut app, 0.1);
    }
    assert_eq!(offset_y(&app, in_scope), 0.0, "animation lands at the top");

    app.world_mut().write_message(ScrollToTop::all());
    for _ in 0..6 {
        tick(&mut app, 0.1);
    }
    assert_eq!(
        offset_y(&app, outside),
        0.0,
        "unscoped tap reaches all primaries"
    );
    assert_eq!(
        offset_y(&app, plain_in_scope),
        400.0,
        "non-primary never reacts"
    );
}

#[test]
fn controller_handle_drives_two_views_simultaneously() {
    // SCROLL-08/WP-4: one controller id attached to two views fans
    // `jumpTo`/`animateTo` out to both (`_positions`,
    // `widgets/scroll_controller.dart:219-244`); detaching one view
    // (`detach`/`unregister`) leaves the other driven. The builder's
    // `.controller(id)` auto-registers through the membership marker.
    let mut app = scroll_test_app();
    let spawn = |app: &mut App| {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .controller("main")
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let first = spawn(&mut app);
    let second = spawn(&mut app);
    tick(&mut app, 0.01);

    let id = ControllerId::new("main");
    let registry = app.world().resource::<ScrollControllerRegistry>();
    assert!(registry.has_clients(&id), "both views auto-registered");
    assert_eq!(registry.clients(&id), [first, second]);

    // Jump fan-out through the message.
    app.world_mut()
        .write_message(ScrollToController::jump(id.clone(), Vec2::new(0.0, 250.0)));
    tick(&mut app, 0.01);
    assert_eq!(offset_y(&app, first), 250.0, "first view jumped");
    assert_eq!(offset_y(&app, second), 250.0, "second view jumped");

    // Animated fan-out through the handle helpers (one-shot system).
    let handle = ScrollControllerHandle::new(id.clone());
    let sent = Arc::new(Mutex::new(false));
    {
        let sent = Arc::clone(&sent);
        app.add_systems(
            Update,
            move |mut writer: MessageWriter<ScrollToController>| {
                let should_send = {
                    let mut sent = sent.lock().unwrap();
                    let should_send = !*sent;
                    *sent = true;
                    should_send
                };
                if should_send {
                    handle.animate_to(&mut writer, Vec2::new(0.0, 450.0), 0.2, EasingCurve::Linear);
                }
            },
        );
    }
    tick(&mut app, 0.1);
    let midway_first = offset_y(&app, first);
    assert!(
        midway_first > 260.0 && midway_first < 440.0,
        "animation interpolates, got {midway_first}"
    );
    assert_eq!(
        offset_y(&app, second),
        midway_first,
        "both views animate in lockstep"
    );
    tick(&mut app, 0.1);
    assert_eq!(offset_y(&app, first), 450.0);
    assert_eq!(offset_y(&app, second), 450.0);

    // Detach one view (removing the membership marker is the
    // builder-path detach, `ScrollController.detach`): the registry
    // reconciliation drops it, and the next jump only drives the
    // survivor.
    assert!(
        app.world()
            .entity(first)
            .contains::<ScrollControllerMembership>(),
        "the builder marked the membership"
    );
    app.world_mut()
        .entity_mut(first)
        .remove::<ScrollControllerMembership>();
    tick(&mut app, 0.01);
    assert_eq!(
        app.world()
            .resource::<ScrollControllerRegistry>()
            .clients(&id),
        [second]
    );
    app.world_mut()
        .write_message(ScrollToController::jump(id.clone(), Vec2::new(0.0, 100.0)));
    tick(&mut app, 0.01);
    assert_eq!(offset_y(&app, first), 450.0, "detached view stays put");
    assert_eq!(offset_y(&app, second), 100.0, "attached view still jumps");

    // A request for an unknown controller is dropped silently
    // (no panic, no movement).
    app.world_mut().write_message(ScrollToController::jump(
        ControllerId::new("missing"),
        Vec2::new(0.0, 700.0),
    ));
    tick(&mut app, 0.01);
    assert_eq!(offset_y(&app, second), 100.0);
}

#[test]
fn controller_membership_change_moves_the_registration() {
    // SCROLL-08/WP-4: replacing the membership marker with another
    // controller id detaches the root from the old controller
    // (Flutter `ScrollController.detach`/`attach`,
    // `widgets/scroll_controller.dart:245-255`) — the old id stops
    // driving the view and the new id takes over.
    let mut app = scroll_test_app();
    let mut commands = app.world_mut().commands();
    let root = ScrollView::vertical()
        .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
        .controller("main")
        .spawn_into(&mut commands, None);
    app.world_mut().flush();
    tick(&mut app, 0.01);
    let main = ControllerId::new("main");
    let other = ControllerId::new("other");
    assert_eq!(
        app.world()
            .resource::<ScrollControllerRegistry>()
            .clients(&main),
        [root]
    );

    app.world_mut()
        .entity_mut(root)
        .insert(ScrollControllerMembership::new("other"));
    tick(&mut app, 0.01);
    let registry = app.world().resource::<ScrollControllerRegistry>();
    assert!(
        !registry.has_clients(&main),
        "old controller lost its client"
    );
    assert_eq!(registry.clients(&other), [root], "new controller owns it");

    app.world_mut()
        .write_message(ScrollToController::jump(main, Vec2::new(0.0, 250.0)));
    tick(&mut app, 0.01);
    assert_eq!(offset_y(&app, root), 0.0, "old controller no longer drives");
    app.world_mut()
        .write_message(ScrollToController::jump(other, Vec2::new(0.0, 250.0)));
    tick(&mut app, 0.01);
    assert_eq!(offset_y(&app, root), 250.0, "new controller drives");
}

#[test]
fn primary_scroll_controller_resource_resolves() {
    // SCROLL-08/WP-4: the primary fallback resource points at a
    // controller id (resolved through the registry) or a single
    // entity; unset resolves to nothing (WP-5 keyboard consumer).
    let mut app = scroll_test_app();
    let spawn = |app: &mut App| {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .controller("primary")
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let first = spawn(&mut app);
    let second = spawn(&mut app);
    tick(&mut app, 0.01);

    let mut primary = PrimaryScrollController::new();
    assert!(!primary.is_set());
    primary.set_controller("primary");
    let registry = app.world().resource::<ScrollControllerRegistry>();
    assert_eq!(primary.entities(Some(registry)), [first, second]);

    primary.set_entity(second);
    assert_eq!(primary.entities(Some(registry)), [second]);

    // The plugin-registered resource is live and replaceable.
    app.world_mut()
        .insert_resource(PrimaryScrollController::entity(first));
    tick(&mut app, 0.01);
    let resource = app.world().resource::<PrimaryScrollController>();
    assert_eq!(
        resource.entities(Some(app.world().resource::<ScrollControllerRegistry>())),
        [first]
    );
}

#[test]
fn keep_scroll_offset_false_neither_saves_nor_restores() {
    // SCROLL-08/WP-4: Flutter `keepScrollOffset: false`
    // (`widgets/scroll_controller.dart:96-111`) — the offset is
    // never saved, and a saved entry is ignored on respawn.
    let mut app = scroll_test_app();
    app.world_mut()
        .resource_mut::<ScrollRestorationStore>()
        .save("list", Vec2::new(0.0, 300.0));

    let spawn = |app: &mut App, keep: bool| {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .offset(Vec2::new(0.0, 10.0))
            .restoration_id("list")
            .keep_scroll_offset(keep)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    // Restores nothing despite the seeded entry.
    let kept_off = spawn(&mut app, false);
    tick(&mut app, 0.01);
    assert_eq!(offset_y(&app, kept_off), 10.0, "restore is gated off");

    // Scrolling ends at a new offset; nothing is written back.
    app.world_mut()
        .write_message(ScrollTo::jump(kept_off, Vec2::new(0.0, 400.0)));
    tick(&mut app, 0.01);
    tick(&mut app, 0.01);
    assert_eq!(offset_y(&app, kept_off), 400.0);
    assert_eq!(
        app.world()
            .resource::<ScrollRestorationStore>()
            .saved_offset("list"),
        Some(Vec2::new(0.0, 300.0)),
        "save is gated off: the seeded entry survives untouched"
    );

    // A keeping respawn still reads the seeded entry.
    assert!(app.world_mut().despawn(kept_off));
    let kept_on = spawn(&mut app, true);
    tick(&mut app, 0.01);
    assert_eq!(offset_y(&app, kept_on), 300.0, "keep=true restores");
}

#[test]
fn scroll_to_page_messages_drive_page_snap_views() {
    // SCROLL-12/FEHL-04/WP-4: `jumpToPage`/`animateToPage`/
    // `nextPage`/`previousPage` (`widgets/page_view.dart:198-259`)
    // resolve through the view's `PageSnap` geometry
    // (`getPixelsFromPage`, `widgets/page_view.dart:412-414`):
    // viewport fraction 0.5 over a 400 px viewport gives a 200 px
    // page, so page 2 sits at 400 px.
    let mut app = scroll_test_app();
    let spawn = |app: &mut App| {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::horizontal()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(2_000.0, 200.0))
            .page_view(0.0, 0.5)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let root = spawn(&mut app);
    assert!(app.world().entity(root).contains::<PageSnap>());
    let offset_x = |app: &App| {
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .offset
            .x
    };

    // jump_to_page via the free helper in a one-shot system.
    let sent = Arc::new(Mutex::new(false));
    {
        let sent = Arc::clone(&sent);
        app.add_systems(Update, move |mut writer: MessageWriter<ScrollToPage>| {
            let should_send = {
                let mut sent = sent.lock().unwrap();
                let should_send = !*sent;
                *sent = true;
                should_send
            };
            if should_send {
                jump_scroll_to_page(&mut writer, ScrollPageTarget::entity(root), 2.0);
            }
        });
    }
    tick(&mut app, 0.01);
    assert_eq!(offset_x(&app), 400.0, "jumpToPage(2) at 200 px pages");

    // animate_to_page via the message constructor.
    app.world_mut()
        .write_message(ScrollToPage::animate(root, 3.0, 0.2, EasingCurve::Linear));
    tick(&mut app, 0.1);
    let midway = offset_x(&app);
    assert!(
        midway > 410.0 && midway < 590.0,
        "animateToPage interpolates, got {midway}"
    );
    tick(&mut app, 0.1);
    assert_eq!(offset_x(&app), 600.0, "animateToPage(3) lands");

    // nextPage/previousPage resolve against the rounded live page.
    app.world_mut()
        .write_message(ScrollToPage::next(root, 0.1, EasingCurve::Linear));
    tick(&mut app, 0.1);
    tick(&mut app, 0.1);
    assert_eq!(offset_x(&app), 800.0, "nextPage -> page 4");
    app.world_mut()
        .write_message(ScrollToPage::previous(root, 0.1, EasingCurve::Linear));
    tick(&mut app, 0.1);
    tick(&mut app, 0.1);
    assert_eq!(offset_x(&app), 600.0, "previousPage -> page 3");
}

#[test]
fn scroll_to_page_fans_out_to_controller_clients() {
    // SCROLL-12/WP-4: a controller-targeted page request resolves
    // per client through each client's own `PageSnap` (here the
    // viewport-derived fallback: no snap policy, page = viewport).
    let mut app = scroll_test_app();
    let spawn = |app: &mut App| {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 2_000.0))
            .controller("pager")
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let first = spawn(&mut app);
    let second = spawn(&mut app);
    tick(&mut app, 0.01);

    let handle = ScrollControllerHandle::new("pager");
    app.world_mut().write_message(ScrollToPage::jump(
        ScrollPageTarget::Controller(handle.id().clone()),
        3.0,
    ));
    tick(&mut app, 0.01);
    assert_eq!(offset_y(&app, first), 600.0, "page 3 at 200 px viewport");
    assert_eq!(offset_y(&app, second), 600.0);

    // Handle helpers queue the same fan-out (next rounds 3 -> 4).
    let sent = Arc::new(Mutex::new(false));
    {
        let sent = Arc::clone(&sent);
        let page_handle = handle.clone();
        app.add_systems(Update, move |mut writer: MessageWriter<ScrollToPage>| {
            let should_send = {
                let mut sent = sent.lock().unwrap();
                let should_send = !*sent;
                *sent = true;
                should_send
            };
            if should_send {
                page_handle.next_page(&mut writer, 0.1, EasingCurve::Linear);
            }
        });
    }
    tick(&mut app, 0.1);
    tick(&mut app, 0.1);
    assert_eq!(offset_y(&app, first), 800.0, "nextPage -> page 4");
    assert_eq!(offset_y(&app, second), 800.0);

    // And the animate helper drives it back.
    let sent2 = Arc::new(Mutex::new(false));
    {
        let sent2 = Arc::clone(&sent2);
        app.add_systems(Update, move |mut writer: MessageWriter<ScrollToPage>| {
            let should_send = {
                let mut sent = sent2.lock().unwrap();
                let should_send = !*sent;
                *sent = true;
                should_send
            };
            if should_send {
                animate_scroll_to_page(&mut writer, handle.clone(), 0.0, 0.1, EasingCurve::Linear);
            }
        });
    }
    tick(&mut app, 0.1);
    tick(&mut app, 0.1);
    assert_eq!(offset_y(&app, first), 0.0, "animateToPage(0) lands");
    assert_eq!(offset_y(&app, second), 0.0);
}

#[test]
fn page_view_spawn_materializes_allow_implicit_scrolling_false() {
    // S-07/WP-4: `PageScrollPhysics.allowImplicitScrolling == false`
    // (`widgets/page_view.dart:639`) is materialized at `PageSnap`
    // spawn, unless a physics policy explicitly sets the flag
    // (Flutter's `_ForceImplicitScrollPhysics` wrapper).
    let mut app = scroll_test_app();
    let spawn = |app: &mut App, policy: Option<ScrollPhysicsPolicy>| {
        let mut commands = app.world_mut().commands();
        let mut view = ScrollView::horizontal()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(2_000.0, 200.0))
            .page_view(0.0, 1.0);
        if let Some(policy) = policy {
            view = view.physics_policy(policy);
        }
        let entity = view.spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let page_view = spawn(&mut app, None);
    assert!(
        !app.world()
            .entity(page_view)
            .get::<ScrollViewState>()
            .unwrap()
            .allow_implicit_scrolling,
        "page-snap spawn defaults to no implicit scrolling"
    );
    // The spawn-inserted ScrollConfig counts as changed on the
    // first sync pass; its materialization must not undo the
    // page-snap default.
    tick(&mut app, 0.01);
    assert!(
        !app.world()
            .entity(page_view)
            .get::<ScrollViewState>()
            .unwrap()
            .allow_implicit_scrolling,
        "the page-snap default survives the first sync materialization"
    );

    let forced = spawn(
        &mut app,
        Some(
            ScrollPhysicsPolicy::from_physics(ScrollPhysics::Clamping)
                .with_allow_implicit_scrolling(true),
        ),
    );
    assert!(
        app.world()
            .entity(forced)
            .get::<ScrollViewState>()
            .unwrap()
            .allow_implicit_scrolling,
        "an explicit policy override wins over the page default"
    );
    tick(&mut app, 0.01);
    assert!(
        app.world()
            .entity(forced)
            .get::<ScrollViewState>()
            .unwrap()
            .allow_implicit_scrolling,
        "an explicit policy override also survives sync materialization"
    );

    // A plain (non-page) view keeps the default.
    let plain = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::horizontal()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(2_000.0, 200.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    assert!(
        app.world()
            .entity(plain)
            .get::<ScrollViewState>()
            .unwrap()
            .allow_implicit_scrolling
    );
}
