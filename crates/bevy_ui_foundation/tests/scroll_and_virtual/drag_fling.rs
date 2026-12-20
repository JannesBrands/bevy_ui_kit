//! Drag fling tests, split from `scroll_and_virtual`.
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
use bevy::input::ButtonInput;
use bevy::input::mouse::MouseButton;
use bevy::math::Vec2;
use bevy::picking::events::PointerPress;
use bevy_ui_foundation::ScrollViewState;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::scroll::ScrollPhysics;

use super::common::{scroll_test_app, tick};
use super::{
    command_drag_end, command_drag_start, command_trigger_drag, drag_pointer, spawn_vertical_view,
    tracker, trigger_drag, trigger_drag_end, trigger_drag_start, trigger_press_with,
    trigger_release_with,
};

#[test]
fn drag_scrolls_after_slop_and_flings_on_release() {
    // A steady 1000 px/s upward mouse drag: the first 1 px is eaten by
    // the precise-pointer hit slop (Flutter `kPrecisePointerHitSlop` =
    // 1 px for mice, `gestures/constants.dart:103` — WP-7 kind-aware
    // slop), the rest applies 1:1, and the release seeds a 1000 px/s
    // scroll fling whose clamping-spline coast adds Flutter's 194.314 px
    // (see `clamping_scroll_simulation_...`).
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    let offset_y = |app: &App| {
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .offset
            .y
    };

    trigger_drag_start(&mut app, root);
    // 10 px of travel: past the 1 px mouse slop, so 9 px applies.
    tick(&mut app, 0.01);
    trigger_drag(&mut app, root, Vec2::new(0.0, -10.0), Vec2::new(0.0, -10.0));
    app.update();
    assert_eq!(
        offset_y(&app),
        9.0,
        "inside the 1 px mouse slop only the first pixel is eaten"
    );

    // Continue at a steady -1000 px/s (10 px per 10 ms tick): the slop
    // break at -10 px of travel already applied the overshoot past 1 px.
    for step in 2..=9 {
        tick(&mut app, 0.01);
        let distance = -10.0 * step as f32;
        trigger_drag(
            &mut app,
            root,
            Vec2::new(0.0, distance),
            Vec2::new(0.0, -10.0),
        );
        app.update();
    }
    // 90 px of pointer travel, first 1 px eaten by the mouse slop.
    assert!(
        (offset_y(&app) - 89.0).abs() < 1e-3,
        "drag applied 90 - 1 = 89 px, got {}",
        offset_y(&app)
    );

    trigger_drag_end(&mut app, root, Vec2::new(0.0, -90.0));
    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.scroll_velocity.y - 1000.0).abs() < 25.0,
        "release seeds the ~1000 px/s fling velocity, got {}",
        state.scroll_velocity.y
    );

    // The ballistic coast lands on drag offset + spline distance.
    for _ in 0..10 {
        tick(&mut app, 0.1);
    }
    assert!(
        (offset_y(&app) - (89.0 + 194.314)).abs() < 1.5,
        "fling settles at 89 + 194.314, got {}",
        offset_y(&app)
    );
    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .scroll_velocity,
        Vec2::ZERO
    );
}

#[test]
fn drag_from_drag_owning_child_does_not_scroll_the_view() {
    // Arena guard: a press that resolves to a widget that owns the drag itself
    // (a dismissible row here; sliders/text inputs stop PointerDragStart
    // propagation entirely, nested scroll views are caught by their own
    // tracker) must not also drag the enclosing scroll view. This replaces the
    // previous any-observer pin: tap/press observers no longer block (see
    // `drag_on_tap_observer_child_scrolls_and_flings` below).
    //
    // The row is vertical here so it competes on the scroll view's own axis:
    // a *horizontal* dismissible inside a vertical view no longer blocks
    // vertical scrolling (Flutter's axis-competing recognizers; see
    // `perpendicular_dismissible_does_not_block_vertical_scroll` below) —
    // this test previously pinned that perpendicular block with the default
    // horizontal dismissible, which was the bug.
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    let child = {
        let mut commands = app.world_mut().commands();
        let child = Container::new().spawn_into(&mut commands, Some(root));
        app.world_mut().flush();
        child
    };
    app.world_mut()
        .entity_mut(child)
        .insert(bevy_ui_foundation::DismissibleState {
            direction: DismissDirection::Vertical,
            ..bevy_ui_foundation::DismissibleState::default()
        });

    command_drag_start(&mut app, child);
    command_trigger_drag(
        &mut app,
        child,
        Vec2::new(0.0, -100.0),
        Vec2::new(0.0, -100.0),
    );
    app.update();
    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .offset,
        Vec2::ZERO,
        "a drag owned by a child widget must not scroll the view"
    );
    command_drag_end(&mut app, child, Vec2::new(0.0, -100.0));
    app.update();
    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .scroll_velocity,
        Vec2::ZERO
    );
}

#[test]
fn drag_on_tap_observer_child_scrolls_and_flings() {
    // Real delivery path: the press lands on a content child (here a tap
    // surface with its own PointerPress observer, like an InkWell/ListTile),
    // bevy_picking triggers PointerDragStart/Drag/DragEnd on that child, and
    // propagation must carry them to the scroll root. Flutter arena semantics:
    // the tap recognizer loses to the scrollable's drag recognizer past the
    // slop, so the view scrolls during the drag and flings on release.
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    let child = {
        let mut commands = app.world_mut().commands();
        let child = Container::new().spawn_into(&mut commands, Some(root));
        app.world_mut().flush();
        child
    };
    app.world_mut()
        .entity_mut(child)
        .observe(|_: On<PointerPress>| {});
    app.world_mut().flush();
    let offset_y = |app: &App| {
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .offset
            .y
    };

    command_drag_start(&mut app, child);
    // Steady -1000 px/s upward drag in 10 px / 10 ms steps, delivered to the
    // child and propagated to the root like the real backend.
    for step in 1..=9 {
        tick(&mut app, 0.01);
        let distance = -10.0 * step as f32;
        command_trigger_drag(
            &mut app,
            child,
            Vec2::new(0.0, distance),
            Vec2::new(0.0, -10.0),
        );
        app.update();
        if step == 1 {
            assert_eq!(
                offset_y(&app),
                9.0,
                "10 px past the 1 px mouse slop applies 9 px"
            );
        }
    }
    assert!(
        (offset_y(&app) - 89.0).abs() < 1e-3,
        "child drag applied 90 - 1 = 89 px, got {}",
        offset_y(&app)
    );

    command_drag_end(&mut app, child, Vec2::new(0.0, -90.0));
    app.update();
    let velocity = app
        .world()
        .entity(root)
        .get::<ScrollViewState>()
        .unwrap()
        .scroll_velocity
        .y;
    assert!(
        (velocity - 1000.0).abs() < 25.0,
        "release on the child seeds the ~1000 px/s fling, got {velocity}"
    );

    // Coast advances over pumped frames with no further input, to rest.
    for _ in 0..10 {
        tick(&mut app, 0.1);
    }
    assert!(
        (offset_y(&app) - (89.0 + 194.314)).abs() < 1.5,
        "fling settles at 89 + 194.314, got {}",
        offset_y(&app)
    );
    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .scroll_velocity,
        Vec2::ZERO
    );
}

#[test]
fn mouse_drag_without_drag_end_finalizes_when_button_released() {
    // An intermediate widget observer can swallow PointerDragEnd (e.g. a
    // bevy_ui_widgets Button stops its propagation). The sync-pass watchdog
    // finalizes the drag when the primary mouse button is verifiably up, so
    // the fling still seeds and the tracker cannot wedge the next drag.
    let mut app = scroll_test_app();
    app.insert_resource(ButtonInput::<MouseButton>::default());
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Left);
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    let offset_y = |app: &App| {
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .offset
            .y
    };

    trigger_drag_start(&mut app, root);
    for step in 1..=9 {
        tick(&mut app, 0.01);
        let distance = -10.0 * step as f32;
        trigger_drag(
            &mut app,
            root,
            Vec2::new(0.0, distance),
            Vec2::new(0.0, -10.0),
        );
        app.update();
    }
    assert!(
        (offset_y(&app) - 89.0).abs() < 1e-3,
        "drag applied 89 px before the swallowed release, got {}",
        offset_y(&app)
    );

    // No PointerDragEnd ever arrives; the button simply comes up.
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .release(MouseButton::Left);
    app.update();
    let velocity = app
        .world()
        .entity(root)
        .get::<ScrollViewState>()
        .unwrap()
        .scroll_velocity
        .y;
    assert!(
        (velocity - 1000.0).abs() < 25.0,
        "watchdog finalizes the drag into the ~1000 px/s fling, got {velocity}"
    );
    for _ in 0..10 {
        tick(&mut app, 0.1);
    }
    assert!(
        (offset_y(&app) - (89.0 + 194.314)).abs() < 1.5,
        "watchdog fling settles at 89 + 194.314, got {}",
        offset_y(&app)
    );
}

#[test]
fn drag_fling_distance_is_frame_rate_independent() {
    // The same 1000 px/s clamping fling stepped at 10 Hz vs 144 Hz lands on
    // the same spline distance (144.0 time units of simulation in both
    // runs): advance_momentum is dt-based, not per-frame.
    let run = |dt: f32| {
        let mut state = ScrollViewState::default();
        state.set_extents(Vec2::new(0.0, 200.0), Vec2::new(0.0, 50_000.0));
        state.scroll_velocity = Vec2::new(0.0, 1000.0);
        for _ in 0..2000 {
            let _ = state.advance_momentum(dt, false);
            if state.scroll_velocity == Vec2::ZERO {
                break;
            }
        }
        (state.offset.y, state.scroll_velocity)
    };
    let (coarse, coarse_v) = run(0.1);
    let (fine, fine_v) = run(1.0 / 144.0);
    assert_eq!(coarse_v, Vec2::ZERO);
    assert_eq!(fine_v, Vec2::ZERO);
    assert!(
        (coarse - 194.314).abs() < 0.1,
        "10 Hz steps settle on the spline distance, got {coarse}"
    );
    // Fine steps stop at the 20 px/s tolerance gate slightly short of the
    // spline asymptote (Flutter stops at the same tolerance); coarse steps
    // jump past the duration end and land on it exactly. The ~0.13 px gap
    // is the tolerance-stop quantisation band, not partition drift.
    assert!(
        (fine - coarse).abs() < 0.25,
        "144 Hz steps land on the same distance ({fine} vs {coarse})"
    );

    // Bouncing friction coast: both partitions stop at the tolerance
    // velocity (20 px/s), within a frame-quantisation band of ~1 px.
    let run_bouncing = |dt: f32| {
        let mut state = ScrollViewState::default();
        state.physics = ScrollPhysics::Bouncing;
        state.set_extents(Vec2::new(0.0, 200.0), Vec2::new(0.0, 50_000.0));
        state.scroll_velocity = Vec2::new(0.0, 1000.0);
        for _ in 0..4000 {
            let _ = state.advance_momentum(dt, false);
            if state.scroll_velocity == Vec2::ZERO {
                break;
            }
        }
        state.offset.y
    };
    let coarse = run_bouncing(0.1);
    let fine = run_bouncing(1.0 / 144.0);
    assert!(
        (485.0..=495.0).contains(&coarse),
        "bouncing friction stops near 489.4 px (499.4 asymptotic), got {coarse}"
    );
    assert!(
        (fine - coarse).abs() < 2.0,
        "bouncing coast is partition-independent ({fine} vs {coarse})"
    );
}

// ---------------------------------------------------------------------------
// Gesture-initiated scrolling parity: press-hold, per-axis slop, touch
// watchdog, multi-touch guard, and always-scrollable acceptance.
// ---------------------------------------------------------------------------

#[test]
fn pointer_down_holds_fling_and_tap_release_keeps_it_stopped_and_cancels_animation() {
    // Flutter's `HoldScrollActivity`: the press lands while the view is
    // coasting and stops it immediately (before any slop), and a tap
    // (press + release without dragging) must not resume the old velocity.
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    {
        let mut entity = app.world_mut().entity_mut(root);
        let mut state = entity.get_mut::<ScrollViewState>().unwrap();
        state.offset = Vec2::new(0.0, 100.0);
        state.scroll_velocity = Vec2::new(0.0, 800.0);
    }

    trigger_press_with(&mut app, root, drag_pointer());
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(
        state.scroll_velocity,
        Vec2::ZERO,
        "pointer-down holds the active fling immediately"
    );
    assert_eq!(state.offset.y, 100.0);
    let held = tracker(&app, root);
    assert!(held.is_holding() && held.is_active() && !held.is_scrolling());

    for _ in 0..3 {
        tick(&mut app, 0.1);
    }
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(state.offset.y, 100.0, "no momentum advances while held");
    assert_eq!(state.scroll_velocity, Vec2::ZERO);

    // A tap: release without any drag. The held velocity is discarded.
    trigger_release_with(&mut app, root, drag_pointer());
    assert!(
        !tracker(&app, root).is_active(),
        "tap release ends the hold"
    );
    for _ in 0..3 {
        tick(&mut app, 0.1);
    }
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(
        state.offset.y, 100.0,
        "tapping a coasting list keeps it stopped instead of resuming the fling"
    );
    assert_eq!(state.scroll_velocity, Vec2::ZERO);

    // Pointer-down also cancels a running programmatic animation.
    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .animate_to(Vec2::new(0.0, 500.0), 1.0, EasingCurve::Linear);
    assert!(
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .is_animating()
    );
    trigger_press_with(&mut app, root, drag_pointer());
    assert!(
        !app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .is_animating(),
        "pointer-down cancels the animate_to drive via the hold"
    );
    trigger_release_with(&mut app, root, drag_pointer());
}

#[test]
fn bouncing_overscroll_held_during_drag_does_not_spring_back_until_release() {
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 300.0))
            .physics(ScrollPhysics::Bouncing)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .offset = Vec2::new(0.0, 150.0); // 50 px past the 100 px maximum.

    trigger_press_with(&mut app, root, drag_pointer());
    trigger_drag_start(&mut app, root);
    tick(&mut app, 0.1);
    tick(&mut app, 0.1);
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(
        state.offset.y, 150.0,
        "overscroll settle must not fight the active drag/hold"
    );
    assert!(tracker(&app, root).is_active());

    // 0.5 px of travel stays inside the 1 px mouse hit slop (Flutter
    // `kPrecisePointerHitSlop`, `gestures/constants.dart:103`).
    trigger_drag(&mut app, root, Vec2::new(0.0, -0.5), Vec2::new(0.0, -0.5));
    app.update();
    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .offset
            .y,
        150.0,
        "still inside the slop: offset unchanged"
    );

    trigger_drag_end(&mut app, root, Vec2::new(0.0, -0.5));
    assert!(!tracker(&app, root).is_active());
    for _ in 0..10 {
        tick(&mut app, 0.1);
    }
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.offset.y - 100.0).abs() < 0.01,
        "overscroll springs back to the edge after release, got {}",
        state.offset.y
    );
    assert_eq!(state.scroll_velocity, Vec2::ZERO);
}
