//! `show_*` route wrappers for the modal pickers (WP-23-14, MAT-29
//! rest of MAT-06).
//!
//! Flutter's `showDatePicker`/`showTimePicker`/`showDateRangePicker`
//! push a dialog route whose `Future` completes with the confirmed
//! value on `OK` and with `null` on Cancel (`date_picker.dart:196`,
//! `time_picker.dart:3246`).
//!
//! Bevy has no navigator or future, so the route is composed instead:
//! the wrapper spawns the modal picker (which since WP-22-7/F-09
//! already presents inside an `Md3Dialog` host with scrim, focus trap,
//! and barrier/Escape dismissal) and a completion callback receives
//! exactly one value.
//!
//! That value is `Some(..)` when `OK` confirms
//! (`Md3DatePicked`/`Md3TimePicked`), or `None` on Cancel, barrier tap,
//! or Escape (`Md3PickerCancelled`, which the dialog dismissal
//! observers emit for every non-confirm path).
//!
//! The Flutter `builder` parameter (a widget wrapper around the
//! dialog) has no `bevy_ui` widget-slot equivalent and is not
//! mapped; hosts that need a wrapped dialog compose [`Md3Dialog`]
//! themselves around a builder spawn.
//!
//! [`Md3Dialog`]: crate::components::containment::Md3Dialog

use super::common::Md3PickerCancelled;
use super::date_builder::Md3DatePicker;
use super::date_state::{Md3DatePickerEntryMode, Md3DatePickerMode, Md3DatePickerState};
use super::time_builder::Md3TimePicker;
use crate::core::events::{Md3Date, Md3DatePicked, Md3TimePicked};
use crate::foundations::theme::Md3Theme;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query};

/// Completion callback of [`show_date_picker`]: `Some(date)` when
/// the dialog confirms, `None` when it is cancelled or dismissed
/// (Flutter's `Future<DateTime?>`, completed with `null`).
pub type Md3DatePickerCompletion = fn(Option<Md3Date>);

/// Completion callback of [`show_date_range_picker`]:
/// `Some((start, end))` when the dialog confirms a complete range,
/// `None` on cancel/dismiss (Flutter's `Future<DateTimeRange?>`).
pub type Md3DateRangePickerCompletion = fn(Option<(Md3Date, Option<Md3Date>)>);

/// Completion callback of [`show_time_picker`]: `Some((hour,
/// minute))` in 24-hour values on confirm, `None` on
/// cancel/dismiss (Flutter's `Future<TimeOfDay?>`).
pub type Md3TimePickerCompletion = fn(Option<(u8, u8)>);

/// Pending completion of a [`show_date_picker`] route; taken on the
/// first outcome so the callback fires exactly once.
#[derive(Component, Debug, Clone, Copy)]
pub(super) struct Md3ShowDateRoute {
    /// Completion callback, consumed by the first confirm/cancel.
    pub(super) on_complete: Option<Md3DatePickerCompletion>,
}

/// Pending completion of a [`show_date_range_picker`] route.
#[derive(Component, Debug, Clone, Copy)]
pub(super) struct Md3ShowDateRangeRoute {
    /// Completion callback, consumed by the first confirm/cancel.
    pub(super) on_complete: Option<Md3DateRangePickerCompletion>,
}

/// Pending completion of a [`show_time_picker`] route.
#[derive(Component, Debug, Clone, Copy)]
pub(super) struct Md3ShowTimeRoute {
    /// Completion callback, consumed by the first confirm/cancel.
    pub(super) on_complete: Option<Md3TimePickerCompletion>,
}

/// Forwards a confirmed single-date route outcome exactly once.
fn on_show_date_picked(picked: On<Md3DatePicked>, mut routes: Query<&mut Md3ShowDateRoute>) {
    if let Ok(mut route) = routes.get_mut(picked.entity)
        && let Some(on_complete) = route.on_complete.take()
    {
        on_complete(Some(picked.start));
    }
}

/// Forwards a confirmed date-range route outcome exactly once.
fn on_show_date_range_picked(
    picked: On<Md3DatePicked>,
    mut routes: Query<&mut Md3ShowDateRangeRoute>,
) {
    if let Ok(mut route) = routes.get_mut(picked.entity)
        && let Some(on_complete) = route.on_complete.take()
    {
        on_complete(Some((picked.start, picked.end)));
    }
}

/// Forwards a confirmed time route outcome exactly once.
fn on_show_time_picked(picked: On<Md3TimePicked>, mut routes: Query<&mut Md3ShowTimeRoute>) {
    if let Ok(mut route) = routes.get_mut(picked.entity)
        && let Some(on_complete) = route.on_complete.take()
    {
        on_complete(Some((picked.hour, picked.minute)));
    }
}

/// Forwards a cancelled date route outcome exactly once.
fn on_show_date_cancelled(
    cancelled: On<Md3PickerCancelled>,
    mut routes: Query<&mut Md3ShowDateRoute>,
) {
    if let Ok(mut route) = routes.get_mut(cancelled.entity)
        && let Some(on_complete) = route.on_complete.take()
    {
        on_complete(None);
    }
}

/// Forwards a cancelled date-range route outcome exactly once.
fn on_show_date_range_cancelled(
    cancelled: On<Md3PickerCancelled>,
    mut routes: Query<&mut Md3ShowDateRangeRoute>,
) {
    if let Ok(mut route) = routes.get_mut(cancelled.entity)
        && let Some(on_complete) = route.on_complete.take()
    {
        on_complete(None);
    }
}

/// Forwards a cancelled time route outcome exactly once.
fn on_show_time_cancelled(
    cancelled: On<Md3PickerCancelled>,
    mut routes: Query<&mut Md3ShowTimeRoute>,
) {
    if let Ok(mut route) = routes.get_mut(cancelled.entity)
        && let Some(on_complete) = route.on_complete.take()
    {
        on_complete(None);
    }
}

/// Shows the modal single-date picker route (WP-23-14, MAT-29).
///
/// Mirrors Flutter's `showDatePicker` (`date_picker.dart:196-202`):
/// `first_date`/`last_date` are required bounds and `initial` is the
/// seeded selected date, debug-asserted at spawn against the bounds and
/// predicates (`date_picker.dart:341-349`, WP-23-14/MAT-08).
///
/// `entry_mode` defaults are the caller's choice; pass
/// [`Md3DatePickerEntryMode::Calendar`] for Flutter's default calendar
/// start with the input toggle.
///
/// `on_complete` fires exactly once: with `Some(date)` on `OK`, or `None`
/// on Cancel/barrier/Escape. Returns the picker entity (the hosting
/// dialog is its `Md3DialogState` ancestor).
#[must_use]
#[allow(
    clippy::too_many_arguments,
    reason = "Flutter showDatePicker parameter list: initial date, required bounds, entry mode, completion"
)]
pub fn show_date_picker(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    initial: Md3Date,
    first_date: Md3Date,
    last_date: Md3Date,
    current_date: Option<Md3Date>,
    entry_mode: Md3DatePickerEntryMode,
    on_complete: Md3DatePickerCompletion,
) -> Entity {
    let mut state = Md3DatePickerState::new_single(Md3DatePickerMode::Modal, initial)
        .with_bounds(first_date, last_date)
        .with_initial_entry_mode(entry_mode);
    if let Some(current) = current_date {
        // Flutter's `currentDate`: the outlined "today" cell. The
        // crate stays clock-free, so hosts pass the date explicitly
        // (Flutter defaults it to the real today).
        state = state.with_today(current);
    }
    let picker = Md3DatePicker::new(state).spawn(commands, parent, theme);
    commands
        .entity(picker)
        .insert(Md3ShowDateRoute {
            on_complete: Some(on_complete),
        })
        .observe(on_show_date_picked)
        .observe(on_show_date_cancelled);
    picker
}

/// Shows the modal date-range picker route (WP-23-14, MAT-29).
///
/// Mirrors Flutter's `showDateRangePicker`: required
/// `first_date`/`last_date` bounds, the seeded range start/end
/// debug-asserted at spawn (WP-23-14/MAT-08), and `entry_mode` for
/// the initial calendar/input presentation.
///
/// `on_complete` fires exactly once with the confirmed `(start, end)`
/// pair on `OK` (confirm is gated until the range is complete) or `None`
/// on Cancel/barrier/Escape. Returns the picker entity.
#[must_use]
#[allow(
    clippy::too_many_arguments,
    reason = "Flutter showDateRangePicker parameter list: initial range, required bounds, entry mode, completion"
)]
pub fn show_date_range_picker(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    initial_start: Md3Date,
    initial_end: Option<Md3Date>,
    first_date: Md3Date,
    last_date: Md3Date,
    current_date: Option<Md3Date>,
    entry_mode: Md3DatePickerEntryMode,
    on_complete: Md3DateRangePickerCompletion,
) -> Entity {
    let mut state =
        Md3DatePickerState::new_range(Md3DatePickerMode::Modal, initial_start, initial_end)
            .with_bounds(first_date, last_date)
            .with_initial_entry_mode(entry_mode);
    if let Some(current) = current_date {
        state = state.with_today(current);
    }
    let picker = Md3DatePicker::new(state).spawn(commands, parent, theme);
    commands
        .entity(picker)
        .insert(Md3ShowDateRangeRoute {
            on_complete: Some(on_complete),
        })
        .observe(on_show_date_range_picked)
        .observe(on_show_date_range_cancelled);
    picker
}

/// Shows the modal time picker route (WP-23-14, MAT-29).
///
/// Mirrors Flutter's `showTimePicker` (`time_picker.dart:3246`):
/// the given builder is forced into its modal presentation
/// ([`Md3TimePicker::modal`]), and `on_complete` fires exactly once
/// with `Some((hour, minute))` (24-hour values) on `OK` or `None`
/// on Cancel/barrier/Escape. Returns the picker entity.
#[must_use]
pub fn show_time_picker(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    picker: Md3TimePicker,
    on_complete: Md3TimePickerCompletion,
) -> Entity {
    let picker_entity = picker.modal(true).spawn(commands, parent, theme);
    commands
        .entity(picker_entity)
        .insert(Md3ShowTimeRoute {
            on_complete: Some(on_complete),
        })
        .observe(on_show_time_picked)
        .observe(on_show_time_cancelled);
    picker_entity
}
