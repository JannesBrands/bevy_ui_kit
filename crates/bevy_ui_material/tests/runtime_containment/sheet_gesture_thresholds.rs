use super::common::{
    hit_data, pointer, scrim_for, sheet_state, spawn_ui_frame, test_app, test_app_with_step,
};
use super::{advance_until_hidden, dismiss_log, observe_dismissed, press_pointer};
use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::picking::events::{PointerDrag, PointerDragEnd, PointerDragStart};
use bevy::picking::pointer::PointerButton;
use bevy::prelude::Vec2;
use bevy_ui_material::components::containment::{
    Md3BottomSheet, Md3SheetDetent, Md3SheetState, Md3SideSheet, Md3SwipeToDismiss,
    SHEET_DISMISS_DISTANCE_DP, SHEET_DISMISS_VELOCITY_DP_S,
};
use bevy_ui_material::core::events::{DismissReason, RequestClose};
use std::time::Duration;

/// Applies a drag delta to the live sheet state component.
fn apply_sheet_drag(app: &mut App, sheet: Entity, delta_dp: f32) {
    let mut state = app
        .world_mut()
        .get_mut::<Md3SheetState>(sheet)
        .expect("sheet state");
    state.apply_drag(delta_dp);
}
/// Settles the live sheet state with the gesture configured on the component.
fn settle_sheet(app: &mut App, sheet: Entity, velocity_dp_s: f32) -> Option<DismissReason> {
    let gesture = *app
        .world()
        .get::<Md3SwipeToDismiss>(sheet)
        .expect("sheet swipe config");
    let mut state = app
        .world_mut()
        .get_mut::<Md3SheetState>(sheet)
        .expect("sheet state");
    state.settle(&gesture, velocity_dp_s)
}
/// Drives a complete sheet swipe on `target`.
fn swipe_sheet(app: &mut App, target: Entity, total: Vec2) {
    app.world_mut().trigger(PointerDragStart {
        entity: target,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    app.world_mut().trigger(PointerDrag {
        entity: target,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: total,
        delta: total,
    });
    app.update();
    app.world_mut().trigger(PointerDragEnd {
        entity: target,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: total,
    });
    app.update();
}

#[test]
fn sheet_barrier_press_and_request_close_map_to_outside_click_and_escape() {
    // Same stock barrier wiring as the dialog: modal sheets install
    // `ModalDialogBarrier` on the scrim and `Dialog`/`ModalDialog` on the
    // surface (`sheets_carousel.rs:497-508`, `sheets_carousel.rs:849-860`), so a
    // scrim press or `Escape` raises `RequestClose`, which the sheet observer
    // attributes to `OutsideClick`/`Escape` (`sheets_carousel.rs:962-996`).
    let mut app = test_app();
    let pressed = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .modal()
            .title("Press")
            .spawn(parent, theme)
    });
    let escaped = spawn_ui_frame(&mut app, |parent, theme| {
        Md3SideSheet::new()
            .modal()
            .title("Escape")
            .spawn(parent, theme)
    });
    let pressed_scrim = scrim_for(&mut app, pressed);
    let escaped_scrim = scrim_for(&mut app, escaped);
    let pressed_dismissals = observe_dismissed(&mut app, pressed);
    let escaped_dismissals = observe_dismissed(&mut app, escaped);

    press_pointer(&mut app, pressed_scrim);
    assert_eq!(sheet_state(&app, pressed).detent, Md3SheetDetent::Hidden);
    assert_eq!(
        dismiss_log(&pressed_dismissals),
        vec![DismissReason::OutsideClick]
    );

    app.world_mut().trigger(RequestClose {
        source: escaped_scrim,
    });
    app.update();
    assert_eq!(sheet_state(&app, escaped).detent, Md3SheetDetent::Hidden);
    assert_eq!(
        dismiss_log(&escaped_dismissals),
        vec![DismissReason::Escape]
    );
}

#[test]
fn sheet_apply_drag_and_settle_enforce_distance_direction_and_velocity() {
    // A sheet is dismissed by swiping it down past a threshold (M3 sheets /
    // Flutter `showModalBottomSheet` drag-to-dismiss). The crate fixes the
    // threshold at `SHEET_DISMISS_DISTANCE_DP` (120 dp) or
    // `SHEET_DISMISS_VELOCITY_DP_S` (700 dp/s, WP-6 unified fling rule).
    // Upward deltas are clamped to zero, a
    // cancelled gesture resets the offset (`sheets_carousel.rs:177-201`).
    // The pointer path runs the M3 exit fade, so the clock steps
    // deterministically for `advance_until_hidden` to settle.
    let mut app = test_app_with_step(Duration::from_millis(16));
    let sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new().title("Drag").spawn(parent, theme)
    });
    let gesture = *app
        .world()
        .get::<Md3SwipeToDismiss>(sheet)
        .expect("sheet swipe config");
    assert!(gesture.enabled);
    assert_eq!(gesture.distance_threshold_dp, SHEET_DISMISS_DISTANCE_DP);
    assert_eq!(gesture.velocity_threshold_dp_s, SHEET_DISMISS_VELOCITY_DP_S);

    // Upward movement (negative delta) is clamped at the docked edge.
    apply_sheet_drag(&mut app, sheet, -40.0);
    assert_eq!(sheet_state(&app, sheet).drag_offset, 0.0);

    // A small drag below the threshold cancels and resets.
    apply_sheet_drag(&mut app, sheet, 60.0);
    apply_sheet_drag(&mut app, sheet, 30.0);
    assert_eq!(sheet_state(&app, sheet).drag_offset, 90.0);
    assert_eq!(settle_sheet(&mut app, sheet, 0.0), None);
    let state = sheet_state(&app, sheet);
    assert_eq!(state.drag_offset, 0.0);
    assert_eq!(state.detent, Md3SheetDetent::Collapsed);

    // Exactly at the distance threshold the pure state machine dismisses.
    apply_sheet_drag(&mut app, sheet, SHEET_DISMISS_DISTANCE_DP);
    assert_eq!(
        sheet_state(&app, sheet).drag_offset,
        SHEET_DISMISS_DISTANCE_DP
    );
    assert_eq!(
        settle_sheet(&mut app, sheet, 0.0),
        Some(DismissReason::Swipe)
    );
    let state = sheet_state(&app, sheet);
    assert_eq!(state.detent, Md3SheetDetent::Hidden);
    assert_eq!(state.drag_offset, 0.0);
    assert!(!state.is_open());

    // The runtime pointer path performs the UI transition: a drag past the
    // threshold hides the surface and emits `Md3Dismissed`.
    let pointer_sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new().title("Pointer").spawn(parent, theme)
    });
    let pointer_dismissals = observe_dismissed(&mut app, pointer_sheet);
    swipe_sheet(
        &mut app,
        pointer_sheet,
        Vec2::new(0.0, SHEET_DISMISS_DISTANCE_DP + 10.0),
    );
    assert_eq!(
        sheet_state(&app, pointer_sheet).detent,
        Md3SheetDetent::Hidden
    );
    assert!(advance_until_hidden(&mut app, pointer_sheet, 40));
    assert_eq!(dismiss_log(&pointer_dismissals), vec![DismissReason::Swipe]);

    // A short but fast fling dismisses as well: a fresh sheet at offset 10 dp
    // survives 699 dp/s but not 700 dp/s (WP-6 unified rule).
    let fling = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new().title("Throw").spawn(parent, theme)
    });
    apply_sheet_drag(&mut app, fling, 10.0);
    assert_eq!(settle_sheet(&mut app, fling, 699.0), None);
    assert_eq!(sheet_state(&app, fling).detent, Md3SheetDetent::Collapsed);
    assert_eq!(
        settle_sheet(&mut app, fling, SHEET_DISMISS_VELOCITY_DP_S),
        Some(DismissReason::Swipe)
    );
    assert_eq!(sheet_state(&app, fling).detent, Md3SheetDetent::Hidden);
}

#[test]
fn sheet_swipe_and_dismiss_flags_gate_the_gesture() {
    // `swipe_to_dismiss(false)` disables the gesture on the component
    // (`sheets_carousel.rs:321-326`, `sheets_carousel.rs:255-259`), and
    // `dismissible(false)` makes `settle` reset instead of hiding
    // (`sheets_carousel.rs:193-200`).
    let mut app = test_app();
    let swipe_off = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .swipe_to_dismiss(false)
            .title("No swipe")
            .spawn(parent, theme)
    });
    let locked = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .dismissible(false)
            .title("Disabled")
            .spawn(parent, theme)
    });
    assert!(
        !app.world()
            .get::<Md3SwipeToDismiss>(swipe_off)
            .expect("sheet swipe config")
            .enabled
    );

    apply_sheet_drag(&mut app, swipe_off, 500.0);
    assert_eq!(settle_sheet(&mut app, swipe_off, 5_000.0), None);
    assert_eq!(
        sheet_state(&app, swipe_off).detent,
        Md3SheetDetent::Collapsed
    );

    apply_sheet_drag(&mut app, locked, 500.0);
    assert_eq!(settle_sheet(&mut app, locked, 5_000.0), None);
    assert_eq!(sheet_state(&app, locked).detent, Md3SheetDetent::Collapsed);

    // The same flags gate the pointer pipeline.
    let swipe_off_dismissals = observe_dismissed(&mut app, swipe_off);
    swipe_sheet(&mut app, swipe_off, Vec2::new(0.0, 500.0));
    assert_eq!(
        sheet_state(&app, swipe_off).detent,
        Md3SheetDetent::Collapsed
    );
    assert_eq!(sheet_state(&app, swipe_off).drag_offset, 0.0);
    assert!(dismiss_log(&swipe_off_dismissals).is_empty());

    // Custom thresholds are part of the public configuration API; the crate
    // defaults are the documented constants above, hosts may lower them.
    let custom = Md3SwipeToDismiss::new()
        .distance_threshold(20.0)
        .velocity_threshold(2_000.0);
    assert!(custom.should_dismiss(20.0, 0.0));
    assert!(!custom.should_dismiss(19.9, 0.0));
    assert!(!custom.should_dismiss(0.0, 1_999.0));
    assert!(custom.should_dismiss(0.0, 2_000.0));
    assert!(!custom.enabled(false).should_dismiss(1_000.0, 5_000.0));
}
