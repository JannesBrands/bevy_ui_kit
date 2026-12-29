//! WP-22-7 (F-09) acceptance tests: modal picker presentations compose
//! an `Md3Dialog` wrapper (scrim, `ModalDialog`, modal `TabGroup`,
//! barrier/Escape dismissal) around the picker content surface, while
//! inline presentations stay naked surfaces.
//!
//! Flutter references: `DatePickerDialog` builds a `Dialog`
//! (`date_picker.dart:310,744-756`) with
//! `insetPadding: EdgeInsets.symmetric(horizontal: 16, vertical: 24)`
//! (`date_picker.dart:333`); the range calendar fills the viewport
//! with zero inset (`date_picker.dart:1666-1667`). `TimePickerDialog`
//! builds a `Dialog` with the same 16/24 inset — vertical 0 for the
//! input presentation — around a 24 dp padded content
//! (`time_picker.dart:2662-2675,3791`), so the landscape dialog is
//! 572 dp wide around the 524 dp content (`time_picker.dart:2409`).
//! The route barrier is the M3 dialog default (scrim at 32 % nominal,
//! `dialog.dart:1733-1739`), and barrier/Escape dismissal pops with
//! no value (a cancel).

use super::common::{
    activate, current_theme, observe_dismissed, press_pointer, px, root, scrim_for, test_app,
};
use super::{descendants, labeled_descendant};

use std::sync::{Arc, Mutex};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::input_focus::tab_navigation::TabGroup;
use bevy::prelude::Node;
use bevy::ui::Val;
use bevy::ui_widgets::{Dialog, ModalDialog, ModalDialogBarrier, RequestClose};

use bevy_ui_material::components::containment::{
    DIALOG_BARRIER_ALPHA, Md3DialogState, Md3ModalScrim,
};
use bevy_ui_material::components::selection::{
    Md3DatePicker, Md3DatePickerMode, Md3DatePickerSelection, Md3DatePickerState,
    Md3PickerCancelled, Md3PickerDialogOrientation, Md3TimePicker, Md3TimePickerState,
};
use bevy_ui_material::core::events::{DismissReason, Md3Date, Md3DatePicked, Md3TimePicked};
use bevy_ui_material::foundations::breakpoints::Md3ViewportContext;

/// Ancestors of `entity`, nearest first (excluding `entity` itself).
fn ancestors(app: &App, entity: Entity) -> Vec<Entity> {
    let mut found = Vec::new();
    let mut current = entity;
    while let Some(parent) = app.world().get::<ChildOf>(current).map(ChildOf::parent) {
        found.push(parent);
        current = parent;
    }
    found
}

/// The hosting dialog surface above `picker`, if the picker was spawned
/// in a modal presentation.
fn hosting_dialog(app: &App, picker: Entity) -> Option<Entity> {
    ancestors(app, picker)
        .into_iter()
        .find(|ancestor| app.world().get::<Md3DialogState>(*ancestor).is_some())
}

/// Observes `Md3PickerCancelled` on the picker and records its entity.
fn observe_cancelled(app: &mut App, picker: Entity) -> Arc<Mutex<Vec<Entity>>> {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    app.world_mut()
        .entity_mut(picker)
        .observe(move |event: On<Md3PickerCancelled>| {
            sink.lock().expect("cancel log").push(event.entity);
        });
    events
}

/// Observes `Md3DatePicked` on the picker, recording `(start, end)`.
fn observe_date_picked(
    app: &mut App,
    picker: Entity,
) -> Arc<Mutex<Vec<(Md3Date, Option<Md3Date>)>>> {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    app.world_mut()
        .entity_mut(picker)
        .observe(move |event: On<Md3DatePicked>| {
            sink.lock()
                .expect("pick log")
                .push((event.start, event.end));
        });
    events
}

/// Observes `Md3TimePicked` on the picker, recording `(hour, minute)`.
fn observe_time_picked(app: &mut App, picker: Entity) -> Arc<Mutex<Vec<(u8, u8)>>> {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    app.world_mut()
        .entity_mut(picker)
        .observe(move |event: On<Md3TimePicked>| {
            sink.lock()
                .expect("pick log")
                .push((event.hour, event.minute));
        });
    events
}

fn spawn_date(app: &mut App, mode: Md3DatePickerMode, date: Md3Date) -> Entity {
    let parent = root(app);
    let theme = current_theme(app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_single(mode, date)).spawn(
            &mut commands,
            parent,
            &theme,
        )
    };
    app.update();
    picker
}

fn spawn_time(app: &mut App, picker_builder: Md3TimePicker) -> Entity {
    let parent = root(app);
    let theme = current_theme(app);
    let picker = {
        let mut commands = app.world_mut().commands();
        picker_builder.spawn(&mut commands, parent, &theme)
    };
    app.update();
    picker
}

/// Asserts the full modal-dialog composition above `picker`: an open
/// basic dialog surface (`Dialog` + `ModalDialog` + modal `TabGroup`)
/// under a barrier scrim targeting it. The barrier colour itself is
/// the dialog's own M3-default nominal (`DIALOG_BARRIER_ALPHA`, pinned
/// by the containment suite); at the spawn frame the entry fade still
/// holds the effective opacity at zero under this harness's frozen
/// clock, so only the black hue is sampled here.
fn assert_modal_composition(app: &mut App, picker: Entity) -> Entity {
    let dialog = hosting_dialog(app, picker).expect("modal picker has a hosting dialog");
    let world = app.world();
    assert!(
        world.get::<Dialog>(dialog).is_some(),
        "dialog surface carries native Dialog"
    );
    assert!(
        world.get::<ModalDialog>(dialog).is_some(),
        "dialog surface carries native ModalDialog"
    );
    let tab_group = world.get::<TabGroup>(dialog).expect("modal TabGroup");
    assert!(tab_group.modal, "TabGroup traps focus inside the dialog");
    assert_eq!(tab_group.order, 0);
    let state = world.get::<Md3DialogState>(dialog).expect("dialog state");
    assert!(state.open, "dialog starts open");
    assert!(state.barrier_dismissible && state.escape_dismissible);

    let scrim = scrim_for(app, dialog);
    let world = app.world();
    assert!(
        world.get::<ModalDialogBarrier>(scrim).is_some(),
        "scrim carries the stock barrier"
    );
    assert_eq!(
        world.get::<Md3ModalScrim>(scrim).map(|scrim| scrim.target),
        Some(dialog),
        "scrim targets the dialog surface"
    );
    let barrier = world
        .get::<bevy::ui::BackgroundColor>(scrim)
        .expect("barrier colour");
    let barrier_rgba = barrier.0.to_srgba();
    assert_eq!(
        (barrier_rgba.red, barrier_rgba.green, barrier_rgba.blue),
        (0.0, 0.0, 0.0),
        "barrier hue is black"
    );
    assert!(
        (DIALOG_BARRIER_ALPHA - 0.32).abs() < 1e-3,
        "the route barrier default nominal is the M3 scrim 0.32 (dialog.dart:1733-1739)"
    );
    assert!(
        ancestors(app, picker).contains(&scrim),
        "the scrim is an ancestor of the picker content"
    );
    dialog
}

/// Asserts `picker` spawned with no dialog wrapper at all.
fn assert_naked_surface(app: &App, picker: Entity) {
    assert!(
        hosting_dialog(app, picker).is_none(),
        "inline picker has no hosting dialog"
    );
    assert!(
        ancestors(app, picker)
            .iter()
            .all(|ancestor| app.world().get::<Md3ModalScrim>(*ancestor).is_none()),
        "inline picker has no modal scrim ancestor"
    );
    assert!(app.world().get::<Dialog>(picker).is_none());
    assert!(app.world().get::<ModalDialog>(picker).is_none());
}

#[test]
fn modal_date_picker_composes_dialog_wrapper() {
    let mut app = test_app();
    let picker = spawn_date(
        &mut app,
        Md3DatePickerMode::Modal,
        Md3Date::new(2026, 6, 15),
    );
    let dialog = assert_modal_composition(&mut app, picker);

    // The dialog wraps the picker at the picker's own tight width
    // (legacy 368 dp without a viewport snapshot) and the picker
    // content — header, grid, actions — lives below it.
    let dialog_width = px(app.world().get::<Node>(dialog).expect("dialog node").width);
    let picker_width = px(app.world().get::<Node>(picker).expect("picker node").width);
    assert_eq!(dialog_width, picker_width);
    assert_eq!(picker_width, 368.0);
    assert!(
        descendants(&app, picker)
            .iter()
            .all(|entity| app.world().get::<Md3DatePickerState>(*entity).is_none()),
        "state lives on the picker root itself"
    );
    let _ok = labeled_descendant(&app, picker, "OK");
    let _cancel = labeled_descendant(&app, picker, "Cancel");
}

#[test]
fn docked_date_picker_stays_naked_surface() {
    let mut app = test_app();
    let picker = spawn_date(
        &mut app,
        Md3DatePickerMode::Docked,
        Md3Date::new(2026, 6, 15),
    );
    assert_naked_surface(&app, picker);
}

#[test]
fn modal_date_dialog_inset_and_width_follow_flutter() {
    // Portrait modal table: 360 dp wide (`date_picker.dart` dialog
    // sizes), inset horizontal 16 / vertical 24 (`date_picker.dart:333`).
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_single(
            Md3DatePickerMode::Modal,
            Md3Date::new(2026, 6, 15),
        ))
        .dialog_orientation(Md3PickerDialogOrientation::Portrait)
        .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let dialog = assert_modal_composition(&mut app, picker);
    assert_eq!(
        px(app.world().get::<Node>(dialog).expect("dialog node").width),
        360.0
    );
    let scrim = scrim_for(&mut app, dialog);
    let padding = app.world().get::<Node>(scrim).expect("scrim node").padding;
    assert_eq!(px(padding.left), 16.0);
    assert_eq!(px(padding.right), 16.0);
    assert_eq!(px(padding.top), 24.0);
    assert_eq!(px(padding.bottom), 24.0);

    // Range calendar: full viewport surface with zero inset
    // (`date_picker.dart:1666-1667`).
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    app.world_mut()
        .insert_resource(Md3ViewportContext::new(1100.0, 750.0));
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_range(
            Md3DatePickerMode::CalendarOnly,
            Md3Date::new(2026, 6, 10),
            Some(Md3Date::new(2026, 6, 18)),
        ))
        .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let dialog = assert_modal_composition(&mut app, picker);
    assert_eq!(
        px(app.world().get::<Node>(dialog).expect("dialog node").width),
        1100.0,
        "range calendar dialog fills the viewport width"
    );
    let scrim = scrim_for(&mut app, dialog);
    let padding = app.world().get::<Node>(scrim).expect("scrim node").padding;
    assert_eq!(
        padding,
        bevy::ui::UiRect::ZERO,
        "range calendar inset is zero"
    );
}

#[test]
fn modal_date_picker_ok_reports_pick_and_dismisses_dialog() {
    let mut app = test_app();
    let picker = spawn_date(
        &mut app,
        Md3DatePickerMode::Modal,
        Md3Date::new(2026, 6, 15),
    );
    let dialog = hosting_dialog(&app, picker).expect("hosting dialog");
    let picks = observe_date_picked(&mut app, picker);
    let cancelled = observe_cancelled(&mut app, picker);
    let dismissals = observe_dismissed(&mut app, dialog);

    let ok = labeled_descendant(&app, picker, "OK");
    activate(&mut app, ok);

    assert_eq!(
        *picks.lock().expect("pick log"),
        vec![(Md3Date::new(2026, 6, 15), None)]
    );
    assert!(
        cancelled.lock().expect("cancel log").is_empty(),
        "confirming must not also report a cancel"
    );
    assert_eq!(
        *dismissals.lock().expect("dismiss log"),
        vec![DismissReason::Action]
    );
    assert!(
        !app.world()
            .get::<Md3DialogState>(dialog)
            .expect("dialog state")
            .open,
        "OK pops the hosting dialog"
    );
}

#[test]
fn modal_date_picker_cancel_restores_dismisses_and_reports_cancelled() {
    let mut app = test_app();
    let picker = spawn_date(
        &mut app,
        Md3DatePickerMode::Modal,
        Md3Date::new(2026, 6, 15),
    );
    // Pending (unconfirmed) change to a different day.
    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3DatePickerState>(picker)
            .expect("picker state");
        state.selection = Md3DatePickerSelection::Single(Md3Date::new(2026, 6, 20));
    }
    app.update();
    let dialog = hosting_dialog(&app, picker).expect("hosting dialog");
    let cancelled = observe_cancelled(&mut app, picker);

    let cancel = labeled_descendant(&app, picker, "Cancel");
    activate(&mut app, cancel);

    assert_eq!(cancelled.lock().expect("cancel log").len(), 1);
    let state = app
        .world()
        .get::<Md3DatePickerState>(picker)
        .expect("picker state");
    assert_eq!(
        state.selection,
        Md3DatePickerSelection::Single(Md3Date::new(2026, 6, 15)),
        "cancel restores the last confirmed selection"
    );
    assert!(
        !app.world()
            .get::<Md3DialogState>(dialog)
            .expect("dialog state")
            .open,
        "Cancel pops the hosting dialog"
    );
}

#[test]
fn modal_date_picker_barrier_dismiss_restores_and_cancels() {
    let mut app = test_app();
    let picker = spawn_date(
        &mut app,
        Md3DatePickerMode::Modal,
        Md3Date::new(2026, 6, 15),
    );
    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3DatePickerState>(picker)
            .expect("picker state");
        state.selection = Md3DatePickerSelection::Single(Md3Date::new(2026, 6, 20));
    }
    app.update();
    let dialog = hosting_dialog(&app, picker).expect("hosting dialog");
    let scrim = scrim_for(&mut app, dialog);
    let cancelled = observe_cancelled(&mut app, picker);
    let dismissals = observe_dismissed(&mut app, dialog);

    // A press landing on the barrier itself (the stock
    // `ModalDialogBarrier` path), not on the surface content.
    press_pointer(&mut app, scrim);

    assert_eq!(
        *dismissals.lock().expect("dismiss log"),
        vec![DismissReason::OutsideClick]
    );
    assert_eq!(cancelled.lock().expect("cancel log").len(), 1);
    let state = app
        .world()
        .get::<Md3DatePickerState>(picker)
        .expect("picker state");
    assert_eq!(
        state.selection,
        Md3DatePickerSelection::Single(Md3Date::new(2026, 6, 15)),
        "barrier dismissal restores the last confirmed selection"
    );
    assert!(
        !app.world()
            .get::<Md3DialogState>(dialog)
            .expect("dialog state")
            .open,
        "barrier tap dismisses the dialog"
    );
}

#[test]
fn modal_date_picker_escape_dismiss_restores_and_cancels() {
    let mut app = test_app();
    let picker = spawn_date(
        &mut app,
        Md3DatePickerMode::ModalInput,
        Md3Date::new(2026, 6, 15),
    );
    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3DatePickerState>(picker)
            .expect("picker state");
        state.selection = Md3DatePickerSelection::Single(Md3Date::new(2026, 6, 20));
    }
    app.update();
    let dialog = hosting_dialog(&app, picker).expect("hosting dialog");
    let scrim = scrim_for(&mut app, dialog);
    let cancelled = observe_cancelled(&mut app, picker);
    let dismissals = observe_dismissed(&mut app, dialog);

    // Escape raises `RequestClose` on the barrier entity (the stock
    // keyboard path, `bevy_ui_widgets` modal.rs).
    app.world_mut().trigger(RequestClose { source: scrim });
    app.update();

    assert_eq!(
        *dismissals.lock().expect("dismiss log"),
        vec![DismissReason::Escape]
    );
    assert_eq!(cancelled.lock().expect("cancel log").len(), 1);
    let state = app
        .world()
        .get::<Md3DatePickerState>(picker)
        .expect("picker state");
    assert_eq!(
        state.selection,
        Md3DatePickerSelection::Single(Md3Date::new(2026, 6, 15)),
        "Escape dismissal restores the last confirmed selection"
    );
    assert!(
        !app.world()
            .get::<Md3DialogState>(dialog)
            .expect("dialog state")
            .open,
        "Escape dismisses the dialog"
    );
}

#[test]
fn inline_time_picker_stays_naked_surface() {
    let mut app = test_app();
    let picker = spawn_time(&mut app, Md3TimePicker::new(10, 30, false));
    assert_naked_surface(&app, picker);
    let state = app
        .world()
        .get::<Md3TimePickerState>(picker)
        .expect("picker state");
    assert!(!state.is_modal(), "the time picker defaults to inline");
}

#[test]
fn modal_time_picker_composes_dialog_wrapper_and_ok_dismisses() {
    let mut app = test_app();
    let picker = spawn_time(&mut app, Md3TimePicker::new(10, 30, false).modal(true));
    let dialog = assert_modal_composition(&mut app, picker);
    let state = app
        .world()
        .get::<Md3TimePickerState>(picker)
        .expect("picker state");
    assert!(state.is_modal());
    // The portrait dialog wraps the surface at its tight width
    // (legacy 328 dp without a viewport snapshot).
    assert_eq!(
        px(app.world().get::<Node>(dialog).expect("dialog node").width),
        px(app.world().get::<Node>(picker).expect("picker node").width)
    );

    let picks = observe_time_picked(&mut app, picker);
    let cancelled = observe_cancelled(&mut app, picker);
    let ok = labeled_descendant(&app, picker, "OK");
    activate(&mut app, ok);

    assert_eq!(*picks.lock().expect("pick log"), vec![(10, 30)]);
    assert!(cancelled.lock().expect("cancel log").is_empty());
    assert!(
        !app.world()
            .get::<Md3DialogState>(dialog)
            .expect("dialog state")
            .open,
        "OK pops the hosting dialog"
    );
}

#[test]
fn modal_time_picker_barrier_dismiss_restores_and_cancels() {
    let mut app = test_app();
    let picker = spawn_time(&mut app, Md3TimePicker::new(10, 30, false).modal(true));
    // Pending (unconfirmed) change.
    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3TimePickerState>(picker)
            .expect("picker state");
        state.hour = 15;
        state.minute = 45;
    }
    app.update();
    let dialog = hosting_dialog(&app, picker).expect("hosting dialog");
    let scrim = scrim_for(&mut app, dialog);
    let cancelled = observe_cancelled(&mut app, picker);
    let dismissals = observe_dismissed(&mut app, dialog);

    press_pointer(&mut app, scrim);

    assert_eq!(
        *dismissals.lock().expect("dismiss log"),
        vec![DismissReason::OutsideClick]
    );
    assert_eq!(cancelled.lock().expect("cancel log").len(), 1);
    let state = app
        .world()
        .get::<Md3TimePickerState>(picker)
        .expect("picker state");
    assert_eq!(
        (state.hour, state.minute),
        (10, 30),
        "barrier dismissal restores"
    );
    assert!(
        !app.world()
            .get::<Md3DialogState>(dialog)
            .expect("dialog state")
            .open,
        "barrier tap dismisses the dialog"
    );
}

#[test]
fn modal_landscape_time_picker_dialog_is_572_wide_with_24_padding() {
    let mut app = test_app();
    let picker = spawn_time(
        &mut app,
        Md3TimePicker::new(10, 30, false)
            .landscape_dial()
            .modal(true),
    );
    let dialog = assert_modal_composition(&mut app, picker);

    // 572 = 524 content + 24 dp padding per side
    // (`time_picker.dart:2409,2674-2675,3791`); the picker root keeps
    // its borderless content-only 524 dp surface.
    assert_eq!(
        px(app.world().get::<Node>(dialog).expect("dialog node").width),
        572.0
    );
    assert_eq!(
        px(app.world().get::<Node>(picker).expect("picker node").width),
        524.0
    );
    let container = app
        .world()
        .get::<ChildOf>(picker)
        .map(ChildOf::parent)
        .expect("picker parent");
    let container_padding = app
        .world()
        .get::<Node>(container)
        .expect("container node")
        .padding;
    assert_eq!(
        container_padding,
        bevy::ui::UiRect::all(Val::Px(24.0)),
        "the dialog supplies the landscape 24 dp content padding"
    );

    // Cancel pops the dialog and reports the cancel, never a pick.
    let picks = observe_time_picked(&mut app, picker);
    let cancelled = observe_cancelled(&mut app, picker);
    let cancel = labeled_descendant(&app, picker, "Cancel");
    activate(&mut app, cancel);
    assert!(picks.lock().expect("pick log").is_empty());
    assert_eq!(cancelled.lock().expect("cancel log").len(), 1);
    assert!(
        !app.world()
            .get::<Md3DialogState>(dialog)
            .expect("dialog state")
            .open,
        "Cancel pops the hosting dialog"
    );
}
