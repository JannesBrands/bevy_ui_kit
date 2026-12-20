//! Assistive-technology text actions for Cupertino text and search
//! fields (found-text-input WP-9/T28).
//!
//! [`handle_cupertino_text_action_requests`] reads the same Bevy
//! `ActionRequest` stream as the foundation dispatch
//! (`bevy_ui_foundation::a11y`) — which cannot import this crate's
//! state and therefore drops these actions — and applies the
//! textual AccessKit actions to the target's
//! [`CupertinoTextFieldState`], mirroring Flutter's `RenderEditable`
//! semantics configuration (`rendering/editable.dart:1380-1386`).
//! Text fields and search fields share the state type, so both are
//! covered:
//!
//! * `SetTextSelection` — Flutter's `onSetSelection`
//!   (`editable.dart:1533-1535`): anchor/focus grapheme indices
//!   into the published `character_lengths`, clamped by
//!   [`CupertinoTextFieldState::set_selection`], through the central
//!   selection policy ([`CupertinoTextFieldState::can_select`]: a
//!   read-only secure field refuses interactive selection,
//!   WP-3/T24). Positions naming a foreign node are dropped.
//! * `ReplaceSelectedText` — delete the selection (empty payload)
//!   or insert the payload over it through the normal user-insert
//!   pipeline (newline policy, smart punctuation, capitalization,
//!   formatter chain, grapheme limit), so a screen-reader edit is
//!   indistinguishable from typing or pasting. Refused while edits
//!   are blocked ([`CupertinoTextFieldState::can_paste`]: read-only
//!   or disabled; secure fields may be edited).
//! * `SetValue` with a textual payload — Flutter's `onSetText`
//!   (`editable.dart:1403-1411`): replace the whole value through
//!   the same insert pipeline (select-all + insert/delete) with the
//!   caret collapsed at the end; a numeric payload is dropped.
//!
//! Applied edits emit the usual [`CupertinoTextChanged`] event and
//! feed the host `Time` clock into the state's `*_at` methods
//! (WP-28-1/TXT-07), sharing the anchored 500 ms undo throttle with
//! keyboard/IME edits. The system runs in `Update` before the
//! native-buffer push
//! (`sync_native_text_input_system`), so with the native
//! `TextInputPlugin` pipeline installed the controller write reaches
//! `EditableText` in the same frame exactly like a programmatic
//! write — Bevy's widgets handle no text actions themselves, so
//! this handler is the only a11y text-action path in either mode.
//! Requests for despawned entities, entities without a Cupertino
//! text state, and missing/mistyped payloads are dropped silently
//! (the AccessKit contract). AccessKit 0.24 carries no
//! cursor-by-word/character actions (Flutter's
//! `onMoveCursorByWord`/`onMoveCursorByCharacter`,
//! `editable.dart:1388-1399`), so nothing is mapped for them.

use accesskit::Action;
use bevy::a11y::ActionRequest;
use bevy::ecs::entity::Entity;
use bevy::ecs::message::MessageReader;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::time::Time;
use bevy_ui_foundation::a11y::{selection_on_target, text_payload};

use super::state::{CupertinoTextChanged, CupertinoTextFieldState};

/// Applies assistive-technology text actions (`SetTextSelection`,
/// `ReplaceSelectedText`, textual `SetValue`) to Cupertino text and
/// search fields; see the module docs for the per-action contract.
/// Registered by `CupertinoTextInputsPlugin` in `Update`, before
/// the native-buffer push.
///
/// WP-28-1/TXT-07: edits go through the `*_at` state methods with the
/// host `Time` clock so an AT replacement shares the same anchored
/// 500 ms undo throttle as keyboard/IME edits.
pub(super) fn handle_cupertino_text_action_requests(
    mut requests: MessageReader<ActionRequest>,
    time: Option<Res<Time>>,
    mut commands: Commands,
    mut fields: Query<&mut CupertinoTextFieldState>,
) {
    let now_ms = bevy_ui_foundation::edit_now_ms(time.as_deref());
    for request in requests.read() {
        let Some(entity) = Entity::try_from_bits(request.target_node.0) else {
            continue;
        };
        let Ok(mut state) = fields.get_mut(entity) else {
            // No Cupertino text state (absent/despawned): dropped.
            continue;
        };
        let target_node = request.target_node;
        let data = request.data.as_ref();
        match request.action {
            Action::SetTextSelection => {
                // Grapheme indices ride the published
                // `character_lengths`; the state setter clamps and
                // stores anchor/focus with downstream affinity (the
                // payload carries no affinity, WP-2).
                if state.can_select()
                    && let Some((anchor, focus)) = selection_on_target(data, target_node)
                {
                    state.set_selection(anchor, focus);
                }
            }
            Action::ReplaceSelectedText => {
                if !state.can_paste() {
                    continue;
                }
                let Some(text) = text_payload(data) else {
                    continue;
                };
                if text.is_empty() {
                    if state.delete_selection() {
                        commands.trigger(state.changed(entity));
                    }
                } else if let Some(changed) = state.insert_str_at(entity, text, now_ms) {
                    commands.trigger(changed);
                }
            }
            Action::SetValue => {
                if !state.can_paste() {
                    continue;
                }
                let Some(text) = text_payload(data) else {
                    continue;
                };
                if let Some(changed) = replace_whole_value(&mut state, entity, text, now_ms) {
                    commands.trigger(changed);
                }
            }
            _ => {}
        }
    }
}

/// `SetValue` whole-value replacement (Flutter's `onSetText`):
/// select-all + the user-insert pipeline, so the formatter chain,
/// smart punctuation, and the grapheme limit apply exactly as for
/// typing; the caret collapses at the end of the new value. An
/// identical replacement emits no change event but still collapses
/// the caret, mirroring `_handleSetText`'s collapsed selection at
/// the text end.
fn replace_whole_value(
    state: &mut CupertinoTextFieldState,
    entity: Entity,
    text: &str,
    now_ms: u64,
) -> Option<CupertinoTextChanged> {
    let before = state.value.clone();
    state.select_all();
    if text.is_empty() {
        return state
            .delete_selection()
            .then(|| state.changed(entity))
            .filter(|_| state.value != before);
    }
    match state.insert_str_at(entity, text, now_ms) {
        Some(changed) if state.value != before => Some(changed),
        _ => {
            state.set_cursor(state.grapheme_len());
            None
        }
    }
}
