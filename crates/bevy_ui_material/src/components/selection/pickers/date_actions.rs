//! Date-picker activation handlers: day taps, month/year paging,
//! mode toggles, typed-input commits, and confirm/cancel.
//!
//! Split from `date_visuals` (md-inputs WP-10) to keep both files
//! under the LOC limit; the repaint machinery stays in `date_visuals`
//! and these observers drive it through [`DatePickerVisuals::sync`].

use super::common::{
    DATE_PICKER_YEAR_PAGE_YEARS, Md3DateCancel, Md3DateChanged, Md3DatePickerCommitted,
    Md3PickerCancelled,
};
use super::date_state::{Md3DatePickerSelection, Md3DatePickerState, date_key, parse_date_text};
use super::date_visuals::{
    DatePickerVisuals, Md3DateConfirm, Md3DateDayCell, Md3DateModeToggle, Md3DateMonthStep,
    Md3DateYearCell, Md3DateYearToggle, Md3InputDateFormFieldState,
};
use super::dialog_host::{dismiss_picker_dialog, picker_hosted_by};
use crate::components::text_inputs::Md3TextFieldState;
use crate::components::text_inputs::labels::{Md3BuiltInLabel, md3_builtin_label};
use crate::core::events::{Activate, DismissReason, Md3Dismissed, Md3TextSubmitted};
use crate::foundations::theme::Md3Theme;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, ParamSet, Query, Res, ResMut};
use bevy::input_focus::InputFocus;
/// Why a typed date commit failed: unparsable text (format error) or a
/// parsed date the picker cannot select (invalid error).
///
/// The two map onto the state's `error_format_text` /
/// `error_invalid_text` overrides (WP-10/DP5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DateInputError {
    Format,
    Invalid,
}

/// Applies parsed date text to a picker state.
///
/// The date must parse (`parse_date_text`) and satisfy the picker's
/// constraints. The visible page follows a new start date, so a typed
/// date in another month rebuilds the grid.
///
/// Range pickers move the start date and drop an end that would
/// precede it. The end field (`is_end`) sets the range end and rejects
/// dates before the start.
///
/// Empty text is accepted only with `accept_empty_date`: it clears the
/// range end and is a no-op for single/start commits.
fn apply_date_text(
    state: &mut Md3DatePickerState,
    text: &str,
    is_end: bool,
) -> Result<(), DateInputError> {
    if text.trim().is_empty() {
        if !state.accept_empty_date {
            return Err(DateInputError::Format);
        }
        if is_end && let Md3DatePickerSelection::Range(_, end) = &mut state.selection {
            *end = None;
        }
        return Ok(());
    }
    let Some(date) = parse_date_text(text, &state.locale) else {
        return Err(DateInputError::Format);
    };
    if !state.is_date_enabled(date) {
        return Err(DateInputError::Invalid);
    }
    if is_end {
        match &mut state.selection {
            Md3DatePickerSelection::Range(start, end) => {
                if date_key(date) < date_key(*start) {
                    return Err(DateInputError::Invalid);
                }
                *end = Some(date);
            }
            Md3DatePickerSelection::Single(_) => return Err(DateInputError::Invalid),
        }
        return Ok(());
    }
    match &mut state.selection {
        Md3DatePickerSelection::Single(current) => *current = date,
        Md3DatePickerSelection::Range(start, end) => {
            *start = date;
            if end.is_some_and(|end| date_key(end) < date_key(date)) {
                *end = None;
            }
        }
    }
    state.visible_year = date.year;
    state.visible_month = date.month;
    Ok(())
}

/// Commits one modal-input text field, returning `false` when invalid.
///
/// Valid text clears the field error, normalizes the field to ISO text,
/// moves the picker selection, and repaints. Invalid text latches the
/// field error and leaves the picker state untouched.
///
/// The marker and digit state are read through the visuals' date-input
/// query, so observer systems never declare a second, conflicting query
/// over the same components.
pub(super) fn commit_date_input(
    entity: Entity,
    pickers: &mut Query<&mut Md3DatePickerState>,
    visuals: &mut DatePickerVisuals,
    theme: Option<&Md3Theme>,
    focus: Option<&mut InputFocus>,
    commands: &mut Commands,
) -> bool {
    let (picker, text, is_end) = {
        let Ok((_, marker, state)) = visuals.date_inputs.get(entity) else {
            return true;
        };
        (marker.picker, state.value.clone(), marker.is_end)
    };
    let (outcome, snapshot_state) = {
        let Ok(mut state) = pickers.get_mut(picker) else {
            return true;
        };
        let previous_selection = state.selection;
        let outcome = apply_date_text(&mut state, &text, is_end);
        let snapshot_state = (*state).clone();
        // A valid typed commit is a pending-selection change like a day
        // tap (`CalendarDatePicker.onDateChanged`); report it unless the
        // text named the already-selected date. `OK` still confirms
        // separately through `Md3DatePicked` in `on_date_confirmed`.
        if outcome.is_ok() && snapshot_state.selection != previous_selection {
            commands.trigger(Md3DateChanged {
                entity: picker,
                start: snapshot_state.selection.start(),
                end: snapshot_state.selection.end(),
            });
        }
        (outcome, snapshot_state)
    };
    if outcome.is_ok() {
        if let Ok((_, mut marker, mut field_state)) = visuals.date_inputs.get_mut(entity) {
            marker.invalid = false;
            field_state.value = if is_end {
                snapshot_state
                    .selection
                    .end()
                    .map_or_else(String::new, |end| {
                        format!("{:04}-{:02}-{:02}", end.year, end.month, end.day)
                    })
            } else {
                let start = snapshot_state.selection.start();
                format!("{:04}-{:02}-{:02}", start.year, start.month, start.day)
            };
            field_state.cursor = field_state.value.len();
            field_state.selection = None;
            field_state.error_text.clear();
            field_state.error_decoration = false;
        }
    } else if let Ok((_, mut marker, mut field_state)) = visuals.date_inputs.get_mut(entity) {
        marker.invalid = true;
        let fallback = md3_builtin_label(&snapshot_state.locale, Md3BuiltInLabel::InvalidDate);
        let error_text = match outcome {
            Err(DateInputError::Format) => snapshot_state
                .error_format_text
                .as_deref()
                .unwrap_or(fallback),
            Err(DateInputError::Invalid) => snapshot_state
                .error_invalid_text
                .as_deref()
                .unwrap_or(fallback),
            Ok(()) => fallback,
        };
        error_text.clone_into(&mut field_state.error_text);
        field_state.error_decoration = true;
    }
    visuals.sync(picker, &snapshot_state, theme, focus, commands);
    outcome.is_ok()
}

/// Commits the modal-input text field when it is submitted with `Enter`.
pub(super) fn on_date_input_submitted(
    submit: On<Md3TextSubmitted>,
    mut pickers: Query<&mut Md3DatePickerState>,
    mut visuals: DatePickerVisuals,
    theme: Option<Res<Md3Theme>>,
    mut focus: Option<ResMut<InputFocus>>,
    mut commands: Commands,
) {
    let _ = commit_date_input(
        submit.entity,
        &mut pickers,
        &mut visuals,
        theme.as_deref(),
        focus.as_deref_mut(),
        &mut commands,
    );
}

/// Validates an `Md3InputDatePickerFormField` on submit (WP-10/DP5).
///
/// It parses compact-first (`parse_date_text`) and, on failure, latches
/// the format/invalid error text. On success it stores the parsed date
/// in the marker and normalizes the field to the locale's compact text.
pub(super) fn on_input_date_form_submitted(
    submit: On<Md3TextSubmitted>,
    mut fields: Query<(&mut Md3InputDateFormFieldState, &mut Md3TextFieldState)>,
    theme: Option<Res<Md3Theme>>,
) {
    let Ok((mut marker, mut field_state)) = fields.get_mut(submit.entity) else {
        return;
    };
    let locale = theme
        .as_deref()
        .map_or_else(bevy_ui_foundation::date::Locale::default, |theme| {
            theme.locale.clone()
        });
    let text = field_state.value.clone();
    if text.trim().is_empty() && marker.accept_empty {
        marker.value = None;
        field_state.error_text.clear();
        field_state.error_decoration = false;
        return;
    }
    if let Some(date) = parse_date_text(&text, &locale) {
        marker.value = Some(date);
        field_state.value = date.to_civil_jiff().map_or_else(
            || format!("{:04}-{:02}-{:02}", date.year, date.month, date.day),
            |civil| bevy_ui_foundation::date::format_date_compact(civil, &locale),
        );
        field_state.cursor = field_state.value.len();
        field_state.selection = None;
        field_state.error_text.clear();
        field_state.error_decoration = false;
    } else {
        let fallback = md3_builtin_label(&locale, Md3BuiltInLabel::InvalidDate);
        marker
            .error_format_text
            .as_deref()
            .unwrap_or(fallback)
            .clone_into(&mut field_state.error_text);
        field_state.error_decoration = true;
    }
}

/// Selects a calendar day from a semantic [`Activate`] event.
///
/// Mirrors `CalendarDatePicker.onDateChanged`: tapping a day moves the
/// pending selection and reports it immediately through
/// [`Md3DateChanged`].
///
/// The `OK` action separately confirms the pending selection through
/// [`Md3DatePicked`](crate::core::events::Md3DatePicked), matching
/// Flutter's dialog returning a value only on confirmation.
///
/// A tap that does not change the selection (already-selected or
/// disabled day) emits nothing, like Flutter's `_handleDayChanged`
/// guard.
pub(super) fn on_date_day_activated(
    activate: On<Activate>,
    cells: Query<&Md3DateDayCell>,
    mut pickers: Query<&mut Md3DatePickerState>,
    mut visuals: DatePickerVisuals,
    theme: Option<Res<Md3Theme>>,
    mut focus: Option<ResMut<InputFocus>>,
    mut commands: Commands,
) {
    let Ok(cell) = cells.get(activate.entity) else {
        return;
    };
    let Ok(mut state) = pickers.get_mut(cell.picker) else {
        return;
    };
    if !state.is_date_enabled(cell.date) || !state.select(cell.date) {
        return;
    }
    let picker = cell.picker;
    let changed = Md3DateChanged {
        entity: picker,
        start: state.selection.start(),
        end: state.selection.end(),
    };
    visuals.sync(
        picker,
        &state,
        theme.as_deref(),
        focus.as_deref_mut(),
        &mut commands,
    );
    commands.trigger(changed);
}

/// Pages the calendar from a semantic [`Activate`] on a header chevron.
///
/// Mirrors Flutter's `_handlePreviousMonth`/`_handleNextMonth`: the visible
/// month moves by one and the six-week grid is rebuilt for the new page. The
/// arrows stop at the configured minimum and maximum months, like Flutter's
/// disabled buttons at `firstDate`/`lastDate`.
pub(super) fn on_date_month_step(
    activate: On<Activate>,
    steps: Query<&Md3DateMonthStep>,
    mut pickers: Query<&mut Md3DatePickerState>,
    mut visuals: DatePickerVisuals,
    theme: Option<Res<Md3Theme>>,
    mut focus: Option<ResMut<InputFocus>>,
    mut commands: Commands,
) {
    let Ok(step) = steps.get(activate.entity) else {
        return;
    };
    let Ok(mut state) = pickers.get_mut(step.picker) else {
        return;
    };
    if state.show_years && !state.input_active() {
        // Year grid: chevrons page decades (WP-10/DP3 simplified
        // paging instead of Flutter's scroll-swipe year list).
        if step.forward {
            if !state.can_next_decade() {
                return;
            }
            state.visible_year = state
                .decade_start()
                .saturating_add(DATE_PICKER_YEAR_PAGE_YEARS);
        } else {
            if !state.can_previous_decade() {
                return;
            }
            state.visible_year = state
                .decade_start()
                .saturating_sub(DATE_PICKER_YEAR_PAGE_YEARS);
        }
        state.clamp_visible_to_bounds();
    } else if step.forward {
        if !state.can_next_month() {
            return;
        }
        state.next_month();
    } else {
        if !state.can_previous_month() {
            return;
        }
        state.previous_month();
    }
    visuals.sync(
        step.picker,
        &state,
        theme.as_deref(),
        focus.as_deref_mut(),
        &mut commands,
    );
}

/// Flips the calendar/input presentation from the header toggle
/// (WP-10/DP3).
///
/// The toggle is available in both modal families since
/// WP-23-14/MAT-07. Toggling swaps the content subtree; leaving the year
/// grid clears it, and the sync rebuilds the content.
///
/// Fixed entry modes (`CalendarOnly`/`InputOnly`) never reach this
/// handler. Flutter asserts on the toggle attempt instead
/// (`date_picker.dart:529-532`); the guard below mirrors that by
/// ignoring the activation.
pub(super) fn on_date_mode_toggled(
    activate: On<Activate>,
    toggles: Query<&Md3DateModeToggle>,
    mut pickers: Query<&mut Md3DatePickerState>,
    mut visuals: DatePickerVisuals,
    theme: Option<Res<Md3Theme>>,
    mut focus: Option<ResMut<InputFocus>>,
    mut commands: Commands,
) {
    let Ok(toggle) = toggles.get(activate.entity) else {
        return;
    };
    let Ok(mut state) = pickers.get_mut(toggle.picker) else {
        return;
    };
    if !state.has_input_toggle() {
        return;
    }
    state.show_input = !state.show_input;
    state.show_years = false;
    visuals.sync(
        toggle.picker,
        &state,
        theme.as_deref(),
        focus.as_deref_mut(),
        &mut commands,
    );
}

/// Toggles the year grid from the header year button (WP-10/DP3).
pub(super) fn on_date_year_toggled(
    activate: On<Activate>,
    toggles: Query<&Md3DateYearToggle>,
    mut pickers: Query<&mut Md3DatePickerState>,
    mut visuals: DatePickerVisuals,
    theme: Option<Res<Md3Theme>>,
    mut focus: Option<ResMut<InputFocus>>,
    mut commands: Commands,
) {
    let Ok(toggle) = toggles.get(activate.entity) else {
        return;
    };
    let Ok(mut state) = pickers.get_mut(toggle.picker) else {
        return;
    };
    state.show_years = !state.show_years && !state.input_active();
    visuals.sync(
        toggle.picker,
        &state,
        theme.as_deref(),
        focus.as_deref_mut(),
        &mut commands,
    );
}

/// Selects a year from the year grid (WP-10/DP3): moves the visible
/// page to that year (same month) and returns to the day grid.
pub(super) fn on_date_year_picked(
    activate: On<Activate>,
    cells: Query<&Md3DateYearCell>,
    mut pickers: Query<&mut Md3DatePickerState>,
    mut visuals: DatePickerVisuals,
    theme: Option<Res<Md3Theme>>,
    mut focus: Option<ResMut<InputFocus>>,
    mut commands: Commands,
) {
    let Ok(cell) = cells.get(activate.entity) else {
        return;
    };
    let Ok(mut state) = pickers.get_mut(cell.picker) else {
        return;
    };
    state.visible_year = cell.year;
    state.show_years = false;
    state.clamp_visible_to_bounds();
    visuals.sync(
        cell.picker,
        &state,
        theme.as_deref(),
        focus.as_deref_mut(),
        &mut commands,
    );
}

/// Confirms the pending date selection from the `OK` action.
///
/// A modal-input field is committed first: valid typed text moves the
/// selection, invalid text latches its error and blocks the confirmation.
pub(super) fn on_date_confirmed(
    activate: On<Activate>,
    confirms: Query<&Md3DateConfirm>,
    mut picker_sets: ParamSet<(
        Query<&mut Md3DatePickerState>,
        Query<(&Md3DatePickerState, &mut Md3DatePickerCommitted)>,
    )>,
    mut visuals: DatePickerVisuals,
    theme: Option<Res<Md3Theme>>,
    mut focus: Option<ResMut<InputFocus>>,
    mut commands: Commands,
) {
    let Ok(confirm) = confirms.get(activate.entity) else {
        return;
    };
    let picker = confirm.picker;
    let inputs: Vec<Entity> = visuals
        .date_inputs
        .iter()
        .filter_map(|(entity, marker, _)| (marker.picker == picker).then_some(entity))
        .collect();
    for entity in inputs {
        let valid = {
            let mut pickers = picker_sets.p0();
            commit_date_input(
                entity,
                &mut pickers,
                &mut visuals,
                theme.as_deref(),
                focus.as_deref_mut(),
                &mut commands,
            )
        };
        if !valid {
            return;
        }
    }
    if let Ok((state, mut committed)) = picker_sets.p1().get_mut(picker) {
        // Range gating (WP-10/DP3): OK cannot confirm a partial range
        // (the action is also painted disabled by the sync).
        if state.range_incomplete() {
            return;
        }
        committed.selection = state.selection;
        committed.visible_year = state.visible_year;
        committed.visible_month = state.visible_month;
        commands.trigger(state.picked_event(picker));
        // WP-22-7: a modal presentation pops its hosting dialog after
        // reporting the pick (`Navigator.pop`, Flutter `_handleOk`).
        dismiss_picker_dialog(&mut commands, &visuals.hosts, picker);
    }
}

/// Restores the last confirmed date selection from the `Cancel` action.
///
/// Month paging and day taps mutate the pending state immediately, so the
/// cancel path has to write the snapshot back and repaint the calendar before
/// reporting [`Md3PickerCancelled`]. A modal presentation then pops its
/// hosting dialog (WP-22-7, Flutter `_handleCancel`).
pub(super) fn on_date_cancelled(
    activate: On<Activate>,
    cancels: Query<&Md3DateCancel>,
    mut pickers: Query<(&mut Md3DatePickerState, &mut Md3DatePickerCommitted)>,
    mut visuals: DatePickerVisuals,
    theme: Option<Res<Md3Theme>>,
    mut focus: Option<ResMut<InputFocus>>,
    mut commands: Commands,
) {
    let Ok(cancel) = cancels.get(activate.entity) else {
        return;
    };
    restore_date_picker(
        cancel.picker,
        &mut pickers,
        &mut visuals,
        theme.as_deref(),
        focus.as_deref_mut(),
        &mut commands,
    );
    dismiss_picker_dialog(&mut commands, &visuals.hosts, cancel.picker);
}

/// Writes the committed snapshot back into `picker`, repaints it, and
/// reports [`Md3PickerCancelled`].
///
/// Shared by the `Cancel` action and the modal barrier/Escape dismissal
/// below (WP-22-7): both pop the route with no value in Flutter.
fn restore_date_picker(
    picker: Entity,
    pickers: &mut Query<(&mut Md3DatePickerState, &mut Md3DatePickerCommitted)>,
    visuals: &mut DatePickerVisuals,
    theme: Option<&Md3Theme>,
    focus: Option<&mut InputFocus>,
    commands: &mut Commands,
) {
    let Ok((mut state, committed)) = pickers.get_mut(picker) else {
        return;
    };
    state.selection = committed.selection;
    state.visible_year = committed.visible_year;
    state.visible_month = committed.visible_month;
    let state = (*state).clone();
    visuals.sync(picker, &state, theme, focus, commands);
    commands.trigger(Md3PickerCancelled { entity: picker });
}

/// Restores the committed snapshot when the hosting dialog is dismissed
/// by a barrier tap, Escape, or programmatically (WP-22-7/F-09).
///
/// Registered on the dialog surface by the modal spawn; the
/// `Action`-reason dismissal already reported picked/cancelled through
/// the confirm/cancel handlers and must not replay the cancel.
pub(super) fn on_date_modal_dialog_dismissed(
    dismissed: On<Md3Dismissed>,
    mut pickers: Query<(&mut Md3DatePickerState, &mut Md3DatePickerCommitted)>,
    mut visuals: DatePickerVisuals,
    theme: Option<Res<Md3Theme>>,
    mut focus: Option<ResMut<InputFocus>>,
    mut commands: Commands,
) {
    if matches!(dismissed.reason, DismissReason::Action) {
        return;
    }
    let Some(picker) = picker_hosted_by(dismissed.entity, &visuals.hosts) else {
        return;
    };
    restore_date_picker(
        picker,
        &mut pickers,
        &mut visuals,
        theme.as_deref(),
        focus.as_deref_mut(),
        &mut commands,
    );
}
