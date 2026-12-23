//! Assistive-technology text actions for MD3 text fields and search
//! bars (found-text-input WP-9/T28).
//!
//! [`handle_md3_text_action_requests`] reads the same Bevy `ActionRequest`
//! stream as the foundation dispatch (`bevy_ui_foundation::a11y`), which
//! cannot import this crate's states and therefore drops these actions.
//!
//! It applies the two textual AccessKit actions to the target's
//! [`Md3TextFieldState`]/[`Md3SearchState`], mirroring Flutter's
//! `RenderEditable` semantics configuration
//! (`rendering/editable.dart:1380-1386`):
//!
//! * `SetTextSelection` — Flutter's `onSetSelection`
//!   (`editable.dart:1533-1535`): anchor/focus grapheme indices into the
//!   published `character_lengths`, clamped by the state setters, through the
//!   central selection policy.
//!
//!   A read-only obscured field refuses interactive selection
//!   ([`Md3TextFieldState::can_select`], WP-3/T24). Positions naming a
//!   foreign node are dropped, as multi-run selections have no single-field
//!   meaning here.
//! * `ReplaceSelectedText` — delete the selection (empty payload) or insert
//!   the payload over it through the field's normal user-insert pipeline
//!   (smart punctuation, capitalization, formatters, grapheme limit), so a
//!   screen-reader edit is indistinguishable from typing or pasting.
//!
//!   Edits are refused while blocked
//!   ([`Md3TextFieldState::selection_policy`]'s `can_paste`: read-only or
//!   disabled; obscured fields may be edited, like password typing).
//! * `SetValue` with a textual payload — Flutter's `onSetText`
//!   (`editable.dart:1403-1411`): replace the whole value through the same
//!   insert pipeline (select-all + insert/delete) with the caret collapsed at
//!   the end; a numeric payload is dropped.
//!
//! Applied edits emit the usual [`Md3TextChanged`] event and feed the
//! host `Time` clock into the state's `*_at` methods (WP-28-1/TXT-07),
//! sharing the anchored 500 ms undo throttle with keyboard/IME edits.
//!
//! The system runs in `Update` before the native-buffer push
//! (`sync_native_text_input_system`), so with the native
//! `TextInputPlugin` pipeline installed the controller write reaches
//! `EditableText` in the same frame exactly like a programmatic
//! `set_value`.
//!
//! Bevy's widgets handle no text actions themselves, so this handler is
//! the only a11y text-action path in either mode. Requests for despawned
//! entities, entities carrying neither MD3 text state, and
//! missing/mistyped payloads are dropped silently (the AccessKit
//! contract).
//!
//! AccessKit 0.24 carries no cursor-by-word/character actions (Flutter's
//! `onMoveCursorByWord`/`onMoveCursorByCharacter`,
//! `editable.dart:1388-1399`), so nothing is mapped for them.

use accesskit::{Action, ActionData};
use bevy::a11y::ActionRequest;
use bevy::ecs::entity::Entity;
use bevy::ecs::message::MessageReader;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::time::Time;
use bevy_ui_foundation::a11y::{selection_on_target, text_payload};

use crate::core::events::Md3TextChanged;
use crate::core::states::Md3Disabled;

use super::search_state::Md3SearchState;
use super::text_state::Md3TextFieldState;

/// Applies assistive-technology text actions (`SetTextSelection`,
/// `ReplaceSelectedText`, textual `SetValue`) to MD3 text fields and
/// search bars; see the module docs for the per-action contract.
/// Registered by `Md3TextInputsPlugin` in `Update`, before the
/// native-buffer push.
///
/// WP-28-1/TXT-07: edits go through the `*_at` state methods with the
/// host `Time` clock so an AT replacement shares the same anchored
/// 500 ms undo throttle as keyboard/IME edits.
pub(super) fn handle_md3_text_action_requests(
    mut requests: MessageReader<ActionRequest>,
    time: Option<Res<Time>>,
    mut commands: Commands,
    mut fields: Query<(&mut Md3TextFieldState, Option<&Md3Disabled>)>,
    mut searches: Query<(&mut Md3SearchState, Option<&Md3Disabled>)>,
) {
    let now_ms = bevy_ui_foundation::edit_now_ms(time.as_deref());
    for request in requests.read() {
        let Some(entity) = Entity::try_from_bits(request.target_node.0) else {
            continue;
        };
        let target_node = request.target_node;
        let data = request.data.as_ref();
        match request.action {
            Action::SetTextSelection | Action::ReplaceSelectedText | Action::SetValue => {
                if let Ok((mut state, _disabled)) = fields.get_mut(entity)
                    && let Some(changed) = apply_to_field(
                        request.action,
                        data,
                        target_node,
                        entity,
                        now_ms,
                        &mut state,
                    )
                {
                    commands.trigger(changed);
                } else if let Ok((mut state, disabled)) = searches.get_mut(entity)
                    && let Some(changed) = apply_to_search(
                        request.action,
                        data,
                        target_node,
                        entity,
                        now_ms,
                        &mut state,
                        disabled.is_some(),
                    )
                {
                    commands.trigger(changed);
                }
                // Neither state (absent/despawned entity): dropped.
            }
            _ => {}
        }
    }
}

/// Applies one text action to a text field state, returning the
/// change payload to trigger (selection setting produces none).
fn apply_to_field(
    action: Action,
    data: Option<&ActionData>,
    target_node: accesskit::NodeId,
    entity: Entity,
    now_ms: u64,
    state: &mut Md3TextFieldState,
) -> Option<Md3TextChanged> {
    match action {
        Action::SetTextSelection => {
            // Grapheme indices ride the published
            // `character_lengths`; the core setter clamps and
            // stores anchor/focus with downstream affinity (the
            // payload carries no affinity, WP-2).
            if state.can_select()
                && let Some((anchor, focus)) = selection_on_target(data, target_node)
            {
                state.set_selection_grapheme(anchor, focus);
            }
            None
        }
        Action::ReplaceSelectedText => {
            if !state.selection_policy().can_paste {
                return None;
            }
            let text = text_payload(data)?;
            if text.is_empty() {
                state.delete_selection(entity)
            } else {
                state.insert_str_at(entity, text, now_ms)
            }
        }
        Action::SetValue => {
            if !state.selection_policy().can_paste {
                return None;
            }
            let text = text_payload(data)?;
            replace_whole_field_value(entity, state, text, now_ms)
        }
        _ => None,
    }
}

/// Applies one text action to a search state, returning the change
/// payload to trigger (selection setting produces none). A disabled
/// search bar (its `Md3Disabled` marker) refuses edits; selection
/// setting follows the same policy as text fields.
fn apply_to_search(
    action: Action,
    data: Option<&ActionData>,
    target_node: accesskit::NodeId,
    entity: Entity,
    now_ms: u64,
    state: &mut Md3SearchState,
    disabled: bool,
) -> Option<Md3TextChanged> {
    match action {
        Action::SetTextSelection => {
            if state.selection_policy().can_select
                && let Some((anchor, focus)) = selection_on_target(data, target_node)
            {
                state.set_selection_grapheme(anchor, focus);
            }
            None
        }
        Action::ReplaceSelectedText => {
            if disabled || !state.selection_policy().can_paste {
                return None;
            }
            let text = text_payload(data)?;
            if text.is_empty() {
                state.delete_selection(entity)
            } else {
                state.insert_str_at(entity, text, now_ms)
            }
        }
        Action::SetValue => {
            if disabled || !state.selection_policy().can_paste {
                return None;
            }
            let text = text_payload(data)?;
            replace_whole_search_value(entity, state, text, now_ms)
        }
        _ => None,
    }
}

/// `SetValue` whole-value replacement for a text field (Flutter's
/// `onSetText`): select-all + the user-insert pipeline, so
/// formatters, smart punctuation, and the grapheme limit apply
/// exactly as for typing; the caret collapses at the end of the new
/// value. An identical replacement emits no change event but still
/// collapses the caret, mirroring `_handleSetText`'s collapsed
/// selection at the text end.
fn replace_whole_field_value(
    entity: Entity,
    state: &mut Md3TextFieldState,
    text: &str,
    now_ms: u64,
) -> Option<Md3TextChanged> {
    let before = state.value.clone();
    state.select_all();
    if text.is_empty() {
        return state
            .delete_selection(entity)
            .filter(|_| state.value != before);
    }
    match state.insert_str_at(entity, text, now_ms) {
        Some(changed) if state.value != before => Some(changed),
        _ => {
            state.set_cursor_grapheme(state.char_count());
            None
        }
    }
}

/// `SetValue` whole-value replacement for a search bar; see
/// [`replace_whole_field_value`].
fn replace_whole_search_value(
    entity: Entity,
    state: &mut Md3SearchState,
    text: &str,
    now_ms: u64,
) -> Option<Md3TextChanged> {
    let before = state.query.clone();
    state.select_all();
    if text.is_empty() {
        return state
            .delete_selection(entity)
            .filter(|_| state.query != before);
    }
    match state.insert_str_at(entity, text, now_ms) {
        Some(changed) if state.query != before => Some(changed),
        _ => {
            state.set_cursor_grapheme(state.char_count());
            None
        }
    }
}
