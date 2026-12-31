//! Dismissible tests, split from `input_and_gestures`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::str_to_string,
    clippy::doc_markdown,
    clippy::too_many_lines,
    clippy::significant_drop_tightening,
    clippy::assert_is_empty
)]

use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::camera::visibility::Visibility;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::picking::events::{Pointer, PointerDrag, PointerDragEnd, PointerDragStart};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::time::TimeUpdateStrategy;
use bevy::ui::{ComputedNode, Display, InlineDirection, Node, PositionType, UiScale, Val};
use bevy_ui_foundation::input::{
    DismissDirection, DismissFlingKind, DismissRequested, DismissUpdateDetails, Dismissible,
    DismissibleBackground, DismissibleDismissed, DismissiblePhase, DismissibleSecondaryBackground,
    DismissibleState, DragStartBehavior, HitTestBehavior, dismissible_resize_height_factor,
};
use bevy_ui_foundation::prelude::*;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::AtomicU32;
use std::time::Duration;

use super::common::gesture_test_app;
use super::{bump, count, counter, hit, pointer, pointer_at, set_computed_size};

#[allow(
    clippy::redundant_pub_crate,
    reason = "shared with the dismissible_drag_start sibling test module in this test crate"
)]
pub(crate) fn spawn_dismissible(app: &mut App, dismissed: &Arc<AtomicU32>) -> Entity {
    let mut commands = app.world_mut().commands();
    let counter = Arc::clone(dismissed);
    let entity = Dismissible::new()
        .on_dismissed(move |_, _| bump(&counter))
        .spawn_into(&mut commands, None);
    app.world_mut().flush();
    set_computed_size(app, entity, Vec2::new(300.0, 80.0));
    entity
}

fn begin_drag(app: &mut App, entity: Entity) {
    app.world_mut().trigger(PointerDragStart {
        entity,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit(),
    });
}

fn drag_by(app: &mut App, entity: Entity, distance: Vec2) {
    app.world_mut().trigger(PointerDrag {
        entity,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance,
        delta: Vec2::ZERO,
    });
}

fn touch_pointer(x: f32, y: f32) -> Pointer {
    Pointer::new(
        PointerId::Touch(7),
        Location {
            target: NormalizedRenderTarget::None {
                width: 800,
                height: 600,
            },
            position: Vec2::new(x, y),
        },
    )
}

#[allow(
    clippy::redundant_pub_crate,
    reason = "shared with the dismissible_drag_start sibling test module in this test crate"
)]
pub(crate) fn begin_touch_drag(app: &mut App, entity: Entity) {
    app.world_mut().trigger(PointerDragStart {
        entity,
        pointer: touch_pointer(100.0, 100.0),
        button: PointerButton::Primary,
        hit: hit(),
    });
}

#[allow(
    clippy::redundant_pub_crate,
    reason = "shared with the dismissible_drag_start sibling test module in this test crate"
)]
pub(crate) fn drag_by_touch(app: &mut App, entity: Entity, distance: Vec2) {
    app.world_mut().trigger(PointerDrag {
        entity,
        pointer: touch_pointer(100.0 + distance.x, 100.0 + distance.y),
        button: PointerButton::Primary,
        distance,
        delta: Vec2::ZERO,
    });
}

#[allow(
    clippy::redundant_pub_crate,
    reason = "shared with the dismissible_drag_start sibling test module in this test crate"
)]
pub(crate) fn end_drag(app: &mut App, entity: Entity, distance: Vec2) {
    app.world_mut().trigger(PointerDragEnd {
        entity,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance,
    });
}

#[test]
fn dismissible_past_threshold_dismisses_and_resizes() {
    let mut app = gesture_test_app();
    let dismissed = counter();
    let row = spawn_dismissible(&mut app, &dismissed);
    app.update();

    begin_drag(&mut app, row);
    drag_by(&mut app, row, Vec2::new(200.0, 0.0));
    let state = app.world().entity(row).get::<DismissibleState>().unwrap();
    // Uncontested alone (#390): the row follows the finger in full —
    // a 200 px mouse drag applies 200 px (no slop debited).
    assert!((state.progress() - 200.0 / 300.0).abs() < 1e-4);
    assert_eq!(state.phase, DismissiblePhase::Dragging);
    assert_eq!(state.offset, Vec2::new(200.0, 0.0));

    end_drag(&mut app, row, Vec2::new(200.0, 0.0));
    assert_eq!(
        app.world()
            .entity(row)
            .get::<DismissibleState>()
            .unwrap()
            .phase,
        DismissiblePhase::Settling
    );
    for _ in 0..12 {
        app.update();
    }

    let state = app.world().entity(row).get::<DismissibleState>().unwrap();
    assert_eq!(count(&dismissed), 1);
    assert_eq!(state.phase, DismissiblePhase::Dismissed);
    assert_eq!(
        state.dismissed_direction,
        Some(DismissDirection::StartToEnd)
    );
    // No self-hiding (WP-14/FOK-11): the runtime no longer sets
    // `Display::None` — the host must remove the row on completion
    // (Flutter's `onDismissed` obligation,
    // `widgets/dismissible.dart:88-92`). The resize end state still
    // collapses the perpendicular axis (height here) to zero.
    assert_ne!(
        app.world().entity(row).get::<Node>().unwrap().display,
        Display::None
    );
    assert_eq!(
        app.world().entity(row).get::<Node>().unwrap().height,
        Val::Px(0.0)
    );
}

#[test]
fn dismissible_resize_follows_flutter_interval_curve_and_dismisses_at_completion() {
    // Flutter: resize = Tween(1 -> 0) of Interval(0.4, 1.0, Curves.ease) over
    // 300 ms, and onDismissed fires only once the resize completes.
    assert_eq!(dismissible_resize_height_factor(0.0), 1.0);
    assert_eq!(
        dismissible_resize_height_factor(0.3),
        1.0,
        "height stays full through the first 40 % of the resize"
    );
    assert_eq!(dismissible_resize_height_factor(0.4), 1.0);
    assert!(
        (dismissible_resize_height_factor(0.7) - 0.197_6).abs() < 0.002,
        "1 - ease(0.5) ≈ 0.1976, got {}",
        dismissible_resize_height_factor(0.7)
    );
    assert_eq!(dismissible_resize_height_factor(1.0), 0.0);

    let mut app = gesture_test_app();
    let dismissed = counter();
    let event = counter();
    let row = {
        let mut commands = app.world_mut().commands();
        let counter = Arc::clone(&dismissed);
        let entity = Dismissible::new()
            .on_dismissed(move |_, _| bump(&counter))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        set_computed_size(&mut app, entity, Vec2::new(300.0, 80.0));
        entity
    };
    {
        let counter = Arc::clone(&event);
        app.world_mut()
            .entity_mut(row)
            .observe(move |_: On<DismissibleDismissed>| bump(&counter));
    }
    app.update();

    begin_drag(&mut app, row);
    drag_by(&mut app, row, Vec2::new(200.0, 0.0));
    end_drag(&mut app, row, Vec2::new(200.0, 0.0));

    // 100 ms per frame: settling takes 2 frames (200 ms movement), then the
    // resize runs for 3 frames (300 ms). The first resize frame is at linear
    // progress 1/3 (~30 %), inside the interval's dead zone.
    let mut saw_full_height_resizing = false;
    for _ in 0..12 {
        app.update();
        let state = app.world().entity(row).get::<DismissibleState>().unwrap();
        if state.phase == DismissiblePhase::Resizing {
            assert_eq!(
                count(&dismissed),
                0,
                "onDismissed must not fire before the resize completes"
            );
            assert_eq!(
                count(&event),
                0,
                "DismissibleDismissed must not fire before the resize completes"
            );
            let node = app.world().entity(row).get::<Node>().unwrap();
            if !saw_full_height_resizing && state.resize_elapsed_secs > 0.0 {
                assert_eq!(
                    node.height,
                    Val::Px(80.0),
                    "height still full at ~33 % resize progress"
                );
                assert!(
                    (state.resize_progress - 1.0).abs() < 1e-3,
                    "eased height factor still 1.0, got {}",
                    state.resize_progress
                );
                saw_full_height_resizing = true;
            }
        }
    }

    assert!(saw_full_height_resizing, "the resize phase was observed");
    let state = app.world().entity(row).get::<DismissibleState>().unwrap();
    assert_eq!(state.phase, DismissiblePhase::Dismissed);
    assert_eq!(
        count(&dismissed),
        1,
        "onDismissed fired once, at completion"
    );
    assert_eq!(count(&event), 1, "DismissibleDismissed fired once");

    for _ in 0..4 {
        app.update();
    }
    assert_eq!(count(&dismissed), 1, "completion never re-fires");
    assert_eq!(count(&event), 1, "completion never re-fires");
}

#[test]
fn dismissible_below_threshold_settles_back() {
    let mut app = gesture_test_app();
    let dismissed = counter();
    let row = spawn_dismissible(&mut app, &dismissed);
    app.update();

    begin_drag(&mut app, row);
    drag_by(&mut app, row, Vec2::new(30.0, 0.0));
    end_drag(&mut app, row, Vec2::new(30.0, 0.0));
    for _ in 0..12 {
        app.update();
    }

    let state = app.world().entity(row).get::<DismissibleState>().unwrap();
    assert_eq!(count(&dismissed), 0);
    assert_eq!(state.phase, DismissiblePhase::Idle);
    assert_eq!(state.offset, Vec2::ZERO);
    let node = app.world().entity(row).get::<Node>().unwrap();
    assert_eq!(node.left, Val::Auto);
    assert_eq!(node.top, Val::Auto);
}

#[test]
fn dismissible_rejects_perpendicular_drag_past_slop() {
    // A horizontal row inside a vertical scroll view: a purely vertical
    // drag past the touch slop belongs to the scroll view (Flutter's
    // axis-competing recognizers), so the row rejects the gesture instead
    // of entering `Dragging` — and later horizontal travel within the
    // same pointer drag does not revive it.
    let mut app = gesture_test_app();
    let dismissed = counter();
    let row = spawn_dismissible(&mut app, &dismissed);
    app.update();

    begin_drag(&mut app, row);
    drag_by(&mut app, row, Vec2::new(0.0, -100.0));
    let state = app.world().entity(row).get::<DismissibleState>().unwrap();
    assert_eq!(state.phase, DismissiblePhase::Idle);
    assert_eq!(state.offset, Vec2::ZERO);

    drag_by(&mut app, row, Vec2::new(250.0, -100.0));
    let state = app.world().entity(row).get::<DismissibleState>().unwrap();
    assert_eq!(state.phase, DismissiblePhase::Idle);
    assert_eq!(state.offset, Vec2::ZERO);

    end_drag(&mut app, row, Vec2::new(250.0, -100.0));
    for _ in 0..12 {
        app.update();
    }
    assert_eq!(count(&dismissed), 0);
}

#[test]
fn dismissible_confirm_and_direction_filter_the_gesture() {
    let mut app = gesture_test_app();
    let dismissed = counter();

    let vetoed = {
        let mut commands = app.world_mut().commands();
        let entity = Dismissible::new()
            .confirm_dismiss(|_, _| false)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        set_computed_size(&mut app, entity, Vec2::new(300.0, 80.0));
        entity
    };
    app.update();
    begin_drag(&mut app, vetoed);
    drag_by(&mut app, vetoed, Vec2::new(250.0, 0.0));
    end_drag(&mut app, vetoed, Vec2::new(250.0, 0.0));
    for _ in 0..12 {
        app.update();
    }
    assert_eq!(
        app.world()
            .entity(vetoed)
            .get::<DismissibleState>()
            .unwrap()
            .phase,
        DismissiblePhase::Idle
    );

    // endToStart only accepts negative horizontal drags.
    let reversed = {
        let mut commands = app.world_mut().commands();
        let counter = Arc::clone(&dismissed);
        let entity = Dismissible::new()
            .direction(DismissDirection::EndToStart)
            .on_dismissed(move |_, _| bump(&counter))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        set_computed_size(&mut app, entity, Vec2::new(300.0, 80.0));
        entity
    };
    app.update();
    begin_drag(&mut app, reversed);
    drag_by(&mut app, reversed, Vec2::new(250.0, 0.0));
    assert_eq!(
        app.world()
            .entity(reversed)
            .get::<DismissibleState>()
            .unwrap()
            .offset,
        Vec2::ZERO
    );
    end_drag(&mut app, reversed, Vec2::new(250.0, 0.0));
    for _ in 0..12 {
        app.update();
    }
    assert_eq!(count(&dismissed), 0);

    // The opposite direction does dismiss.
    begin_drag(&mut app, reversed);
    drag_by(&mut app, reversed, Vec2::new(-250.0, 0.0));
    end_drag(&mut app, reversed, Vec2::new(-250.0, 0.0));
    for _ in 0..12 {
        app.update();
    }
    assert_eq!(count(&dismissed), 1);
    assert_eq!(
        app.world()
            .entity(reversed)
            .get::<DismissibleState>()
            .unwrap()
            .dismissed_direction,
        Some(DismissDirection::EndToStart)
    );
}

#[test]
fn dismissible_per_direction_thresholds_details_and_deferred_confirm() {
    let mut app = gesture_test_app();
    let updates = Arc::new(Mutex::new(Vec::<DismissUpdateDetails>::new()));

    let row = {
        let mut commands = app.world_mut().commands();
        let updates = Arc::clone(&updates);
        let entity = Dismissible::new()
            .direction(DismissDirection::EndToStart)
            .dismiss_threshold_for(DismissDirection::EndToStart, 0.9)
            .behavior(HitTestBehavior::Translucent)
            .on_update(move |_, details| updates.lock().unwrap().push(details))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    set_computed_size(&mut app, row, Vec2::new(300.0, 80.0));
    app.update();

    let pickable = app.world().entity(row).get::<Pickable>().unwrap();
    assert!(pickable.is_hoverable && !pickable.should_block_lower);

    begin_drag(&mut app, row);
    drag_by(&mut app, row, Vec2::new(-250.0, 0.0));
    let state = app.world().entity(row).get::<DismissibleState>().unwrap();
    assert!(!state.reached, "0.833 is below the 0.9 direction threshold");
    {
        let updates = updates.lock().unwrap();
        let last = updates.last().unwrap();
        assert_eq!(last.direction, DismissDirection::EndToStart);
        assert!(!last.reached);
        assert!(!last.previous_reached);
    }
    end_drag(&mut app, row, Vec2::new(-250.0, 0.0));
    for _ in 0..12 {
        app.update();
    }
    assert_eq!(
        app.world()
            .entity(row)
            .get::<DismissibleState>()
            .unwrap()
            .phase,
        DismissiblePhase::Idle
    );

    // A deferred confirmation parks the row and blocks further drags.
    let dismissed = counter();
    let resized = counter();
    let deferred = {
        let mut commands = app.world_mut().commands();
        let counter = Arc::clone(&dismissed);
        let resize_counter = Arc::clone(&resized);
        let entity = Dismissible::new()
            .confirm_dismiss_deferred(|_, _| None)
            .on_dismissed(move |_, _| bump(&counter))
            .on_resize(move |_, _| bump(&resize_counter))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    set_computed_size(&mut app, deferred, Vec2::new(300.0, 80.0));
    app.update();
    begin_drag(&mut app, deferred);
    drag_by(&mut app, deferred, Vec2::new(250.0, 0.0));
    end_drag(&mut app, deferred, Vec2::new(250.0, 0.0));
    // WP-14/FOK-11: confirmation is consulted only once the move
    // animation completes (Flutter `_handleMoveCompleted`,
    // `widgets/dismissible.dart:548-553`), not at drag end — so the row
    // is still settling here and parks after the next frame.
    assert_eq!(
        app.world()
            .entity(deferred)
            .get::<DismissibleState>()
            .unwrap()
            .phase,
        DismissiblePhase::Settling
    );
    app.update();
    assert_eq!(
        app.world()
            .entity(deferred)
            .get::<DismissibleState>()
            .unwrap()
            .phase,
        DismissiblePhase::AwaitingConfirmation
    );
    begin_drag(&mut app, deferred);
    assert_eq!(
        app.world()
            .entity(deferred)
            .get::<DismissibleState>()
            .unwrap()
            .phase,
        DismissiblePhase::AwaitingConfirmation,
        "drags are ignored while the confirmation is pending"
    );

    // Veto settles back without dismissing.
    app.world_mut()
        .entity_mut(deferred)
        .get_mut::<DismissibleState>()
        .unwrap()
        .resolve_confirm_dismiss(false);
    for _ in 0..12 {
        app.update();
    }
    assert_eq!(count(&dismissed), 0);
    assert_eq!(
        app.world()
            .entity(deferred)
            .get::<DismissibleState>()
            .unwrap()
            .phase,
        DismissiblePhase::Idle
    );

    // Accept dismisses.
    begin_drag(&mut app, deferred);
    drag_by(&mut app, deferred, Vec2::new(250.0, 0.0));
    end_drag(&mut app, deferred, Vec2::new(250.0, 0.0));
    app.update(); // move completes -> parks in AwaitingConfirmation
    app.world_mut()
        .entity_mut(deferred)
        .get_mut::<DismissibleState>()
        .unwrap()
        .resolve_confirm_dismiss(true);
    for _ in 0..12 {
        app.update();
    }
    assert_eq!(count(&dismissed), 1);
    assert!(
        count(&resized) >= 1,
        "onResize fires while the resize progresses (Flutter's onResize)"
    );
}

#[test]
fn dismissible_touch_drag_pends_then_discards_at_acceptance() {
    // Contested by a host click observer on the row (#390): touch
    // hit slop is 18 px (Flutter `computeHitSlop` for touch,
    // `gestures/events.dart:2550-2562`; `kTouchSlop`,
    // `gestures/constants.dart:65`): travel inside it stays in the
    // pending phase with no offset; the acceptance sample then
    // discards all pending travel (Flutter `DragStartBehavior.start`).
    let mut app = gesture_test_app();
    let dismissed = counter();
    let row = spawn_dismissible(&mut app, &dismissed);
    app.world_mut()
        .entity_mut(row)
        .observe(|_: On<bevy::picking::events::PointerClick>| {});
    app.world_mut().flush();
    app.update();

    begin_touch_drag(&mut app, row);
    drag_by_touch(&mut app, row, Vec2::new(10.0, 0.0));
    let state = app.world().entity(row).get::<DismissibleState>().unwrap();
    assert_eq!(state.phase, DismissiblePhase::PendingDrag);
    assert_eq!(state.offset, Vec2::ZERO, "no offset while pending");

    drag_by_touch(&mut app, row, Vec2::new(30.0, 0.0));
    let state = app.world().entity(row).get::<DismissibleState>().unwrap();
    assert_eq!(state.phase, DismissiblePhase::Dragging);
    assert_eq!(
        state.offset,
        Vec2::ZERO,
        "acceptance sample discards the pending 30 px (#390)"
    );
}

#[test]
fn dismissible_rejects_perpendicular_before_entering_dragging() {
    // A vertical touch drag on a horizontal row: sub-slop travel pends,
    // perpendicular travel past the 18 px hit slop rejects to Idle
    // without ever entering Dragging (Flutter's axis-competing
    // recognizers, `gestures/monodrag.dart`).
    let mut app = gesture_test_app();
    let dismissed = counter();
    let row = spawn_dismissible(&mut app, &dismissed);
    app.update();

    begin_touch_drag(&mut app, row);
    drag_by_touch(&mut app, row, Vec2::new(0.0, -10.0));
    let state = app.world().entity(row).get::<DismissibleState>().unwrap();
    assert_eq!(state.phase, DismissiblePhase::PendingDrag);
    assert_eq!(state.offset, Vec2::ZERO);

    drag_by_touch(&mut app, row, Vec2::new(0.0, -30.0));
    let state = app.world().entity(row).get::<DismissibleState>().unwrap();
    assert_eq!(
        state.phase,
        DismissiblePhase::Idle,
        "rejected, never Dragging"
    );
    assert_eq!(state.offset, Vec2::ZERO);
}

// ── WP-14: fling, exact thresholds, resize axis, slots, ambient RTL ────────

#[test]
fn dismissible_describe_fling_matches_flutter_gates() {
    // Flutter `_describeFlingGesture` (`widgets/dismissible.dart:468-498`)
    // with `_kMinFlingVelocity = 700`, `_kMinFlingVelocityDelta = 400`
    // (`:19-20`): 600 px/s is *not* a fling, 1000 px/s (the velocity
    // Flutter's own fling tests use, `test/widgets/dismissible_test.dart:155`)
    // is, and a cross-axis-heavy release is not.
    let mut state = DismissibleState {
        offset: Vec2::new(90.0, 0.0),
        ..Default::default()
    };
    assert_eq!(
        state.describe_fling(Vec2::new(1000.0, 0.0)),
        DismissFlingKind::Forward
    );
    assert_eq!(
        state.describe_fling(Vec2::new(600.0, 0.0)),
        DismissFlingKind::None,
        "below _kMinFlingVelocity (700 px/s)"
    );
    assert_eq!(
        state.describe_fling(Vec2::new(-1000.0, 0.0)),
        DismissFlingKind::Reverse
    );
    assert_eq!(
        state.describe_fling(Vec2::new(1000.0, 700.0)),
        DismissFlingKind::None,
        "main-cross = 300 < _kMinFlingVelocityDelta (400)"
    );
    state.offset = Vec2::ZERO;
    assert_eq!(
        state.describe_fling(Vec2::new(1000.0, 0.0)),
        DismissFlingKind::None,
        "zero drag extent is never a fling"
    );
}

#[test]
fn dismissible_threshold_lookup_is_exact_per_direction() {
    // Flutter `_dismissThreshold` is an exact map lookup
    // (`dismissThresholds[_dismissDirection] ?? 0.4`,
    // `widgets/dismissible.dart:359`) — an axis-wide `horizontal` entry
    // must not fall back for `startToEnd`.
    let mut state = DismissibleState::default();
    state.set_threshold(DismissDirection::Horizontal, 0.9);
    assert_eq!(state.threshold_for(DismissDirection::StartToEnd), 0.4);
    assert_eq!(state.threshold_for(DismissDirection::Horizontal), 0.9);
    state.set_threshold(DismissDirection::StartToEnd, 0.7);
    assert_eq!(state.threshold_for(DismissDirection::StartToEnd), 0.7);
}

#[test]
fn dismissible_exact_threshold_without_fling_does_not_dismiss() {
    // Flutter compares strictly (`_moveController.value > _dismissThreshold`,
    // `widgets/dismissible.dart:445,530`): a drag ending at exactly
    // 40 % of the 300 px extent (offset 120, uncontested so no slop
    // debit) with zero release velocity settles back.
    let mut app = gesture_test_app();
    let dismissed = counter();
    let row = spawn_dismissible(&mut app, &dismissed);
    app.update();

    begin_drag(&mut app, row);
    drag_by(&mut app, row, Vec2::new(120.0, 0.0));
    let state = app.world().entity(row).get::<DismissibleState>().unwrap();
    assert!(
        (state.progress() - 0.4).abs() < 1e-6,
        "progress = {}",
        state.progress()
    );
    assert!(!state.reached, "exactly at the threshold is not reached");
    end_drag(&mut app, row, Vec2::new(120.0, 0.0));
    for _ in 0..12 {
        app.update();
    }
    assert_eq!(count(&dismissed), 0);
    let state = app.world().entity(row).get::<DismissibleState>().unwrap();
    assert_eq!(state.phase, DismissiblePhase::Idle);
    assert_eq!(state.offset, Vec2::ZERO);
}

#[test]
fn dismissible_forward_fling_dismisses_below_threshold() {
    // A ~1000 px/s forward fling at ~30 % drag dismisses even though the
    // 0.4 threshold was never crossed (Flutter `_handleDragEnd` forward
    // fling, `widgets/dismissible.dart:513-521`; its tests fling at
    // 1000 px/s, `test/widgets/dismissible_test.dart:155`). Samples are
    // fed 16 px per 16 ms frame so the LSQ tracker estimates ~1000 px/s.
    let mut app = gesture_test_app();
    let dismissed = counter();
    let row = spawn_dismissible(&mut app, &dismissed);
    set_computed_size(&mut app, row, Vec2::new(300.0, 80.0));
    app.world_mut()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            16,
        )));
    app.update();

    app.world_mut().trigger(PointerDragStart {
        entity: row,
        pointer: pointer_at(0.0, 0.0),
        button: PointerButton::Primary,
        hit: hit(),
    });
    for x in [16.0_f32, 32.0, 48.0, 64.0, 80.0, 96.0] {
        app.update();
        app.world_mut().trigger(PointerDrag {
            entity: row,
            pointer: pointer_at(x, 0.0),
            button: PointerButton::Primary,
            distance: Vec2::new(x, 0.0),
            delta: Vec2::new(16.0, 0.0),
        });
    }
    let state = app.world().entity(row).get::<DismissibleState>().unwrap();
    assert!(
        state.progress() < 0.4,
        "drag alone stays below threshold, progress = {}",
        state.progress()
    );
    app.world_mut().trigger(PointerDragEnd {
        entity: row,
        pointer: pointer_at(96.0, 0.0),
        button: PointerButton::Primary,
        distance: Vec2::new(96.0, 0.0),
    });
    let state = app.world().entity(row).get::<DismissibleState>().unwrap();
    assert!(
        state.release_velocity.x > 700.0 && state.release_velocity.x < 1300.0,
        "LSQ release velocity ≈ 1000 px/s, got {}",
        state.release_velocity.x
    );
    assert_eq!(state.phase, DismissiblePhase::Settling);
    assert_eq!(
        state.dismissed_direction,
        Some(DismissDirection::StartToEnd)
    );

    // 16 ms frames: ~13 settle frames at fling speed + ~19 resize frames.
    for _ in 0..60 {
        app.update();
    }
    assert_eq!(count(&dismissed), 1, "fling dismissed below the threshold");
    assert_eq!(
        app.world()
            .entity(row)
            .get::<DismissibleState>()
            .unwrap()
            .phase,
        DismissiblePhase::Dismissed
    );
}

#[test]
fn dismissible_confirm_fires_after_move_completes_not_at_drag_end() {
    // Flutter consults `confirmDismiss` in `_handleMoveCompleted`, after
    // the move controller completes (`widgets/dismissible.dart:548-574`)
    // — never in `_handleDragEnd`. Accepting lets the resize run.
    let mut app = gesture_test_app();
    let confirmed = counter();
    let dismissed = counter();
    let row = {
        let mut commands = app.world_mut().commands();
        let confirm_counter = Arc::clone(&confirmed);
        let dismiss_counter = Arc::clone(&dismissed);
        let entity = Dismissible::new()
            .confirm_dismiss(move |_, _| {
                bump(&confirm_counter);
                true
            })
            .on_dismissed(move |_, _| bump(&dismiss_counter))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        set_computed_size(&mut app, entity, Vec2::new(300.0, 80.0));
        entity
    };
    app.update();
    begin_drag(&mut app, row);
    drag_by(&mut app, row, Vec2::new(250.0, 0.0));
    end_drag(&mut app, row, Vec2::new(250.0, 0.0));
    assert_eq!(count(&confirmed), 0, "not consulted at drag end");
    for _ in 0..12 {
        app.update();
    }
    assert_eq!(count(&confirmed), 1, "consulted once, at move completion");
    assert_eq!(count(&dismissed), 1);
}

#[test]
fn dismissible_vertical_dismiss_resizes_width_not_height() {
    // Flutter collapses the axis perpendicular to the dismiss direction
    // (`SizeTransition` axis, `widgets/dismissible.dart:637-639`): a
    // vertical dismiss collapses the *width*, leaving the height alone.
    let mut app = gesture_test_app();
    let dismissed = counter();
    let row = {
        let mut commands = app.world_mut().commands();
        let counter = Arc::clone(&dismissed);
        let entity = Dismissible::new()
            .direction(DismissDirection::Vertical)
            .on_dismissed(move |_, _| bump(&counter))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        set_computed_size(&mut app, entity, Vec2::new(120.0, 300.0));
        entity
    };
    app.update();
    begin_drag(&mut app, row);
    drag_by(&mut app, row, Vec2::new(0.0, 200.0));
    end_drag(&mut app, row, Vec2::new(0.0, 200.0));

    let mut saw_resizing = false;
    for _ in 0..12 {
        app.update();
        let state = app.world().entity(row).get::<DismissibleState>().unwrap();
        if state.phase == DismissiblePhase::Resizing {
            saw_resizing = true;
            let node = app.world().entity(row).get::<Node>().unwrap();
            assert_ne!(
                node.height,
                Val::Px(0.0),
                "height is not the resize axis here"
            );
            if state.resize_elapsed_secs > 0.0 {
                assert_eq!(
                    node.width,
                    Val::Px(state.resize_start_width * state.resize_progress),
                    "width collapses during a vertical dismiss resize"
                );
            }
        }
    }
    assert!(saw_resizing, "the resize phase was observed");
    let node = app.world().entity(row).get::<Node>().unwrap();
    assert_eq!(node.width, Val::Px(0.0), "width fully collapsed");
    assert_ne!(node.height, Val::Px(0.0), "height untouched");
    assert_eq!(count(&dismissed), 1);
}

#[test]
fn dismissible_background_slots_follow_drag_direction() {
    // Flutter stacks `background` behind the child and swaps in
    // `secondaryBackground` for `endToStart`/`up` travel
    // (`widgets/dismissible.dart:614-619,653-669`); only the displaced
    // slot is exposed (`_moveAnimation.isDismissed` gate, `:656`).
    let mut app = gesture_test_app();
    let dismissed = counter();
    let row = {
        let mut commands = app.world_mut().commands();
        let counter = Arc::clone(&dismissed);
        let entity = Dismissible::new()
            .on_dismissed(move |_, _| bump(&counter))
            .background(UiText::new("behind"))
            .secondary_background(UiText::new("behind-secondary"))
            .child(UiText::new("row"))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        set_computed_size(&mut app, entity, Vec2::new(300.0, 80.0));
        entity
    };
    app.update();

    let state = app.world().entity(row).get::<DismissibleState>().unwrap();
    let background = state.background.expect("background slot spawned");
    let secondary = state.secondary_background.expect("secondary slot spawned");
    let content = state.content.expect("content wrapper spawned");
    assert!(
        app.world()
            .get::<DismissibleBackground>(background)
            .is_some()
    );
    assert!(
        app.world()
            .get::<DismissibleSecondaryBackground>(secondary)
            .is_some()
    );
    let slot_node = app.world().entity(background).get::<Node>().unwrap();
    assert_eq!(slot_node.position_type, PositionType::Absolute);
    assert_eq!(slot_node.width, Val::Percent(100.0));
    assert_eq!(slot_node.height, Val::Percent(100.0));
    // At rest neither slot is exposed.
    assert_eq!(
        *app.world().entity(background).get::<Visibility>().unwrap(),
        Visibility::Hidden
    );
    assert_eq!(
        *app.world().entity(secondary).get::<Visibility>().unwrap(),
        Visibility::Hidden
    );

    // Drag right (startToEnd): background exposed, content wrapper slid.
    begin_drag(&mut app, row);
    drag_by(&mut app, row, Vec2::new(100.0, 0.0));
    app.update();
    assert_eq!(
        *app.world().entity(background).get::<Visibility>().unwrap(),
        Visibility::Inherited,
        "background exposed on startToEnd travel"
    );
    assert_eq!(
        *app.world().entity(secondary).get::<Visibility>().unwrap(),
        Visibility::Hidden
    );
    assert_eq!(
        app.world().entity(content).get::<Node>().unwrap().left,
        Val::Px(100.0),
        "wrapper carries the slide offset, not the root"
    );
    end_drag(&mut app, row, Vec2::new(100.0, 0.0));
    for _ in 0..12 {
        app.update();
    }
    assert_eq!(
        *app.world().entity(background).get::<Visibility>().unwrap(),
        Visibility::Hidden,
        "slots hide again once settled back"
    );

    // Drag left (endToStart): secondary exposed instead.
    begin_drag(&mut app, row);
    drag_by(&mut app, row, Vec2::new(-100.0, 0.0));
    app.update();
    assert_eq!(
        *app.world().entity(secondary).get::<Visibility>().unwrap(),
        Visibility::Inherited,
        "secondary exposed on endToStart travel"
    );
    assert_eq!(
        *app.world().entity(background).get::<Visibility>().unwrap(),
        Visibility::Hidden
    );
}

#[test]
fn dismissible_slot_sync_leaves_unmarked_children_alone() {
    // #249: the slot sync must visit slot-marked entities only. A direct
    // child of a dismissible row without any slot marker is not a
    // background slot: the sync must not absolutize, resize, or hide it,
    // while the real slots still follow drag state.
    let mut app = gesture_test_app();
    let row = {
        let mut commands = app.world_mut().commands();
        let entity = Dismissible::new()
            .background(UiText::new("behind"))
            .secondary_background(UiText::new("behind-secondary"))
            .child(UiText::new("row"))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        set_computed_size(&mut app, entity, Vec2::new(300.0, 80.0));
        entity
    };
    let plain_node = Node {
        width: Val::Px(42.0),
        height: Val::Px(17.0),
        ..Default::default()
    };
    let plains: Vec<Entity> = {
        let mut commands = app.world_mut().commands();
        (0..16)
            .map(|index| {
                let visible = (index % 2 == 0).then_some(Visibility::Inherited);
                let mut entity = commands.spawn((plain_node.clone(), ChildOf(row)));
                if let Some(visibility) = visible {
                    entity.insert(visibility);
                }
                entity.id()
            })
            .collect()
    };
    app.world_mut().flush();

    let mutated = |app: &App| {
        plains
            .iter()
            .filter(|plain| {
                let entity = app.world().entity(**plain);
                let node = entity.get::<Node>().expect("plain node kept");
                node.width != Val::Px(42.0)
                    || node.height != Val::Px(17.0)
                    || node.position_type != PositionType::Relative
                    || entity
                        .get::<Visibility>()
                        .is_some_and(|v| *v != Visibility::Inherited)
            })
            .count()
    };
    app.update();
    assert_eq!(
        mutated(&app),
        0,
        "unmarked children of a dismissible row must not be rewritten as slots"
    );

    // Marked slots still react to the row being dragged.
    let state = app.world().entity(row).get::<DismissibleState>().unwrap();
    let background = state.background.expect("background slot spawned");
    begin_drag(&mut app, row);
    drag_by(&mut app, row, Vec2::new(100.0, 0.0));
    app.update();
    assert_eq!(
        *app.world().entity(background).get::<Visibility>().unwrap(),
        Visibility::Inherited,
        "background exposed on startToEnd travel"
    );
    assert_eq!(
        mutated(&app),
        0,
        "unmarked children stay untouched while the row moves"
    );
}

#[test]
fn dismissible_rtl_ambient_direction_mirrors_start_to_end() {
    // No per-row `rtl(..)`: an RTL `Node.direction` on the ancestor is
    // Flutter's ambient `Directionality` — `startToEnd` then travels
    // towards negative x (`_extentToDirection`,
    // `widgets/dismissible.dart:343-355`).
    let mut app = gesture_test_app();
    let dismissed = counter();
    let (parent, row) = {
        let mut commands = app.world_mut().commands();
        let parent = commands
            .spawn(Node {
                direction: InlineDirection::Rtl,
                ..Default::default()
            })
            .id();
        let counter = Arc::clone(&dismissed);
        let row = Dismissible::new()
            .direction(DismissDirection::StartToEnd)
            .on_dismissed(move |_, _| bump(&counter))
            .child(UiText::new("rtl row"))
            .spawn_into(&mut commands, Some(parent));
        app.world_mut().flush();
        set_computed_size(&mut app, row, Vec2::new(300.0, 80.0));
        (parent, row)
    };
    let _ = parent;
    app.update();

    begin_drag(&mut app, row);
    drag_by(&mut app, row, Vec2::new(-200.0, 0.0));
    let state = app.world().entity(row).get::<DismissibleState>().unwrap();
    assert!(
        state.resolved_rtl,
        "ambient RTL resolved without a per-row flag"
    );
    assert_eq!(
        state.offset,
        Vec2::new(-200.0, 0.0),
        "startToEnd drags towards negative x in RTL (full travel, uncontested)"
    );
    assert_eq!(state.active_direction(), DismissDirection::StartToEnd);
    end_drag(&mut app, row, Vec2::new(-200.0, 0.0));
    for _ in 0..12 {
        app.update();
    }
    assert_eq!(count(&dismissed), 1);
    let state = app.world().entity(row).get::<DismissibleState>().unwrap();
    assert_eq!(
        state.dismissed_direction,
        Some(DismissDirection::StartToEnd)
    );
    assert_eq!(
        state.offset,
        Vec2::new(-300.0, 0.0),
        "dismissal offset follows the RTL sign"
    );
}

#[test]
fn dismissible_drag_start_behavior_down_replays_pending_travel() {
    // Touch hit slop is 18 px: `Start` (default) debits it (offset 12
    // after 30 px of travel, pinned by the excess-only test above),
    // while `dragStartBehavior: down` replays the full travel from the
    // down position (Flutter `gestures/recognizer.dart:48`,
    // `widgets/dismissible.dart:686`).
    let mut app = gesture_test_app();
    let dismissed = counter();
    let row = {
        let mut commands = app.world_mut().commands();
        let counter = Arc::clone(&dismissed);
        let entity = Dismissible::new()
            .drag_start_behavior(DragStartBehavior::Down)
            .on_dismissed(move |_, _| bump(&counter))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        set_computed_size(&mut app, entity, Vec2::new(300.0, 80.0));
        entity
    };
    app.update();

    begin_touch_drag(&mut app, row);
    drag_by_touch(&mut app, row, Vec2::new(30.0, 0.0));
    let state = app.world().entity(row).get::<DismissibleState>().unwrap();
    assert_eq!(state.phase, DismissiblePhase::Dragging);
    assert_eq!(state.offset, Vec2::new(30.0, 0.0), "full travel replayed");
}

#[test]
fn dismissible_requested_fires_with_dismissed_for_host_removal() {
    // `DismissRequested` is the host-removal signal emitted at the same
    // completion point as `DismissibleDismissed` (WP-14 step 6): the
    // runtime no longer self-hides, so the host despawns on it.
    let mut app = gesture_test_app();
    let requested = counter();
    let row = spawn_dismissible(&mut app, &counter());
    {
        let counter = Arc::clone(&requested);
        app.world_mut()
            .entity_mut(row)
            .observe(move |_: On<DismissRequested>| bump(&counter));
    }
    app.update();
    begin_drag(&mut app, row);
    drag_by(&mut app, row, Vec2::new(200.0, 0.0));
    end_drag(&mut app, row, Vec2::new(200.0, 0.0));
    for _ in 0..12 {
        app.update();
    }
    assert_eq!(count(&requested), 1);
    // The host obligation in action: removing the row is the host's job.
    app.world_mut().despawn(row);
    assert!(app.world().get_entity(row).is_err());
}

#[test]
fn dismissible_drag_with_ui_scale() {
    let mut app = gesture_test_app();
    app.world_mut().insert_resource(UiScale(2.0));
    let dismissed = counter();
    let row = spawn_dismissible(&mut app, &dismissed);
    // Stamp the 300x80 dp row as a UiScale(2.0) layout pass leaves it:
    // physical size times two, `inverse_scale_factor` halved.
    app.world_mut().entity_mut(row).insert(ComputedNode {
        size: Vec2::new(600.0, 160.0),
        inverse_scale_factor: 0.5,
        ..ComputedNode::default()
    });
    app.update();

    begin_drag(&mut app, row);
    // 202 window px is 101 dp; uncontested, the row offsets by the
    // full 101 dp.
    drag_by(&mut app, row, Vec2::new(202.0, 0.0));
    let state = app.world().entity(row).get::<DismissibleState>().unwrap();
    assert_eq!(state.offset, Vec2::new(101.0, 0.0));
}
