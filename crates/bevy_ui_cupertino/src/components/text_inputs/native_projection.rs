//! Native editor projection: `EditableText` ↔ Cupertino controller
//! state (WP-11/A-03).
//!
//! Authority follows the installed pipeline, in ordered phases rather
//! than same-frame tie-breaking (the WP-10/A-04 pattern, adapted to
//! Cupertino's grapheme-indexed state):
//!
//! * **Native pipeline installed**
//!   ([`super::CupertinoNativeTextEditingEnabled`]): Bevy's
//!   `TextInputPlugin` is the live editor — keyboard, `IME`,
//!   clipboard, and pointer caret live only in `EditableText` on the
//!   value entity. The upstream `FocusedInput` observer queues edits,
//!   `apply_text_edits` applies them in `PostUpdate`
//!   (`EditableTextSystems`), and
//!   [`project_native_text_edits_system`] (registered right after that
//!   set) pulls the applied buffer into
//!   [`CupertinoTextFieldState`] — the crate equivalent of Flutter's
//!   `TextEditingController`
//!   (`flutter/lib/src/widgets/editable_text.dart:231`), so the
//!   Cupertino state is a pure controller projection: value, caret,
//!   selection, and `IME` preedit all mirror the editor, and
//!   `CupertinoTextChanged` fires once per accepted native change.
//!   Programmatic controller writes push the other way in `Update`
//!   ([`sync_native_text_input_system`]) and defer while native edits
//!   are in flight or the buffer still diverges from the agreed
//!   stand — the pull phase reconciles those first, so a live native
//!   edit deterministically lands before the next push.
//! * **Headless** (no `TextPlugin`/`TextInputPlugin`): there is no
//!   native edit application to order against, so
//!   [`sync_native_text_input_system`] keeps a bidirectional bridge in
//!   one pass — the Cupertino keyboard engine edits the state through
//!   its `TextEditCore` adapter and the push mirrors it, while a
//!   directly written buffer pulls back (sanitised, grapheme-limited).
//!   The both-sides-changed branch exists only on this path.
//!
//! The value entity carries the native [`TextInput`] marker (upstream
//! `#[require(EditableText)]`, `text_input.rs:71`) next to its
//! [`CupertinoTextFieldValueText`](super::CupertinoTextFieldValueText)
//! marker, linked to the owning root state by
//! [`CupertinoNativeTextInput`]; pointer clicks and autofocus focus
//! this entity (the sync system's focus redirect) so the upstream
//! plugin owns caret placement while focused. Read-only/disabled
//! contracts mirror onto the buffer as `TextReadWriteMode::ReadOnly`
//! (the component's absence is upstream's `Editable` default).
//!
//! Secure fields (Flutter `obscureText`, `text_field.dart:274`):
//! the buffer only ever holds the masked representation (one bullet
//! per grapheme cluster, [`CupertinoTextFieldState::display_text`]);
//! the mirror's `synced_value` is that masked stand. A pull diffs the
//! buffer against the stand and applies only the real
//! inserted/deleted graphemes to the raw value, so the secret never
//! reaches the buffer, the mirror, the value text (which paints
//! bullets), or the accessibility value. Native `Copy`/`Cut` edits
//! queued on a secure field are scrubbed before application
//! ([`veto_secure_clipboard_edits_system`]) — secure copy/cut stay
//! clipboard no-ops exactly like the headless engine, while paste
//! into a secure field is allowed. The `IME` preedit projects from
//! the editor's compose state into
//! [`CupertinoTextFieldState::preedit`] for display splicing and
//! clears on commit/cancel (the raw compose string is only ever
//! stored for masked display; it never enters the value or the
//! selected text).
//!
//! Pull sanitisation runs every adopted buffer through the state's
//! own insert pipeline ([`CupertinoTextFieldState::sanitize_native_pull`]):
//! single-line fields strip breaks (Flutter's `singleLineFormatter`,
//! `editable_text.dart:990-994`), multiline fields keep them, control
//! characters are dropped, smart dashes/quotes curl, and
//! `max_chars` truncates per grapheme cluster
//! (`LengthLimitingTextInputFormatter`, `text_formatter.dart:578-602`).
//! Whenever the accepted representation differs from the buffer
//! (masked, sanitised, truncated), the pull pushes the corrected
//! text back in the same pass and records it as the agreed stand, so
//! the phases converge without event loops and idle frames emit
//! nothing.

use bevy::ecs::change_detection::{DetectChanges, Mut};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::{Changed, Or, With};
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::text::{EditableText, TextEdit, TextReadWriteMode};
use bevy_ui_foundation::input::native_text::{
    grapheme_index_of_byte, native_preedit, native_push_deferred, native_selection_key,
    obscured_value_after_pull, queue_selection_edits, record_synced_value,
    seed_editor_letter_tracking, sync_text_read_write_mode,
};
use bevy_ui_foundation::input::soft_keyboard::{
    SoftKeyboardEnterKey, SoftKeyboardHints, SoftKeyboardInputMode, sync_soft_keyboard_hints,
};
use bevy_ui_foundation::text::{grapheme_count, truncate_graphemes};

use super::{CupertinoTextChanged, CupertinoTextFieldState};
use bevy_ui_foundation::{
    AutofillHints, AutofillSecret, NativeTextInputActive, sync_autofill_secret,
};

/// Maps the Cupertino text-field state to the hints for the on-screen keyboard.
pub(super) const fn soft_keyboard_hints(state: &CupertinoTextFieldState) -> SoftKeyboardHints {
    use super::state::{CupertinoKeyboardType, CupertinoTextInputAction};
    let input_mode = match state.keyboard_type {
        CupertinoKeyboardType::Text
        | CupertinoKeyboardType::Datetime
        | CupertinoKeyboardType::VisiblePassword => SoftKeyboardInputMode::Text,
        CupertinoKeyboardType::Multiline => SoftKeyboardInputMode::Multiline,
        CupertinoKeyboardType::Number => SoftKeyboardInputMode::Number,
        CupertinoKeyboardType::Phone => SoftKeyboardInputMode::Tel,
        CupertinoKeyboardType::EmailAddress => SoftKeyboardInputMode::Email,
        CupertinoKeyboardType::Url => SoftKeyboardInputMode::Url,
        CupertinoKeyboardType::None => SoftKeyboardInputMode::None,
    };
    let enter_key = match state.text_input_action {
        CupertinoTextInputAction::Submit | CupertinoTextInputAction::Newline => {
            SoftKeyboardEnterKey::Default
        }
        CupertinoTextInputAction::Done => SoftKeyboardEnterKey::Done,
        CupertinoTextInputAction::Next => SoftKeyboardEnterKey::Next,
        CupertinoTextInputAction::Previous => SoftKeyboardEnterKey::Previous,
        CupertinoTextInputAction::Search => SoftKeyboardEnterKey::Search,
        CupertinoTextInputAction::Go => SoftKeyboardEnterKey::Go,
        CupertinoTextInputAction::Send => SoftKeyboardEnterKey::Send,
    };
    SoftKeyboardHints {
        obscured: state.secure,
        autocorrect: state.autocorrect_enabled(),
        input_mode,
        enter_key,
        capitalization: state.text_capitalization,
    }
}

/// Native `TextInput` mirror of a text/search field value.
///
/// Sits on the value entity next to the native `TextInput` and
/// `EditableText` components and links that entity to the root owning
/// the [`CupertinoTextFieldState`]. `synced_value` is the buffer text
/// both sides last agreed on (the masked bullet stand for secure
/// fields — never the raw value); `synced_cursor` /
/// `synced_selection` are the agreed caret/selection as grapheme
/// indices into the raw value (`None` selection = collapsed at the
/// caret), matching the Cupertino state's own index space so no
/// byte translation is needed on the controller side.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct CupertinoNativeTextInput {
    /// Owning text/search field root entity.
    pub owner: Entity,
    /// Buffer representation last mirrored into `EditableText`
    /// (bullets for a secure field, the raw value otherwise).
    pub synced_value: String,
    /// Caret grapheme index last mirrored (end of `synced_value` at
    /// spawn).
    pub synced_cursor: usize,
    /// Ordered selection grapheme range last mirrored (`None` =
    /// collapsed at `synced_cursor`).
    pub synced_selection: Option<(usize, usize)>,
    /// Whether a caret/selection baseline has been established yet.
    ///
    /// A fresh native editor starts collapsed at `0` until the plugin
    /// applies its queued `TextEnd`, so the first sync records the
    /// controller caret as the baseline instead of pulling that
    /// transient native selection back.
    pub has_synced_selection: bool,
}

impl CupertinoNativeTextInput {
    /// Links a native text input buffer to its owning root.
    #[must_use]
    pub fn new(owner: Entity, value: impl Into<String>) -> Self {
        let synced_value = value.into();
        let synced_cursor = grapheme_count(&synced_value);
        Self {
            owner,
            synced_value,
            synced_cursor,
            synced_selection: None,
            has_synced_selection: false,
        }
    }
}

/// Builds the native [`EditableText`] buffer mirroring a field value.
///
/// `value` is the buffer representation (masked bullets for secure
/// fields); `allow_newlines` follows the effective multiline mode
/// and is re-synced per frame by [`sync_native_text_input_system`],
/// as is the grapheme limit (handed over as a character limit and
/// re-applied grapheme-wise on the pull path).
pub(super) fn native_editable_text(
    value: &str,
    max_chars: Option<usize>,
    allow_newlines: bool,
) -> EditableText {
    let mut editable = EditableText::new(value);
    editable.allow_newlines = allow_newlines;
    editable.max_characters = max_chars;
    // Found-text WP-7/T29: Bevy expresses the native caret reveal
    // margin as a viewport fraction (0.0..=0.5 per edge), not
    // Flutter's absolute 20px `scrollPadding`; 0.2 is Bevy's own
    // default step, pinned here so the native viewport keeps the
    // caret off the edges the way the headless 20px reveal does.
    editable.cursor_margin = bevy::math::Vec2::splat(0.2);
    editable
}

/// The native editor buffer for the value, with the bound text
/// style's tracking seeded into the editor style set: Bevy syncs the
/// editor styles from `TextFont`/`LineHeight`/`TextLayout` without
/// the `LetterSpacing` component, so the native-pipeline render would
/// otherwise lose it (see
/// [`seed_editor_letter_tracking`] in the foundation).
pub(super) fn tracked_native_editable_text(
    value: &str,
    max_chars: Option<usize>,
    allow_newlines: bool,
    tracking_px: f32,
) -> EditableText {
    let mut editable = native_editable_text(value, max_chars, allow_newlines);
    seed_editor_letter_tracking(&mut editable, tracking_px);
    editable
}

/// Push phase (and headless bridge) of the native mirror synchronisation.
///
/// In `Update`, after the keyboard system: native hosts run only the
/// deferring push here (plus the read/write-mode, flag, and focus
/// mirrors) and let [`project_native_text_edits_system`] pull native
/// edits back in `PostUpdate`; headless hosts run the full
/// bidirectional bridge. The focus redirect moves `InputFocus` from
/// the owning root (which carries `TabIndex` and receives
/// clicks/autofocus) onto the native value entity while the native
/// pipeline is installed, so the upstream editor is the focused
/// editor for pointer, tab, and autofocus entry alike.
pub fn sync_native_text_input_system(
    mut commands: Commands,
    native_editing: Option<Res<NativeTextInputActive>>,
    mut focus: Option<ResMut<InputFocus>>,
    mut fields: Query<&mut CupertinoTextFieldState>,
    mut natives: Query<(
        Entity,
        &mut CupertinoNativeTextInput,
        &mut EditableText,
        Option<&TextReadWriteMode>,
        Option<&mut SoftKeyboardHints>,
    )>,
) {
    let native_active = native_editing.as_deref().is_some_and(|enabled| enabled.0);
    for (entity, mut mirror, mut editable, mode, mut hints) in &mut natives {
        let owner = mirror.owner;
        let Ok(state) = fields.get_mut(owner) else {
            continue;
        };
        let read_only = state.read_only || state.disabled;
        sync_text_read_write_mode(&mut commands, entity, read_only, mode);
        sync_native_flags(&mut editable, &state);
        let desired_hints = soft_keyboard_hints(&state);
        sync_soft_keyboard_hints(&mut commands, entity, hints.as_mut(), desired_hints);
        if native_active {
            if !state.disabled
                && let Some(focus) = focus.as_mut().filter(|focus| focus.get() == Some(owner))
            {
                focus.set(entity, FocusCause::Navigated);
            }
            push_native_field(state, &mut mirror, &mut editable);
        } else {
            sync_headless_field(
                &mut commands,
                owner,
                state,
                read_only,
                &mut mirror,
                &mut editable,
            );
        }
    }
}

/// Pull phase: projects applied native edits into the controller states.
///
/// Registered in `PostUpdate` after `EditableTextSystems` by
/// `CupertinoTextInputsPlugin`; see the module docs for the phase
/// contract. Gated on [`super::CupertinoNativeTextEditingEnabled`]: headless
/// hosts run the bridge in [`sync_native_text_input_system`] instead.
pub fn project_native_text_edits_system(
    mut commands: Commands,
    native_editing: Option<Res<NativeTextInputActive>>,
    mut fields: Query<&mut CupertinoTextFieldState>,
    mut natives: Query<
        (Entity, &mut CupertinoNativeTextInput, &mut EditableText),
        Changed<EditableText>,
    >,
) {
    if !native_editing.as_deref().is_some_and(|enabled| enabled.0) {
        return;
    }
    for (_entity, mut mirror, mut editable) in &mut natives {
        let owner = mirror.owner;
        let Ok(mut state) = fields.get_mut(owner) else {
            continue;
        };
        let read_only = state.read_only || state.disabled;
        let text_diverged = editable.value() != mirror.synced_value.as_str();
        if text_diverged && !read_only {
            pull_native_text(
                &mut commands,
                owner,
                &mut state,
                &editable,
                &mirror.synced_value,
            );
            apply_native_selection(&editable, &mut state);
            // Push the accepted representation back: re-masks a secure
            // buffer, and rewrites it whenever sanitisation/truncation
            // changed the text. The native caret is already in place
            // for a plain field, so selection edits are only queued
            // for the secure rebuild (byte lengths differ there).
            let representation = state.display_text();
            push_state_value(
                &mut mirror,
                &mut editable,
                &representation,
                state.cursor,
                state.selection_anchor,
                state.secure,
            );
        } else if !mirror.has_synced_selection {
            // Establish the baseline from the controller (a fresh
            // editor starts collapsed at 0 until its queued TextEnd
            // applies).
            record_synced_selection(&mut mirror, state.cursor, state.selection_anchor);
        } else if selection_diverged(&mirror, &editable) {
            // Selection-only native change (shift-selection, select-all,
            // pointer caret placement upstream): mirror the caret,
            // emit nothing.
            apply_native_selection(&editable, &mut state);
            record_synced_selection(&mut mirror, state.cursor, state.selection_anchor);
        }
        project_preedit(&editable, &mut state);
    }
}

/// Secure copy/cut veto at the apply boundary (WP-11/A-03).
///
/// Upstream offers no hook to refuse a queued `Copy`/`Cut`, and
/// `TextReadWriteMode::ReadOnly` would also block the typing/paste a
/// secure field must accept (it only blocks destructive edits
/// wholesale). So the narrow veto scrubs queued `Copy`/`Cut` edits
/// from secure buffers in `PostUpdate` immediately before
/// `EditableTextSystems` applies them: a secure selection can never
/// reach the clipboard (not even as bullets — the copy is a no-op,
/// exactly like the headless engine), while paste and typing flow
/// through untouched.
pub fn veto_secure_clipboard_edits_system(
    fields: Query<&CupertinoTextFieldState>,
    mut natives: Query<(&CupertinoNativeTextInput, &mut EditableText)>,
) {
    for (mirror, mut editable) in &mut natives {
        if fields.get(mirror.owner).is_ok_and(|state| state.secure)
            && !editable.pending_edits.is_empty()
        {
            editable
                .pending_edits
                .retain(|edit| !matches!(edit, TextEdit::Copy | TextEdit::Cut));
        }
    }
}

/// Mirrors the native limits of a field onto its buffer.
fn sync_native_flags(editable: &mut Mut<'_, EditableText>, state: &CupertinoTextFieldState) {
    if editable.max_characters != state.max_chars {
        editable.max_characters = state.max_chars;
    }
    // WP-14/C52: Enter only inserts a break when the field's action
    // does not finalise on multiline (`Submit`/`Newline` defaults);
    // `Done`/`Next`/`Previous`/`Search`/... finalise instead, so
    // the native editor must not also insert the break.
    let allow_newlines = state.is_multi_line()
        && !state
            .text_input_action
            .finalises_on_enter(state.is_multi_line());
    if editable.allow_newlines != allow_newlines {
        editable.allow_newlines = allow_newlines;
    }
    // Bevy's `EditableText` defaults `visible_lines` to `Some(1.0)`
    // (single-line); Cupertino multiline fields auto-size with content
    // (up to their scroll wrapper cap), so they must opt out. Single-line
    // fields keep the one-line custom measure.
    let visible_lines = if state.is_multi_line() {
        None
    } else {
        Some(1.0)
    };
    if editable.visible_lines != visible_lines {
        editable.visible_lines = visible_lines;
    }
}

/// Native-mode push phase for one field: forwards a programmatic
/// controller write (value/caret/selection) into the buffer and
/// records it as the agreed stand. Never reads the buffer back —
/// that is the pull phase's job.
fn push_native_field(
    state: Mut<'_, CupertinoTextFieldState>,
    mirror: &mut Mut<'_, CupertinoNativeTextInput>,
    editable: &mut Mut<'_, EditableText>,
) {
    if !state.is_changed() && mirror.has_synced_selection {
        return;
    }
    if native_push_deferred(&mirror.synced_value, editable) {
        return;
    }
    let representation = state.display_text();
    push_state_value(
        mirror,
        editable,
        &representation,
        state.cursor,
        state.selection_anchor,
        true,
    );
}

/// Writes the buffer representation of a state value into the native
/// buffer, records it as synchronised, and re-applies the controller
/// caret/selection to the native editor.
///
/// `representation` is the raw value, or its masked bullets for a
/// secure field. `set_text` leaves the editor's old selection
/// untouched (only clamped by the next layout), so when `queue_edits`
/// is set (native plugin installed) the selection is rebuilt from
/// the text start with queued `TextEdit` moves; either way the
/// agreed caret is recorded in the mirror so later native selection
/// changes can be told apart from our own pushes. Caret/selection
/// are grapheme indices in both geometries (the masked stand has one
/// bullet per cluster), so the queued moves step graphemes directly.
fn push_state_value(
    mirror: &mut Mut<'_, CupertinoNativeTextInput>,
    editable: &mut Mut<'_, EditableText>,
    representation: &str,
    cursor: usize,
    anchor: Option<usize>,
    queue_edits: bool,
) {
    if editable.value() != representation {
        editable.editor_mut().set_text(representation);
    }
    let selection = anchor.map(|anchor| (anchor.min(cursor), anchor.max(cursor)));
    let caret_changed = mirror.synced_cursor != cursor || mirror.synced_selection != selection;
    let representation_changed = mirror.synced_value != representation;
    if queue_edits && (caret_changed || representation_changed) {
        queue_selection_edits(editable, cursor, anchor, grapheme_count(representation));
    }
    record_synced_value(&mut mirror.synced_value, representation);
    record_synced_selection(mirror, cursor, anchor);
}

/// Records the agreed caret/anchor and marks the baseline established.
fn record_synced_selection(
    mirror: &mut Mut<'_, CupertinoNativeTextInput>,
    cursor: usize,
    anchor: Option<usize>,
) {
    mirror.synced_cursor = cursor;
    mirror.synced_selection = anchor.map(|anchor| (anchor.min(cursor), anchor.max(cursor)));
    mirror.has_synced_selection = true;
}

/// The native caret key translated to grapheme indices of the buffer
/// (the controller's index space; for a secure field the masked
/// buffer shares the raw value's grapheme count).
fn native_selection_graphemes(editable: &EditableText) -> (usize, Option<(usize, usize)>) {
    let buffer = editable.value().to_string();
    let (focus, selection) = native_selection_key(editable);
    (
        grapheme_index_of_byte(&buffer, focus),
        selection.map(|(start, end)| {
            (
                grapheme_index_of_byte(&buffer, start),
                grapheme_index_of_byte(&buffer, end),
            )
        }),
    )
}

/// Whether the native caret differs from the last mirrored caret.
fn selection_diverged(mirror: &CupertinoNativeTextInput, editable: &EditableText) -> bool {
    mirror.has_synced_selection
        && native_selection_graphemes(editable) != (mirror.synced_cursor, mirror.synced_selection)
}

/// Stages `anchor`/`cursor` (grapheme indices) into the state: a
/// collapsed caret when `anchor` is `None`, else the anchor fixed
/// with the caret extended to `cursor` (either direction).
fn stage_selection(state: &mut CupertinoTextFieldState, cursor: usize, anchor: Option<usize>) {
    match anchor {
        None => state.set_cursor(cursor),
        Some(anchor) => {
            state.selection_anchor = Some(anchor);
            state.cursor = anchor;
            state.extend_selection_to(cursor);
        }
    }
}

/// Mirrors the native selection into the controller state.
fn apply_native_selection(editable: &EditableText, state: &mut CupertinoTextFieldState) {
    let (focus, selection) = native_selection_graphemes(editable);
    let anchor = selection.map(|(start, end)| if focus >= end { start } else { end });
    stage_selection(state, focus, anchor);
}

/// Applies the headless two-way sync for one mirror (native hosts use
/// the split push/pull phases; see the module docs).
fn sync_headless_field(
    commands: &mut Commands,
    owner: Entity,
    mut state: Mut<'_, CupertinoTextFieldState>,
    read_only: bool,
    mirror: &mut Mut<'_, CupertinoNativeTextInput>,
    editable: &mut Mut<'_, EditableText>,
) {
    let state_changed = state.is_changed();
    let diverged = editable.value() != mirror.synced_value.as_str();
    if state_changed && diverged && !read_only {
        // Both sides changed this frame: the native text wins, the
        // controller caret captured before the pull is restored after.
        let saved_cursor = state.cursor;
        let saved_anchor = state.selection_anchor;
        pull_native_text(commands, owner, &mut state, editable, &mirror.synced_value);
        stage_selection(&mut state, saved_cursor, saved_anchor);
        let representation = state.display_text();
        push_state_value(
            mirror,
            editable,
            &representation,
            state.cursor,
            state.selection_anchor,
            false,
        );
    } else if state_changed {
        // Only the committed value is exported: the IME preedit is
        // spliced into the display by the visual sync, never pushed.
        let representation = state.display_text();
        push_state_value(
            mirror,
            editable,
            &representation,
            state.cursor,
            state.selection_anchor,
            false,
        );
    } else if diverged && !read_only {
        pull_native_text(commands, owner, &mut state, editable, &mirror.synced_value);
        apply_native_selection(editable, &mut state);
        let representation = state.display_text();
        push_state_value(
            mirror,
            editable,
            &representation,
            state.cursor,
            state.selection_anchor,
            false,
        );
    } else if !mirror.has_synced_selection {
        record_synced_selection(mirror, state.cursor, state.selection_anchor);
    }
    // Selection-only pull is intentionally absent headless: without
    // the native pipeline the editor selection is never maintained
    // (queued moves are never applied), so there is no native caret
    // to mirror.
}

/// Pulls the native buffer text into the controller state (sanitised,
/// grapheme-limited), emitting `CupertinoTextChanged` on any change.
///
/// For a secure field `synced_value` is the masked stand the buffer
/// started from, so the raw candidate is rebuilt by applying the
/// grapheme diff between the two to the current raw value; the
/// masked string itself is never adopted.
fn pull_native_text(
    commands: &mut Commands,
    owner: Entity,
    state: &mut CupertinoTextFieldState,
    editable: &EditableText,
    synced_value: &str,
) {
    let buffer = editable.value().to_string();
    let candidate = if state.secure {
        let caret_grapheme = grapheme_index_of_byte(&buffer, native_selection_key(editable).0);
        obscured_value_after_pull(&state.value, synced_value, &buffer, caret_grapheme)
    } else {
        buffer
    };
    let sanitized = state.sanitize_native_pull(&candidate);
    let accepted = match state.max_chars {
        Some(max) => truncate_graphemes(&sanitized, max).to_owned(),
        None => sanitized,
    };
    if accepted != state.value {
        state.set_value(accepted);
        commands.trigger(CupertinoTextChanged {
            entity: owner,
            text: state.value.clone(),
        });
    }
}

/// Projects the native compose state onto the controller state's
/// `preedit` (display splice only; the committed value stays in the
/// buffer). Clears on commit/cancel, when no compose range remains.
fn project_preedit(editable: &EditableText, state: &mut Mut<'_, CupertinoTextFieldState>) {
    match native_preedit(editable) {
        Some(preedit) => {
            if state.preedit != preedit {
                state.preedit.clone_from(&preedit);
            }
        }
        None => {
            if !state.preedit.is_empty() {
                state.preedit.clear();
            }
        }
    }
}

/// Mirrors the real value of a secure field onto its [`AutofillSecret`].
pub(super) fn sync_autofill_secrets_system(
    mut commands: Commands,
    mut fields: Query<
        (
            Entity,
            &CupertinoTextFieldState,
            Option<Mut<'_, AutofillSecret>>,
        ),
        (
            With<AutofillHints>,
            Or<(Changed<CupertinoTextFieldState>, Changed<AutofillHints>)>,
        ),
    >,
) {
    for (entity, state, current) in &mut fields {
        let secret = state.secure.then_some(state.value.as_str());
        sync_autofill_secret(&mut commands, entity, current, secret);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WP-11/A-03 secure-diff oracle: inserted graphemes are the real
    /// characters between the common masked prefix/suffix, a pure
    /// deletion is located by the native caret, and replacement mixes
    /// both. Flutter reference: obscured fields keep the raw value in
    /// the controller and only mask at paint time
    /// (`text_field.dart:274,330-345`).
    #[test]
    fn obscured_diff_applies_insert_delete_and_replace_to_the_raw_value() {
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
        // The native buffer dropped two masks while the raw value
        // holds a single grapheme: the deletion end must clamp to
        // the raw length instead of indexing past `raw_bounds`.
        assert_eq!(obscured_value_after_pull("a", "••", "", 0), "");
        assert_eq!(obscured_value_after_pull("ab", "•••", "", 5), "");
    }
}
