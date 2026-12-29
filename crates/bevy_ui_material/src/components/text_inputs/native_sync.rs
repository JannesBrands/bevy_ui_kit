//! Synchronisation with the native text input buffer (WP-10/A-04).
//!
//! Authority follows the installed pipeline, in ordered phases rather than
//! same-frame tie-breaking:
//!
//! * **Native pipeline installed** (`Md3NativeTextEditingEnabled`): the
//!   `bevy::ui_widgets::TextInputPlugin` is the live editor. Keyboard,
//!   `IME`, clipboard, and pointer caret live only in `EditableText`.
//!
//!   This system then runs as the **push phase** only (`Update`): a
//!   programmatic controller write on [`Md3TextFieldState`] /
//!   [`Md3SearchState`] is pushed into the buffer (masked representation
//!   for obscured fields).
//! * the push defers while native edits are in flight
//!   (`pending_edits`/`pending_paste`) or while the buffer still diverges
//!   from the last agreed stand.
//! * **Headless** (no `TextPlugin`/`TextInputPlugin`): there is no native
//!   edit application to order against, so this system keeps the original
//!   bidirectional bridge in one pass. The Material keyboard engine edits
//!   the state directly and the push mirrors it, while a directly written
//!   buffer is pulled back (sanitised, formatted, grapheme-limited).
//!
//!   The both-sides-changed branch (native text wins, Material caret
//!   restored) exists only on this path.
//!
//! The **pull phase**
//! (`super::native_projection::project_native_text_edits_system`,
//! `PostUpdate` after `EditableTextSystems`) reconciles those first, so a
//! live native edit deterministically lands before the next push and no
//! caret-restoration heuristic is needed.
//!
//! The Material state is the `TextEditingController`-equivalent
//! projection (Flutter `editable_text.dart:231`): hosts write it through
//! `set_value`/`set_cursor`/`set_selection`, which the push phase then
//! forwards.
//!
//! Shared pull rules on both paths:
//!
//! * line breaks are stripped unless the field is effectively multiline
//!   (md-inputs WP-1/T02; search queries are always single-line);
//! * the *effective* grapheme limit is enforced per grapheme cluster
//!   (md-inputs WP-5/T10): an `EnforcementNone` field accepts overlong
//!   native edits, a `TruncateAfterCompositionEnds` field only while its
//!   buffer is composing; the native `max_characters` projection mirrors
//!   that decision per frame;
//! * the legacy formatter pipeline runs;
//! * the native selection mirrors into the state;
//! * `Md3TextChanged` fires on any value change.
//!
//! `sync_text_field_visuals_system` then refreshes the value text, the
//! counter, and the (masked) a11y value.
//!
//! Obscured-safety (md-inputs WP-1/T01, WP-23-13/MAT-05) applies to
//! every push and pull.
//!
//! For an obscured field the buffer is kept masked: pushes write one mask
//! character per grapheme (Flutter `obscureText`/`obscuringCharacter`,
//! `text_field.dart:274,330-345`). A native edit can briefly place real
//! characters in the buffer; the next pull and remask restore the mask.
//! `Md3NativeTextInput::synced_value` stores that masked comparison stand.
//!
//! A pull computes the grapheme diff (common prefix/suffix) between the
//! synchronised masked stand and the native buffer, and applies the
//! inserted/deleted middle piece (real characters) to the raw value; the
//! masked string is never adopted as the value. Caret byte offsets are
//! translated through grapheme indices between the raw and the masked
//! string geometry.
//!
//! `IME` composition (which `EditableText::value` excludes) is never
//! part of a push: only the committed value is exported.
//!
//! The transient compose region the native editor paints from its raw
//! buffer is rewritten with masks by the projection phase
//! (`mask_obscured_compose` in the foundation, MAT-05), so no composing
//! cleartext reaches the glyphs either.
//!
//! Committing is unaffected because `ImeCommit` clears the compose
//! region before inserting the real string. The briefly revealed latest
//! character (MAT-05) lives only in the `display_text` projection, never
//! in this buffer.
//!
//! The agreed text and caret live in [`Md3NativeTextInput`]; systems only
//! write when a comparison fails, so idle frames neither mutate a
//! component nor emit an event. Headless-safe: no renderer, window, or
//! asset server is required (selection edits are only queued while the
//! native pipeline is installed).

use bevy::ecs::change_detection::{DetectChanges, DetectChangesMut, Mut};
use bevy::ecs::entity::Entity;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::text::{ComputedTextBlock, EditableText, TextReadWriteMode};
use bevy_ui_foundation::input::native_text::{
    native_push_deferred, native_selection_key, obscured_value_after_pull, queue_selection_edits,
    record_synced_value, sync_text_read_write_mode,
};
use bevy_ui_foundation::text::{grapheme_count, truncate_graphemes};

use crate::core::states::Md3Disabled;

use super::editing_value::masked_if_obscured;
use super::markers::Md3NativeTextInput;
use super::search_state::Md3SearchState;
use super::text_state::{Md3TextFieldState, grapheme_index_of_byte};
use bevy_ui_foundation::{NativeTextInputActive, TextLayoutMetrics};

use bevy_ui_foundation::input::soft_keyboard::{
    SoftKeyboardEnterKey, SoftKeyboardHints, SoftKeyboardInputMode, sync_soft_keyboard_hints,
};

/// Maps a Material text-field state to the hints for the on-screen keyboard.
pub(super) const fn soft_keyboard_hints_for_field(state: &Md3TextFieldState) -> SoftKeyboardHints {
    use super::editing_value::{Md3KeyboardType, Md3TextInputAction};
    let input_mode = match state.keyboard_type {
        Md3KeyboardType::Text => SoftKeyboardInputMode::Text,
        Md3KeyboardType::Multiline => SoftKeyboardInputMode::Multiline,
        Md3KeyboardType::Number => SoftKeyboardInputMode::Number,
        Md3KeyboardType::Decimal => SoftKeyboardInputMode::Decimal,
        Md3KeyboardType::Email => SoftKeyboardInputMode::Email,
        Md3KeyboardType::Url => SoftKeyboardInputMode::Url,
    };
    let enter_key = match state.text_input_action {
        Md3TextInputAction::Submit | Md3TextInputAction::Newline => SoftKeyboardEnterKey::Default,
        Md3TextInputAction::Next => SoftKeyboardEnterKey::Next,
        Md3TextInputAction::Previous => SoftKeyboardEnterKey::Previous,
        Md3TextInputAction::Done => SoftKeyboardEnterKey::Done,
        Md3TextInputAction::Go => SoftKeyboardEnterKey::Go,
        Md3TextInputAction::Search => SoftKeyboardEnterKey::Search,
    };
    SoftKeyboardHints {
        obscured: state.obscure_text,
        autocorrect: state.autocorrect_enabled(),
        input_mode,
        enter_key,
        capitalization: state.text_capitalization,
    }
}

/// Maps a Material search-bar state to the hints for the on-screen keyboard.
pub(super) fn soft_keyboard_hints_for_search() -> SoftKeyboardHints {
    SoftKeyboardHints {
        input_mode: SoftKeyboardInputMode::Search,
        enter_key: SoftKeyboardEnterKey::Search,
        ..SoftKeyboardHints::default()
    }
}

/// Push/pull synchronisation of every native mirror with its owner state.
///
/// In `Update`, after the keyboard system: headless hosts run the full
/// bidirectional bridge (`sync_native_field` / `sync_native_search`);
/// native hosts run only the deferring push phase here and let
/// `project_native_text_edits_system` (`PostUpdate`) pull native edits back
/// first (see the module docs).
///
/// Native hosts also move the focus of an enabled widget to its editor.
/// Bevy focuses the widget on each press and with Tab, and an editor
/// without the focus loses its selection.
pub fn sync_native_text_input_system(
    mut commands: Commands,
    native_editing: Option<Res<NativeTextInputActive>>,
    mut focus: Option<ResMut<InputFocus>>,
    mut fields: Query<(&mut Md3TextFieldState, Option<&Md3Disabled>)>,
    mut searches: Query<(&mut Md3SearchState, Option<&Md3Disabled>)>,
    mut natives: Query<(
        Entity,
        &mut Md3NativeTextInput,
        &mut EditableText,
        Option<&TextReadWriteMode>,
        Option<&mut SoftKeyboardHints>,
    )>,
    blocks: Query<&ComputedTextBlock>,
) {
    let native_active = native_editing.as_deref().is_some_and(|enabled| enabled.0);
    for (native_entity, mut native, mut editable, mode, mut hints) in &mut natives {
        let owner = native.owner;
        if native_active
            && (fields
                .get(owner)
                .is_ok_and(|(state, disabled)| state.enabled && disabled.is_none())
                || searches
                    .get(owner)
                    .is_ok_and(|(_, disabled)| disabled.is_none()))
            && let Some(focus) = focus.as_mut().filter(|focus| focus.get() == Some(owner))
        {
            focus.set(native_entity, FocusCause::Navigated);
        }
        if let Ok((state, disabled)) = fields.get_mut(owner) {
            let read_only = disabled.is_some() || !state.enabled || state.read_only;
            sync_text_read_write_mode(&mut commands, native_entity, read_only, mode);
            let desired_hints = soft_keyboard_hints_for_field(&state);
            sync_soft_keyboard_hints(&mut commands, native_entity, hints.as_mut(), desired_hints);
            let visual_lines = blocks.get(native_entity).ok().and_then(|block| {
                let display = state.display_text();
                TextLayoutMetrics::from_computed_text_block(block, &display)
                    .map(|metrics| metrics.line_count())
                    .filter(|lines| *lines > 0)
            });
            if native_active {
                push_native_field(state, &mut native, &mut editable, visual_lines);
            } else {
                sync_native_field(
                    &mut commands,
                    owner,
                    state,
                    read_only,
                    &mut native,
                    &mut editable,
                    false,
                    visual_lines,
                );
            }
        } else if let Ok((state, disabled)) = searches.get_mut(owner) {
            let read_only = disabled.is_some() || state.read_only;
            sync_text_read_write_mode(&mut commands, native_entity, read_only, mode);
            let desired_hints = soft_keyboard_hints_for_search();
            sync_soft_keyboard_hints(&mut commands, native_entity, hints.as_mut(), desired_hints);
            if native_active {
                push_native_search(state, &mut native, &mut editable);
            } else {
                sync_native_search(
                    &mut commands,
                    owner,
                    state,
                    read_only,
                    &mut native,
                    &mut editable,
                    false,
                );
            }
        }
    }
}

/// Whether the native editor currently holds an `IME` composition
/// (its compose range is present).
///
/// The committed-buffer pull keys its `TruncateAfterCompositionEnds`
/// exemption off this live buffer state, not the state's preedit
/// mirror, which the projection phase only refreshes after the pull. A
/// just-committed composition must already truncate in the same pull
/// (md-inputs WP-5/T10).
fn native_is_composing(editable: &EditableText) -> bool {
    editable.editor().raw_compose().is_some()
}

/// Mirrors the native limits of a text field onto its buffer (shared by
/// the headless bridge and the native push phase).
fn sync_native_field_flags(
    editable: &mut Mut<'_, EditableText>,
    state: &Md3TextFieldState,
    visual_lines: Option<usize>,
) {
    // md-inputs WP-5/T10: the buffer limit is the *effective* limit —
    // `None` for `EnforcementNone` fields and while a composition is
    // live on either side, so the native editor can grow past the
    // limit exactly where the Material state accepts it.
    let effective =
        state.effective_max_chars(state.is_composing() || native_is_composing(editable));
    if editable.max_characters != effective {
        editable.max_characters = effective;
    }
    // md-inputs WP-1/T02: the native newline mode follows the effective
    // multiline mode per frame, so a runtime `max_lines`/`expands`
    // change reaches the native editor (and its Enter handling)
    // without a respawn.
    let allow_newlines = state.effective_multiline();
    if editable.allow_newlines != allow_newlines {
        editable.allow_newlines = allow_newlines;
    }
    // MAT-04/33: the native editor's visible-line count is the shell's
    // line contract — the shaped visual (soft-wrapped) line count when
    // available, otherwise the hard-line count, clamped between
    // `min_lines` and `max_lines`; unbounded (`None`) for `expands`.
    let visible_lines = if state.expands {
        None
    } else {
        let (minimum, maximum) = state.visible_line_bounds();
        let content_lines = visual_lines.unwrap_or_else(|| state.visible_line_count());
        Some(crate::usize_to_f32(content_lines.clamp(minimum, maximum)))
    };
    if editable.visible_lines != visible_lines {
        editable.visible_lines = visible_lines;
    }
}

/// Native-mode push phase for a text field: forwards a programmatic
/// controller write (value/caret/selection) into the buffer and records
/// it as the agreed stand. Never reads the buffer back — that is the
/// pull phase's job (`native_projection`).
fn push_native_field(
    state: Mut<'_, Md3TextFieldState>,
    native: &mut Mut<'_, Md3NativeTextInput>,
    editable: &mut Mut<'_, EditableText>,
    visual_lines: Option<usize>,
) {
    sync_native_field_flags(editable, &state, visual_lines);
    if !state.is_changed() && native.has_synced_selection {
        return;
    }
    if native_push_deferred(&native.synced_value, editable) {
        return;
    }
    let representation =
        masked_if_obscured(&state.value, state.obscure_text, state.obscuring_character);
    push_state_value(
        native,
        editable,
        &state.value,
        &representation,
        state.cursor,
        state.selection,
        true,
    );
}

/// Native-mode push phase for a search query (see [`push_native_field`]).
fn push_native_search(
    state: Mut<'_, Md3SearchState>,
    native: &mut Mut<'_, Md3NativeTextInput>,
    editable: &mut Mut<'_, EditableText>,
) {
    if editable.max_characters != state.max_chars {
        editable.max_characters = state.max_chars;
    }
    // Search stays strictly single-line (md-inputs WP-1/T02), whatever a
    // host previously wrote into the native buffer flag.
    if editable.allow_newlines {
        editable.allow_newlines = false;
    }
    if !state.is_changed() && native.has_synced_selection {
        return;
    }
    if native_push_deferred(&native.synced_value, editable) {
        return;
    }
    push_state_value(
        native,
        editable,
        &state.query,
        &state.query,
        state.cursor,
        state.selection,
        true,
    );
}

/// Writes the buffer representation of a state value into the native
/// buffer, records it as synchronised, and re-applies the Material
/// caret/selection to the native editor.
///
/// `raw_value` and `representation` are the same text unless the field
/// is obscured, in which case `representation` is the masked string
/// (md-inputs WP-1/T01). Only the representation ever reaches the
/// native buffer, while `cursor`/`selection` are raw byte offsets that
/// [`byte_in_representation`] translates into the representation's
/// geometry through grapheme indices. The mirror records the
/// representation as its comparison stand and the raw caret/selection
/// as the agreed selection.
///
/// `set_text` leaves the editor's old selection untouched (only clamped
/// by the next layout), so the caret is restored explicitly. When
/// `queue_edits` is set (native plugin installed) the selection is
/// rebuilt from the text start with queued `TextEdit` moves. Either way
/// the agreed caret is recorded in the mirror so later native selection
/// changes can be told apart from our own pushes.
pub(super) fn push_state_value(
    native: &mut Mut<'_, Md3NativeTextInput>,
    editable: &mut Mut<'_, EditableText>,
    raw_value: &str,
    representation: &str,
    cursor: usize,
    selection: Option<(usize, usize)>,
    queue_edits: bool,
) {
    if editable.value() != representation {
        editable.editor_mut().set_text(representation);
    }
    let caret_changed = native.synced_cursor != cursor || native.synced_selection != selection;
    let representation_changed = native.synced_value != representation;
    if queue_edits && (caret_changed || representation_changed) {
        let grapheme_of = |byte: usize| grapheme_index_of_byte(raw_value, byte);
        let anchor = selection.map(|(start, end)| if cursor >= end { start } else { end });
        queue_selection_edits(
            editable,
            grapheme_of(cursor),
            anchor.map(grapheme_of),
            grapheme_count(representation),
        );
    }
    if native.synced_value != representation {
        record_synced_value(&mut native.synced_value, representation);
    }
    record_synced_selection(native, cursor, selection);
}

/// Translates a raw byte offset into the byte offset of the same
/// grapheme index in `representation` (md-inputs WP-1/T01).
///
/// The raw value and its masked representation share their grapheme
/// index space (one mask character per cluster), so the translation is
/// the identity for unobscured fields and snaps interior offsets down
/// to the containing cluster, exactly like
/// [`grapheme_index_of_byte`].
fn byte_in_representation(raw_value: &str, representation: &str, raw_byte: usize) -> usize {
    let grapheme = grapheme_index_of_byte(raw_value, raw_byte);
    truncate_graphemes(representation, grapheme).len()
}

/// Records the agreed caret/selection and marks the baseline established.
pub(super) fn record_synced_selection(
    native: &mut Mut<'_, Md3NativeTextInput>,
    cursor: usize,
    selection: Option<(usize, usize)>,
) {
    native
        .reborrow()
        .map_unchanged(|native| &mut native.synced_cursor)
        .set_if_neq(cursor);
    native
        .reborrow()
        .map_unchanged(|native| &mut native.synced_selection)
        .set_if_neq(selection);
    native
        .reborrow()
        .map_unchanged(|native| &mut native.has_synced_selection)
        .set_if_neq(true);
}

/// Whether the native caret differs from the last mirrored caret.
pub(super) fn native_selection_diverged(
    native: &Md3NativeTextInput,
    editable: &EditableText,
) -> bool {
    native.has_synced_selection
        && native_selection_key(editable) != (native.synced_cursor, native.synced_selection)
}

/// Whether the native caret differs from the last mirrored caret of a
/// text field, translating the mirrored raw offsets into the buffer
/// representation for obscured fields (md-inputs WP-1/T01).
pub(super) fn native_field_selection_diverged(
    native: &Md3NativeTextInput,
    editable: &EditableText,
    state: &Md3TextFieldState,
) -> bool {
    if !native.has_synced_selection {
        return false;
    }
    if !state.obscure_text {
        return native_selection_key(editable) != (native.synced_cursor, native.synced_selection);
    }
    let representation =
        masked_if_obscured(&state.value, state.obscure_text, state.obscuring_character);
    let expected_cursor =
        byte_in_representation(&state.value, &representation, native.synced_cursor);
    let expected_selection = native.synced_selection.map(|(start, end)| {
        (
            byte_in_representation(&state.value, &representation, start),
            byte_in_representation(&state.value, &representation, end),
        )
    });
    native_selection_key(editable) != (expected_cursor, expected_selection)
}

/// Applies the headless two-way sync for one native mirror of an
/// [`Md3TextFieldState`] (native hosts use the split push/pull phases;
/// see the module docs).
fn sync_native_field(
    commands: &mut Commands,
    owner: Entity,
    mut state: Mut<'_, Md3TextFieldState>,
    read_only: bool,
    native: &mut Mut<'_, Md3NativeTextInput>,
    editable: &mut Mut<'_, EditableText>,
    queue_edits: bool,
    visual_lines: Option<usize>,
) {
    sync_native_field_flags(editable, &state, visual_lines);
    let state_changed = state.is_changed();
    let native_diverged = editable.value() != native.synced_value.as_str();
    if state_changed && native_diverged && !read_only {
        // Both sides changed this frame: the native edit wins the text, the
        // Material caret captured before the pull is restored afterwards.
        let saved_cursor = state.cursor;
        let saved_selection = state.selection;
        pull_native_field_text(commands, owner, &mut state, editable, &native.synced_value);
        match saved_selection {
            Some((start, end)) => {
                let anchor = if saved_cursor >= end { start } else { end };
                state.set_selection(anchor, saved_cursor);
            }
            None => state.set_cursor(saved_cursor),
        }
        let representation =
            masked_if_obscured(&state.value, state.obscure_text, state.obscuring_character);
        push_state_value(
            native,
            editable,
            &state.value,
            &representation,
            state.cursor,
            state.selection,
            queue_edits,
        );
    } else if state_changed {
        // Only the committed value is exported: the `IME` preedit is
        // spliced into the display by the visual sync, never pushed.
        let representation =
            masked_if_obscured(&state.value, state.obscure_text, state.obscuring_character);
        push_state_value(
            native,
            editable,
            &state.value,
            &representation,
            state.cursor,
            state.selection,
            queue_edits,
        );
    } else if native_diverged && !read_only {
        pull_native_field_text(commands, owner, &mut state, editable, &native.synced_value);
        apply_native_selection(editable, &mut state);
        // The native caret is already in place for an unobscured field;
        // record it as agreed instead of queueing edits that would
        // rebuild the same selection. An obscured push rewrites the
        // buffer with mask characters of different byte lengths, so
        // the caret is rebuilt in buffer geometry there (WP-1/T01).
        let representation =
            masked_if_obscured(&state.value, state.obscure_text, state.obscuring_character);
        push_state_value(
            native,
            editable,
            &state.value,
            &representation,
            state.cursor,
            state.selection,
            queue_edits && state.obscure_text,
        );
    } else if !native.has_synced_selection {
        record_synced_selection(native, state.cursor, state.selection);
    } else if queue_edits && native_field_selection_diverged(native, editable, &state) {
        // Selection-only native change (shift-selection, select-all): pull
        // the caret into the Material state and treat it as already agreed.
        apply_native_selection(editable, &mut state);
        record_synced_selection(native, state.cursor, state.selection);
    }
}

/// Pulls the native buffer text into a text field state (sanitised and
/// formatted), emitting `Md3TextChanged` on any change.
///
/// For an obscured field `synced_value` is the masked comparison stand
/// and the buffer evolved from it, so the raw candidate is rebuilt by
/// applying the grapheme diff between the two to the current raw value
/// (md-inputs WP-1/T01); the masked string itself is never adopted.
pub(super) fn pull_native_field_text(
    commands: &mut Commands,
    owner: Entity,
    state: &mut Md3TextFieldState,
    editable: &EditableText,
    synced_value: &str,
) {
    // MAT-05: capture the pre-edit stand for the reveal decision
    // (exactly-one-grapheme growth at the old caret,
    // `editable_text.dart:3768,3773`); `set_value_with_limit` clears
    // any pending reveal, so the pull re-arms after it.
    let before_graphemes = grapheme_count(&state.value);
    let before_caret = grapheme_index_of_byte(&state.value, state.cursor);
    let native_text = editable.value().to_string();
    let candidate = if state.obscure_text {
        let caret_grapheme = grapheme_index_of_byte(&native_text, native_selection_key(editable).0);
        obscured_value_after_pull(&state.value, synced_value, &native_text, caret_grapheme)
    } else {
        native_text
    };
    // md-inputs WP-30-1: a native pull is a user edit, so the newly
    // inserted run gets the same smart-punctuation/capitalization
    // preparation as the headless user-insert paths.
    let candidate = state.prepare_pulled_text(&state.value, &candidate);
    let allow_newlines = state.effective_multiline();
    // md-inputs WP-5/T10: a native pull is a user edit, so it
    // truncates to the *effective* limit for the buffer's live
    // composing state (`set_value_with_limit`, not the always-
    // truncating programmatic `set_value`).
    let effective = state.effective_max_chars(native_is_composing(editable));
    let sanitized = sanitize_native_buffer(&candidate, effective, allow_newlines);
    // Native edits go through the same formatter pipeline as the
    // Material keyboard path (`EditableText._formatAndSetValue`).
    let formatted = state.format_text(&sanitized);
    if let Some(changed) = state.set_value_with_limit(owner, formatted, effective) {
        commands.trigger(changed);
        state.refresh_obscure_reveal(before_graphemes, before_caret);
    }
}

/// Applies the headless two-way sync for one native mirror of an
/// [`Md3SearchState`] (see [`sync_native_field`]).
fn sync_native_search(
    commands: &mut Commands,
    owner: Entity,
    mut state: Mut<'_, Md3SearchState>,
    read_only: bool,
    native: &mut Mut<'_, Md3NativeTextInput>,
    editable: &mut Mut<'_, EditableText>,
    queue_edits: bool,
) {
    if editable.max_characters != state.max_chars {
        editable.max_characters = state.max_chars;
    }
    // Search stays strictly single-line (md-inputs WP-1/T02), whatever a
    // host previously wrote into the native buffer flag.
    if editable.allow_newlines {
        editable.allow_newlines = false;
    }
    let state_changed = state.is_changed();
    let native_diverged = editable.value() != native.synced_value.as_str();
    if state_changed && native_diverged && !read_only {
        let saved_cursor = state.cursor;
        let saved_selection = state.selection;
        pull_native_search_text(commands, owner, &mut state, editable);
        match saved_selection {
            Some((start, end)) => {
                let anchor = if saved_cursor >= end { start } else { end };
                state.set_selection(anchor, saved_cursor);
            }
            None => state.set_cursor(saved_cursor),
        }
        push_state_value(
            native,
            editable,
            &state.query,
            &state.query,
            state.cursor,
            state.selection,
            queue_edits,
        );
    } else if state_changed {
        push_state_value(
            native,
            editable,
            &state.query,
            &state.query,
            state.cursor,
            state.selection,
            queue_edits,
        );
    } else if native_diverged && !read_only {
        pull_native_search_text(commands, owner, &mut state, editable);
        apply_native_search_selection(editable, &mut state);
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
    } else if queue_edits && native_selection_diverged(native, editable) {
        // Without the native pipeline the editor selection is never
        // maintained (it sits at 0), so only pull when it is real.
        apply_native_search_selection(editable, &mut state);
        record_synced_selection(native, state.cursor, state.selection);
    }
}

/// Pulls the native buffer text into a search state (sanitised), emitting
/// `Md3TextChanged` on any change.
pub(super) fn pull_native_search_text(
    commands: &mut Commands,
    owner: Entity,
    state: &mut Md3SearchState,
    editable: &EditableText,
) {
    let native_text = editable.value().to_string();
    let sanitized = sanitize_native_buffer(&native_text, state.max_chars, false);
    if let Some(changed) = state.set_query(owner, sanitized) {
        // Native typing opens the view, like the headless keyboard path
        // (Flutter `onChanged` → `openView`).
        if state.focused {
            state.apply_expanded(true);
        }
        commands.trigger(changed);
    }
}

/// Mirrors the native selection into [`Md3TextFieldState`].
///
/// The state setters snap both offsets down to grapheme-cluster
/// boundaries, matching the cluster stepping of `bevy_text`'s native
/// deletion and cursor edits even when the native value was reformatted
/// or truncated on the way back.
///
/// For an obscured field the native offsets address the masked buffer,
/// so they are translated through grapheme indices into raw byte offsets
/// first (md-inputs WP-1/T01). The raw and masked grapheme counts agree
/// because the pull applied the same diff to the value.
pub(super) fn apply_native_selection(editable: &EditableText, state: &mut Md3TextFieldState) {
    let (focus, selection) = native_selection_key(editable);
    if !state.obscure_text {
        match selection {
            None => state.set_cursor(focus),
            Some((start, end)) => {
                let anchor = if focus >= end { start } else { end };
                state.set_selection(anchor, focus);
            }
        }
        return;
    }
    let buffer = editable.value().to_string();
    let to_raw = |buffer_byte: usize| {
        let grapheme = grapheme_index_of_byte(&buffer, buffer_byte);
        truncate_graphemes(&state.value, grapheme).len()
    };
    let raw_focus = to_raw(focus);
    match selection {
        None => state.set_cursor(raw_focus),
        Some((start, end)) => {
            let (raw_start, raw_end) = (to_raw(start), to_raw(end));
            let anchor = if raw_focus >= raw_end {
                raw_start
            } else {
                raw_end
            };
            state.set_selection(anchor, raw_focus);
        }
    }
}

/// Mirrors the native selection into [`Md3SearchState`].
pub(super) fn apply_native_search_selection(editable: &EditableText, state: &mut Md3SearchState) {
    let (focus, selection) = native_selection_key(editable);
    match selection {
        None => state.set_cursor(focus),
        Some((start, end)) => {
            let anchor = if focus >= end { start } else { end };
            state.set_selection(anchor, focus);
        }
    }
}

/// Sanitises a native buffer pull and enforces the grapheme limit.
///
/// Single-line text (and every search query) must not gain `\n`/`\r`
/// from pasted or composed text, mirroring Flutter's
/// `FilteringTextInputFormatter.singleLineFormatter` for
/// `maxLines == 1` (`editable_text.dart:990-994`).
///
/// An effectively multiline field keeps `\n` and only normalises `\r`
/// away (md-inputs WP-1/T02). The limit is re-applied because the native
/// widget counts characters while Material counts user-perceived
/// grapheme clusters.
fn sanitize_native_buffer(text: &str, max_chars: Option<usize>, allow_newlines: bool) -> String {
    let mut cleaned = String::with_capacity(text.len());
    if allow_newlines {
        cleaned.extend(text.chars().filter(|ch| *ch != '\r'));
    } else {
        cleaned.extend(text.chars().filter(|ch| !matches!(*ch, '\n' | '\r')));
    }
    match max_chars {
        Some(max) => truncate_graphemes(&cleaned, max).to_owned(),
        None => cleaned,
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::expect_used,
        reason = "test fixtures assert on spawned entities"
    )]
    use bevy::app::App;
    use bevy::prelude::MinimalPlugins;
    use bevy::text::EditableText;

    use super::super::Md3TextInputsPlugin;
    use super::super::markers::Md3NativeTextInput;
    use super::super::text_state::{Md3TextFieldState, native_editable_text};

    fn setup() -> (App, bevy::ecs::entity::Entity, bevy::ecs::entity::Entity) {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(Md3TextInputsPlugin);
        let owner = app
            .world_mut()
            .spawn(Md3TextFieldState::with_value("hello"))
            .id();
        let native = app
            .world_mut()
            .spawn((
                Md3NativeTextInput::new(owner, "hello"),
                native_editable_text("hello", None, false),
            ))
            .id();
        app.update();
        (app, owner, native)
    }

    #[test]
    fn material_selection_is_recorded_on_the_native_mirror() {
        let (mut app, owner, native) = setup();
        app.world_mut()
            .get_mut::<Md3TextFieldState>(owner)
            .expect("state")
            .set_selection(1, 3);
        app.update();
        let mirror = app
            .world()
            .get::<Md3NativeTextInput>(native)
            .expect("mirror");
        assert_eq!(mirror.synced_selection, Some((1, 3)));
        assert_eq!(mirror.synced_cursor, 3);
    }

    #[test]
    fn native_edit_wins_text_and_material_selection_is_restored() {
        let (mut app, owner, native) = setup();
        app.world_mut()
            .get_mut::<Md3TextFieldState>(owner)
            .expect("state")
            .set_selection(1, 3);
        app.update();

        // Same-frame native text edit plus a new Material selection move:
        // the native text wins, the Material selection is restored onto it.
        {
            let mut editable = app
                .world_mut()
                .get_mut::<EditableText>(native)
                .expect("editable");
            editable.editor_mut().set_text("hello!");
        }
        app.world_mut()
            .get_mut::<Md3TextFieldState>(owner)
            .expect("state")
            .set_selection(1, 3);
        app.update();

        let state = app.world().get::<Md3TextFieldState>(owner).expect("state");
        assert_eq!(state.value, "hello!");
        assert_eq!(state.selection, Some((1, 3)));
        let mirror = app
            .world()
            .get::<Md3NativeTextInput>(native)
            .expect("mirror");
        assert_eq!(mirror.synced_value, "hello!");
        assert_eq!(mirror.synced_selection, Some((1, 3)));
    }

    /// md-inputs WP-1/T01 diff oracle: inserted graphemes are the real
    /// characters between the common masked prefix/suffix, a pure
    /// deletion is located by the native caret, and replacement mixes
    /// both. Flutter reference: obscured fields keep the raw value in
    /// the controller and only mask at paint time
    /// (`text_field.dart:274,330-345`).
    #[test]
    fn obscured_diff_applies_insert_delete_and_replace_to_the_raw_value() {
        use super::obscured_value_after_pull;

        // Append a typed character after five masks.
        assert_eq!(
            obscured_value_after_pull("hello", "•••••", "•••••x", 6),
            "hellox"
        );
        // Insert in the middle: the real character breaks the mask run.
        assert_eq!(
            obscured_value_after_pull("hello", "•••••", "••x•••", 3),
            "hexllo"
        );
        // Delete the middle grapheme: the buffer lost one mask and the
        // caret rests at the deletion site (grapheme 2).
        assert_eq!(
            obscured_value_after_pull("hello", "•••••", "••••", 2),
            "helo"
        );
        // Replace a selection: two masks became one real character.
        assert_eq!(
            obscured_value_after_pull("hello", "•••••", "••x••", 3),
            "hexlo"
        );
        // Multi-byte raw graphemes keep their bytes; the mask stand has
        // one bullet per cluster.
        assert_eq!(obscured_value_after_pull("aé🙂", "•••", "•••z", 4), "aé🙂z");
    }

    #[test]
    fn obscured_value_after_pull_does_not_panic_when_deleted_exceeds_raw_len() {
        use super::obscured_value_after_pull;

        // Two masked graphemes deleted from a one-grapheme raw value:
        // the end index must clamp into the raw bounds.
        assert_eq!(obscured_value_after_pull("a", "••", "", 0), "");
    }

    fn obscured_setup() -> (App, bevy::ecs::entity::Entity, bevy::ecs::entity::Entity) {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(Md3TextInputsPlugin);
        let mut state = Md3TextFieldState::with_value("hello");
        state.obscure_text = true;
        let owner = app.world_mut().spawn(state).id();
        let native = app
            .world_mut()
            .spawn((
                Md3NativeTextInput::new(owner, "•••••"),
                native_editable_text("•••••", None, false),
            ))
            .id();
        app.update();
        (app, owner, native)
    }

    /// WP-1/T01: a headless edit of an obscured field pushes only mask
    /// characters into the native buffer and the mirror; the raw value
    /// never reaches either sink.
    #[test]
    fn obscured_headless_edit_pushes_only_mask_graphemes() {
        let (mut app, owner, native) = obscured_setup();
        let _ = app
            .world_mut()
            .get_mut::<Md3TextFieldState>(owner)
            .expect("state")
            .insert_char(owner, '!');
        app.update();

        let editable = app.world().get::<EditableText>(native).expect("editable");
        assert_eq!(editable.value(), "••••••");
        let mirror = app
            .world()
            .get::<Md3NativeTextInput>(native)
            .expect("mirror");
        assert_eq!(mirror.synced_value, "••••••");
        assert_eq!(
            app.world()
                .get::<Md3TextFieldState>(owner)
                .expect("state")
                .value,
            "hello!"
        );
    }

    /// WP-1/T01: a native edit of the masked buffer (a typed real
    /// character among the masks) pulls back as that real character in
    /// the raw value, and the buffer is re-masked by the push.
    #[test]
    fn obscured_native_edit_pulls_real_characters_and_remasks() {
        let (mut app, owner, native) = obscured_setup();
        {
            let mut editable = app
                .world_mut()
                .get_mut::<EditableText>(native)
                .expect("editable");
            editable.editor_mut().set_text("••x•••");
        }
        app.update();
        app.update();

        assert_eq!(
            app.world()
                .get::<Md3TextFieldState>(owner)
                .expect("state")
                .value,
            "hexllo"
        );
        let editable = app.world().get::<EditableText>(native).expect("editable");
        assert_eq!(editable.value(), "••••••");
    }

    /// WP-1/T02: a multiline pull keeps `\n` (dropping `\r`), a
    /// single-line pull strips breaks, and a runtime `max_lines`
    /// change flips the native `allow_newlines` flag. Flutter
    /// reference: `maxLines == 1` installs the single-line formatter
    /// (`editable_text.dart:990-994`).
    #[test]
    fn multiline_pull_sanitisation_and_allow_newlines_follow_max_lines() {
        let (mut app, owner, native) = setup();
        {
            let mut editable = app
                .world_mut()
                .get_mut::<EditableText>(native)
                .expect("editable");
            editable.editor_mut().set_text("a\nb");
        }
        app.update();
        assert_eq!(
            app.world()
                .get::<Md3TextFieldState>(owner)
                .expect("state")
                .value,
            "ab",
            "single-line pull strips the break"
        );
        assert!(
            !app.world()
                .get::<EditableText>(native)
                .expect("editable")
                .allow_newlines
        );

        // Runtime switch to multiline: the flag follows on the next sync.
        app.world_mut()
            .get_mut::<Md3TextFieldState>(owner)
            .expect("state")
            .max_lines = 3;
        app.update();
        assert!(
            app.world()
                .get::<EditableText>(native)
                .expect("editable")
                .allow_newlines,
            "runtime max_lines change reaches the native buffer"
        );

        {
            let mut editable = app
                .world_mut()
                .get_mut::<EditableText>(native)
                .expect("editable");
            editable.editor_mut().set_text("a\r\nb");
        }
        app.update();
        assert_eq!(
            app.world()
                .get::<Md3TextFieldState>(owner)
                .expect("state")
                .value,
            "a\nb",
            "multiline pull keeps the break and normalises CRLF"
        );
    }

    /// MAT-04: the native `visible_lines` projection follows the
    /// clamped hard-line count (`minLines: 2, maxLines: 4` reserves 2,
    /// grows to the content, clamps at 4), and `expands` projects
    /// unbounded (`None`) plus `allow_newlines`. Flutter reference:
    /// growth between min/max then scroll
    /// (`editable_text.dart:1292-1296`), `expands` fills the parent
    /// (`:1354-1375`).
    #[test]
    fn visible_lines_follow_the_line_contract() {
        let (mut app, owner, native) = setup();
        app.world_mut()
            .get_mut::<Md3TextFieldState>(owner)
            .expect("state")
            .min_lines = 2;
        app.world_mut()
            .get_mut::<Md3TextFieldState>(owner)
            .expect("state")
            .max_lines = 4;
        app.update();
        assert_eq!(
            app.world()
                .get::<EditableText>(native)
                .expect("editable")
                .visible_lines,
            Some(2.0),
            "empty one-line content reserves the 2-line minimum"
        );
        let _ = app
            .world_mut()
            .get_mut::<Md3TextFieldState>(owner)
            .expect("state")
            .set_value(owner, "a\nb\nc");
        app.update();
        assert_eq!(
            app.world()
                .get::<EditableText>(native)
                .expect("editable")
                .visible_lines,
            Some(3.0),
            "content grows the visible count"
        );
        assert!(
            app.world()
                .get::<EditableText>(native)
                .expect("editable")
                .allow_newlines
        );
        let _ = app
            .world_mut()
            .get_mut::<Md3TextFieldState>(owner)
            .expect("state")
            .set_value(owner, "a\nb\nc\nd\ne\nf");
        app.update();
        assert_eq!(
            app.world()
                .get::<EditableText>(native)
                .expect("editable")
                .visible_lines,
            Some(4.0),
            "content past maxLines clamps (the editor scrolls)"
        );

        app.world_mut()
            .get_mut::<Md3TextFieldState>(owner)
            .expect("state")
            .expands = true;
        app.update();
        let editable = app.world().get::<EditableText>(native).expect("editable");
        assert_eq!(editable.visible_lines, None, "expands is unbounded");
        assert!(editable.allow_newlines, "expands accepts breaks");
    }

    /// WP-1/T02: the search mirror stays strictly single-line — the
    /// native flag is forced off and pulled breaks are stripped.
    #[test]
    fn search_mirror_forces_single_line_mode() {
        use super::super::search_state::Md3SearchState;

        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(Md3TextInputsPlugin);
        let owner = app.world_mut().spawn(Md3SearchState::new()).id();
        let native = app
            .world_mut()
            .spawn((
                Md3NativeTextInput::new(owner, ""),
                native_editable_text("", None, true),
            ))
            .id();
        app.update();
        assert!(
            !app.world()
                .get::<EditableText>(native)
                .expect("editable")
                .allow_newlines,
            "search forces allow_newlines off"
        );

        {
            let mut editable = app
                .world_mut()
                .get_mut::<EditableText>(native)
                .expect("editable");
            editable.editor_mut().set_text("a\nb");
        }
        app.update();
        assert_eq!(
            app.world()
                .get::<Md3SearchState>(owner)
                .expect("search")
                .query,
            "ab"
        );
    }

    #[test]
    fn native_only_edit_pulls_back_into_the_state() {
        let (mut app, owner, native) = setup();
        {
            let mut editable = app
                .world_mut()
                .get_mut::<EditableText>(native)
                .expect("editable");
            editable.editor_mut().set_text("bye");
        }
        app.update();
        assert_eq!(
            app.world()
                .get::<Md3TextFieldState>(owner)
                .expect("state")
                .value,
            "bye"
        );
    }

    /// md-inputs WP-5/T10: an `EnforcementNone` pull keeps overlong
    /// native text (Flutter `MaxLengthEnforcement.none`,
    /// `services/text_formatter.dart:55-58`) and the buffer limit
    /// projects as `None`; the enforced pull still truncates per
    /// grapheme and projects `Some(limit)`.
    #[test]
    fn enforcement_none_pull_keeps_overlong_native_text() {
        use super::super::decoration::Md3CounterMode;

        let (mut app, owner, native) = setup();
        {
            let mut state = app
                .world_mut()
                .get_mut::<Md3TextFieldState>(owner)
                .expect("state");
            state.counter_mode = Md3CounterMode::EnforcementNone;
            state.max_chars = Some(3);
        }
        app.update();
        assert_eq!(
            app.world()
                .get::<EditableText>(native)
                .expect("editable")
                .max_characters,
            None,
            "EnforcementNone projects no native buffer limit"
        );
        {
            let mut editable = app
                .world_mut()
                .get_mut::<EditableText>(native)
                .expect("editable");
            editable.editor_mut().set_text("abcdef");
        }
        app.update();
        let state = app.world().get::<Md3TextFieldState>(owner).expect("state");
        assert_eq!(state.value, "abcdef", "the pull keeps the overlong text");
        assert!(state.is_over_limit());
    }

    /// md-inputs WP-5/T10: while a composition is live,
    /// `TruncateAfterCompositionEnds` projects no native buffer
    /// limit; a committed (non-composing) overlong pull truncates.
    #[test]
    fn truncate_after_composition_projects_no_limit_while_composing() {
        use super::super::decoration::Md3CounterMode;

        let (mut app, owner, native) = setup();
        {
            let mut state = app
                .world_mut()
                .get_mut::<Md3TextFieldState>(owner)
                .expect("state");
            state.counter_mode = Md3CounterMode::TruncateAfterCompositionEnds;
            state.max_chars = Some(3);
            state.set_ime_preedit("にに");
        }
        app.update();
        assert_eq!(
            app.world()
                .get::<EditableText>(native)
                .expect("editable")
                .max_characters,
            None,
            "a live composition suspends the native buffer limit"
        );

        // Composition over: the next overlong pull truncates again.
        app.world_mut()
            .get_mut::<Md3TextFieldState>(owner)
            .expect("state")
            .clear_ime_preedit();
        app.update();
        assert_eq!(
            app.world()
                .get::<EditableText>(native)
                .expect("editable")
                .max_characters,
            Some(3),
        );
        {
            let mut editable = app
                .world_mut()
                .get_mut::<EditableText>(native)
                .expect("editable");
            editable.editor_mut().set_text("abcdef");
        }
        app.update();
        let state = app.world().get::<Md3TextFieldState>(owner).expect("state");
        assert_eq!(
            state.value, "abc",
            "a committed pull truncates to the limit"
        );
    }
}
