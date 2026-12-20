//! Time-picker activation and pointer handlers.

use super::common::{Md3PickerCancelled, Md3TimeCancel, Md3TimePickerCommitted};
use super::dialog_host::{dismiss_picker_dialog, picker_hosted_by};
use super::time_state::{Md3TimePickerField, Md3TimePickerState};
use super::time_visuals::{
    Md3PeriodButton, Md3PeriodSegment, Md3TimeConfirm, Md3TimeDial, Md3TimeDialDigit,
    Md3TimeDialDragging, Md3TimeDialLayout, Md3TimeFieldButton, Md3TimeInputField,
    Md3TimeModeToggle, TimePickerVisuals,
};
use crate::components::text_inputs::Md3TextFieldState;
use crate::components::text_inputs::labels::{Md3BuiltInLabel, md3_builtin_label};
use crate::core::events::{Activate, DismissReason, Md3Dismissed, Md3TextSubmitted};
use crate::foundations::theme::Md3Theme;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::observer::On;
use bevy::ecs::query::With;
use bevy::ecs::system::ParamSet;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::math::Vec2;
use bevy::picking::events::{PointerClick, PointerDrag, PointerDragEnd};
use bevy::time::Time;
use bevy::ui::{ComputedNode, UiGlobalTransform};
use bevy_ui_foundation::MAX_ANCESTOR_WALK;
use bevy_ui_foundation::date::Locale;

/// Sets the hour or minute from a semantic [`Activate`] on a dial marker.
///
/// The 12-hour hero ring reports `1..=12`; the picker keeps the current AM/PM
/// half so selecting `11` while PM produces `23`, matching Flutter's
/// `_TimePickerDial` (`time_picker.dart`). The minute ring reports the five
/// minute markers `00..=55`.
pub(super) fn on_time_dial_digit_activated(
    activate: On<Activate>,
    digits: Query<&Md3TimeDialDigit>,
    mut pickers: Query<&mut Md3TimePickerState>,
    mut visuals: TimePickerVisuals,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    let Ok(digit) = digits.get(activate.entity) else {
        return;
    };
    let Ok(mut state) = pickers.get_mut(digit.picker) else {
        return;
    };
    if state.disabled {
        return;
    }
    if digit.field.is_hour() {
        let hour = if state.use_24h {
            digit.value
        } else {
            let pm = state.is_pm();
            match digit.value {
                12 if pm => 12,
                12 => 0,
                0..=11 if pm => digit.value + 12,
                other => other % 12,
            }
        };
        let _ = state.set_hour(hour);
        // WP-11/TP4: picking the hour advances to the minute ring.
        let _ = state.set_field(Md3TimePickerField::Minute);
    } else {
        let _ = state.set_minute(digit.value);
    }
    visuals.sync(digit.picker, *state, theme.as_deref(), &mut commands);
}

/// Switches the dial ring when the user clicks the `HH` or `MM` headline field.
pub(super) fn on_time_field_activated(
    activate: On<Activate>,
    buttons: Query<&Md3TimeFieldButton>,
    mut pickers: Query<&mut Md3TimePickerState>,
    mut visuals: TimePickerVisuals,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    let Ok(button) = buttons.get(activate.entity) else {
        return;
    };
    let Ok(mut state) = pickers.get_mut(button.picker) else {
        return;
    };
    if state.disabled {
        return;
    }
    let _ = state.set_field(button.field);
    visuals.sync(button.picker, *state, theme.as_deref(), &mut commands);
}

/// Switches between the dial and input presentations from the header
/// toggle (md-inputs WP-11/TP2): only `Dial`/`Input` modes toggle;
/// the sync rebuilds the content body.
pub(super) fn on_time_mode_toggled(
    activate: On<Activate>,
    toggles: Query<&Md3TimeModeToggle>,
    mut pickers: Query<&mut Md3TimePickerState>,
    mut visuals: TimePickerVisuals,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    use super::time_state::Md3TimePickerMode;
    let Ok(toggle) = toggles.get(activate.entity) else {
        return;
    };
    let Ok(mut state) = pickers.get_mut(toggle.picker) else {
        return;
    };
    if state.disabled || !state.mode.is_toggleable() {
        return;
    }
    state.mode = if state.input_active() {
        Md3TimePickerMode::Dial
    } else {
        Md3TimePickerMode::Input
    };
    visuals.sync(toggle.picker, *state, theme.as_deref(), &mut commands);
}

/// Flips `AM`/`PM` when the user clicks the day-period badge.
pub(super) fn on_time_period_activated(
    activate: On<Activate>,
    buttons: Query<&Md3PeriodButton>,
    mut pickers: Query<&mut Md3TimePickerState>,
    mut visuals: TimePickerVisuals,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    let Ok(button) = buttons.get(activate.entity) else {
        return;
    };
    let Ok(mut state) = pickers.get_mut(button.picker) else {
        return;
    };
    if state.disabled {
        return;
    }
    let _ = state.toggle_period();
    visuals.sync(button.picker, *state, theme.as_deref(), &mut commands);
}

/// Sets the day period from one half of the landscape segmented control.
///
/// Flutter's `_AmPmButton` calls `_setAm`/`_setPm`, which no-op when the
/// period already matches (`time_picker.dart:585-605`); only a mismatched
/// segment flips the hour.
pub(super) fn on_time_period_segment_activated(
    activate: On<Activate>,
    segments: Query<&Md3PeriodSegment>,
    mut pickers: Query<&mut Md3TimePickerState>,
    mut visuals: TimePickerVisuals,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    let Ok(segment) = segments.get(activate.entity) else {
        return;
    };
    let Ok(mut state) = pickers.get_mut(segment.picker) else {
        return;
    };
    if state.disabled {
        return;
    }
    if state.is_pm() != segment.pm {
        let _ = state.toggle_period();
    }
    visuals.sync(segment.picker, *state, theme.as_deref(), &mut commands);
}

/// Commits one input-mode time field, returning `false` when invalid.
///
/// The field's typed digits are parsed against the picker's mode: hours
/// accept `0..=23` in 24-hour mode and `1..=12` in 12-hour mode (converted
/// with the current day period), minutes accept `0..=59`. A valid commit
/// clears the field error, normalizes its text to two digits, updates the
/// picker state, and repaints. An invalid commit latches the field's
/// error state and leaves the picker state untouched. The marker and
/// digit state are read through the visuals' input-box query so observer
/// systems never declare a second, conflicting query over the same
/// components.
pub(super) fn commit_time_input_field(
    entity: Entity,
    pickers: &mut Query<&mut Md3TimePickerState>,
    visuals: &mut TimePickerVisuals,
    theme: Option<&Md3Theme>,
    focus: Option<&mut InputFocus>,
    commands: &mut Commands,
) -> bool {
    let (picker, field_kind, text) = {
        let Ok((_, marker, state, ..)) = visuals.input_boxes.get(entity) else {
            return true;
        };
        (marker.picker, marker.field, state.value.clone())
    };
    let Ok(mut picker_state) = pickers.get_mut(picker) else {
        return true;
    };
    if picker_state.disabled {
        return true;
    }
    let picker_snapshot = *picker_state;
    let trimmed = text.trim();
    let parsed: Option<u16> = (!trimmed.is_empty()
        && trimmed.bytes().all(|byte| byte.is_ascii_digit()))
    .then(|| trimmed.parse().ok())
    .flatten();
    let valid = parsed.filter(|value| match field_kind {
        Md3TimePickerField::Hour if picker_snapshot.use_24h => *value <= 23,
        Md3TimePickerField::Hour => (1..=12).contains(value),
        Md3TimePickerField::Minute => *value <= 59,
    });
    if let Some(value) = valid {
        if let Ok((_, mut marker, mut state, ..)) = visuals.input_boxes.get_mut(entity) {
            marker.invalid = false;
            state.error_text.clear();
            state.error_decoration = false;
            state.value = format!("{value:02}");
            state.cursor = state.value.len();
            state.selection = None;
        }
        match field_kind {
            Md3TimePickerField::Hour => {
                let hour = if picker_snapshot.use_24h {
                    u8::try_from(value).unwrap_or_default()
                } else {
                    let raw = u8::try_from(value).unwrap_or_default();
                    let pm = picker_snapshot.is_pm();
                    match raw {
                        12 if pm => 12,
                        12 => 0,
                        hour if pm => hour.saturating_add(12),
                        hour => hour,
                    }
                };
                let _ = picker_state.set_hour(hour);
            }
            Md3TimePickerField::Minute => {
                let _ = picker_state.set_minute(u8::try_from(value).unwrap_or_default());
            }
        }
        let applied = *picker_state;
        visuals.sync(picker, applied, theme, commands);
        // WP-11/TP4: a valid hour commit advances focus to the minute
        // box (the typing auto-advance in the frame system reaches
        // this same state through its own two-digit check).
        if field_kind.is_hour()
            && let Some(focus) = focus
        {
            let minute_box = visuals
                .input_boxes
                .iter()
                .find_map(|(box_entity, marker, ..)| {
                    (marker.picker == picker && marker.field == Md3TimePickerField::Minute)
                        .then_some(box_entity)
                });
            if let Some(box_entity) = minute_box {
                focus.set(box_entity, FocusCause::Navigated);
            }
        }
        true
    } else {
        if let Ok((_, mut marker, mut state, ..)) = visuals.input_boxes.get_mut(entity) {
            marker.invalid = true;
            let locale = theme.map_or_else(Locale::default, |theme| theme.locale.clone());
            md3_builtin_label(&locale, Md3BuiltInLabel::InvalidTime)
                .clone_into(&mut state.error_text);
            state.error_decoration = true;
        }
        visuals.sync(picker, picker_snapshot, theme, commands);
        false
    }
}

/// Commits an input field when its text is submitted with `Enter`.
pub(super) fn on_time_input_submitted(
    submit: On<Md3TextSubmitted>,
    mut pickers: Query<&mut Md3TimePickerState>,
    mut visuals: TimePickerVisuals,
    theme: Option<Res<Md3Theme>>,
    mut focus: Option<ResMut<InputFocus>>,
    mut commands: Commands,
) {
    let _ = commit_time_input_field(
        submit.entity,
        &mut pickers,
        &mut visuals,
        theme.as_deref(),
        focus.as_deref_mut(),
        &mut commands,
    );
}

/// Focuses an input field's text when the box is clicked, selecting its
/// digits so typing replaces them.
pub(super) fn on_time_input_clicked(
    click: On<PointerClick>,
    mut focus: Option<ResMut<InputFocus>>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    markers: Query<&Md3TimeInputField>,
    mut fields: Query<&mut Md3TextFieldState>,
    pickers: Query<&Md3TimePickerState>,
) {
    let mut current = Some(click.original_event_target());
    let mut box_entity = None;
    for _ in 0..MAX_ANCESTOR_WALK {
        let Some(entity) = current else { break };
        if markers.contains(entity) {
            box_entity = Some(entity);
            break;
        }
        current = parents.get(entity).ok().map(ChildOf::parent);
    }
    let Some(box_entity) = box_entity else {
        return;
    };
    let Ok(marker) = markers.get(box_entity) else {
        return;
    };
    if pickers.get(marker.picker).is_ok_and(|state| state.disabled) {
        return;
    }
    if let Some(focus) = focus.as_mut()
        && let Ok(kids) = children.get(box_entity)
        && let Some(text) = kids.iter().next().copied()
    {
        focus.set(text, FocusCause::Pressed);
    }
    if let Ok(mut state) = fields.get_mut(box_entity) {
        state.select_all();
    }
}

/// Picks an hour or minute from a pointer position on the dial surface.
/// Resolves the dial that owns `entity`, walking up from a child marker.
///
/// Bevy dispatches `PointerDrag` to the entity where the press started, so a
/// drag that begins on a digit reports the digit. Flutter's dial reacts to a
/// drag anywhere on the clock face, including its labels, so the handler walks
/// up to the enclosing [`Md3TimeDial`] before applying the pointer position.
pub(super) fn owning_dial(
    entity: Entity,
    parents: &Query<&ChildOf>,
    dials: &Query<(
        &Md3TimeDial,
        &Md3TimeDialLayout,
        &ComputedNode,
        &UiGlobalTransform,
    )>,
) -> Option<Entity> {
    let mut current = entity;
    for _ in 0..MAX_ANCESTOR_WALK {
        if dials.contains(current) {
            return Some(current);
        }
        current = parents.get(current).ok()?.parent();
    }
    None
}

pub(super) fn apply_dial_pointer(
    dial_entity: Entity,
    position: Vec2,
    round_to_five: bool,
    advance_on_hour_pick: bool,
    dials: &Query<(
        &Md3TimeDial,
        &Md3TimeDialLayout,
        &ComputedNode,
        &UiGlobalTransform,
    )>,
    parents: &Query<&ChildOf>,
    pickers: &mut Query<&mut Md3TimePickerState>,
    visuals: &mut TimePickerVisuals,
    theme: Option<&Md3Theme>,
    commands: &mut Commands,
) {
    let Some(dial_entity) = owning_dial(dial_entity, parents, dials) else {
        return;
    };
    let Ok((dial, layout, node, transform)) = dials.get(dial_entity) else {
        return;
    };
    let Ok(mut state) = pickers.get_mut(dial.picker) else {
        return;
    };
    // The dial diameter is known at spawn (layout DP sizes), so a tap that
    // lands before the first layout pass must not be dropped on a
    // zero/stale `ComputedNode` size. Pointer positions are logical; the
    // global transform works in physical pixels, so convert with the
    // node's inverse scale factor (1.0 before the first layout) and map
    // through the inverse transform, which yields the dial-local offset
    // from the dial centre in logical dp.
    if state.disabled || layout.diameter_dp <= 0.0 {
        return;
    }
    let inverse_scale = if node.inverse_scale_factor > 0.0 {
        node.inverse_scale_factor
    } else {
        1.0
    };
    let Some(inverse) = transform.try_inverse() else {
        return;
    };
    let offset = inverse.transform_point2(position / inverse_scale) * inverse_scale;
    let was_hour = state.active_field.is_hour();
    let picked = state.pick_dial_point(offset.x, offset.y, round_to_five);
    // WP-11/TP4: a tap that picks the hour advances to the minute ring
    // (drags advance on release instead, in `on_time_dial_drag_ended`).
    let advanced = advance_on_hour_pick && was_hour && picked;
    if advanced {
        let _ = state.set_field(Md3TimePickerField::Minute);
    }
    if picked || advanced {
        visuals.sync(dial.picker, *state, theme, commands);
    }
}

/// Applies a tap anywhere on the dial, rounding minutes to a five-minute mark.
pub(super) fn on_time_dial_clicked(
    click: On<PointerClick>,
    digits: Query<(), With<Md3TimeDialDigit>>,
    dragging: Query<(), With<Md3TimeDialDragging>>,
    dials: Query<(
        &Md3TimeDial,
        &Md3TimeDialLayout,
        &ComputedNode,
        &UiGlobalTransform,
    )>,
    parents: Query<&ChildOf>,
    mut pickers: Query<&mut Md3TimePickerState>,
    mut visuals: TimePickerVisuals,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    // A click on a ring marker is handled by the marker's own `Activate`
    // observer, which knows the exact digit. Do not re-derive the value from
    // the pointer angle, or a tap on the edge of a label could round to the
    // neighbouring minute.
    if digits.contains(click.entity) {
        return;
    }
    // A pointer that is (or was just) dragging must not be re-rounded like a
    // fresh tap; `on_time_dial_drag_ended` clears the marker.
    let Some(dial) = owning_dial(click.entity, &parents, &dials) else {
        return;
    };
    if dragging.contains(dial) {
        return;
    }
    apply_dial_pointer(
        dial,
        click.pointer.position,
        true,
        true,
        &dials,
        &parents,
        &mut pickers,
        &mut visuals,
        theme.as_deref(),
        &mut commands,
    );
}

/// Applies a drag on the dial, keeping the exact minute the pointer points at.
pub(super) fn on_time_dial_dragged(
    drag: On<PointerDrag>,
    dials: Query<(
        &Md3TimeDial,
        &Md3TimeDialLayout,
        &ComputedNode,
        &UiGlobalTransform,
    )>,
    parents: Query<&ChildOf>,
    mut pickers: Query<&mut Md3TimePickerState>,
    mut visuals: TimePickerVisuals,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    if let Some(dial) = owning_dial(drag.entity, &parents, &dials) {
        commands.entity(dial).insert(Md3TimeDialDragging);
    }
    apply_dial_pointer(
        drag.entity,
        drag.pointer.position,
        false,
        false,
        &dials,
        &parents,
        &mut pickers,
        &mut visuals,
        theme.as_deref(),
        &mut commands,
    );
}

/// Clears the in-flight drag marker once the gesture ends, advancing
/// an hour drag to the minute ring (WP-11/TP4 hour auto-advance).
pub(super) fn on_time_dial_drag_ended(
    drag: On<PointerDragEnd>,
    dials: Query<(
        &Md3TimeDial,
        &Md3TimeDialLayout,
        &ComputedNode,
        &UiGlobalTransform,
    )>,
    parents: Query<&ChildOf>,
    mut pickers: Query<&mut Md3TimePickerState>,
    mut visuals: TimePickerVisuals,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    let Some(dial) = owning_dial(drag.entity, &parents, &dials) else {
        return;
    };
    commands.entity(dial).remove::<Md3TimeDialDragging>();
    let Ok((dial_marker, ..)) = dials.get(dial) else {
        return;
    };
    let picker = dial_marker.picker;
    let Ok(mut state) = pickers.get_mut(picker) else {
        return;
    };
    if state.disabled || !state.active_field.is_hour() || !state.value_set {
        return;
    }
    let _ = state.set_field(Md3TimePickerField::Minute);
    visuals.sync(picker, *state, theme.as_deref(), &mut commands);
}

/// Confirms the pending time selection from the `OK` action.
///
/// Input-mode fields are committed first: a valid typed value updates the
/// picker, an invalid one latches its error state and blocks the
/// confirmation (no `Md3TimePicked`) until the digits are fixed.
pub(super) fn on_time_confirmed(
    activate: On<Activate>,
    confirms: Query<&Md3TimeConfirm>,
    mut picker_sets: ParamSet<(
        Query<&mut Md3TimePickerState>,
        Query<(&Md3TimePickerState, &mut Md3TimePickerCommitted)>,
    )>,
    mut visuals: TimePickerVisuals,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    let Ok(confirm) = confirms.get(activate.entity) else {
        return;
    };
    let picker = confirm.picker;
    // A direct `Activate` bypasses `InteractionDisabled`; a disabled picker
    // therefore has to reject the confirmation itself.
    let disabled = picker_sets
        .p0()
        .get(picker)
        .map_or(true, |state| state.disabled);
    if disabled {
        return;
    }
    let boxes: Vec<Entity> = visuals
        .input_boxes
        .iter()
        .filter_map(|(entity, marker, ..)| (marker.picker == picker).then_some(entity))
        .collect();
    for entity in boxes {
        let valid = {
            let mut pickers = picker_sets.p0();
            commit_time_input_field(
                entity,
                &mut pickers,
                &mut visuals,
                theme.as_deref(),
                None,
                &mut commands,
            )
        };
        if !valid {
            return;
        }
    }
    if let Ok((state, mut committed)) = picker_sets.p1().get_mut(picker) {
        committed.hour = state.hour;
        committed.minute = state.minute;
        committed.value_set = state.value_set;
        commands.trigger(state.picked_event(picker));
        // WP-22-7: a modal presentation pops its hosting dialog after
        // reporting the pick (`Navigator.pop`, Flutter `_handleOk`).
        dismiss_picker_dialog(&mut commands, &visuals.hosts, picker);
    }
}

/// Restores the last confirmed time from the `Cancel` action.
///
/// Input-mode fields are reset to the restored digits and their errors
/// cleared, so uncommitted typing never survives a cancel. A modal
/// presentation then pops its hosting dialog (WP-22-7, Flutter
/// `_handleCancel`).
pub(super) fn on_time_cancelled(
    activate: On<Activate>,
    cancels: Query<&Md3TimeCancel>,
    mut pickers: Query<(&mut Md3TimePickerState, &mut Md3TimePickerCommitted)>,
    mut visuals: TimePickerVisuals,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    let Ok(cancel) = cancels.get(activate.entity) else {
        return;
    };
    restore_time_picker(
        cancel.picker,
        &mut pickers,
        &mut visuals,
        theme.as_deref(),
        &mut commands,
    );
    dismiss_picker_dialog(&mut commands, &visuals.hosts, cancel.picker);
}

/// Writes the committed snapshot back into `picker`, resets its input
/// fields, repaints it, and reports [`Md3PickerCancelled`]. Shared by
/// the `Cancel` action and the modal barrier/Escape dismissal below
/// (WP-22-7): both pop the route with no value in Flutter.
fn restore_time_picker(
    picker: Entity,
    pickers: &mut Query<(&mut Md3TimePickerState, &mut Md3TimePickerCommitted)>,
    visuals: &mut TimePickerVisuals,
    theme: Option<&Md3Theme>,
    commands: &mut Commands,
) {
    let Ok((mut state, committed)) = pickers.get_mut(picker) else {
        return;
    };
    if state.disabled {
        return;
    }
    state.hour = committed.hour;
    state.minute = committed.minute;
    state.value_set = committed.value_set;
    state.active_field = Md3TimePickerField::Hour;
    let restored = *state;
    let boxes: Vec<(Entity, Md3TimePickerField)> = visuals
        .input_boxes
        .iter()
        .filter_map(|(entity, marker, ..)| {
            (marker.picker == picker).then_some((entity, marker.field))
        })
        .collect();
    for (entity, field_kind) in boxes {
        let value = match field_kind {
            Md3TimePickerField::Hour if !restored.use_24h => restored.display_hour(),
            Md3TimePickerField::Hour => restored.hour,
            Md3TimePickerField::Minute => restored.minute,
        };
        if let Ok((_, mut marker, mut field_state, ..)) = visuals.input_boxes.get_mut(entity) {
            marker.invalid = false;
            field_state.value = if restored.value_set {
                format!("{value:02}")
            } else {
                String::new()
            };
            field_state.cursor = field_state.value.len();
            field_state.selection = None;
            field_state.error_text.clear();
            field_state.error_decoration = false;
        }
    }
    visuals.sync(picker, restored, theme, commands);
    commands.trigger(Md3PickerCancelled { entity: picker });
}

/// Restores the committed snapshot when the hosting dialog is dismissed
/// by a barrier tap, Escape, or programmatically (WP-22-7/F-09).
///
/// Registered on the dialog surface by the modal spawn; the
/// `Action`-reason dismissal already reported picked/cancelled through
/// the confirm/cancel handlers and must not replay the cancel.
pub(super) fn on_time_modal_dialog_dismissed(
    dismissed: On<Md3Dismissed>,
    mut pickers: Query<(&mut Md3TimePickerState, &mut Md3TimePickerCommitted)>,
    mut visuals: TimePickerVisuals,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    if matches!(dismissed.reason, DismissReason::Action) {
        return;
    }
    let Some(picker) = picker_hosted_by(dismissed.entity, &visuals.hosts) else {
        return;
    };
    restore_time_picker(
        picker,
        &mut pickers,
        &mut visuals,
        theme.as_deref(),
        &mut commands,
    );
}

/// Repaints dial and input pickers whose state changed after spawning,
/// applies arrow-key increments while a picker control is focused
/// (WP-11/TP5), and auto-advances the input hour box to the minute
/// box after two valid digits (WP-11/TP4).
///
/// The sweep visits every picker (pickers are few and the sync's
/// snapshot gate early-outs), so arrow/auto-advance edges that change
/// no state by themselves still repaint exactly once.
#[allow(
    clippy::too_many_arguments,
    reason = "Bevy system parameters are injected, not called; each is an independent optional resource/query the frame sweep needs"
)]
#[allow(
    clippy::too_many_lines,
    reason = "cohesive frame sweep: arrow increments, typing auto-advance, repaint, and animation advance"
)]
pub(in crate::components::selection) fn sync_time_picker_visuals_system(
    time: Option<Res<Time>>,
    keys: Option<Res<bevy::input::ButtonInput<bevy::input::keyboard::KeyCode>>>,
    mut pickers: Query<(Entity, &mut Md3TimePickerState)>,
    mut visuals: TimePickerVisuals,
    theme: Option<Res<Md3Theme>>,
    mut focus: Option<ResMut<InputFocus>>,
    mut commands: Commands,
) {
    use bevy::input::keyboard::KeyCode;
    for (picker, mut state) in &mut pickers {
        // Arrow increments (TP5): Up/Right +1, Down/Left −1 on the
        // active field, wrapping through the state increments
        // (60 for minutes, 24 for hours in 24-hour space, which is
        // the 12-hour display cycle in 12-hour mode). Only fires
        // while focus sits on one of this picker's controls.
        if let (Some(keys), Some(focus)) = (keys.as_deref(), focus.as_deref())
            && let Some(focused) = focus.get()
            && !state.disabled
        {
            let owned = visuals
                .digits
                .get(focused)
                .is_ok_and(|(_, digit, ..)| digit.picker == picker)
                || visuals
                    .fields
                    .get(focused)
                    .is_ok_and(|(_, button, ..)| button.picker == picker)
                || visuals
                    .input_boxes
                    .get(focused)
                    .is_ok_and(|(_, marker, ..)| marker.picker == picker);
            if owned {
                let step = if keys.just_pressed(KeyCode::ArrowUp)
                    || keys.just_pressed(KeyCode::ArrowRight)
                {
                    1_i32
                } else if keys.just_pressed(KeyCode::ArrowDown)
                    || keys.just_pressed(KeyCode::ArrowLeft)
                {
                    -1_i32
                } else {
                    0
                };
                if step != 0 {
                    match state.active_field {
                        Md3TimePickerField::Hour if step > 0 => {
                            let _ = state.increment_hour();
                        }
                        Md3TimePickerField::Hour => {
                            let _ = state.decrement_hour();
                        }
                        Md3TimePickerField::Minute if step > 0 => {
                            let _ = state.increment_minute();
                        }
                        Md3TimePickerField::Minute => {
                            let _ = state.decrement_minute();
                        }
                    }
                }
            }
        }

        // Two-digit hour auto-advance (TP4): while the hour box is
        // focused and holds two valid digits, commit them and move
        // focus to the minute box.
        let mut advance_focus_to_minute = false;
        if let Some(focused) = focus.as_deref().and_then(InputFocus::get)
            && !state.disabled
            && state.input_active()
            && let Ok((_, marker, field_state, ..)) = visuals.input_boxes.get(focused)
            && marker.picker == picker
            && marker.field.is_hour()
            && !marker.invalid
        {
            let text = field_state.value.clone();
            let trimmed = text.trim();
            let parsed: Option<u16> = (trimmed.len() == 2
                && trimmed.bytes().all(|byte| byte.is_ascii_digit()))
            .then(|| trimmed.parse().ok())
            .flatten();
            let valid_hour = parsed.filter(|value| {
                if state.use_24h {
                    *value <= 23
                } else {
                    (1..=12).contains(value)
                }
            });
            if let Some(value) = valid_hour {
                let hour = if state.use_24h {
                    u8::try_from(value).unwrap_or_default()
                } else {
                    let raw = u8::try_from(value).unwrap_or_default();
                    let pm = state.is_pm();
                    match raw {
                        12 if pm => 12,
                        12 => 0,
                        hour if pm => hour.saturating_add(12),
                        hour => hour,
                    }
                };
                let _ = state.set_hour(hour);
                advance_focus_to_minute = true;
            }
        }

        visuals.sync(picker, *state, theme.as_deref(), &mut commands);

        if advance_focus_to_minute && let Some(focus) = focus.as_deref_mut() {
            let minute_box = visuals.input_boxes.iter().find_map(|(entity, marker, ..)| {
                (marker.picker == picker && marker.field == Md3TimePickerField::Minute)
                    .then_some(entity)
            });
            if let Some(entity) = minute_box {
                focus.set(entity, FocusCause::Navigated);
            }
        }
    }
    let dt_secs = time.as_deref().map_or(0.0, Time::delta_secs);
    let reduced_motion = theme.as_deref().is_some_and(|theme| theme.reduced_motion);
    visuals.advance_hands(dt_secs, reduced_motion);
    visuals.advance_containers(dt_secs, reduced_motion);
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::expect_used,
        reason = "test fixtures assert on spawned entities"
    )]
    use super::super::time_builder::Md3TimePicker;
    use super::super::time_state::{Md3TimePickerField, Md3TimePickerMode, Md3TimePickerState};
    use super::super::time_visuals::{Md3TimeDialDigit, Md3TimeInputField};
    use crate::Md3Plugin;
    use crate::components::text_inputs::Md3TextFieldState;
    use crate::core::events::Md3TextSubmitted;
    use crate::foundations::theme::Md3Theme;
    use bevy::app::App;
    use bevy::ecs::entity::Entity;
    use bevy::prelude::MinimalPlugins;

    fn test_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(Md3Plugin);
        app
    }

    fn spawn_picker(app: &mut App, picker: Md3TimePicker) -> Entity {
        let parent = app.world_mut().spawn_empty().id();
        let theme = Md3Theme::default();
        let mut commands = app.world_mut().commands();
        picker.spawn(&mut commands, parent, &theme)
    }

    fn descendants(app: &App, root: Entity) -> Vec<Entity> {
        let mut found = Vec::new();
        let mut stack = vec![root];
        while let Some(entity) = stack.pop() {
            if let Some(children) = app.world().get::<bevy::ecs::hierarchy::Children>(entity) {
                for child in children.iter().copied() {
                    found.push(child);
                    stack.push(child);
                }
            }
        }
        found
    }

    fn input_box(app: &App, picker: Entity, field: Md3TimePickerField) -> Entity {
        descendants(app, picker)
            .into_iter()
            .find(|entity| {
                app.world()
                    .get::<Md3TimeInputField>(*entity)
                    .is_some_and(|marker| marker.field == field)
            })
            .expect("input box")
    }

    fn submit_box(app: &mut App, picker: Entity, field: Md3TimePickerField, text: &str) {
        let editor = input_box(app, picker, field);
        {
            let mut state = app
                .world_mut()
                .get_mut::<Md3TextFieldState>(editor)
                .expect("field state");
            state.value = text.to_owned();
            state.cursor = state.value.len();
            state.selection = None;
        }
        app.world_mut().trigger(Md3TextSubmitted {
            entity: editor,
            value: text.to_owned(),
        });
        app.update();
        let _ = picker;
    }

    #[test]
    fn time_input_commit_validates_and_applies_digits() {
        let mut app = test_app();
        let picker = spawn_picker(
            &mut app,
            Md3TimePicker::new(15, 30, false).mode(Md3TimePickerMode::Input),
        );
        app.update();

        // Out-of-range hour: error latches, picker state untouched.
        submit_box(&mut app, picker, Md3TimePickerField::Hour, "99");
        let state = app
            .world()
            .get::<Md3TimePickerState>(picker)
            .expect("picker state");
        assert_eq!(state.hour, 15);
        let editor = input_box(&app, picker, Md3TimePickerField::Hour);
        let marker = app
            .world()
            .get::<Md3TimeInputField>(editor)
            .expect("marker");
        assert!(marker.invalid);
        let field_state = app
            .world()
            .get::<Md3TextFieldState>(editor)
            .expect("field state");
        assert_ne!(field_state.error_text.as_str(), "");

        // Valid 12-hour value applies with the PM period and normalizes.
        submit_box(&mut app, picker, Md3TimePickerField::Hour, "11");
        let state = app
            .world()
            .get::<Md3TimePickerState>(picker)
            .expect("picker state");
        assert_eq!(state.hour, 23);
        let marker = app
            .world()
            .get::<Md3TimeInputField>(editor)
            .expect("marker");
        assert!(!marker.invalid);

        submit_box(&mut app, picker, Md3TimePickerField::Minute, "5");
        let state = app
            .world()
            .get::<Md3TimePickerState>(picker)
            .expect("picker state");
        assert_eq!(state.minute, 5);
    }

    #[test]
    fn time_scroll_mode_presents_the_dial_not_text_boxes() {
        let mut app = test_app();
        let picker = spawn_picker(
            &mut app,
            Md3TimePicker::new(9, 0, true).mode(Md3TimePickerMode::Scroll),
        );
        app.update();
        let all = descendants(&app, picker);
        assert!(
            all.iter()
                .any(|entity| app.world().get::<Md3TimeDialDigit>(*entity).is_some()),
            "scroll mode should present dial digits"
        );
        assert!(
            all.iter()
                .all(|entity| app.world().get::<Md3TimeInputField>(*entity).is_none()),
            "scroll mode should not present text boxes"
        );
        // The dialog root itself is not a button.
        assert!(
            app.world()
                .get::<bevy::ui_widgets::Button>(picker)
                .is_none()
        );
    }
}
