//! Headless IME bridge/drain of the Material text inputs (split from
//! `visual_sync` for the file-size limit, md-inputs WP-29-1).

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::message::{MessageReader, MessageWriter};
use bevy::ecs::query::{Or, With};
use bevy::ecs::system::{Commands, Query, Res};
use bevy::input_focus::InputFocus;
use bevy::time::Time;
use bevy::window::Ime;
use bevy_ui_foundation::{
    HeadlessImeBatch, HeadlessImeStep, TextEditingDeltaApplied, edit_now_ms,
    write_text_editing_delta,
};

#[allow(
    deprecated,
    reason = "the bridge is the deprecated Md3ImeState host shim's remaining consumer (found-text-input WP-5/T17)"
)]
use crate::core::interaction::Md3ImeState;
use crate::core::states::Md3Disabled;

use super::markers::Md3NativeTextInput;
use super::search_state::Md3SearchState;
use super::text_state::Md3TextFieldState;

/// Bridges a platform [`Md3ImeState`] into the Material text state.
///
/// Deprecated host shim (found-text-input WP-5/T17): hosts that maintain
/// their own platform IME model forward it here;
/// [`drain_bevy_ime_system`] below is the supported path for Bevy `Ime`
/// messages.
///
/// The bridge translates the shim into the same apply paths
/// (`apply_ime_preedit` / `commit_ime` / `cancel_ime_composing`), so both
/// entry points write identical state (value, core composing range, mirror).
///
/// Hosts that maintain a platform IME insert [`Md3ImeState`] on an
/// `Md3TextField` or `Md3Search` entity. Read-only and disabled widgets
/// ignore platform mutations, matching Flutter's `EditableText.readOnly`
/// contract.
///
/// The system mirrors an open preedit into
/// [`Md3TextFieldState::ime_preedit`], so it appears through
/// [`Md3TextFieldState::display_text`], and commits
/// [`Md3ImeState::last_commit`] through [`Md3TextFieldState::commit_ime`] /
/// [`Md3SearchState::insert_str`], emitting `Md3TextChanged`.
///
/// The bridge is the *headless* IME path only (WP-10/A-04). When the native
/// `EditableText` pipeline is installed and the widget owns a native mirror,
/// upstream owns composition: its `Ime` messages compose into the buffer
/// directly and `project_native_text_edits_system` projects the preedit and
/// commits into the state.
///
/// The bridge therefore deliberately discards the platform commit (and
/// clears the preedit) instead of editing the state a second time. Widgets
/// without a native mirror keep the bridge in every mode.
#[allow(
    deprecated,
    reason = "the deprecated Md3ImeState host shim stays bridged until its planned 0.2.0 removal (found-text-input WP-5/T17)"
)]
pub(super) fn bridge_ime_state_system(
    mut commands: Commands,
    time: Option<Res<Time>>,
    native_editing: Option<Res<bevy_ui_foundation::NativeTextInputActive>>,
    natives: Query<&Md3NativeTextInput>,
    mut widgets: Query<
        (
            Entity,
            Option<&mut Md3TextFieldState>,
            Option<&mut Md3SearchState>,
            &mut Md3ImeState,
            Option<&Md3Disabled>,
        ),
        Or<(With<Md3TextFieldState>, With<Md3SearchState>)>,
    >,
) {
    // WP-10/A-04: with the native pipeline live, a mirrored widget's IME is
    // owned upstream; the bridge only serves mirror-less widgets then.
    let native_owned: Vec<Entity> = if native_editing.as_deref().is_some_and(|enabled| enabled.0) {
        natives.iter().map(|native| native.owner).collect()
    } else {
        Vec::new()
    };
    for (entity, field_state, search_state, mut ime, disabled) in &mut widgets {
        if native_owned.contains(&entity) {
            // Discard deliberately (never apply twice): the projection
            // phase owns the preedit/commit for this widget.
            if !ime.last_commit.is_empty() {
                ime.last_commit.clear();
            }
            if let Some(mut state) = field_state
                && state.ime_preedit.is_some()
            {
                state.clear_ime_preedit();
            } else if let Some(mut state) = search_state
                && state.ime_preedit.is_some()
            {
                state.clear_ime_preedit();
            }
            continue;
        }
        // Read-only (or disabled) widgets must be decided *before* the
        // commit is consumed: taking `last_commit` first and then bailing
        // out would silently drop the commit while leaving the Material
        // preedit stale forever. A blocked widget therefore discards the
        // commit deliberately and clears its preedit, so the platform IME
        // and the Material state agree that composition is over.
        let read_only = disabled.is_some()
            || field_state.as_ref().is_some_and(|state| state.read_only)
            || search_state.as_ref().is_some_and(|state| state.read_only);
        if read_only {
            if !ime.last_commit.is_empty() {
                ime.last_commit.clear();
            }
            if let Some(mut state) = field_state
                && state.ime_preedit.is_some()
            {
                state.clear_ime_preedit();
            } else if let Some(mut state) = search_state
                && state.ime_preedit.is_some()
            {
                state.clear_ime_preedit();
            }
            continue;
        }
        let commit = if ime.last_commit.is_empty() {
            String::new()
        } else {
            std::mem::take(&mut ime.last_commit)
        };
        let preedit = (!ime.preedit.is_empty()).then(|| ime.preedit.clone());

        if let Some(mut state) = field_state {
            if let Some(preedit) = preedit.as_deref()
                && state.ime_preedit.as_deref() != Some(preedit)
            {
                state.apply_ime_preedit(preedit, ime.cursor_range);
            } else if preedit.is_none() && state.ime_preedit.is_some() {
                state.clear_ime_preedit();
            }
            if !commit.is_empty()
                && let Some(changed) =
                    state.commit_ime_at(entity, &commit, edit_now_ms(time.as_deref()))
            {
                commands.trigger(changed);
            }
        } else if let Some(mut state) = search_state {
            if let Some(preedit) = preedit.as_deref()
                && state.ime_preedit.as_deref() != Some(preedit)
            {
                state.apply_ime_preedit(preedit, ime.cursor_range);
            } else if preedit.is_none() && state.ime_preedit.is_some() {
                state.clear_ime_preedit();
            }
            if !commit.is_empty()
                && let Some(changed) =
                    state.commit_ime_at(entity, &commit, edit_now_ms(time.as_deref()))
            {
                commands.trigger(changed);
            }
        }
    }
}

/// Drains Bevy `Ime` messages into the focused Md3 text field/search
/// (found-text-input WP-5/T17).
///
/// This is the Md3 headless `IME` path: before it, Md3 fields ignored Bevy
/// `Ime` entirely unless a host forwarded a deprecated [`Md3ImeState`]
/// through [`bridge_ime_state_system`].
///
/// It is registered after the keyboard dispatch in the plugin chain, so
/// commits land after same-frame keystrokes (the Cupertino ordering). Every
/// message is consumed each frame, including with no focused field, so stale
/// IME text can never replay into a later focus.
///
/// The native gate mirrors the bridge's: when the native pipeline is
/// installed and the focused widget owns a native mirror, Bevy's
/// `TextInputPlugin` is the sole `IME` owner (its edits project into the
/// state in `PostUpdate`) and this drain applies nothing.
///
/// Mirror-less widgets keep the drain in every mode. Read-only and disabled
/// widgets refuse preedits/commits (cancels still clear); each commit emits
/// `Md3TextChanged` plus a synthesised [`TextEditingDeltaApplied`] message.
#[allow(
    clippy::too_many_arguments,
    reason = "one cohesive drain over focus, native gate, owner resolution, and both state queries (the keyboard dispatch has the same shape)"
)]
pub(super) fn drain_bevy_ime_system(
    focus: Option<Res<InputFocus>>,
    time: Option<Res<Time>>,
    native_editing: Option<Res<bevy_ui_foundation::NativeTextInputActive>>,
    mut messages: Option<MessageReader<Ime>>,
    mut deltas: Option<MessageWriter<TextEditingDeltaApplied>>,
    parents: Query<&ChildOf>,
    natives: Query<&Md3NativeTextInput>,
    mut fields: Query<(&mut Md3TextFieldState, Option<&Md3Disabled>)>,
    mut searches: Query<(&mut Md3SearchState, Option<&Md3Disabled>)>,
    mut commands: Commands,
) {
    let Some(reader) = messages.as_mut() else {
        return;
    };
    // WP-A03/A03: the shared foundation headless batch — this drain
    // only adds the Md3 owner resolution, native-mirror gate, and
    // the field/search state projection (formatter veto included in
    // `commit_ime`) on top of it.
    let batch = HeadlessImeBatch::drain(reader);
    if batch.is_empty() {
        return;
    }
    // WP-27-1/TXT-07: commits feed the 500 ms undo window.
    let now_ms = edit_now_ms(time.as_deref());
    let Some(focused) = focus.as_deref().and_then(InputFocus::get) else {
        return;
    };
    let native_owner = natives.get(focused).ok().map(|native| native.owner);
    let native_active =
        native_owner.is_some() && native_editing.as_deref().is_some_and(|enabled| enabled.0);
    let Some(owner) =
        super::keyboard_traits::resolve_edit_owner(focused, &parents, &fields, &searches, &natives)
    else {
        return;
    };
    if native_active && native_owner == Some(owner) {
        // The native editor owns composition for this widget; the
        // projection phase mirrors its preedit/commits instead.
        return;
    }
    for step in batch.steps() {
        if let Ok((mut state, disabled)) = fields.get_mut(owner) {
            let read_only = disabled.is_some() || !state.enabled || state.read_only;
            match step {
                HeadlessImeStep::Preedit { text, cursor } => {
                    if !read_only {
                        state.apply_ime_preedit(text, *cursor);
                    }
                }
                HeadlessImeStep::Commit { text } => {
                    if !read_only {
                        let before = state.value.clone();
                        if let Some(changed) = state.commit_ime_at(owner, text, now_ms) {
                            commands.trigger(changed);
                            write_text_editing_delta(deltas.as_mut(), owner, &before, &state.value);
                        }
                    }
                }
                HeadlessImeStep::Disabled | HeadlessImeStep::Enabled => {
                    state.cancel_ime_composing();
                }
            }
        } else if let Ok((mut state, disabled)) = searches.get_mut(owner) {
            let read_only = disabled.is_some() || state.read_only;
            match step {
                HeadlessImeStep::Preedit { text, cursor } => {
                    if !read_only {
                        state.apply_ime_preedit(text, *cursor);
                    }
                }
                HeadlessImeStep::Commit { text } => {
                    if !read_only {
                        let before = state.query.clone();
                        if let Some(changed) = state.commit_ime_at(owner, text, now_ms) {
                            commands.trigger(changed);
                            write_text_editing_delta(deltas.as_mut(), owner, &before, &state.query);
                        }
                    }
                }
                HeadlessImeStep::Disabled | HeadlessImeStep::Enabled => {
                    state.cancel_ime_composing();
                }
            }
        }
    }
}
