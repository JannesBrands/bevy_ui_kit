//! Native pull phase: projecting `EditableText` edits into the Material
//! controller state (WP-10/A-04).
//!
//! With Bevy's native pipeline installed, [`EditableText`] is the live
//! editor. Flutter's `TextEditingController` is the *model* the Md3
//! state projects (`flutter/lib/src/widgets/editable_text.dart:231`).
//!
//! The upstream `TextInputPlugin` turns keyboard/`IME`/clipboard/pointer
//! input into queued `TextEdit`s, and `apply_text_edits` applies them in
//! `PostUpdate`. This system runs immediately **after** that set
//! (`EditableTextSystems`) and pulls every buffer whose [`EditableText`]
//! changed (`Changed<EditableText>`):
//!
//! * the committed text is sanitised (`\n`/`\r` stripped single-line,
//!   kept multiline — md-inputs WP-1/T02), truncated to
//!   [`Md3TextFieldState::max_chars`] per grapheme cluster, and run
//!   through the field's formatter pipeline
//!   (`EditableText._formatAndSetValue` equivalent), emitting
//!   `Md3TextChanged` exactly once per accepted change;
//! * an obscured field's pull diffs the masked stand against the buffer
//!   and adopts only the real inserted/deleted graphemes (WP-1/T01 — the
//!   masked string is never the value);
//! * the native caret/selection mirrors into the state (raw byte offsets
//!   for obscured fields are translated through grapheme indices);
//! * the `IME` preedit (excluded from `EditableText::value`) projects
//!   into [`Md3TextFieldState::ime_preedit`] /
//!   [`Md3SearchState::ime_preedit`] so display splicing and caret
//!   positioning keep working while composition is in progress, and
//!   clears on commit/cancel;
//! * for an obscured field the compose region in the native buffer is
//!   rewritten with masks first (WP-23-13/MAT-05: the editor paints
//!   glyphs from its raw buffer, so a raw preedit would leak cleartext
//!   until commit; the commit itself lands through the value pull because
//!   `ImeCommit` clears the compose region before inserting the real
//!   string);
//! * whenever sanitisation, formatting, truncation, or re-masking made
//!   the accepted representation differ from the buffer, the corrected
//!   text is pushed back into the editor in the same pass and recorded
//!   as the agreed stand. The resulting `Changed<EditableText>` re-runs
//!   this system next frame as a no-op comparison, so phases converge
//!   without event loops.
//!
//! Programmatic writes flow the other way in `Update`
//! (`sync_native_text_input_system`'s push phase), which defers while
//! native edits are in flight.
//!
//! The phases therefore have a fixed order: push (programmatic) in
//! `Update`, native application (`apply_text_edits`), then pull in
//! `PostUpdate`, instead of the former same-frame tie-break.
//!
//! A programmatic write that races a live native edit lands after it:
//! the pull reconciles first, and the next push forwards whatever the
//! state then holds.
//!
//! The system is gated on [`NativeTextInputActive`]: headless hosts
//! keep the bidirectional bridge in `native_sync`, which owns buffers
//! that never pass through `apply_text_edits`.

use bevy::ecs::change_detection::Mut;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::{Changed, Or, With};
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::text::EditableText;

use crate::core::states::Md3Disabled;

use super::editing_value::masked_if_obscured;
use super::markers::Md3NativeTextInput;
use super::native_sync::{
    apply_native_search_selection, apply_native_selection, native_field_selection_diverged,
    native_selection_diverged, pull_native_field_text, pull_native_search_text, push_state_value,
    record_synced_selection,
};
use super::search_state::Md3SearchState;
use super::text_state::Md3TextFieldState;
use bevy_ui_foundation::input::native_text::native_preedit;
use bevy_ui_foundation::{
    AutofillHints, AutofillSecret, NativeTextInputActive, sync_autofill_secret,
};

/// Pulls applied native edits into the owning controller states.
///
/// Registered in `PostUpdate` after `EditableTextSystems` by
/// `Md3TextInputsPlugin`; see the module docs for the phase contract.
pub fn project_native_text_edits_system(
    mut commands: Commands,
    native_editing: Option<Res<NativeTextInputActive>>,
    mut font_context: Option<ResMut<bevy::text::FontCx>>,
    mut layout_context: Option<ResMut<bevy::text::LayoutCx>>,
    mut fields: Query<(&mut Md3TextFieldState, Option<&Md3Disabled>)>,
    mut searches: Query<(&mut Md3SearchState, Option<&Md3Disabled>)>,
    mut natives: Query<(Entity, &mut Md3NativeTextInput, &mut EditableText), Changed<EditableText>>,
) {
    if !native_editing.as_deref().is_some_and(|enabled| enabled.0) {
        return;
    }
    for (_native_entity, mut native, mut editable) in &mut natives {
        let owner = native.owner;
        if let Ok((state, disabled)) = fields.get_mut(owner) {
            let read_only = disabled.is_some() || state.read_only;
            project_field_text(
                &mut commands,
                owner,
                state,
                read_only,
                &mut native,
                &mut editable,
                font_context.as_deref_mut(),
                layout_context.as_deref_mut(),
            );
        } else if let Ok((state, disabled)) = searches.get_mut(owner) {
            let read_only = disabled.is_some() || state.read_only;
            project_search_text(
                &mut commands,
                owner,
                state,
                read_only,
                &mut native,
                &mut editable,
            );
        }
    }
}

/// Pull phase for one text field mirror (see the module docs).
#[allow(
    clippy::too_many_arguments,
    reason = "one pull-phase step over the already-collected mirror facts"
)]
fn project_field_text(
    commands: &mut Commands,
    owner: Entity,
    mut state: Mut<'_, Md3TextFieldState>,
    read_only: bool,
    native: &mut Mut<'_, Md3NativeTextInput>,
    editable: &mut Mut<'_, EditableText>,
    font_context: Option<&mut bevy::text::FontCx>,
    layout_context: Option<&mut bevy::text::LayoutCx>,
) {
    let text_diverged = editable.value() != native.synced_value.as_str();
    if text_diverged && !read_only {
        pull_native_field_text(commands, owner, &mut state, editable, &native.synced_value);
        apply_native_selection(editable, &mut state);
        // Push the accepted representation back: re-masks an obscured
        // buffer, and rewrites it whenever sanitisation/formatting/
        // truncation changed the text. The native caret is already in
        // place for an unobscured field, so selection edits are only
        // queued for the obscured rebuild (WP-1/T01).
        let representation =
            masked_if_obscured(&state.value, state.obscure_text, state.obscuring_character);
        push_state_value(
            native,
            editable,
            &state.value,
            &representation,
            state.cursor,
            state.selection,
            state.obscure_text,
        );
    } else if !native.has_synced_selection {
        // Establish the baseline from the controller (a fresh editor
        // starts collapsed at 0 until its queued `TextEnd` applies).
        record_synced_selection(native, state.cursor, state.selection);
    } else if native_field_selection_diverged(native, editable, &state) {
        // Selection-only native change (shift-selection, select-all,
        // pointer caret placement): mirror the caret, emit nothing.
        apply_native_selection(editable, &mut state);
        record_synced_selection(native, state.cursor, state.selection);
    }
    project_field_preedit(&mut *editable, &mut state, font_context, layout_context);
}

/// Pull phase for one search mirror (strictly single-line, no masking).
fn project_search_text(
    commands: &mut Commands,
    owner: Entity,
    mut state: Mut<'_, Md3SearchState>,
    read_only: bool,
    native: &mut Mut<'_, Md3NativeTextInput>,
    editable: &mut Mut<'_, EditableText>,
) {
    let text_diverged = editable.value() != native.synced_value.as_str();
    if text_diverged && !read_only {
        pull_native_search_text(commands, owner, &mut state, editable);
        apply_native_search_selection(editable, &mut state);
        // The native caret is already correct; only a sanitised/truncated
        // rewrite (inside `push_state_value`) touches the buffer.
        push_state_value(
            native,
            editable,
            &state.query,
            &state.query,
            state.cursor,
            state.selection,
            false,
        );
    } else if !native.has_synced_selection {
        record_synced_selection(native, state.cursor, state.selection);
    } else if native_selection_diverged(native, editable) {
        apply_native_search_selection(editable, &mut state);
        record_synced_selection(native, state.cursor, state.selection);
    }
    project_search_preedit(editable, &mut state);
}

/// Projects the native compose state onto a text field's `IME` preedit
/// (display splice only; the committed value stays in the buffer).
///
/// For an obscured field the buffer's compose region is masked in place
/// first (MAT-05), and the projection keeps the real preedit text: it
/// reaches only the masked `display_text` projection, never a raw sink.
fn project_field_preedit(
    editable: &mut EditableText,
    state: &mut Md3TextFieldState,
    font_context: Option<&mut bevy::text::FontCx>,
    layout_context: Option<&mut bevy::text::LayoutCx>,
) {
    let preedit = if state.obscure_text {
        bevy_ui_foundation::mask_obscured_compose(
            editable,
            state.obscuring_character,
            state.ime_preedit.as_deref(),
            font_context,
            layout_context,
        )
    } else {
        native_preedit(editable)
    };
    match preedit {
        Some(preedit) => {
            if state.ime_preedit.as_deref() != Some(preedit.as_str()) {
                state.set_ime_preedit(preedit);
            }
        }
        None => {
            if state.ime_preedit.is_some() {
                state.clear_ime_preedit();
            }
        }
    }
}

/// Projects the native compose state onto a search state's `IME` preedit.
fn project_search_preedit(editable: &EditableText, state: &mut Md3SearchState) {
    match native_preedit(editable) {
        Some(preedit) => {
            if state.ime_preedit.as_deref() != Some(preedit.as_str()) {
                state.set_ime_preedit(preedit);
            }
        }
        None => {
            if state.ime_preedit.is_some() {
                state.clear_ime_preedit();
            }
        }
    }
}

/// Mirrors the real value of an obscured field onto its [`AutofillSecret`].
pub(super) fn sync_autofill_secrets_system(
    mut commands: Commands,
    mut fields: Query<
        (Entity, &Md3TextFieldState, Option<Mut<'_, AutofillSecret>>),
        (
            With<AutofillHints>,
            Or<(Changed<Md3TextFieldState>, Changed<AutofillHints>)>,
        ),
    >,
) {
    for (entity, state, current) in &mut fields {
        let secret = state.obscure_text.then_some(state.value.as_str());
        sync_autofill_secret(&mut commands, entity, current, secret);
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::expect_used,
        reason = "test fixtures assert on the composing editor state"
    )]
    use bevy::text::EditableText;

    use super::project_field_preedit;
    use crate::components::text_inputs::text_state::Md3TextFieldState;

    /// MAT-05: projecting an obscured field's native composition
    /// masks the compose region in the buffer (the glyphs the editor
    /// paints) while the state mirror keeps the real preedit for the
    /// masked display splice; a second pass over the already-masked
    /// region keeps the mirror instead of overwriting it with
    /// bullets. Flutter masks the composing range in
    /// `buildTextSpan` (`editable_text.dart:6100-6102`).
    #[test]
    fn obscured_projection_masks_the_compose_region_and_keeps_the_mirror() {
        let mut fonts = bevy::text::FontCx::default();
        let mut layouts = bevy::text::LayoutCx::default();
        let mut state = Md3TextFieldState::with_value("ab");
        state.obscure_text = true;
        let mut editable = EditableText::new("••");
        editable
            .editor_mut()
            .driver(&mut fonts, &mut layouts.0)
            .set_compose("にに", None);
        project_field_preedit(
            &mut editable,
            &mut state,
            Some(&mut fonts),
            Some(&mut layouts),
        );
        let editor = editable.editor();
        let range = editor.raw_compose().clone().expect("still composing");
        assert_eq!(&editor.raw_text()[range], "••", "painted compose is masked");
        assert_eq!(state.ime_preedit.as_deref(), Some("にに"));
        assert_eq!(state.value, "ab", "the preedit stays uncommitted");
        assert_eq!(
            state.display_text(),
            "••••",
            "display splice of value + preedit is fully masked"
        );

        project_field_preedit(
            &mut editable,
            &mut state,
            Some(&mut fonts),
            Some(&mut layouts),
        );
        assert_eq!(
            state.ime_preedit.as_deref(),
            Some("にに"),
            "re-projection keeps the real mirror"
        );

        // Unobscured fields project the raw preedit untouched.
        let mut plain = Md3TextFieldState::with_value("ab");
        let mut editable = EditableText::new("ab");
        editable
            .editor_mut()
            .driver(&mut fonts, &mut layouts.0)
            .set_compose("に", None);
        project_field_preedit(&mut editable, &mut plain, None, None);
        assert_eq!(plain.ime_preedit.as_deref(), Some("に"));
        let editor = editable.editor();
        let range = editor.raw_compose().clone().expect("still composing");
        assert_eq!(&editor.raw_text()[range], "に");
    }
}
