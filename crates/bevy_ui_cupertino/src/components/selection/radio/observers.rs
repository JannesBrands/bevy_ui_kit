//! Radio observers: semantic activation, Bevy `ValueChange<Entity>`
//! proposals, arrow keys on a focused item, and the `toggleable`
//! deselect paths for pointer clicks and `Space`/`Enter`.

use super::super::shared::PartVisuals;
use super::group::{CupertinoRadioGroup, CupertinoRadioGroupState, CupertinoRadioGroupTracker};
use super::paint::{apply_cupertino_radio_selection, paint_radio};
use super::state::CupertinoRadioState;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::observer::On;
use bevy::ecs::query::Has;
use bevy::ecs::system::{Commands, Query, ResMut};
use bevy::input::ButtonState;
use bevy::input::keyboard::{KeyCode, KeyboardInput};
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus};
use bevy::picking::events::{PointerCancel, PointerClick, PointerPress, PointerRelease};
use bevy::picking::pointer::PointerButton;
use bevy::ui::Checked;
use bevy::ui_widgets::{Activate, ValueChange};
use bevy_ui_foundation::ControlledSync;

/// Clears the selection of a toggleable radio that was activated
/// while already selected (Flutter's `toggleable`,
/// `radio.dart:183` + `toggleable.dart:242-255`): a grouped radio
/// applies selection `None` (no [`CupertinoRadioChanged`] carries the
/// cleared, valueless selection); a hand-built state-only radio
/// without a group marker simply deselects itself.
#[allow(
    clippy::too_many_arguments,
    reason = "observer resolution queries for group, members, and parts"
)]
fn clear_toggleable_radio(
    entity: Entity,
    marker: Option<CupertinoRadioGroup>,
    radios: &mut Query<(
        Entity,
        &mut CupertinoRadioState,
        &Children,
        Option<&CupertinoRadioGroup>,
    )>,
    groups: Query<&mut CupertinoRadioGroupState>,
    syncs: Query<(
        &mut ControlledSync<Option<u32>>,
        &mut CupertinoRadioGroupTracker,
    )>,
    parts: &mut Query<PartVisuals<'_>>,
    commands: &mut Commands,
) {
    match marker {
        Some(marker) => {
            let _ = apply_cupertino_radio_selection(
                marker.0, None, None, radios, groups, syncs, parts, commands, true,
            );
        }
        None => {
            if let Ok((_, mut state, children, _)) = radios.get_mut(entity)
                && state.set_selected(false)
            {
                paint_radio(children, &state, parts);
            }
        }
    }
}

/// Selects a radio on semantic activation.
///
/// The radio root carries no `Button`, so Bevy emits no automatic
/// `Activate` for clicks or focused keys (those flow through
/// `ValueChange<Entity>` instead); this observer serves host-triggered
/// semantic activation (assistive technologies, tests) and applies the
/// group selection exactly like the native path. A hand-built state-only
/// entity without a group marker falls back to the pre-migration
/// single-radio behaviour.
pub(super) fn on_radio_activate(
    activate: On<Activate>,
    mut radios: Query<(
        Entity,
        &mut CupertinoRadioState,
        &Children,
        Option<&CupertinoRadioGroup>,
    )>,
    groups: Query<&mut CupertinoRadioGroupState>,
    syncs: Query<(
        &mut ControlledSync<Option<u32>>,
        &mut CupertinoRadioGroupTracker,
    )>,
    mut parts: Query<PartVisuals<'_>>,
    mut commands: Commands,
) {
    let entity = activate.entity;
    let Ok((_, mut state, children, marker)) = radios.get_mut(entity) else {
        return;
    };
    if state.disabled {
        return;
    }
    let value = state.value;
    // Toggleable: activating the selected radio clears the group
    // selection (Flutter's `toggleable`); no change event carries the
    // cleared (valueless) selection.
    if state.toggleable && state.selected {
        clear_toggleable_radio(
            entity,
            marker.copied(),
            &mut radios,
            groups,
            syncs,
            &mut parts,
            &mut commands,
        );
        return;
    }
    let Some(marker) = marker.copied() else {
        if state.set_selected(true) {
            paint_radio(children, &state, &mut parts);
            commands.trigger(state.changed_event(entity));
        }
        return;
    };
    let _ = apply_cupertino_radio_selection(
        marker.0,
        Some(entity),
        Some(value),
        &mut radios,
        groups,
        syncs,
        &mut parts,
        &mut commands,
        true,
    );
}

/// Applies Bevy-originated `ValueChange<Entity>` proposals to the group.
///
/// Bevy's radio observers never mutate `Checked` themselves; they propose
/// the clicked/arrowed member here (pointer click, focused `Space`/`Enter`
/// on an item, arrows/`Home`/`End` on a focused group). This observer is
/// the single place that applies a native proposal: group state, every
/// member's `selected` flag and `Checked`, the paint, and the
/// [`CupertinoRadioChanged`] event. Disabled members and disabled groups
/// reject proposals (Bevy's own observers gate on `InteractionDisabled`,
/// but a directly delivered event bypasses that gate). This observer
/// supersedes Bevy's `radio_self_update` helper — registering both would
/// race two `Checked` writes, so hosts must not add it for Cupertino
/// radios.
///
/// A proposal naming the already-selected member clears the group
/// selection when that member is `toggleable` (Flutter's
/// `toggleable`): Bevy's own click/key observers suppress re-click
/// proposals for checked items entirely, so real pointer/key input
/// reaches the toggle-off through the entity observers below instead;
/// proposals that do arrive here (host-triggered, programmatic) are
/// translated to `None` the same way.
///
/// Every accepted proposal also moves keyboard focus to the winner
/// (Flutter's `nextFocus.requestFocus()` on arrow selection,
/// `radio_group.dart:187-211`; the segmented/sliding focused-input
/// pattern): Bevy's group handler fires proposals for arrows while
/// the *group* is focused, and without this the focus would stay on
/// the owner while the selection roved on.
pub(super) fn on_cupertino_radio_group_value_change(
    change: On<ValueChange<Entity>>,
    mut radios: Query<(
        Entity,
        &mut CupertinoRadioState,
        &Children,
        Option<&CupertinoRadioGroup>,
    )>,
    groups: Query<&mut CupertinoRadioGroupState>,
    syncs: Query<(
        &mut ControlledSync<Option<u32>>,
        &mut CupertinoRadioGroupTracker,
    )>,
    mut parts: Query<PartVisuals<'_>>,
    mut focus: Option<ResMut<InputFocus>>,
    mut commands: Commands,
) {
    let owner = change.source;
    let button = change.value;
    let Ok((_, state, _, marker)) = radios.get_mut(button) else {
        return;
    };
    if state.disabled {
        return;
    }
    let value = state.value;
    if groups.get(owner).map_or(true, |group| group.disabled) {
        return;
    }
    if let Some(focus) = focus.as_deref_mut() {
        focus.set(button, FocusCause::Navigated);
    }
    // Toggleable re-proposal of the current selection clears it.
    if state.toggleable && state.selected {
        clear_toggleable_radio(
            button,
            marker.copied(),
            &mut radios,
            groups,
            syncs,
            &mut parts,
            &mut commands,
        );
        return;
    }
    let _ = apply_cupertino_radio_selection(
        owner,
        Some(button),
        Some(value),
        &mut radios,
        groups,
        syncs,
        &mut parts,
        &mut commands,
        true,
    );
}

/// Clears a toggleable radio's selection on a primary pointer click
/// on the already-selected member.
///
/// Bevy's `radio_button_on_click` observer suppresses the proposal
/// entirely for a checked item (it returns before triggering any
/// `ValueChange`), so the toggle-off cannot ride the group-proposal
/// path. Entity observers run after the global Bevy observers at the
/// same target, so by the time this observer runs Bevy has already
/// declined to propose — clearing the selection here cannot race a
/// re-selection in the same dispatch.
pub(super) fn on_radio_pointer_click_toggle(
    mut click: On<PointerClick>,
    mut radios: Query<(
        Entity,
        &mut CupertinoRadioState,
        &Children,
        Option<&CupertinoRadioGroup>,
    )>,
    groups: Query<&mut CupertinoRadioGroupState>,
    syncs: Query<(
        &mut ControlledSync<Option<u32>>,
        &mut CupertinoRadioGroupTracker,
    )>,
    mut parts: Query<PartVisuals<'_>>,
    mut commands: Commands,
) {
    if click.button != PointerButton::Primary {
        return;
    }
    let entity = click.entity;
    let Ok((_, state, _, marker)) = radios.get_mut(entity) else {
        return;
    };
    if state.disabled || !state.toggleable || !state.selected {
        return;
    }
    let marker = marker.copied();
    clear_toggleable_radio(
        entity,
        marker,
        &mut radios,
        groups,
        syncs,
        &mut parts,
        &mut commands,
    );
    click.propagate(false);
}

/// Clears a toggleable radio's selection on focused `Space`/`Enter`
/// on the already-selected member.
///
/// Mirrors [`on_radio_pointer_click_toggle`] for the keyboard path:
/// Bevy's `radio_button_on_key_input` returns without proposing when
/// the item is checked, and this entity observer runs after that
/// global observer at the same target.
pub(super) fn on_radio_focused_key_toggle(
    mut input: On<FocusedInput<KeyboardInput>>,
    mut radios: Query<(
        Entity,
        &mut CupertinoRadioState,
        &Children,
        Option<&CupertinoRadioGroup>,
    )>,
    groups: Query<&mut CupertinoRadioGroupState>,
    syncs: Query<(
        &mut ControlledSync<Option<u32>>,
        &mut CupertinoRadioGroupTracker,
    )>,
    mut parts: Query<PartVisuals<'_>>,
    mut commands: Commands,
) {
    let entity = input.focused_entity;
    let event = &input.event().input;
    if event.state != ButtonState::Pressed
        || event.repeat
        || !matches!(event.key_code, KeyCode::Space | KeyCode::Enter)
    {
        return;
    }
    let Ok((_, state, _, marker)) = radios.get_mut(entity) else {
        return;
    };
    if state.disabled || !state.toggleable || !state.selected {
        return;
    }
    let marker = marker.copied();
    clear_toggleable_radio(
        entity,
        marker,
        &mut radios,
        groups,
        syncs,
        &mut parts,
        &mut commands,
    );
    input.propagate(false);
}

/// Marks a radio pressed (the pressed overlay paints while held).
pub(super) fn on_radio_pointer_press(
    press: On<PointerPress>,
    mut radios: Query<(&mut CupertinoRadioState, &Children)>,
    mut parts: Query<PartVisuals<'_>>,
) {
    if press.button != PointerButton::Primary {
        return;
    }
    if let Ok((mut state, children)) = radios.get_mut(press.entity)
        && !state.disabled
    {
        state.pressed = true;
        paint_radio(children, &state, &mut parts);
    }
}

/// Clears the pressed overlay on release.
pub(super) fn on_radio_pointer_release(
    release: On<PointerRelease>,
    mut radios: Query<(&mut CupertinoRadioState, &Children)>,
    mut parts: Query<PartVisuals<'_>>,
) {
    if release.button != PointerButton::Primary {
        return;
    }
    if let Ok((mut state, children)) = radios.get_mut(release.entity)
        && state.pressed
    {
        state.pressed = false;
        paint_radio(children, &state, &mut parts);
    }
}

/// Clears the pressed overlay on cancel.
pub(super) fn on_radio_pointer_cancel(
    cancel: On<PointerCancel>,
    mut radios: Query<(&mut CupertinoRadioState, &Children)>,
    mut parts: Query<PartVisuals<'_>>,
) {
    if let Ok((mut state, children)) = radios.get_mut(cancel.entity)
        && state.pressed
    {
        state.pressed = false;
        paint_radio(children, &state, &mut parts);
    }
}

/// Arrow/`Home`/`End` keys while a radio *item* is focused.
///
/// Bevy's group key handler only fires when the group itself is the focused
/// entity; a click or programmatic focus lands on the item (roving
/// `TabIndex(-1)`), so this observer mirrors Bevy's handler for that case:
/// it walks the enabled members from the checked position (wrapping, like
/// Bevy) and triggers the same `ValueChange<bool>` /
/// `ValueChange<Entity>` pair the group handler triggers. Selection,
/// `Checked`, and paint are applied by
/// [`on_cupertino_radio_group_value_change`], never here — but focus
/// roves with the selection here too (segmented/sliding pattern,
/// Flutter's `nextFocus.requestFocus()`), so `InputFocus` rests on
/// the winner even before the proposal lands.
pub(super) fn on_radio_focused_input(
    mut input: On<FocusedInput<KeyboardInput>>,
    radios: Query<(
        Entity,
        &CupertinoRadioState,
        Option<&CupertinoRadioGroup>,
        Has<Checked>,
    )>,
    mut focus: Option<ResMut<InputFocus>>,
    mut commands: Commands,
) {
    let focused = input.focused_entity;
    let Ok((_, _, marker, _)) = radios.get(focused) else {
        return;
    };
    let Some(marker) = marker.copied() else {
        return;
    };
    let event = &input.event().input;
    if event.state != ButtonState::Pressed || event.repeat {
        return;
    }
    let key_code = event.key_code;
    if !matches!(
        key_code,
        KeyCode::ArrowUp
            | KeyCode::ArrowDown
            | KeyCode::ArrowLeft
            | KeyCode::ArrowRight
            | KeyCode::Home
            | KeyCode::End
    ) {
        return;
    }
    // Enabled members of this group, in query (spawn) order.
    let members: Vec<(Entity, bool)> = radios
        .iter()
        .filter(|(_, state, member_marker, _)| {
            member_marker.is_some_and(|m| m.0 == marker.0) && !state.disabled
        })
        .map(|(entity, _, _, checked)| (entity, checked))
        .collect();
    if members.is_empty() {
        return;
    }
    let current = members
        .iter()
        .position(|(_, checked)| *checked)
        .unwrap_or(usize::MAX);
    let next_index = match key_code {
        KeyCode::ArrowUp | KeyCode::ArrowLeft => {
            if current == 0 || current >= members.len() {
                members.len() - 1
            } else {
                current - 1
            }
        }
        KeyCode::ArrowDown | KeyCode::ArrowRight => {
            if current >= members.len() - 1 {
                0
            } else {
                current + 1
            }
        }
        KeyCode::Home => 0,
        KeyCode::End => members.len() - 1,
        _ => return,
    };
    if current == next_index {
        return;
    }
    let next = members[next_index].0;
    input.propagate(false);
    if let Some(focus) = focus.as_deref_mut() {
        focus.set(next, FocusCause::Navigated);
    }
    commands.trigger(ValueChange::<bool> {
        source: next,
        value: true,
        is_final: true,
    });
    commands.trigger(ValueChange::<Entity> {
        source: marker.0,
        value: next,
        is_final: true,
    });
}
