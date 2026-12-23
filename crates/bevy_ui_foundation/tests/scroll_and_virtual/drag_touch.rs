//! Drag touch tests, split from `scroll_and_virtual`.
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
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::input::ButtonInput;
use bevy::input::mouse::MouseButton;
use bevy::input::touch::{TouchInput, TouchPhase, Touches};
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::picking::events::Pointer;
use bevy::picking::events::{
    PointerClick, PointerDrag, PointerDragEnd, PointerDragStart, PointerPress, PointerRelease,
};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::ui_widgets::Activate;
use bevy_ui_foundation::ScrollViewState;
use bevy_ui_foundation::input::{GestureActivated, GestureState};
use bevy_ui_foundation::prelude::*;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::common::{scroll_test_app, tick};
use super::{
    command_drag_end, command_drag_start, command_trigger_drag, drag_hit, drag_pointer,
    spawn_vertical_view, tracker, trigger_drag, trigger_drag_end, trigger_drag_start,
    trigger_press_with,
};

fn pointer_with_id(id: PointerId) -> Pointer {
    Pointer::new(
        id,
        Location {
            target: NormalizedRenderTarget::None {
                width: 800,
                height: 600,
            },
            position: Vec2::new(100.0, 100.0),
        },
    )
}

fn trigger_drag_start_with(app: &mut App, entity: Entity, pointer: Pointer) {
    app.world_mut().trigger(PointerDragStart {
        entity,
        pointer,
        button: PointerButton::Primary,
        hit: drag_hit(),
    });
}

fn trigger_drag_with(app: &mut App, entity: Entity, pointer: Pointer, distance: Vec2, delta: Vec2) {
    app.world_mut().trigger(PointerDrag {
        entity,
        pointer,
        button: PointerButton::Primary,
        distance,
        delta,
    });
}

fn trigger_drag_end_with(app: &mut App, entity: Entity, pointer: Pointer, distance: Vec2) {
    app.world_mut().trigger(PointerDragEnd {
        entity,
        pointer,
        button: PointerButton::Primary,
        distance,
    });
}

fn command_trigger_press(app: &mut App, entity: Entity, pointer: Pointer) {
    app.world_mut().commands().trigger(PointerPress {
        entity,
        pointer,
        button: PointerButton::Primary,
        hit: drag_hit(),
        count: 1,
    });
    app.world_mut().flush();
}

fn send_touch_phase(app: &mut App, id: u64, phase: TouchPhase) {
    app.world_mut().write_message(TouchInput {
        phase,
        position: Vec2::new(100.0, 100.0),
        window: Entity::PLACEHOLDER,
        force: None,
        id,
    });
}

/// App whose `Touches` resource is driven by `TouchInput` messages (the
/// production `touch_screen_input_system`), for watchdog tests.
fn touch_app() -> App {
    let mut app = scroll_test_app();
    app.add_message::<TouchInput>();
    app.init_resource::<Touches>();
    app.add_systems(
        bevy::app::PreUpdate,
        bevy::input::touch::touch_screen_input_system,
    );
    app
}

#[test]
fn scroll_view_root_is_explicitly_hoverable_and_blocking() {
    // Presses on viewport gaps/padding hit no content child, and apps with
    // marker-gated picking only hover marked nodes: the root carries an
    // explicit blocking+hoverable Pickable so gap presses target it.
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    assert_eq!(
        app.world().entity(root).get::<Pickable>().copied(),
        Some(Pickable {
            should_block_lower: true,
            is_hoverable: true,
        })
    );
}

#[test]
fn perpendicular_drag_does_not_break_vertical_slop() {
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    trigger_drag_start(&mut app, root);
    for step in 1..=9 {
        tick(&mut app, 0.01);
        trigger_drag(
            &mut app,
            root,
            Vec2::new(10.0 * step as f32, 0.0),
            Vec2::new(10.0, 0.0),
        );
        app.update();
    }
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(
        state.offset,
        Vec2::ZERO,
        "90 px horizontal travel does not scroll a vertical view"
    );
    let held = tracker(&app, root);
    assert!(held.is_active(), "the drag is tracking");
    assert!(
        !held.is_scrolling(),
        "perpendicular travel never broke the slop"
    );

    // Vertical travel now applies only its excess past the slop (the
    // 1 px mouse hit slop, WP-7: 90 px travel applies 89 px).
    tick(&mut app, 0.01);
    trigger_drag(
        &mut app,
        root,
        Vec2::new(90.0, -90.0),
        Vec2::new(0.0, -90.0),
    );
    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.offset.y - 89.0).abs() < 1e-3,
        "got {}",
        state.offset.y
    );
    assert!(tracker(&app, root).is_scrolling());
    trigger_drag_end(&mut app, root, Vec2::new(90.0, -90.0));
    assert!(!tracker(&app, root).is_active());
}

#[test]
fn both_axis_drag_preserves_diagonal_travel_past_slop() {
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::new(ScrollAxis::Both)
            .extents(Vec2::new(400.0, 400.0), Vec2::new(2_000.0, 2_000.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    trigger_drag_start(&mut app, root);
    // Mouse pan slop is 2 px (Flutter `kPrecisePointerPanSlop`,
    // `gestures/constants.dart:106`): both axes break it here, applying
    // their excess past 2 px (28 px / 8 px). Touch pointers keep the
    // sub-threshold diagonal component instead; see the WP-7 tests.
    trigger_drag(
        &mut app,
        root,
        Vec2::new(-30.0, -10.0),
        Vec2::new(-30.0, -10.0),
    );
    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(
        state.offset,
        Vec2::new(28.0, 8.0),
        "diagonal travel preserved past the slop break"
    );
    trigger_drag_end(&mut app, root, Vec2::new(-30.0, -10.0));
}

#[test]
fn second_pointer_does_not_hijack_or_finalize_active_drag() {
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    let mouse = drag_pointer();
    let touch = pointer_with_id(PointerId::Touch(7));

    trigger_drag_start_with(&mut app, root, mouse.clone());
    trigger_drag_with(
        &mut app,
        root,
        mouse.clone(),
        Vec2::new(0.0, -30.0),
        Vec2::new(0.0, -30.0),
    );
    app.update();
    let offset_y = |app: &App| {
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .offset
            .y
    };
    // Mouse hit slop is 1 px, so 30 px of travel applies 29 px.
    assert_eq!(offset_y(&app), 29.0);

    // A second finger starts, drags, and ends: none of it may touch the
    // mouse-driven drag.
    trigger_drag_start_with(&mut app, root, touch.clone());
    trigger_drag_with(
        &mut app,
        root,
        touch.clone(),
        Vec2::new(0.0, -80.0),
        Vec2::new(0.0, -50.0),
    );
    trigger_drag_end_with(&mut app, root, touch.clone(), Vec2::new(0.0, -80.0));
    app.update();
    assert_eq!(offset_y(&app), 29.0, "second pointer did not move the view");
    let held = tracker(&app, root);
    assert!(held.is_active(), "second pointer did not finalize the drag");
    assert_eq!(held.pointer_id(), PointerId::Mouse);
    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .scroll_velocity,
        Vec2::ZERO
    );

    // The original pointer keeps driving and ends the drag normally.
    trigger_drag_with(
        &mut app,
        root,
        mouse.clone(),
        Vec2::new(0.0, -40.0),
        Vec2::new(0.0, -10.0),
    );
    app.update();
    assert_eq!(offset_y(&app), 39.0);
    trigger_drag_end_with(&mut app, root, mouse, Vec2::new(0.0, -40.0));
    assert!(!tracker(&app, root).is_active());
}

#[test]
fn second_pointer_does_not_hijack_or_clear_press_hold() {
    // The press-hold phase (pointer down, no drag yet) is owned by the
    // pressing pointer exactly like an active drag: a second finger's
    // drag-start must not take the hold over, and its drag-end must not
    // clear the first finger's hold.
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    let first = pointer_with_id(PointerId::Touch(7));
    let second = pointer_with_id(PointerId::Touch(8));

    trigger_press_with(&mut app, root, first.clone());
    assert!(tracker(&app, root).is_holding(), "first finger holds");

    trigger_drag_start_with(&mut app, root, second.clone());
    let held = tracker(&app, root);
    assert!(
        held.is_holding() && !held.is_scrolling(),
        "second finger did not hijack the hold into a drag"
    );
    trigger_drag_end_with(&mut app, root, second, Vec2::ZERO);
    assert!(
        tracker(&app, root).is_holding(),
        "second finger's drag-end did not clear the first finger's hold"
    );

    // The owning pointer still turns its hold into a drag normally.
    trigger_drag_start_with(&mut app, root, first.clone());
    let held = tracker(&app, root);
    assert!(held.is_active() && !held.is_holding());
    assert_eq!(held.pointer_id(), PointerId::Touch(7));
    trigger_drag_end_with(&mut app, root, first, Vec2::ZERO);
    assert!(!tracker(&app, root).is_active());
}

#[test]
fn touch_drag_finalizes_via_touches_watchdog_without_drag_end() {
    // A touch drag that starts on a button-like child: no
    // `PointerDragEnd` event reaches the scroll root on this path, so
    // the `Touches` watchdog in the sync pass must finalize the drag
    // (and seed the fling) instead.
    let mut app = touch_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    let touch = pointer_with_id(PointerId::Touch(7));

    send_touch_phase(&mut app, 7, TouchPhase::Started);
    app.update();
    trigger_press_with(&mut app, root, touch.clone());
    trigger_drag_start_with(&mut app, root, touch.clone());
    for step in 1..=9 {
        tick(&mut app, 0.01);
        trigger_drag_with(
            &mut app,
            root,
            touch.clone(),
            Vec2::new(0.0, -10.0 * step as f32),
            Vec2::new(0.0, -10.0),
        );
        app.update();
    }
    let offset_y = |app: &App| {
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .offset
            .y
    };
    assert!(
        (offset_y(&app) - 72.0).abs() < 1e-3,
        "got {}",
        offset_y(&app)
    );
    assert!(tracker(&app, root).is_active());

    // Finger lifts: no PointerDragEnd is ever delivered.
    send_touch_phase(&mut app, 7, TouchPhase::Ended);
    app.update();
    assert!(
        !tracker(&app, root).is_active(),
        "watchdog finalized the swallowed drag-end"
    );
    let velocity = app
        .world()
        .entity(root)
        .get::<ScrollViewState>()
        .unwrap()
        .scroll_velocity
        .y;
    assert!(
        (velocity - 1000.0).abs() < 25.0,
        "watchdog release seeds the ~1000 px/s fling, got {velocity}"
    );
    for _ in 0..10 {
        tick(&mut app, 0.1);
    }
    assert!(
        (offset_y(&app) - (72.0 + 194.314)).abs() < 1.5,
        "watchdog fling settles at 72 + 194.314, got {}",
        offset_y(&app)
    );
}

#[test]
fn touch_cancel_via_touches_watchdog_clears_without_fling() {
    let mut app = touch_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    let touch = pointer_with_id(PointerId::Touch(3));

    send_touch_phase(&mut app, 3, TouchPhase::Started);
    app.update();
    trigger_press_with(&mut app, root, touch.clone());
    trigger_drag_start_with(&mut app, root, touch.clone());
    for step in 1..=4 {
        tick(&mut app, 0.01);
        trigger_drag_with(
            &mut app,
            root,
            touch.clone(),
            Vec2::new(0.0, -10.0 * step as f32),
            Vec2::new(0.0, -10.0),
        );
        app.update();
    }
    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .offset
            .y,
        22.0
    );

    send_touch_phase(&mut app, 3, TouchPhase::Canceled);
    app.update();
    assert!(
        !tracker(&app, root).is_active(),
        "watchdog cleared the cancelled touch drag"
    );
    for _ in 0..3 {
        tick(&mut app, 0.1);
    }
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(state.offset.y, 22.0, "cancel seeds no fling");
    assert_eq!(state.scroll_velocity, Vec2::ZERO);
}

#[test]
fn dragging_inkwell_child_past_slop_suppresses_tap_and_clears_pressed() {
    // B1+B10 inside a scroll view: the drag arena win must cancel the
    // child's tap (no on_tap, no GestureActivated, no double-tap) and its
    // pressed visuals must go out while the view scrolls.
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    let taps = Arc::new(Mutex::new(0_u32));
    let activated = Arc::new(Mutex::new(0_u32));
    let inkwell = {
        let mut commands = app.world_mut().commands();
        let counter = Arc::clone(&taps);
        let entity = InkWell::new()
            .on_tap(move |_| *counter.lock().unwrap() += 1)
            .spawn_into(&mut commands, Some(root));
        app.world_mut().flush();
        entity
    };
    {
        let counter = Arc::clone(&activated);
        app.world_mut()
            .entity_mut(inkwell)
            .observe(move |_: On<GestureActivated>| *counter.lock().unwrap() += 1);
        app.world_mut().flush();
    }

    // Witness the physical mouse button alongside the synthetic pointer
    // events: `ButtonPlugin` (registered by `UiFoundationPlugin` itself)
    // stops `PointerDragEnd` propagation at the `Button` child, so in a
    // real app the scroll watchdog finalizes the drag on the witnessed
    // press→release transition instead of the event path.
    app.init_resource::<ButtonInput<MouseButton>>();
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Left);

    command_trigger_press(&mut app, inkwell, drag_pointer());
    assert!(
        app.world()
            .entity(inkwell)
            .get::<GestureState>()
            .unwrap()
            .pressed
    );
    assert!(
        app.world()
            .entity(inkwell)
            .get::<InkWellInteraction>()
            .unwrap()
            .pressed,
        "ink highlight lit on press"
    );

    command_drag_start(&mut app, inkwell);
    command_trigger_drag(
        &mut app,
        inkwell,
        Vec2::new(0.0, -40.0),
        Vec2::new(0.0, -40.0),
    );
    app.update();

    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.offset.y - 39.0).abs() < 1e-3,
        "scroll drag applied 39 px (40 px travel past the 1 px mouse slop), got {}",
        state.offset.y
    );
    let gesture = app.world().entity(inkwell).get::<GestureState>().unwrap();
    assert!(gesture.tap_cancelled, "child tap cancelled past the slop");
    assert!(!gesture.pressed, "gesture pressed state cleared on cancel");
    assert!(
        !app.world()
            .entity(inkwell)
            .get::<InkWellInteraction>()
            .unwrap()
            .pressed,
        "ink pressed highlight cleared while scrolling"
    );

    // The release click / activation that Bevy still derives for the
    // cancelled press must not reach the child.
    app.world_mut().trigger(PointerRelease {
        entity: inkwell,
        pointer: drag_pointer(),
        button: PointerButton::Primary,
        hit: drag_hit(),
    });
    app.world_mut().trigger(PointerClick {
        entity: inkwell,
        pointer: drag_pointer(),
        button: PointerButton::Primary,
        hit: drag_hit(),
        duration: Duration::from_millis(50),
        count: 2,
    });
    app.world_mut().trigger(Activate { entity: inkwell });
    app.update();

    assert_eq!(*taps.lock().unwrap(), 0, "on_tap suppressed");
    assert_eq!(*activated.lock().unwrap(), 0, "GestureActivated suppressed");
    let gesture = app.world().entity(inkwell).get::<GestureState>().unwrap();
    assert_eq!(gesture.taps, 0);
    assert_eq!(gesture.double_taps, 0);

    command_drag_end(&mut app, inkwell, Vec2::new(0.0, -40.0));
    // The witnessed release lets the drag watchdog finalize the drag
    // whose `PointerDragEnd` `ButtonPlugin` swallowed at the child.
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .release(MouseButton::Left);
    app.update();
    assert!(!tracker(&app, root).is_active());
}

#[test]
fn perpendicular_dismissible_does_not_block_vertical_scroll() {
    // B9: a default (horizontal) Dismissible inside a vertical ScrollView
    // owns horizontal drags only; vertical drags scroll the view, matching
    // Flutter's axis-competing recognizers.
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
        .insert(bevy_ui_foundation::DismissibleState::default());
    assert!(
        app.world()
            .entity(child)
            .get::<bevy_ui_foundation::DismissibleState>()
            .unwrap()
            .direction
            .is_horizontal()
    );

    command_drag_start(&mut app, child);
    command_trigger_drag(
        &mut app,
        child,
        Vec2::new(0.0, -90.0),
        Vec2::new(0.0, -90.0),
    );
    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.offset.y - 89.0).abs() < 1e-3,
        "perpendicular dismissible let the vertical drag scroll, got {}",
        state.offset.y
    );
    command_drag_end(&mut app, child, Vec2::new(0.0, -90.0));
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
fn configured_gesture_slop_drives_scroll_slop() {
    // The scroll drag slop for *touch* pointers follows
    // `GestureConfig::touch_slop_dp` instead of being hard-wired to
    // 18 px. (Mouse pointers ignore the configured touch slop: Flutter's
    // `computeHitSlop` returns the 1 px precise constant for mice before
    // consulting settings, `gestures/events.dart:2550-2562`.)
    let mut app = scroll_test_app();
    let mut gesture_config = GestureConfig::default();
    gesture_config.set_touch_slop_dp(5.0);
    app.insert_resource(gesture_config);
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    let touch = pointer_with_id(PointerId::Touch(3));
    trigger_drag_start_with(&mut app, root, touch.clone());
    trigger_drag_with(
        &mut app,
        root,
        touch.clone(),
        Vec2::new(0.0, -20.0),
        Vec2::new(0.0, -20.0),
    );
    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.offset.y - 15.0).abs() < 1e-3,
        "20 px travel with a 5 px configured slop applies 15 px, got {}",
        state.offset.y
    );
    trigger_drag_end_with(&mut app, root, touch, Vec2::new(0.0, -20.0));
}

// --- WP-25-9/GEST-12: scroll recognizer as an arena member ---------

fn touch_pointer_at(id: u64, position: Vec2) -> Pointer {
    Pointer::new(
        PointerId::Touch(id),
        Location {
            target: NormalizedRenderTarget::None {
                width: 800,
                height: 600,
            },
            position,
        },
    )
}

/// Backend-style delivery (commands + flush) so propagation from the
/// press target up to the scroll root runs like `bevy_picking`.
fn command_drag_start_with(app: &mut App, entity: Entity, pointer: Pointer) {
    app.world_mut().commands().trigger(PointerDragStart {
        entity,
        pointer,
        button: PointerButton::Primary,
        hit: drag_hit(),
    });
    app.world_mut().flush();
}

fn command_trigger_drag_with(
    app: &mut App,
    entity: Entity,
    pointer: Pointer,
    distance: Vec2,
    delta: Vec2,
) {
    app.world_mut().commands().trigger(PointerDrag {
        entity,
        pointer,
        button: PointerButton::Primary,
        distance,
        delta,
    });
    app.world_mut().flush();
}

fn command_drag_end_with(app: &mut App, entity: Entity, pointer: Pointer, distance: Vec2) {
    app.world_mut().commands().trigger(PointerDragEnd {
        entity,
        pointer,
        button: PointerButton::Primary,
        distance,
    });
    app.world_mut().flush();
}

#[test]
fn scroll_wins_arena_against_child_pan_when_scroll_slop_breaks_first() {
    // GEST-12, scroll-first direction: the vertical scroll view's
    // touch hit slop (18 px) breaks before the child pan recognizer's
    // pan slop (36 px, Flutter `kPanSlop`/`computePanSlop`), so the
    // scroll accepts the arena and the child's later accept is
    // refused (cancel, no pan start) — deterministically, regardless
    // of observer order on the shared samples.
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    let pan_starts = Arc::new(Mutex::new(0_u32));
    let pan_cancels = Arc::new(Mutex::new(0_u32));
    let child = {
        let mut commands = app.world_mut().commands();
        let (starts, cancels) = (Arc::clone(&pan_starts), Arc::clone(&pan_cancels));
        let entity = GestureDetector::new()
            .on_pan_start(move |_, _| *starts.lock().unwrap() += 1)
            .on_pan_cancel(move |_| *cancels.lock().unwrap() += 1)
            .spawn_into(&mut commands, Some(root));
        app.world_mut().flush();
        entity
    };
    let pointer_id = PointerId::Touch(7);
    let at = |travel: f32| touch_pointer_at(7, Vec2::new(100.0, 100.0 - travel));

    command_trigger_press(&mut app, child, at(0.0));
    {
        let arena = app.world().resource::<GestureArenaState>();
        assert!(
            arena.is_member(pointer_id, child, GestureArenaKind::Pan),
            "child pan recognizer joined at press"
        );
        assert!(
            arena.is_member(pointer_id, root, GestureArenaKind::VerticalScrollDrag),
            "vertical scroll root joined as VerticalScrollDrag at press (WP-27-1 per-axis)"
        );
        assert!(
            !arena.is_member(pointer_id, root, GestureArenaKind::ScrollDrag),
            "single-axis root does not join the aggregated ScrollDrag member"
        );
    }
    command_drag_start_with(&mut app, child, at(0.0));
    for step in 1..=5 {
        tick(&mut app, 0.01);
        let travel = 10.0 * step as f32;
        command_trigger_drag_with(
            &mut app,
            child,
            at(travel),
            Vec2::new(0.0, -travel),
            Vec2::new(0.0, -10.0),
        );
        app.update();
    }

    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(
        state.offset.y, 32.0,
        "scroll applied 2 px past the 18 px slop break, then 10 px/sample"
    );
    assert_eq!(*pan_starts.lock().unwrap(), 0, "child pan never starts");
    assert_eq!(
        *pan_cancels.lock().unwrap(),
        1,
        "child pan cancels when its accept is refused at 40 px"
    );
    {
        let arena = app.world().resource::<GestureArenaState>();
        let accepted = arena.accepted_by(pointer_id).expect("arena accepted");
        assert_eq!(accepted.entity(), root);
        assert_eq!(accepted.kind(), GestureArenaKind::VerticalScrollDrag);
        assert!(
            arena.is_rejected(pointer_id, child, GestureArenaKind::Pan),
            "losing child is rejected in the arena"
        );
    }

    command_drag_end_with(&mut app, child, at(50.0), Vec2::new(0.0, -50.0));
    app.update();
    assert_eq!(
        *pan_starts.lock().unwrap(),
        0,
        "still no pan start at release"
    );
    let arena = app.world().resource::<GestureArenaState>();
    let winner = arena.winner(pointer_id).expect("arena resolved");
    assert_eq!(winner.entity(), root);
    assert_eq!(winner.kind(), GestureArenaKind::VerticalScrollDrag);
    let velocity = app
        .world()
        .entity(root)
        .get::<ScrollViewState>()
        .unwrap()
        .scroll_velocity
        .y;
    assert!(
        velocity > 0.0,
        "the winning scroll drag still flings, got {velocity}"
    );
}

#[test]
fn child_vertical_drag_wins_arena_against_both_axis_scroll() {
    // GEST-12, child-first direction: the child's vertical drag
    // recognizer (touch hit slop 18 px) accepts before the both-axis
    // scroll view's pan slop break (36 px); the scroll member is
    // rejected, applies no offset, and seeds no fling at release —
    // including the samples that arrive after the child accepted.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::new(ScrollAxis::Both)
            .extents(Vec2::new(400.0, 400.0), Vec2::new(2_000.0, 2_000.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let starts = Arc::new(Mutex::new(0_u32));
    let ends = Arc::new(Mutex::new(0_u32));
    let child = {
        let mut commands = app.world_mut().commands();
        let (start_counter, end_counter) = (Arc::clone(&starts), Arc::clone(&ends));
        let entity = GestureDetector::new()
            .on_vertical_drag_start(move |_, _| *start_counter.lock().unwrap() += 1)
            .on_vertical_drag_end(move |_, _| *end_counter.lock().unwrap() += 1)
            .spawn_into(&mut commands, Some(root));
        app.world_mut().flush();
        entity
    };
    let pointer_id = PointerId::Touch(9);
    let at = |travel: f32| touch_pointer_at(9, Vec2::new(100.0, 100.0 - travel));

    command_trigger_press(&mut app, child, at(0.0));
    command_drag_start_with(&mut app, child, at(0.0));
    for step in 1..=5 {
        tick(&mut app, 0.01);
        let travel = 10.0 * step as f32;
        command_trigger_drag_with(
            &mut app,
            child,
            at(travel),
            Vec2::new(0.0, -travel),
            Vec2::new(0.0, -10.0),
        );
        app.update();
    }

    assert_eq!(
        *starts.lock().unwrap(),
        1,
        "child vertical drag accepted at 20 px"
    );
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(state.offset, Vec2::ZERO, "losing scroll applies no offset");
    {
        let arena = app.world().resource::<GestureArenaState>();
        let accepted = arena.accepted_by(pointer_id).expect("arena accepted");
        assert_eq!(accepted.entity(), child);
        assert_eq!(accepted.kind(), GestureArenaKind::VerticalDrag);
        assert!(
            arena.is_rejected(pointer_id, root, GestureArenaKind::ScrollDrag),
            "scroll member rejected after the child accepted"
        );
    }

    command_drag_end_with(&mut app, child, at(50.0), Vec2::new(0.0, -50.0));
    app.update();
    assert_eq!(
        *ends.lock().unwrap(),
        1,
        "accepted child drag ends normally"
    );
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(state.offset, Vec2::ZERO, "scroll never moved");
    assert_eq!(
        state.scroll_velocity,
        Vec2::ZERO,
        "losing scroll seeds no fling"
    );
    let arena = app.world().resource::<GestureArenaState>();
    let winner = arena.winner(pointer_id).expect("arena resolved");
    assert_eq!(winner.entity(), child);
    assert_eq!(winner.kind(), GestureArenaKind::VerticalDrag);
    assert!(
        !arena.is_member(pointer_id, root, GestureArenaKind::ScrollDrag),
        "scroll member finished rejected at drag end"
    );
}

/// WP-27-1/GEST-12 per-axis membership: a horizontal scroll root
/// joins as `HorizontalScrollDrag` (never the aggregated `ScrollDrag`
/// or the vertical variant), so horizontal travel is decided by the
/// axis-keyed member: the scroll accepts at its hit-slop break and
/// the child's vertical recognizer never starts.
#[test]
fn horizontal_scroll_wins_axis_competition_against_vertical_child() {
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::new(ScrollAxis::Horizontal)
            .extents(Vec2::new(400.0, 200.0), Vec2::new(5_000.0, 200.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let starts = Arc::new(Mutex::new(0_u32));
    let child = {
        let mut commands = app.world_mut().commands();
        let counter = Arc::clone(&starts);
        GestureDetector::new()
            .on_vertical_drag_start(move |_, _| *counter.lock().unwrap() += 1)
            .spawn_into(&mut commands, Some(root))
    };
    app.world_mut().flush();
    let pointer_id = PointerId::Touch(11);
    let at = |travel: f32| touch_pointer_at(11, Vec2::new(100.0 - travel, 100.0));

    command_trigger_press(&mut app, child, at(0.0));
    {
        let arena = app.world().resource::<GestureArenaState>();
        assert!(
            arena.is_member(pointer_id, root, GestureArenaKind::HorizontalScrollDrag),
            "horizontal scroll root joined per-axis at press"
        );
        assert!(
            !arena.is_member(pointer_id, root, GestureArenaKind::VerticalScrollDrag),
            "no vertical scroll member on a horizontal root"
        );
        assert!(
            !arena.is_member(pointer_id, root, GestureArenaKind::ScrollDrag),
            "no aggregated ScrollDrag member on a single-axis root"
        );
    }
    command_drag_start_with(&mut app, child, at(0.0));
    for step in 1..=5 {
        tick(&mut app, 0.01);
        let travel = 10.0 * step as f32;
        command_trigger_drag_with(
            &mut app,
            child,
            at(travel),
            Vec2::new(-travel, 0.0),
            Vec2::new(-10.0, 0.0),
        );
        app.update();
    }

    assert_eq!(
        *starts.lock().unwrap(),
        0,
        "vertical child drag never starts on horizontal travel"
    );
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(
        state.offset.x, 32.0,
        "scroll applied 2 px past the 18 px slop break, then 10 px/sample"
    );
    {
        let arena = app.world().resource::<GestureArenaState>();
        let accepted = arena.accepted_by(pointer_id).expect("arena accepted");
        assert_eq!(accepted.entity(), root);
        assert_eq!(accepted.kind(), GestureArenaKind::HorizontalScrollDrag);
    }
    command_drag_end_with(&mut app, child, at(50.0), Vec2::new(-50.0, 0.0));
    app.update();
    let arena = app.world().resource::<GestureArenaState>();
    let winner = arena.winner(pointer_id).expect("arena resolved");
    assert_eq!(winner.entity(), root);
    assert_eq!(winner.kind(), GestureArenaKind::HorizontalScrollDrag);
}

/// WP-27-1/GEST-12 per-axis membership, reverse direction: vertical
/// travel accepts the child's `VerticalDrag` member; the horizontal
/// scroll member is rejected, applies no offset, and seeds no fling.
#[test]
fn vertical_child_wins_axis_competition_against_horizontal_scroll() {
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::new(ScrollAxis::Horizontal)
            .extents(Vec2::new(400.0, 200.0), Vec2::new(5_000.0, 200.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let starts = Arc::new(Mutex::new(0_u32));
    let child = {
        let mut commands = app.world_mut().commands();
        let counter = Arc::clone(&starts);
        GestureDetector::new()
            .on_vertical_drag_start(move |_, _| *counter.lock().unwrap() += 1)
            .spawn_into(&mut commands, Some(root))
    };
    app.world_mut().flush();
    let pointer_id = PointerId::Touch(12);
    let at = |travel: f32| touch_pointer_at(12, Vec2::new(100.0, 100.0 - travel));

    command_trigger_press(&mut app, child, at(0.0));
    command_drag_start_with(&mut app, child, at(0.0));
    for step in 1..=5 {
        tick(&mut app, 0.01);
        let travel = 10.0 * step as f32;
        command_trigger_drag_with(
            &mut app,
            child,
            at(travel),
            Vec2::new(0.0, -travel),
            Vec2::new(0.0, -10.0),
        );
        app.update();
    }

    assert_eq!(
        *starts.lock().unwrap(),
        1,
        "child vertical drag accepted at 20 px on vertical travel"
    );
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(
        state.offset,
        Vec2::ZERO,
        "losing horizontal scroll never moved"
    );
    {
        let arena = app.world().resource::<GestureArenaState>();
        let accepted = arena.accepted_by(pointer_id).expect("arena accepted");
        assert_eq!(accepted.entity(), child);
        assert_eq!(accepted.kind(), GestureArenaKind::VerticalDrag);
        assert!(
            arena.is_rejected(pointer_id, root, GestureArenaKind::HorizontalScrollDrag),
            "horizontal scroll member rejected after the child accepted"
        );
    }
    command_drag_end_with(&mut app, child, at(50.0), Vec2::new(0.0, -50.0));
    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(
        state.scroll_velocity,
        Vec2::ZERO,
        "losing scroll seeds no fling"
    );
    let arena = app.world().resource::<GestureArenaState>();
    assert_eq!(
        arena.winner(pointer_id).expect("arena resolved").kind(),
        GestureArenaKind::VerticalDrag
    );
}

#[test]
fn scroll_drag_with_ui_scale() {
    let mut app = scroll_test_app();
    app.world_mut().insert_resource(bevy::ui::UiScale(2.0));
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    trigger_drag_start(&mut app, root);
    // 42 window px is 21 dp; past the 1 dp mouse hit slop the offset
    // moves by the 20 dp excess.
    trigger_drag(&mut app, root, Vec2::new(0.0, -42.0), Vec2::new(0.0, -42.0));
    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(state.offset, Vec2::new(0.0, 20.0));
    trigger_drag_end(&mut app, root, Vec2::new(0.0, -42.0));
}
