//! Page snap tests, split from `scroll_and_virtual`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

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
use bevy::ecs::observer::On;
use bevy::math::Vec2;
use bevy::ui::ScrollPosition;
use bevy_ui_foundation::ScrollViewState;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::scroll::{PageSnap, ScrollAnimationCompleted, ScrollPhysics, Tolerance};
use std::sync::{Arc, Mutex};

use super::common::{scroll_test_app, tick};
use super::{
    drag_pointer, send_wheel, spawn_vertical_view, trigger_drag, trigger_drag_end,
    trigger_drag_start, trigger_press_with,
};

// ---------------------------------------------------------------------------
// Page snapping (Flutter `PageView` / `PageScrollPhysics`)
// ---------------------------------------------------------------------------

#[test]
fn scroll_view_snaps_to_page_intervals() {
    let mut state = ScrollViewState::default();
    state.axis = ScrollAxis::Horizontal;
    state.set_extents(Vec2::new(400.0, 300.0), Vec2::new(1_600.0, 300.0));
    state.offset = Vec2::new(250.0, 0.0);

    assert!((state.snapped_offset(400.0).x - 400.0).abs() < 1e-3);
    assert!((state.snap_to_interval(400.0).x - 150.0).abs() < 1e-3);
    assert!((state.offset.x - 400.0).abs() < 1e-3);

    state.offset = Vec2::new(190.0, 0.0);
    assert!(state.snapped_offset(400.0).x.abs() < 1e-3);

    // The snap is clamped to the legal scroll range (max = 1200).
    state.offset = Vec2::new(5_000.0, 0.0);
    assert!((state.snapped_offset(400.0).x - 1_200.0).abs() < 1e-3);

    // `jump_to` mirrors `ScrollController.jumpTo`: `forcePixels`
    // unclamped, then ballistic settle (`goBallistic(0)`) — since
    // found-scroll-sliver WP-6/S-17 the applied offset is raw and the
    // settle (not the jump) lands on the edge.
    assert!((state.jump_to(Vec2::new(9_999.0, 0.0)).x - 9_999.0).abs() < 1e-3);
    assert!((state.jump_to(Vec2::new(-50.0, 0.0)).x + 50.0).abs() < 1e-3);
}

#[test]
fn page_snap_geometry_matches_page_controller() {
    let snap = PageSnap::new(400.0);
    assert!((snap.nearest_page_offset(250.0, 400.0, 1_000.0) - 400.0).abs() < 1e-3);
    assert!((snap.next_page_offset(0.0, 400.0, 1_000.0) - 400.0).abs() < 1e-3);
    assert!((snap.previous_page_offset(800.0, 400.0, 1_000.0) - 400.0).abs() < 1e-3);
    assert!((snap.page_for_offset(600.0, 400.0) - 1.5).abs() < 1e-3);

    let viewport_snap = PageSnap::from_viewport().with_viewport_fraction(0.5);
    assert!((viewport_snap.resolved_page_extent(800.0) - 400.0).abs() < 1e-3);

    let disabled = PageSnap::new(400.0).with_enabled(false);
    assert_eq!(
        disabled.nearest_page_offset(250.0, 400.0, 1_000.0),
        400.0,
        "geometry helpers stay pure even when snapping is disabled"
    );
}

#[test]
fn page_snap_springs_to_the_nearest_page_immediately() {
    // Flutter's PageScrollPhysics creates its spring synchronously when the
    // scroll activity ends: there is no 120 ms idle dead time, so the first
    // frame at a stable off-page offset already moves.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::horizontal()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(1_500.0, 200.0))
            .offset(Vec2::new(250.0, 0.0))
            .page_snap(300.0)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    tick(&mut app, 0.016);
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        state.offset.x > 250.5,
        "the snap must already be moving one frame after the activity \
         ended (no idle dead time), got {}",
        state.offset.x
    );

    tick(&mut app, 0.10);
    tick(&mut app, 0.10);
    let midway = app
        .world()
        .entity(root)
        .get::<ScrollViewState>()
        .unwrap()
        .offset
        .x;
    assert!(midway > 250.0 && midway < 300.0, "midway = {midway}");

    // Total spring time now ~0.72 s: the default spring (250 -> 300) is done
    // (within 1 px at rest) by ~0.5 s and snaps exactly to the page.
    tick(&mut app, 0.25);
    tick(&mut app, 0.25);
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!((state.offset.x - 300.0).abs() < 1e-2);
    let position = app.world().entity(root).get::<ScrollPosition>().unwrap();
    assert!((position.x - 300.0).abs() < 1e-2);
}

#[test]
fn reduced_motion_snaps_page_immediately() {
    let mut app = scroll_test_app();
    app.insert_resource(UiMotionConfig::new(true));
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::horizontal()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(1_500.0, 200.0))
            .offset(Vec2::new(250.0, 0.0))
            .page_snap(300.0)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    tick(&mut app, 0.13);
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!((state.offset.x - 300.0).abs() < 1e-3);
}

#[test]
fn page_view_builder_applies_the_initial_page() {
    let view = ScrollView::horizontal()
        .extents(Vec2::new(300.0, 200.0), Vec2::new(1_500.0, 200.0))
        .page_view(2.0, 1.0);
    let mut app = scroll_test_app();
    let mut commands = app.world_mut().commands();
    let root = view.spawn_into(&mut commands, None);
    app.world_mut().flush();

    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!((state.offset.x - 600.0).abs() < 1e-3);
    assert!(app.world().entity(root).contains::<PageSnap>());
}

// ---------------------------------------------------------------------------
// Scroll physics, overscroll reporting, and animated programmatic scrolls
// ---------------------------------------------------------------------------

#[test]
fn page_view_initial_page_scales_with_viewport_fraction() {
    let mut app = scroll_test_app();
    let mut commands = app.world_mut().commands();
    let root = ScrollView::horizontal()
        .extents(Vec2::new(400.0, 200.0), Vec2::new(2_000.0, 200.0))
        .page_view(2.0, 0.5)
        .spawn_into(&mut commands, None);
    app.world_mut().flush();

    // Page extent = viewport * viewportFraction = 200, so page 2 is at 400 px
    // (`_PagePosition.getPixelsFromPage`).
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!((state.offset.x - 400.0).abs() < 1e-3);
    let snap = app.world().entity(root).get::<PageSnap>().unwrap();
    assert!((snap.resolved_page_extent(400.0) - 200.0).abs() < 1e-3);
    assert!((snap.page_for_offset(400.0, 400.0) - 2.0).abs() < 1e-3);
}

#[test]
fn animate_to_interpolates_and_snaps_with_reduced_motion() {
    let mut state = ScrollViewState::default();
    state.set_extents(Vec2::new(400.0, 300.0), Vec2::new(400.0, 1_300.0));
    state.offset = Vec2::new(0.0, 100.0);

    state.animate_to(Vec2::new(0.0, 500.0), 0.2, EasingCurve::Linear);
    assert!(state.is_animating());
    assert_eq!(state.animation_target(), Some(Vec2::new(0.0, 500.0)));

    let step = state.advance_animation(0.1, false);
    assert!((step.y - 200.0).abs() < 1e-3, "halfway step = {step:?}");
    assert!((state.offset.y - 300.0).abs() < 1e-3);

    let _ = state.advance_animation(0.1, false);
    assert!((state.offset.y - 500.0).abs() < 1e-3);
    assert!(!state.is_animating());

    // Completion is recorded exactly once and drained by take.
    assert_eq!(
        state.take_animation_completion(),
        Some(Vec2::new(0.0, 500.0))
    );
    assert_eq!(state.take_animation_completion(), None);
    let _ = state.advance_animation(0.1, false);
    assert_eq!(
        state.take_animation_completion(),
        None,
        "advancing with no running animation must not re-fire completion"
    );

    // Reduced motion snaps straight to the target instead of interpolating,
    // and still records the completion.
    state.animate_to(Vec2::new(0.0, 0.0), 0.5, EasingCurve::Emphasized);
    let _ = state.advance_animation(0.016, true);
    assert_eq!(state.offset, Vec2::ZERO);
    assert!(!state.is_animating());
    assert_eq!(state.take_animation_completion(), Some(Vec2::ZERO));
    assert_eq!(state.take_animation_completion(), None);
}

#[test]
fn animate_to_runs_in_ecs_and_a_wheel_takes_over() {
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
        .animate_to(Vec2::new(0.0, 400.0), 0.2, EasingCurve::Linear);

    tick(&mut app, 0.1);
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.offset.y - 200.0).abs() < 1e-2,
        "halfway through the animation, got {}",
        state.offset.y
    );

    tick(&mut app, 0.1);
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!((state.offset.y - 400.0).abs() < 1e-2);
    assert!(!state.is_animating());
    let position = app.world().entity(root).get::<ScrollPosition>().unwrap();
    assert!((position.y - 400.0).abs() < 1e-2);

    // Wheel input replaces the driven activity, exactly like a new scroll
    // activity in Flutter.
    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .animate_to(Vec2::new(0.0, 0.0), 0.5, EasingCurve::Linear);
    send_wheel(&mut app, -1.0);
    app.update();

    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(!state.is_animating(), "wheel input must cancel animate_to");
    assert!(state.offset.y > 400.0, "wheel moved the offset further");
}

#[test]
fn scroll_by_reports_overscroll_at_the_boundaries() {
    let mut state = ScrollViewState::default();
    state.set_extents(Vec2::new(0.0, 200.0), Vec2::new(0.0, 500.0));

    // Inside the range nothing is rejected.
    let delta = state.scroll_by_with_overscroll(Vec2::new(0.0, 100.0));
    assert_eq!(delta.consumed, Vec2::new(0.0, 100.0));
    assert_eq!(delta.overscroll, Vec2::ZERO);

    // Past the end the excess is reported instead of silently dropped.
    let delta = state.scroll_by_with_overscroll(Vec2::new(0.0, 400.0));
    assert_eq!(delta.consumed, Vec2::new(0.0, 200.0));
    assert!((delta.overscroll.y - 200.0).abs() < 1e-3);

    // Past the start the overscroll is negative.
    let delta = state.scroll_by_with_overscroll(Vec2::new(0.0, -350.0));
    assert_eq!(delta.consumed, Vec2::new(0.0, -300.0));
    assert!((delta.overscroll.y + 50.0).abs() < 1e-3);

    // Bouncing physics permits the excess, so it reports none.
    state.physics = ScrollPhysics::Bouncing;
    let delta = state.scroll_by_with_overscroll(Vec2::new(0.0, 40.0));
    assert_eq!(delta.consumed, Vec2::new(0.0, 40.0));
    assert_eq!(delta.overscroll, Vec2::ZERO);
}

#[test]
fn page_snap_velocity_bias_picks_the_flung_page() {
    let snap = PageSnap::new(300.0);
    // Forward fling from page 0.33: biased to page 1 (nearest would be 0).
    assert!((snap.ballistic_target_offset(100.0, 300.0, 1200.0, 600.0) - 300.0).abs() < 1e-3);
    assert!((snap.ballistic_target_offset(100.0, 300.0, 1200.0, 0.0)).abs() < 1e-3);
    // Backward fling from page 0.67: biased to page 0 (nearest would be 1).
    assert!((snap.ballistic_target_offset(200.0, 300.0, 1200.0, -600.0)).abs() < 1e-3);
    assert!((snap.ballistic_target_offset(200.0, 300.0, 1200.0, 600.0) - 300.0).abs() < 1e-3);
    assert!((snap.ballistic_target_offset(250.0, 300.0, 1200.0, 0.0) - 300.0).abs() < 1e-3);

    // The snap starts in the same call that reports the activity end and is
    // already advanced by dt: at t=16 ms the offset is moving (no idle gap).
    let mut flung = PageSnap::new(300.0);
    let next = flung.step_with_velocity(0.016, 260.0, 300.0, 1200.0, 600.0, false);
    assert_eq!(flung.snapping_target(), Some(300.0));
    assert!(
        (next - 268.37).abs() < 0.5,
        "spring(260 -> 300, v=600) at 16 ms = {next}"
    );

    let mut flung_back = PageSnap::new(300.0);
    let next = flung_back.step_with_velocity(0.016, 200.0, 300.0, 1200.0, -600.0, false);
    assert_eq!(flung_back.snapping_target(), Some(0.0));
    assert!(
        next < 200.0 && next > 150.0,
        "backward spring at 16 ms = {next}"
    );

    // Without a reported velocity, the first unchanged frame starts the
    // snap (the activity has ended); a frame that still moved does not.
    let mut stationary = PageSnap::new(300.0);
    assert_eq!(stationary.step(0.016, 250.0, 300.0, 1200.0, false), 250.0);
    assert_eq!(stationary.snapping_target(), None);
    let next = stationary.step(0.016, 250.0, 300.0, 1200.0, false);
    assert_eq!(stationary.snapping_target(), Some(300.0));
    assert!(
        (next - 251.09).abs() < 0.5,
        "spring starts moving immediately, got {next}"
    );
}

#[test]
fn animate_to_completion_event_fires_once_in_ecs() {
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 1_000.0),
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
                    .push((event.entity, event.target));
            });
    }

    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .animate_to(Vec2::new(0.0, 400.0), 0.2, EasingCurve::Linear);

    tick(&mut app, 0.1);
    assert!(completions.lock().unwrap().is_empty(), "not finished yet");
    tick(&mut app, 0.1);
    {
        let done = completions.lock().unwrap();
        assert_eq!(done.len(), 1, "completion fires at the end, once");
        assert_eq!(done[0], (root, Vec2::new(0.0, 400.0)));
    }
    tick(&mut app, 0.1);
    assert_eq!(completions.lock().unwrap().len(), 1, "never re-fires");

    // A cancelled animation (wheel takes over) never completes.
    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .animate_to(Vec2::new(0.0, 0.0), 0.5, EasingCurve::Linear);
    send_wheel(&mut app, -1.0);
    app.update();
    tick(&mut app, 0.3);
    assert_eq!(
        completions.lock().unwrap().len(),
        1,
        "wheel-cancelled animations must not fire completion"
    );
}

#[test]
fn page_snap_does_not_snap_while_drag_is_active() {
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::horizontal()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(1_500.0, 200.0))
            .offset(Vec2::new(250.0, 0.0))
            .page_snap(300.0)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    trigger_press_with(&mut app, root, drag_pointer());
    trigger_drag_start(&mut app, root);
    for step in 1..=9 {
        tick(&mut app, 0.01);
        trigger_drag(
            &mut app,
            root,
            Vec2::new(-10.0 * step as f32, 0.0),
            Vec2::new(-10.0, 0.0),
        );
        app.update();
    }
    let offset_x = |app: &App| {
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .offset
            .x
    };
    // 250 + 90 px travel applied in full (uncontested, #380) = 340.
    assert!(
        (offset_x(&app) - 340.0).abs() < 1e-3,
        "got {}",
        offset_x(&app)
    );

    // The drag is still active and the offset has stopped changing between
    // frames: PageSnap must not start fighting the pointer.
    for _ in 0..3 {
        tick(&mut app, 0.1);
    }
    assert_eq!(
        offset_x(&app),
        340.0,
        "no page snap while the drag is active"
    );
    assert_eq!(
        app.world()
            .entity(root)
            .get::<PageSnap>()
            .unwrap()
            .snapping_target(),
        None
    );

    // Release after a stationary gap (zero fling velocity): the nearest
    // page (300) is snapped to once the drag activity has ended.
    trigger_drag_end(&mut app, root, Vec2::new(-90.0, 0.0));
    for _ in 0..20 {
        tick(&mut app, 0.1);
    }
    assert!(
        (offset_x(&app) - 300.0).abs() < 0.01,
        "snaps to page 300 after release, got {}",
        offset_x(&app)
    );
}

#[test]
fn page_snap_fraction_above_one_uses_the_initial_page_offset() {
    // S-16: with viewportFraction 1.5 the first page is centred, so
    // page 0 starts at viewport*(fraction-1)/2 = 100 px (`_initialPageOffset`,
    // `widgets/page_view.dart:399-421`) and page<->pixel mapping round-trips.
    let snap = PageSnap::from_viewport().with_viewport_fraction(1.5);
    assert!((snap.resolved_page_extent(400.0) - 600.0).abs() < 1e-3);
    assert!((snap.initial_page_offset(400.0) - 100.0).abs() < 1e-3);
    assert!((snap.offset_for_page(0.0, 400.0, 5_000.0) - 100.0).abs() < 1e-3);
    assert!((snap.offset_for_page(2.0, 400.0, 5_000.0) - 1_300.0).abs() < 1e-3);
    assert!((snap.page_for_offset(1_300.0, 400.0) - 2.0).abs() < 1e-3);
    assert!((snap.page_for_offset(100.0, 400.0)).abs() < 1e-3);
    assert!((snap.nearest_page_offset(1_350.0, 400.0, 5_000.0) - 1_300.0).abs() < 1e-3);

    // Fraction <= 1 has no initial offset (previous behaviour).
    let half = PageSnap::from_viewport().with_viewport_fraction(0.5);
    assert!((half.initial_page_offset(400.0)).abs() < 1e-3);
    assert!((half.offset_for_page(2.0, 400.0, 5_000.0) - 400.0).abs() < 1e-3);

    // The builder applies the same mapping for the initial page.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::horizontal()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(5_000.0, 200.0))
            .page_view(2.0, 1.5)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.offset.x - 1_300.0).abs() < 1e-3,
        "initial page 2 at fraction 1.5 sits at 1300, got {}",
        state.offset.x
    );
}

#[test]
fn page_snap_defers_outward_out_of_range_to_parent_ballistics() {
    // S-16: PageScrollPhysics defers at/past an edge when moving away
    // from the range (`widgets/page_view.dart:617-635`).
    let snap = PageSnap::from_viewport();
    assert!(snap.defers_to_parent_ballistics(-50.0, 1_000.0, -10.0));
    assert!(snap.defers_to_parent_ballistics(-50.0, 1_000.0, 0.0));
    assert!(snap.defers_to_parent_ballistics(1_050.0, 1_000.0, 10.0));
    assert!(snap.defers_to_parent_ballistics(1_000.0, 1_000.0, 0.0));
    // Moving back into range snaps normally.
    assert!(!snap.defers_to_parent_ballistics(-50.0, 1_000.0, 10.0));
    assert!(!snap.defers_to_parent_ballistics(1_050.0, 1_000.0, -10.0));
    assert!(!snap.defers_to_parent_ballistics(500.0, 1_000.0, 10.0));
}

#[test]
fn page_snap_bias_follows_the_tolerance_velocity() {
    // S-02 (WP-2): the half-page bias threshold is tolerance.velocity.
    // A 10 px/s drift is below the DPR-1 gate (20 px/s) and snaps to
    // the nearest page, but above the DPR-3 gate (~6.7 px/s) and
    // biases forward a full page.
    let snap = PageSnap::new(400.0);
    let at_dpr1 = snap.ballistic_target_offset_with_tolerance(
        100.0,
        400.0,
        2_000.0,
        10.0,
        Tolerance::for_dpr(1.0),
    );
    assert!(
        (at_dpr1 - 0.0).abs() < 1e-3,
        "nearest page 0, got {at_dpr1}"
    );
    let at_dpr3 = snap.ballistic_target_offset_with_tolerance(
        100.0,
        400.0,
        2_000.0,
        10.0,
        Tolerance::for_dpr(3.0),
    );
    assert!(
        (at_dpr3 - 400.0).abs() < 1e-3,
        "biased to page 1, got {at_dpr3}"
    );
}

#[test]
fn page_snap_resize_preserves_the_page_not_the_pixels() {
    // SCROLL-12/WP-4: `_PagePosition.applyViewportDimension`
    // recomputes pixels from the page on resize
    // (`widgets/page_view.dart:471-498`) — page 2 at an 800 px
    // viewport (offset 1600) resized to 400 px must land at 800 px
    // (still page 2), not stay at 1600 px (which would read as
    // page 4 under the new viewport).
    let mut snap = PageSnap::from_viewport();
    // First frame records the movement; the second settles on page 2.
    assert_eq!(snap.step(0.016, 1_600.0, 800.0, 10_000.0, false), 1_600.0);
    assert_eq!(snap.step(0.016, 1_600.0, 800.0, 10_000.0, false), 1_600.0);

    let resized = snap.step(0.016, 1_600.0, 400.0, 10_000.0, false);
    assert!(
        (resized - 800.0).abs() < 1e-3,
        "resize 800 -> 400 keeps page 2 at 800 px, got {resized}"
    );
    assert_eq!(snap.step(0.016, resized, 400.0, 10_000.0, false), 800.0);

    // A zero-viewport interlude caches the page for the next
    // non-zero resize (`_cachedPage`, `widgets/page_view.dart:482-491`).
    assert_eq!(snap.step(0.016, 800.0, 0.0, 10_000.0, false), 800.0);
    let resumed = snap.step(0.016, 800.0, 200.0, 10_000.0, false);
    assert!(
        (resumed - 400.0).abs() < 1e-3,
        "zero -> 200 px keeps page 2 at 400 px, got {resumed}"
    );

    // Growing the viewport scales back up symmetrically.
    let grown = snap.step(0.016, resumed, 1_000.0, 10_000.0, false);
    assert!(
        (grown - 2_000.0).abs() < 1e-3,
        "200 -> 1000 px keeps page 2 at 2000 px, got {grown}"
    );
}

#[test]
fn page_snap_resize_preserves_fractional_page_mid_swipe() {
    // SCROLL-12/WP-4: the preserved quantity is the fractional page
    // (`getPageFromPixels`, `widgets/page_view.dart:401-410`), so a
    // half-swiped page 0.5 at 800 px (offset 400) resized to 400 px
    // viewport corrects to 200 px rather than snapping.
    let mut snap = PageSnap::from_viewport();
    let _ = snap.step(0.016, 400.0, 800.0, 10_000.0, false);
    let corrected = snap.step(0.016, 400.0, 400.0, 10_000.0, false);
    assert!(
        (corrected - 200.0).abs() < 1e-3,
        "half-page 0.5 preserved: 400 px @800 -> 200 px @400, got {corrected}"
    );
    assert!(
        (snap.page_for_offset(corrected, 400.0) - 0.5).abs() < 1e-3,
        "still halfway through page 0"
    );
}
