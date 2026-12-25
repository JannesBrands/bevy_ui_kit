//! Keyboard editing, clipboard operations, and IME commits for Cupertino
//! text fields.
//!
//! [`handle_text_input_keyboard_system`] is the one keyboard entry point
//! registered by `CupertinoTextInputsPlugin`. It consumes `KeyboardInput`
//! messages for the entity that owns `InputFocus`, plus `Ime`
//! messages when the host's window plugin publishes them, and it polls a
//! clipboard paste whose read has not resolved yet (only possible on
//! wasm32, where clipboard reads are asynchronous).
//!
//! Shortcuts mirror the native Bevy text input (`bevy_ui_widgets`):
//!
//! * Ctrl/Cmd+A/C/X/V for select-all/copy/cut/paste.
//! * Ctrl/Cmd+Z and Ctrl/Cmd+Shift+Z / Ctrl+Y for undo/redo.
//! * Ctrl/Cmd+arrow for word-wise caret motion, and Ctrl/Cmd+Shift+arrow to
//!   extend the selection word-wise.
//! * Shift+arrow / Shift+Home / Shift+End for grapheme-wise and
//!   boundary-wise extension.
//!
//! Arrow intents are *logical* (WP-27-1/TXT-06): `ArrowLeft` always moves to
//! the previous logical character even in RTL (where the caret paints
//! rightward); the legacy visual swap survives only behind the per-field
//! `visual_arrow_swap` host flag.
//!
//! Modifier state is read from `ButtonInput<Key>` when the host provides one
//! (the pattern Bevy itself uses) and otherwise tracked from the
//! `KeyboardInput` stream itself, so message-injected headless hosts work
//! too. The toolbar buttons in [`super::toolbar`] drive the same helpers, so
//! keyboard and toolbar behaviour cannot drift apart.
//!
//! Clipboard access goes through the optional `bevy_clipboard::Clipboard`
//! resource: hosts with `TextPlugin` (or an explicit `ClipboardPlugin`)
//! get copy/cut/paste; hosts without it (bare `MinimalPlugins`) keep the
//! state and event behaviour and the clipboard write is simply skipped.
//!
//! No system here panics when the resource or the `Ime` message buffer is
//! absent.
//!
//! Native mode (WP-11/A-03): when `TextPlugin` + `TextInputPlugin` are
//! installed and `InputFocus` sits on the field's native value entity,
//! Bevy's `TextInputPlugin` is the sole live editor.
//!
//! Its `FocusedInput` observer queues the edits (keyboard, clipboard,
//! `IME`, pointer caret), `apply_text_edits` applies them, and
//! `super::native_projection` pulls the result into the controller state.
//!
//! This system then only forwards what upstream does not own: `Enter` on a
//! single-line field (submit; a multiline field's break is upstream's, via
//! the synced `allow_newlines`) and undo/redo (upstream has no history
//! walk).
//!
//! `Ime` messages are still drained here so they cannot replay stale text,
//! but they are not applied — the native editor consumed them too, and the
//! pull phase projects its compose state instead.
//!
//! Without the native pipeline this file's engine below is the editor,
//! exactly as before.
//!
//! Selection painting, IME preedit, and secure-field clipboard policy:
//!
//! * The visual sync paints the selection by span-splitting the value
//!   text (see `sync_text_field_visuals_system` in `super::text_field_sync`).
//! * Pointer presses/drags place and extend the caret from the value's
//!   `TextLayoutInfo` glyphs when a layout pass has run (see
//!   `super::text_field`), and the caret step system offsets the caret
//!   node to the caret's glyph boundary in that case.
//! * IME *preedit* (composition) text is stored on the focused field's
//!   `preedit` field and painted after the committed value. `Ime::Commit`
//!   clears the preedit and inserts the committed text (in native mode
//!   the preedit instead projects from the editor's compose state and
//!   the commit lands through the pull — same `preedit` field, same
//!   painting).
//! * A Backspace key pressed while composing only clears the local preedit
//!   (the IME owns the composition and re-sends an updated preedit —
//!   applying a local backspace to the committed value would double-delete).
//! * Secure fields never write their raw value to the clipboard: Copy and
//!   Cut on a secure field are clipboard no-ops (a secure Cut also keeps
//!   the selection and value), and the selection toolbar does not even
//!   offer Copy/Cut for a secure field. Paste into a secure field is
//!   allowed.
//! * IME commits insert their (user-typed) text as-is; the raw preedit is
//!   only ever stored for masked display, never exposed through
//!   `selected_text()`.
//! * A failed clipboard write is logged (`bevy::log::warn!`) and a Cut
//!   whose write failed keeps the selection instead of deleting it.

use bevy::clipboard::{Clipboard, ClipboardRead};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::Local;
use bevy::input::ButtonInput;
use bevy::time::Time;
use bevy::ui::ScrollPosition;
use bevy::window::Ime;
use bevy_ui_foundation::numeric::positive_or;

use super::text_field_stack::CupertinoTextFieldScrollHold;
use super::{
    ButtonState, Commands, CupertinoNativeTextInput, CupertinoTextChanged, CupertinoTextDirection,
    CupertinoTextFieldScrollView, CupertinoTextFieldState, CupertinoTextFieldValueText,
    CupertinoThemeData, Entity, InputFocus, Key, KeyCode, KeyboardInput, MessageReader, Query, Res,
    ResMut, TabIndex,
};
use bevy::ecs::message::MessageWriter;
use bevy_ui_foundation::{
    FocusKeyFrameState, HeadlessImeBatch, Modifiers, ScrollViewState, TextEditingDeltaApplied,
    TextLayoutMetrics, edit_now_ms, effective_navigation_key_code, matches_edit_shortcut,
    write_text_editing_delta,
};

// ---------------------------------------------------------------------------
// Pending paste (async clipboard reads, wasm32 only in practice)
// ---------------------------------------------------------------------------

/// A paste request whose clipboard read has not resolved yet.
///
/// On native targets `Clipboard::fetch_text` resolves synchronously, so
/// this stays empty; on wasm32 the read is parked here and polled by
/// [`handle_text_input_keyboard_system`] on later frames. A newer paste
/// request replaces a still-pending one.
#[derive(Resource, Debug, Default)]
pub(super) struct PendingClipboardPaste {
    /// `(target field, in-flight read)` while a paste is unresolved.
    pub(super) pending: Option<(Entity, ClipboardRead)>,
}

/// The field scroll views the macOS scroll intents jump
/// (WP-27-1/TXT-04 rest): `(entity, marker, state, position)`.
type CupertinoFieldScrolls<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static CupertinoTextFieldScrollView,
        &'static mut ScrollViewState,
        &'static mut ScrollPosition,
    ),
>;

/// Bundles the native-editing probe with the shared foundation frame state.
///
/// WP-22-5/F-03: one system parameter keeps
/// [`handle_text_input_keyboard_system`] within Bevy's 16-parameter limit.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct NativeFrameAccess<'w, 's> {
    /// Whether Bevy's native text pipeline owns editing.
    native_editing: Option<Res<'w, bevy_ui_foundation::NativeTextInputActive>>,
    /// Shared foundation dispatched-key records this frame.
    frame: Option<ResMut<'w, FocusKeyFrameState>>,
    /// Host clock for the 500 ms undo window (WP-27-1/TXT-07).
    time: Option<Res<'w, Time>>,
    /// Single-line field scroll views for the macOS scroll
    /// intents (WP-27-1/TXT-04 rest).
    scrolls: CupertinoFieldScrolls<'w, 's>,
}

// ---------------------------------------------------------------------------
// Modifier tracking & shortcut matching
// ---------------------------------------------------------------------------
//
// WP-A03/A03: both live in the foundation now — the snapshot type is
// `bevy_ui_foundation::Modifiers` (sourced from `ButtonInput<Key>` via
// `from_logical_keys` or refined from the message stream via
// `observe_keyboard_input`, which is what makes shortcuts work on
// message-only headless hosts), and shortcut-letter matching is
// `bevy_ui_foundation::matches_edit_shortcut`. This file only pairs
// the snapshot with the injected `TextEditShortcutProfile` per frame
// (command/word/line resolution below).

// ---------------------------------------------------------------------------
// Clipboard / selection operations shared by keyboard and toolbar
// ---------------------------------------------------------------------------

/// Inserts user-entered `text` through the selection-aware state edit
/// and returns the change payload, if any.
///
/// Sanitisation lives in the state now (`prepare_insert`, C59): control
/// characters are stripped, newlines survive only on multiline fields,
/// and smart dashes/quotes curl the text — so pastes and IME commits
/// behave exactly like typed input.
fn insert_sanitized(
    state: &mut CupertinoTextFieldState,
    entity: Entity,
    text: &str,
    now_ms: u64,
) -> Option<CupertinoTextChanged> {
    state.insert_str_at(entity, text, now_ms)
}

/// Deletes the current selection through the state edit and stamps the
/// change payload the pure local mutator does not carry.
fn delete_selection(
    state: &mut CupertinoTextFieldState,
    entity: Entity,
) -> Option<CupertinoTextChanged> {
    state.delete_selection().then(|| CupertinoTextChanged {
        entity,
        text: state.value.clone(),
    })
}

/// Copies the selected raw text to the clipboard, when one is present.
///
/// The gate is the central selection policy (found-text-input WP-3/T24):
/// secure fields never write their raw value to the clipboard (the copy is
/// a no-op and the selection is kept), while read-only and disabled fields
/// may copy — matching Flutter's `copySelection`, which guards only on
/// `obscureText` (`editable_text.dart:2819-2823`).
///
/// Disabled fields still receive no keyboard dispatch at the system entry,
/// so this only widens the helper itself. A missing clipboard resource is a
/// no-op; a failed write is logged and the selection is kept.
pub(super) fn copy_selection_to_clipboard(
    state: &CupertinoTextFieldState,
    clipboard: Option<&mut Clipboard>,
) {
    if !state.selection_policy().can_copy {
        return;
    }
    let text = state.selected_text();
    if text.is_empty() {
        return;
    }
    if let Some(clipboard) = clipboard
        && let Err(error) = clipboard.set_text(text)
    {
        bevy::log::warn!("Cupertino text field: clipboard copy failed: {error}");
    }
}

/// Copies the selection to the clipboard and deletes it.
///
/// Returns the change payload when text was removed. The central selection
/// policy (WP-3/T24) refuses read-only, disabled, and secure fields alike:
/// they neither write the clipboard nor delete, so a secure Cut is a no-op
/// that keeps both value and selection.
///
/// When a clipboard resource is present the selection is deleted only after
/// the write succeeds: a failed write is logged and keeps the selection (on
/// wasm32 `set_text` reports success once the async write is queued and logs
/// its own failure). A missing clipboard resource still deletes (state
/// behaviour does not depend on clipboard availability).
pub(super) fn cut_selection_to_clipboard(
    state: &mut CupertinoTextFieldState,
    entity: Entity,
    clipboard: Option<&mut Clipboard>,
) -> Option<CupertinoTextChanged> {
    if !state.selection_policy().can_cut {
        return None;
    }
    let text = state.selected_text();
    if text.is_empty() {
        return None;
    }
    if let Some(clipboard) = clipboard
        && let Err(error) = clipboard.set_text(text)
    {
        bevy::log::warn!("Cupertino text field: clipboard cut failed: {error}");
        return None;
    }
    delete_selection(state, entity)
}

/// Pastes the clipboard text into the field through the selection-aware
/// insert.
///
/// The read resolves synchronously on native targets. On wasm32 a pending
/// read is parked in [`PendingClipboardPaste`] and applied by
/// [`handle_text_input_keyboard_system`] once it resolves. Control
/// characters are stripped (single-line field) and read-only/disabled
/// fields refuse the paste before any clipboard access.
pub(super) fn paste_clipboard_into_field(
    state: &mut CupertinoTextFieldState,
    entity: Entity,
    clipboard: Option<&mut Clipboard>,
    commands: &mut Commands,
    now_ms: u64,
) -> Option<CupertinoTextChanged> {
    if !state.selection_policy().can_paste {
        return None;
    }
    let clipboard = clipboard?;
    let mut read = clipboard.fetch_text();
    match read.poll_result() {
        Some(Ok(text)) => insert_sanitized(state, entity, &text, now_ms),
        Some(Err(_error)) => None,
        None => {
            commands.insert_resource(PendingClipboardPaste {
                pending: Some((entity, read)),
            });
            None
        }
    }
}

/// Jumps the field's single-line scroll viewport for a macOS scroll-only
/// intent.
///
/// WP-27-1/TXT-04 rest: Flutter's `ScrollToDocumentBoundaryIntent` /
/// `ScrollIntent` (`editable_text.dart:5651-5687`). `page: Some(forward)`
/// pages by one viewport, `None` jumps to the document boundary.
///
/// The caret never moves; the jump latches a scroll hold (the state's
/// signature) so the caret-scroll reveal does not immediately pull the
/// viewport back.
fn apply_mac_scroll(
    state: &CupertinoTextFieldState,
    owner: Entity,
    scrolls: &mut CupertinoFieldScrolls<'_, '_>,
    commands: &mut Commands,
    page: Option<bool>,
    forward: bool,
) {
    let signature = state.scroll_signature();
    for (scroll_entity, marker, mut scroll_state, mut scroll_position) in scrolls.iter_mut() {
        if marker.owner != owner {
            continue;
        }
        if let Some(page_forward) = page {
            scroll_state.scroll_by_page(page_forward);
        } else {
            scroll_state.scroll_to_document_boundary(forward);
        }
        scroll_position.0 = scroll_state.offset;
        commands
            .entity(scroll_entity)
            .insert(CupertinoTextFieldScrollHold { signature });
    }
}

/// Applies one arrow-key caret move.
///
/// `forward` is logical direction (toward the end of the value); callers
/// pass the *logical* arrow direction (WP-27-1/TXT-06: `ArrowLeft` is
/// always backward unless the host's `visual_arrow_swap` flag requests the
/// RTL visual swap).
fn move_grapheme(state: &mut CupertinoTextFieldState, forward: bool, word: bool, shift: bool) {
    match (word, shift, forward) {
        (true, true, true) => state.move_cursor_word_right(true),
        (true, true, false) => state.move_cursor_word_left(true),
        (true, false, true) => state.move_cursor_word_right(false),
        (true, false, false) => state.move_cursor_word_left(false),
        (false, true, true) => state.extend_cursor_right(),
        (false, true, false) => state.extend_cursor_left(),
        (false, false, true) => state.move_cursor_right(),
        (false, false, false) => state.move_cursor_left(),
    }
}

/// Selects the whole value, unless the field is disabled or the
/// central selection policy refuses select-all.
///
/// Found-text-input WP-3/T24: a read-only *secure* field refuses select-all
/// (Flutter `_userSelectionEnabled` is false for readOnly+obscure,
/// `editable_text.dart:2164`); a read-only plain field and a secure writable
/// field may still select all.
///
/// The disabled guard stays on top of the policy because Cupertino disabled
/// fields receive no interaction at all.
pub(super) fn select_all_text(state: &mut CupertinoTextFieldState) {
    if !state.disabled && state.selection_policy().can_select_all {
        state.select_all();
    }
}

/// Polls a parked paste read and applies it to its target field once
/// resolved. Unresolved reads are parked again for the next frame.
fn poll_pending_paste(
    pending: Option<&mut PendingClipboardPaste>,
    fields: &mut Query<&mut CupertinoTextFieldState>,
    commands: &mut Commands,
    now_ms: u64,
) {
    let Some(pending) = pending else {
        return;
    };
    let Some((target, mut read)) = pending.pending.take() else {
        return;
    };
    match read.poll_result() {
        Some(Ok(text)) => {
            if let Ok(mut state) = fields.get_mut(target)
                && let Some(changed) = insert_sanitized(&mut state, target, &text, now_ms)
            {
                commands.trigger(changed);
            }
        }
        Some(Err(_error)) => {}
        None => {
            pending.pending = Some((target, read));
        }
    }
}

// ---------------------------------------------------------------------------
// Keyboard system
// ---------------------------------------------------------------------------

/// Ordered `(TabIndex, Entity ordinal, entity)` stops for the
/// `Next`/`Previous` Enter actions (WP-14/C52; the MD3 stepper
/// order). Collected only on a traversing Enter press.
fn collect_tab_stops(tabs: &Query<(Entity, &TabIndex)>) -> Vec<(i32, u32, Entity)> {
    let mut stops: Vec<(i32, u32, Entity)> = tabs
        .iter()
        .map(|(entity, tab)| (tab.0, entity.index().index(), entity))
        .collect();
    stops.sort_by_key(|(index, ordinal, _)| (*index, *ordinal));
    stops
}

/// Finalizes editing on Enter (Flutter `_finalizeEditing`,
/// `editable_text.dart:3977-4026`).
///
/// Runs `onEditingComplete` first, the focus traversal for
/// `Next`/`Previous`, then `onSubmitted` with the value.
///
/// Events queue through `Commands`; the traversal writes `InputFocus`
/// immediately, so a host editing-complete observer (flushed afterwards) can
/// still move focus itself.
#[allow(
    clippy::too_many_arguments,
    reason = "one cohesive finalize pass over both dispatch paths"
)]
fn finalize_enter(
    state: &CupertinoTextFieldState,
    entity: Entity,
    traverse: Option<bool>,
    focus: &mut Option<ResMut<InputFocus>>,
    tabs: &Query<(Entity, &TabIndex)>,
    commands: &mut Commands,
) {
    commands.trigger(CupertinoTextFieldState::editing_complete(entity));
    if let Some(forward) = traverse
        && let Some(focus_target) = focus.as_deref_mut()
    {
        let stops = collect_tab_stops(tabs);
        let _ = bevy_ui_foundation::step_tab_focus(focus_target, &stops, Some(entity), forward);
    }
    commands.trigger(state.submitted(entity));
}

/// Layout snapshot of `owner`'s value text plus its page height in rows.
///
/// Found-text WP-7/T13: the shaped [`bevy::text::ComputedTextBlock`] lines
/// mapped to grapheme coordinates over the display text.
///
/// `None` while composing (the display text splices the preedit at the
/// caret, so its grapheme indices no longer line up with the committed
/// value) or before the first shaping pass; callers then keep the
/// paragraph/document fallback moves.
fn layout_metrics_for(
    state: &CupertinoTextFieldState,
    values: &Query<(
        &CupertinoTextFieldValueText,
        &bevy::text::ComputedTextBlock,
        Option<&bevy::ui::ComputedNode>,
    )>,
    owner: Entity,
) -> Option<(TextLayoutMetrics, f32)> {
    if !state.preedit.is_empty() {
        return None;
    }
    let (block, computed) = values
        .iter()
        .find(|(marker, ..)| marker.owner == owner)
        .map(|(_, block, computed)| (block.clone(), computed.copied()))?;
    let metrics = TextLayoutMetrics::from_computed_text_block(&block, &state.display_text())?;
    let viewport_height = computed.map_or(0.0, |node| {
        let inverse = positive_or(node.inverse_scale_factor, 1.0);
        node.size().y * inverse
    });
    Some((metrics, viewport_height))
}

/// Applies keyboard messages (and IME commits) to the focused text input.
///
/// In native mode (focus on the native value entity with the
/// `TextPlugin` + `TextInputPlugin` pipeline installed, WP-11/A-03)
/// this forwards only single-line `Enter` submits and undo/redo;
/// every other key is the upstream editor's. Otherwise this is the
/// headless editor described below.
///
/// Returns immediately without [`InputFocus`] or `KeyboardInput` messages,
/// so the same system runs under `MinimalPlugins`. Disabled fields consume
/// nothing; read-only fields still navigate, select, and copy but never
/// mutate the value.
///
/// Clipboard access is optional (see the module docs), and `Ime` messages
/// are always drained so a commit or preedit produced while nothing is
/// focused is dropped rather than replayed into a field focused later.
/// `Ime::Preedit` text is stored on the focused field and painted by the
/// visual sync; `Ime::Commit` clears it and inserts.
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive pass over modifiers, shortcuts, plain edits, IME, and pending paste"
)]
#[allow(
    private_interfaces,
    reason = "the Local/ResMut state types are module-private details of this registered system"
)]
pub fn handle_text_input_keyboard_system(
    mut focus: Option<ResMut<InputFocus>>,
    tabs: Query<(Entity, &TabIndex)>,
    theme: Option<Res<CupertinoThemeData>>,
    shortcut_profile: Option<Res<bevy_ui_foundation::TextEditShortcutProfile>>,
    // WP-22-5/F-03: bundled native-editing probe + shared frame
    // state (fresh from `PreUpdate` dispatch when dispatch owns
    // the keys; the registration edge orders this system after the
    // foundation passes on the polling path). Absent without the
    // foundation plugin: nothing is suppressed, as before.
    mut native_frame: NativeFrameAccess<'_, '_>,
    native_mirrors: Query<&CupertinoNativeTextInput>,
    keys: Option<Res<ButtonInput<Key>>>,
    mut messages: MessageReader<KeyboardInput>,
    mut ime_messages: Option<MessageReader<Ime>>,
    mut deltas: Option<MessageWriter<TextEditingDeltaApplied>>,
    mut clipboard: Option<ResMut<Clipboard>>,
    mut pending_paste: Option<ResMut<PendingClipboardPaste>>,
    mut tracked_modifiers: Local<Modifiers>,
    mut fields: Query<&mut CupertinoTextFieldState>,
    values: Query<(
        &CupertinoTextFieldValueText,
        &bevy::text::ComputedTextBlock,
        Option<&bevy::ui::ComputedNode>,
    )>,
    mut commands: Commands,
) {
    // Drain IME messages first: consumed even without a focused field, so
    // they cannot replay stale text into a later focus. Preedits apply to
    // the focused field below (in drain order, last one wins); commits
    // apply after same-frame keystrokes at the end of the system.
    // WP-A03/A03: the shared foundation headless batch classifies
    // the drain; this system only decides its Cupertino application
    // order (preedits before same-frame keystrokes, commits after,
    // `Disabled` cancels, `Enabled` is inert here).
    let ime_batch = ime_messages
        .as_mut()
        .map_or_else(HeadlessImeBatch::default, HeadlessImeBatch::drain);

    // WP-27-1/TXT-07: one host-clock reading feeds every timed
    // edit in this pass (0 without a `Time` resource).
    let now_ms = edit_now_ms(native_frame.time.as_deref());

    // A parked paste targets the field that requested it, independently of
    // where focus sits now.
    poll_pending_paste(
        pending_paste.as_deref_mut(),
        &mut fields,
        &mut commands,
        now_ms,
    );

    // WP-11/A-03 native mode: focus sits on the native value entity
    // and Bevy's `TextInputPlugin` owns editing (see the module
    // docs). This dispatch forwards only Enter (single-line submit;
    // a multiline break is upstream's via the synced
    // `allow_newlines`, and a read-only field's upstream insert is
    // refused by its read/write mode) and undo/redo, which upstream
    // does not implement — the state walks its history there and the
    // push phase forwards the result into the buffer. IME messages
    // above were drained (upstream consumed them as well) and are
    // deliberately not applied here: the pull phase projects the
    // editor's compose/commit instead, so nothing applies twice.
    let native_owner = focus
        .as_deref()
        .and_then(InputFocus::get)
        .and_then(|focused| {
            // The focus can still sit on the field itself. The sync moves
            // it to the native editor, which then inserts the same key.
            native_mirrors
                .get(focused)
                .ok()
                .or_else(|| native_mirrors.iter().find(|mirror| mirror.owner == focused))
        })
        .map(|mirror| mirror.owner);
    if native_frame
        .native_editing
        .as_deref()
        .is_some_and(|enabled| enabled.0)
        && let Some(owner) = native_owner
    {
        let Ok(mut state) = fields.get_mut(owner) else {
            return;
        };
        if state.disabled {
            return;
        }
        let mut modifiers = keys
            .as_deref()
            .map_or(*tracked_modifiers, Modifiers::from_logical_keys);
        let profile = shortcut_profile.as_deref().copied().unwrap_or_default();
        let mut consumed_arrows: Vec<KeyCode> = Vec::new();
        for message in messages.read() {
            modifiers = modifiers.observe_keyboard_input(message);
            if message.state != ButtonState::Pressed {
                continue;
            }
            // WP-22-5/F-03: shared frame state — a handler-handled
            // or shortcut-consumed key is not forwarded here either
            // (no Enter submit / undo-redo re-handling).
            if native_frame.frame.as_deref().is_some_and(|frame| {
                frame.stops(message.key_code) || frame.shortcut_consumed(message.key_code)
            }) {
                continue;
            }
            if matches!(
                message.key_code,
                KeyCode::ArrowLeft | KeyCode::ArrowRight | KeyCode::ArrowUp | KeyCode::ArrowDown
            ) {
                consumed_arrows.push(message.key_code);
            }
            let command = profile.command_is_active(
                modifiers.contains(Modifiers::CONTROL),
                modifiers.contains(Modifiers::SUPER),
            );
            let shift = modifiers.contains(Modifiers::SHIFT);
            // WP-19-1/CUP-18: keyboard-driven selection changes
            // happen in the native editor; flag them here (the
            // pull phase cannot tell the cause) so the handles
            // stay hidden, as in Flutter (`SelectionChangedCause
            // .keyboard`, `text_field.dart:1211-1213`).
            let selects_all = command && matches_edit_shortcut(message, "a", KeyCode::KeyA);
            let extends_selection = shift
                && matches!(
                    message.key_code,
                    KeyCode::ArrowLeft
                        | KeyCode::ArrowRight
                        | KeyCode::ArrowUp
                        | KeyCode::ArrowDown
                        | KeyCode::Home
                        | KeyCode::End
                );
            if selects_all || extends_selection {
                state.selection_from_keyboard = true;
            }
            match message.key_code {
                KeyCode::Enter | KeyCode::NumpadEnter => {
                    // WP-14/C52 native constraint: the synced
                    // `allow_newlines` (see `native_projection`)
                    // already drops the break whenever the action
                    // finalises, so finalising here never also
                    // inserts one; conversely a non-finalising
                    // action (`Submit`/`Newline` on a multiline
                    // field) leaves the break entirely to the
                    // upstream editor. Traversal, editing-complete
                    // and the submitted payload therefore share one
                    // path with the headless dispatch below.
                    let action = state.text_input_action;
                    if action.finalises_on_enter(state.is_multi_line()) {
                        finalize_enter(
                            &state,
                            owner,
                            action.traverses(),
                            &mut focus,
                            &tabs,
                            &mut commands,
                        );
                    }
                }
                _ if command && matches_edit_shortcut(message, "z", KeyCode::KeyZ) && !shift => {
                    if let Some(changed) = state.undo(owner) {
                        commands.trigger(changed);
                    }
                }
                _ if command
                    && ((shift && matches_edit_shortcut(message, "z", KeyCode::KeyZ))
                        || matches_edit_shortcut(message, "y", KeyCode::KeyY)) =>
                {
                    if let Some(changed) = state.redo(owner) {
                        commands.trigger(changed);
                    }
                }
                _ => {}
            }
        }
        *tracked_modifiers = modifiers;
        if let Some(frame) = native_frame.frame.as_deref_mut() {
            for key in consumed_arrows {
                frame.mark_stopped(key);
            }
        }
        return;
    }

    let Some(focused) = focus.as_deref().and_then(InputFocus::get) else {
        return;
    };
    let Ok(mut state) = fields.get_mut(focused) else {
        return;
    };
    if state.disabled {
        return;
    }

    // Composition text paints after the committed value; the IME owns the
    // composition string, so each preedit replaces the stored one whole
    // through the foundation-backed apply (found-text-input WP-5/T17):
    // the pub `preedit` mirror and the core composing range move
    // together.
    for (preedit, cursor) in ime_batch.preedits() {
        state.apply_ime_preedit(preedit, cursor);
    }
    if ime_batch.saw_disabled() {
        state.cancel_ime_composing();
    }

    // Host-provided key state wins when present; the message stream keeps
    // the snapshot honest within the frame and carries it across frames
    // on hosts without a `ButtonInput<Key>` resource.
    let ambient_direction = theme
        .as_deref()
        .map_or(CupertinoTextDirection::Ltr, |theme| theme.direction);
    // The field's own explicit direction wins over the theme's (C59).
    let rtl = state.resolved_text_direction(ambient_direction).is_rtl();
    // WP-27-1/TXT-06: arrows are logical by default; the visual
    // RTL swap applies only behind the explicit host flag.
    let visual_swap = rtl && state.visual_arrow_swap;
    let mut modifiers = keys
        .as_deref()
        .map_or(*tracked_modifiers, Modifiers::from_logical_keys);
    // Found-text WP-2: the injected/resource profile drives the
    // command/word/line resolution of the foundation snapshot.
    let profile = shortcut_profile.as_deref().copied().unwrap_or_default();
    *tracked_modifiers = modifiers;
    // WP-19-1/CUP-18: a keyboard-driven caret/selection move hides
    // the selection handles (Flutter `SelectionChangedCause
    // .keyboard`); compared after the dispatch below.
    let selection_before = (state.cursor, state.selection_anchor);

    let mut consumed_arrows: Vec<KeyCode> = Vec::new();
    for message in messages.read() {
        modifiers = modifiers.observe_keyboard_input(message);
        if message.state != ButtonState::Pressed {
            continue;
        }
        // WP-22-5/F-03: shared frame state — a handler-handled or
        // shortcut-consumed key is not edited here (one key, one
        // owner; no per-widget guard).
        if native_frame.frame.as_deref().is_some_and(|frame| {
            frame.stops(message.key_code) || frame.shortcut_consumed(message.key_code)
        }) {
            continue;
        }
        // A focused text field owns arrow keys; record handled presses after
        // the message loop so later traversal/directional passes stand down.
        if matches!(
            message.key_code,
            KeyCode::ArrowLeft | KeyCode::ArrowRight | KeyCode::ArrowUp | KeyCode::ArrowDown
        ) {
            consumed_arrows.push(message.key_code);
        }
        let control = modifiers.contains(Modifiers::CONTROL);
        let super_key = modifiers.contains(Modifiers::SUPER);
        let shift = modifiers.contains(Modifiers::SHIFT);
        let alt = modifiers.contains(Modifiers::ALT);
        let command = profile.command_is_active(control, super_key);
        let word = profile.word_is_active(control, super_key, alt);
        let line = profile.line_is_active(control, super_key, alt);
        // Found-text WP-7/T22: logical-key navigation (numpad keys
        // arrive as arrows/Home/End/Page logical keys with NumLock
        // off, and as Shift+digit extend intents with it on).
        let nav_code = effective_navigation_key_code(message, shift);
        // Super chords are inert on Windows/Linux profiles (Flutter
        // lists Meta+arrows as no-ops there,
        // `default_text_editing_shortcuts.dart:756-766`); the guard
        // covers navigation only.
        if super_key
            && !profile.is_mac_os()
            && matches!(
                nav_code,
                KeyCode::ArrowLeft
                    | KeyCode::ArrowRight
                    | KeyCode::ArrowUp
                    | KeyCode::ArrowDown
                    | KeyCode::Home
                    | KeyCode::End
                    | KeyCode::PageUp
                    | KeyCode::PageDown
            )
        {
            continue;
        }
        match nav_code {
            KeyCode::Backspace => {
                if !state.preedit.is_empty() {
                    // While composing, the IME owns the text: Bevy sends a
                    // fresh preedit for the shortened composition. Only
                    // clear the local copy — a local backspace on the
                    // committed value would delete twice.
                    state.cancel_ime_composing();
                } else if word {
                    // Found-text WP-2: word-modifier Backspace deletes to
                    // the word boundary.
                    if let Some(changed) = state.delete_to_word_boundary(focused, false) {
                        commands.trigger(changed);
                    }
                } else if line {
                    // WP-24-1/TXT-05 + WP-25-6/TXT-05 rests: delete to
                    // the `_linebreak()` boundary over the optional
                    // snapshot — secure fields delete to the document
                    // edge, a stale/empty snapshot falls back to the
                    // paragraph delete, a usable boundary no-op stays.
                    let metrics =
                        layout_metrics_for(&state, &values, focused).map(|(metrics, _)| metrics);
                    if let Some(changed) =
                        state.delete_to_line_break_boundary(focused, metrics.as_ref(), false)
                    {
                        commands.trigger(changed);
                    }
                } else if let Some(changed) = state.backspace_at(focused, now_ms) {
                    commands.trigger(changed);
                }
            }
            KeyCode::Delete => {
                if shift && !command && !word && !line {
                    // CUA Shift+Delete cuts (found-text F02).
                    if let Some(changed) =
                        cut_selection_to_clipboard(&mut state, focused, clipboard.as_deref_mut())
                    {
                        commands.trigger(changed);
                    }
                } else if word {
                    if let Some(changed) = state.delete_to_word_boundary(focused, true) {
                        commands.trigger(changed);
                    }
                } else if line {
                    let metrics =
                        layout_metrics_for(&state, &values, focused).map(|(metrics, _)| metrics);
                    if let Some(changed) =
                        state.delete_to_line_break_boundary(focused, metrics.as_ref(), true)
                    {
                        commands.trigger(changed);
                    }
                } else if let Some(changed) = state.delete_forward_at(focused, now_ms) {
                    commands.trigger(changed);
                }
            }
            KeyCode::Insert => {
                // CUA Ctrl+Insert copies, Shift+Insert pastes (found-text F02).
                if command {
                    copy_selection_to_clipboard(&state, clipboard.as_deref_mut());
                } else if shift
                    && let Some(changed) = paste_clipboard_into_field(
                        &mut state,
                        focused,
                        clipboard.as_deref_mut(),
                        &mut commands,
                        now_ms,
                    )
                {
                    commands.trigger(changed);
                }
            }
            KeyCode::ArrowLeft => {
                // WP-27-1/TXT-06: ArrowLeft is the logical backward
                // move (forward = `visual_swap`, i.e. only the
                // explicit host flag turns it into the visual RTL
                // forward move). WP-24-1/TXT-03 + WP-25-6/TXT-04:
                // the profile line modifier (Alt on Windows/Linux,
                // Cmd on macOS) moves to the `_linebreak()` boundary
                // instead of one grapheme; Shift extends. Secure
                // fields ride the document boundary; the paragraph
                // move is the layout-free fallback. macOS
                // Shift+Cmd+Left expands (WP-27-1/TXT-04).
                if line && !word {
                    let metrics =
                        layout_metrics_for(&state, &values, focused).map(|(metrics, _)| metrics);
                    if shift && profile.is_mac_os() && super_key {
                        let handled = metrics.as_ref().is_some_and(|metrics| {
                            state.expand_selection_to_visual_line_break(metrics, visual_swap)
                        });
                        if !handled {
                            state.expand_selection_to_line_break(visual_swap);
                        }
                    } else if !state.move_to_line_break_boundary(
                        metrics.as_ref(),
                        visual_swap,
                        shift,
                    ) {
                        state.move_to_line_break(visual_swap, shift);
                    }
                } else if shift && word && profile.is_mac_os() && alt {
                    // macOS Shift+Alt+Left: collapse at the anchor
                    // on reversal (OrCaretLocation).
                    state.extend_word_collapse_at_reversal(visual_swap);
                } else {
                    move_grapheme(&mut state, visual_swap, word, shift);
                }
            }
            KeyCode::ArrowRight => {
                if line && !word {
                    let metrics =
                        layout_metrics_for(&state, &values, focused).map(|(metrics, _)| metrics);
                    if shift && profile.is_mac_os() && super_key {
                        let handled = metrics.as_ref().is_some_and(|metrics| {
                            state.expand_selection_to_visual_line_break(metrics, !visual_swap)
                        });
                        if !handled {
                            state.expand_selection_to_line_break(!visual_swap);
                        }
                    } else if !state.move_to_line_break_boundary(
                        metrics.as_ref(),
                        !visual_swap,
                        shift,
                    ) {
                        state.move_to_line_break(!visual_swap, shift);
                    }
                } else if shift && word && profile.is_mac_os() && alt {
                    state.extend_word_collapse_at_reversal(!visual_swap);
                } else {
                    move_grapheme(&mut state, !visual_swap, word, shift);
                }
            }
            // Found-text WP-2: Home/End are line motions; command+Home/End
            // is the document boundary (Shift extends either).
            // Found-text WP-7/T13: without the command modifier the
            // visual line boundary wins (Home/End at soft wraps,
            // `continuesAtWrap` included), falling back to the
            // paragraph break while no layout snapshot exists.
            KeyCode::Home => {
                // WP-27-1/TXT-04 rest: on macOS plain Home scrolls
                // the field viewport to the document boundary and
                // Shift+Home *expands* to it
                // (`default_text_editing_shortcuts.dart:684-693`).
                if profile.is_mac_os() {
                    if shift && !super_key && !control {
                        state.expand_selection_to_document_boundary(false);
                    } else if !shift && !super_key && !control {
                        apply_mac_scroll(
                            &state,
                            focused,
                            &mut native_frame.scrolls,
                            &mut commands,
                            None,
                            false,
                        );
                    }
                } else if command {
                    if shift {
                        state.extend_cursor_home();
                    } else {
                        state.move_cursor_home();
                    }
                } else {
                    let handled =
                        layout_metrics_for(&state, &values, focused).is_some_and(|(metrics, _)| {
                            state.move_to_visual_line_boundary(&metrics, false, shift)
                        });
                    if !handled && !state.move_to_line_break_boundary(None, false, shift) {
                        state.move_to_line_break(false, shift);
                    }
                }
            }
            KeyCode::End => {
                if profile.is_mac_os() {
                    if shift && !super_key && !control {
                        state.expand_selection_to_document_boundary(true);
                    } else if !shift && !super_key && !control {
                        apply_mac_scroll(
                            &state,
                            focused,
                            &mut native_frame.scrolls,
                            &mut commands,
                            None,
                            true,
                        );
                    }
                } else if command {
                    if shift {
                        state.extend_cursor_end();
                    } else {
                        state.move_cursor_end();
                    }
                } else {
                    let handled =
                        layout_metrics_for(&state, &values, focused).is_some_and(|(metrics, _)| {
                            state.move_to_visual_line_boundary(&metrics, true, shift)
                        });
                    if !handled && !state.move_to_line_break_boundary(None, true, shift) {
                        state.move_to_line_break(true, shift);
                    }
                }
            }
            // Found-text WP-7/T13+T22: Up/Down move to the adjacent
            // visual line preserving the column; Ctrl+Shift+Up/Down
            // is the paragraph chord (Flutter common map,
            // `default_text_editing_shortcuts.dart:256-265`), and
            // command/Alt document chords keep their document
            // meaning. Without a layout snapshot the previous
            // document fallback applies.
            KeyCode::ArrowUp => {
                if control && shift {
                    state.move_to_line_break(false, true);
                } else if profile.is_mac_os() && alt && !command {
                    // WP-25-6/TXT-04: macOS Alt+Up is the line-break
                    // chord (collapse), Shift+Alt+Up extends to the
                    // paragraph boundary
                    // (`default_text_editing_shortcuts.dart:649-661`).
                    if shift {
                        // WP-27-1/TXT-04: collapse at the anchor on
                        // reversal (OrCaretLocation).
                        state.extend_paragraph_collapse_at_reversal(false);
                    } else {
                        let metrics = layout_metrics_for(&state, &values, focused)
                            .map(|(metrics, _)| metrics);
                        if !state.move_to_line_break_boundary(metrics.as_ref(), false, false) {
                            state.move_to_line_break(false, false);
                        }
                    }
                } else if command || (alt && !word) {
                    if shift && profile.is_mac_os() && super_key {
                        state.expand_selection_to_document_boundary(false);
                    } else if shift {
                        state.extend_cursor_home();
                    } else {
                        state.move_cursor_home();
                    }
                } else {
                    let handled =
                        layout_metrics_for(&state, &values, focused).is_some_and(|(metrics, _)| {
                            state.move_vertically_visual(&metrics, false, shift)
                        });
                    if !handled {
                        if shift {
                            state.extend_cursor_home();
                        } else {
                            state.move_cursor_home();
                        }
                    }
                }
            }
            KeyCode::ArrowDown => {
                if control && shift {
                    state.move_to_line_break(true, true);
                } else if profile.is_mac_os() && alt && !command {
                    if shift {
                        state.extend_paragraph_collapse_at_reversal(true);
                    } else {
                        let metrics = layout_metrics_for(&state, &values, focused)
                            .map(|(metrics, _)| metrics);
                        if !state.move_to_line_break_boundary(metrics.as_ref(), true, false) {
                            state.move_to_line_break(true, false);
                        }
                    }
                } else if command || (alt && !word) {
                    if shift && profile.is_mac_os() && super_key {
                        state.expand_selection_to_document_boundary(true);
                    } else if shift {
                        state.extend_cursor_end();
                    } else {
                        state.move_cursor_end();
                    }
                } else {
                    let handled =
                        layout_metrics_for(&state, &values, focused).is_some_and(|(metrics, _)| {
                            state.move_vertically_visual(&metrics, true, shift)
                        });
                    if !handled {
                        if shift {
                            state.extend_cursor_end();
                        } else {
                            state.move_cursor_end();
                        }
                    }
                }
            }
            // WP-27-1/TXT-04 rest: plain PageUp/PageDown on macOS
            // scroll the field viewport by a page
            // (`default_text_editing_shortcuts.dart:695-702`); the
            // caret stays put. Shift+Page extends by a page below.
            KeyCode::PageUp | KeyCode::PageDown if profile.is_mac_os() && !shift => {
                if !super_key && !control {
                    let forward = nav_code == KeyCode::PageDown;
                    apply_mac_scroll(
                        &state,
                        focused,
                        &mut native_frame.scrolls,
                        &mut commands,
                        Some(forward),
                        forward,
                    );
                }
            }
            KeyCode::PageUp => {
                let handled = layout_metrics_for(&state, &values, focused).is_some_and(
                    |(metrics, viewport_height)| {
                        let rows = metrics.page_rows(viewport_height);
                        state.move_page_visual(&metrics, false, rows, shift)
                    },
                );
                if !handled {
                    if shift {
                        state.extend_cursor_home();
                    } else {
                        state.move_cursor_home();
                    }
                }
            }
            KeyCode::PageDown => {
                let handled = layout_metrics_for(&state, &values, focused).is_some_and(
                    |(metrics, viewport_height)| {
                        let rows = metrics.page_rows(viewport_height);
                        state.move_page_visual(&metrics, true, rows, shift)
                    },
                );
                if !handled {
                    if shift {
                        state.extend_cursor_end();
                    } else {
                        state.move_cursor_end();
                    }
                }
            }
            KeyCode::Enter | KeyCode::NumpadEnter => {
                // WP-14/C52 action dispatch (Flutter
                // `_finalizeEditing`, `editable_text.dart:3977-4026`):
                // finalizing actions emit editing-complete, traverse
                // for Next/Previous, then submit with the value;
                // the default Submit/Newline actions insert the
                // break on multiline fields instead (C59).
                if state
                    .text_input_action
                    .finalises_on_enter(state.is_multi_line())
                {
                    finalize_enter(
                        &state,
                        focused,
                        state.text_input_action.traverses(),
                        &mut focus,
                        &tabs,
                        &mut commands,
                    );
                } else if let Some(changed) = state.insert_str_at(focused, "\n", now_ms) {
                    // Multiline break insert; a read-only field's
                    // insert refuses silently.
                    commands.trigger(changed);
                }
            }
            _ => {
                // Found-text WP-2/F01: macOS plain-Ctrl Emacs movements
                // (Ctrl+T transpose added by WP-25-6/TXT-04).
                if profile.is_mac_os()
                    && control
                    && !super_key
                    && matches_edit_shortcut(message, "a", KeyCode::KeyA)
                {
                    // WP-24-1/TXT-05 + WP-25-6/TXT-03 rest: Ctrl+A/E ride
                    // `_linebreak()` (secure fields: document boundary;
                    // paragraph move as the layout-free fallback).
                    let metrics =
                        layout_metrics_for(&state, &values, focused).map(|(metrics, _)| metrics);
                    if !state.move_to_line_break_boundary(metrics.as_ref(), false, shift) {
                        state.move_to_line_break(false, shift);
                    }
                } else if profile.is_mac_os()
                    && control
                    && !super_key
                    && matches_edit_shortcut(message, "e", KeyCode::KeyE)
                {
                    let metrics =
                        layout_metrics_for(&state, &values, focused).map(|(metrics, _)| metrics);
                    if !state.move_to_line_break_boundary(metrics.as_ref(), true, shift) {
                        state.move_to_line_break(true, shift);
                    }
                } else if profile.is_mac_os()
                    && control
                    && !super_key
                    && matches_edit_shortcut(message, "f", KeyCode::KeyF)
                {
                    if shift {
                        state.extend_cursor_right();
                    } else {
                        state.move_cursor_right();
                    }
                } else if profile.is_mac_os()
                    && control
                    && !super_key
                    && matches_edit_shortcut(message, "b", KeyCode::KeyB)
                {
                    if shift {
                        state.extend_cursor_left();
                    } else {
                        state.move_cursor_left();
                    }
                } else if profile.is_mac_os()
                    && control
                    && !super_key
                    && matches_edit_shortcut(message, "n", KeyCode::KeyN)
                {
                    // WP-25-6/TXT-04: macOS Ctrl+N is the adjacent-line
                    // move (`default_text_editing_shortcuts.dart:742-750`),
                    // not the document end; the document move stays the
                    // layout-free fallback.
                    let handled =
                        layout_metrics_for(&state, &values, focused).is_some_and(|(metrics, _)| {
                            state.move_vertically_visual(&metrics, true, shift)
                        });
                    if !handled {
                        if shift {
                            state.extend_cursor_end();
                        } else {
                            state.move_cursor_end();
                        }
                    }
                } else if profile.is_mac_os()
                    && control
                    && !super_key
                    && matches_edit_shortcut(message, "p", KeyCode::KeyP)
                {
                    let handled =
                        layout_metrics_for(&state, &values, focused).is_some_and(|(metrics, _)| {
                            state.move_vertically_visual(&metrics, false, shift)
                        });
                    if !handled {
                        if shift {
                            state.extend_cursor_home();
                        } else {
                            state.move_cursor_home();
                        }
                    }
                } else if profile.is_mac_os()
                    && control
                    && !super_key
                    && matches_edit_shortcut(message, "t", KeyCode::KeyT)
                {
                    // WP-25-6/TXT-04: macOS Ctrl+T transposes the two
                    // clusters around the caret (`:681-682`).
                    if let Some(changed) = state.transpose_characters(focused) {
                        commands.trigger(changed);
                    }
                } else if command && matches_edit_shortcut(message, "z", KeyCode::KeyZ) && !shift {
                    if let Some(changed) = state.undo(focused) {
                        commands.trigger(changed);
                    }
                } else if command
                    && ((shift && matches_edit_shortcut(message, "z", KeyCode::KeyZ))
                        || matches_edit_shortcut(message, "y", KeyCode::KeyY))
                {
                    if let Some(changed) = state.redo(focused) {
                        commands.trigger(changed);
                    }
                } else if command && matches_edit_shortcut(message, "a", KeyCode::KeyA) {
                    select_all_text(&mut state);
                } else if command && matches_edit_shortcut(message, "c", KeyCode::KeyC) {
                    copy_selection_to_clipboard(&state, clipboard.as_deref_mut());
                } else if command && matches_edit_shortcut(message, "x", KeyCode::KeyX) {
                    if let Some(changed) =
                        cut_selection_to_clipboard(&mut state, focused, clipboard.as_deref_mut())
                    {
                        commands.trigger(changed);
                    }
                } else if command && matches_edit_shortcut(message, "v", KeyCode::KeyV) {
                    if let Some(changed) = paste_clipboard_into_field(
                        &mut state,
                        focused,
                        clipboard.as_deref_mut(),
                        &mut commands,
                        now_ms,
                    ) {
                        commands.trigger(changed);
                    }
                } else if matches!(message.logical_key, Key::Copy) {
                    copy_selection_to_clipboard(&state, clipboard.as_deref_mut());
                } else if matches!(message.logical_key, Key::Cut) {
                    if let Some(changed) =
                        cut_selection_to_clipboard(&mut state, focused, clipboard.as_deref_mut())
                    {
                        commands.trigger(changed);
                    }
                } else if matches!(message.logical_key, Key::Paste) {
                    if let Some(changed) = paste_clipboard_into_field(
                        &mut state,
                        focused,
                        clipboard.as_deref_mut(),
                        &mut commands,
                        now_ms,
                    ) {
                        commands.trigger(changed);
                    }
                } else if !command {
                    let typed = match &message.logical_key {
                        Key::Character(text) => Some(text.as_str()),
                        Key::Space => Some(" "),
                        _ => None,
                    };
                    if let Some(text) = typed
                        && !text.chars().any(char::is_control)
                        && let Some(changed) = state.insert_str_at(focused, text, now_ms)
                    {
                        commands.trigger(changed);
                    }
                }
            }
        }
    }
    if let Some(frame) = native_frame.frame.as_deref_mut() {
        for key in consumed_arrows {
            frame.mark_stopped(key);
        }
    }
    *tracked_modifiers = modifiers;
    if (state.cursor, state.selection_anchor) != selection_before {
        state.selection_from_keyboard = true;
    }

    // IME commits land through the same selection-aware insert as typed
    // text, after any same-frame keystrokes; each commit ends the
    // composition, so the stored preedit clears before the insert (even
    // when the insert itself is rejected, e.g. by `max_chars`).
    for commit in ime_batch.commits() {
        state.cancel_ime_composing();
        let before = state.value.clone();
        if let Some(changed) = insert_sanitized(&mut state, focused, commit, now_ms) {
            commands.trigger(changed);
            write_text_editing_delta(deltas.as_mut(), focused, &before, &state.value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::state::select_range;
    use super::*;

    /// In-process clipboard contents (the fallback buffer resolves ready).
    fn clipboard_text(clipboard: &mut Clipboard) -> String {
        let mut read = clipboard.fetch_text();
        match read.poll_result() {
            Some(Ok(text)) => text,
            Some(Err(_)) | None => String::new(),
        }
    }

    /// Secure state with the whole value selected over a primed clipboard.
    fn secure_selected() -> (CupertinoTextFieldState, Clipboard) {
        let mut state = CupertinoTextFieldState::with_value("secret");
        state.secure = true;
        state.select_all();
        let mut clipboard = Clipboard::default();
        assert!(clipboard.set_text("before").is_ok());
        (state, clipboard)
    }

    /// Found-text WP-2/T07: command/word/line modifiers resolve per
    /// injected profile (Super inert as command on Windows/Linux).
    #[test]
    fn modifiers_resolve_per_shortcut_profile() {
        // WP-A03/A03: the snapshot is the foundation `Modifiers`
        // bitflags; this test pins the per-profile resolution the
        // keyboard dispatch derives from it per message (Flutter
        // `default_text_editing_shortcuts.dart`, found-text T07).
        use bevy_ui_foundation::TextEditShortcutProfile;
        let win = TextEditShortcutProfile::WindowsLinux;
        let held = Modifiers::CONTROL | Modifiers::SUPER | Modifiers::ALT;
        let (control, super_key, alt) = (
            held.contains(Modifiers::CONTROL),
            held.contains(Modifiers::SUPER),
            held.contains(Modifiers::ALT),
        );
        assert!(win.command_is_active(control, super_key));
        assert!(win.word_is_active(control, super_key, alt));
        assert!(win.line_is_active(control, super_key, alt));
        assert!(
            !win.command_is_active(false, super_key),
            "Super alone is not command on the Windows profile"
        );
        let mac = TextEditShortcutProfile::MacOs;
        assert!(
            mac.command_is_active(control, super_key),
            "Super is command on macOS"
        );
        assert!(
            mac.word_is_active(control, super_key, alt),
            "Alt is the word modifier on macOS"
        );
        assert!(
            mac.line_is_active(control, super_key, alt),
            "Super is the line modifier on macOS"
        );
        assert!(
            !mac.command_is_active(control, false),
            "plain Ctrl is not command on macOS"
        );
    }

    #[test]
    fn secure_copy_and_cut_never_write_the_clipboard() {
        let (state, mut clipboard) = secure_selected();
        copy_selection_to_clipboard(&state, Some(&mut clipboard));
        assert_eq!(clipboard_text(&mut clipboard), "before");
        // Secure selections are masked, never the raw secret.
        assert_eq!(state.selected_text(), "\u{2022}".repeat(6));

        let (mut state, mut clipboard) = secure_selected();
        let changed =
            cut_selection_to_clipboard(&mut state, Entity::PLACEHOLDER, Some(&mut clipboard));
        assert!(changed.is_none(), "secure cut reports no change");
        assert_eq!(state.value, "secret", "secure cut keeps the value");
        assert_eq!(
            state.selected_text(),
            "\u{2022}".repeat(6),
            "secure cut keeps the (masked) selection"
        );
        assert_eq!(clipboard_text(&mut clipboard), "before");
    }

    #[test]
    fn plain_cut_writes_then_deletes_the_selection() {
        let mut state = CupertinoTextFieldState::with_value("secret");
        state.select_all();
        let mut clipboard = Clipboard::default();
        let changed =
            cut_selection_to_clipboard(&mut state, Entity::PLACEHOLDER, Some(&mut clipboard));
        assert!(changed.is_some_and(|event| event.text.is_empty()));
        assert_eq!(state.value, "");
        assert_eq!(clipboard_text(&mut clipboard), "secret");
    }

    /// End-to-end visual sync: selection/preedit span painting and the
    /// single-span restoration when the selection clears.
    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "one end-to-end sync scenario: spawn, selection paint, focus tint, preedit paint"
    )]
    fn sync_paints_selection_and_preedit_spans_and_restores_single_span() {
        use crate::components::text_inputs::{
            CupertinoTextField, CupertinoTextFieldValueText, CupertinoTextInputsPlugin,
        };
        use crate::foundations::{CupertinoFoundationsPlugin, CupertinoThemeData};
        use bevy::app::App;
        use bevy::color::Alpha;
        use bevy::ecs::hierarchy::Children;
        use bevy::prelude::MinimalPlugins;
        use bevy::text::{TextSpan, Underline};
        use bevy::ui::{Node, widget::Text};

        fn main_text(app: &App, value: Entity) -> Option<String> {
            app.world().get::<Text>(value).map(|text| text.0.clone())
        }
        fn first_child(app: &App, value: Entity) -> Option<Entity> {
            app.world()
                .get::<Children>(value)
                .and_then(|c| c.iter().next().copied())
        }
        fn span_texts(app: &App, value: Entity) -> Vec<String> {
            let world = app.world();
            let Some(children) = world.get::<Children>(value) else {
                return Vec::new();
            };
            children
                .iter()
                .filter_map(|c| world.get::<TextSpan>(*c))
                .map(|s| s.0.clone())
                .collect()
        }

        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            CupertinoFoundationsPlugin,
            CupertinoTextInputsPlugin,
        ));
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let root = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            CupertinoTextField::new()
                .value("hello world")
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        let value = {
            let mut query = app
                .world_mut()
                .query::<(Entity, &CupertinoTextFieldValueText)>();
            query
                .iter(app.world())
                .next()
                .map_or(Entity::PLACEHOLDER, |(e, _)| e)
        };
        app.update();
        assert_eq!(main_text(&app, value), Some("hello world".to_owned()));
        assert!(
            span_texts(&app, value).is_empty(),
            "no selection: single span"
        );

        if let Some(mut state) = app.world_mut().get_mut::<CupertinoTextFieldState>(root) {
            select_range(&mut state, 0, 5);
        }
        app.update();
        app.update();
        assert_eq!(main_text(&app, value), Some(String::new()));
        assert_eq!(
            span_texts(&app, value),
            ["hello".to_owned(), " world".to_owned()]
        );
        // Flutter `text_field.dart:1550-1597`: the selection colour
        // (`primaryColor.withOpacity(0.2)`) reaches the text only while
        // focused — as the *background* behind the selected span
        // (CUP-19), never as a foreground tint: the span's text stays
        // the normal label colour in both states.
        let selection_foreground = |app: &App| {
            first_child(app, value)
                .and_then(|span| app.world().get::<bevy::text::TextColor>(span))
                .map(|color| color.0)
        };
        let selection_background = |app: &App| {
            first_child(app, value).and_then(|span| {
                app.world()
                    .get::<bevy::text::TextBackgroundColor>(span)
                    .map(|background| background.0)
            })
        };
        let label_color = theme.resolved_color(&crate::foundations::colors::CupertinoColors::LABEL);
        assert_eq!(
            selection_foreground(&app),
            Some(label_color),
            "unfocused selection span keeps the label foreground"
        );
        assert_eq!(
            selection_background(&app),
            None,
            "unfocused selection span carries no highlight background"
        );
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(root, bevy::input_focus::FocusCause::Navigated);
        app.update();
        app.update();
        assert_eq!(
            selection_foreground(&app),
            Some(label_color),
            "focused selection span keeps the label foreground (no tint)"
        );
        assert_eq!(
            selection_background(&app),
            Some(theme.resolved_primary_color().with_alpha(0.2)),
            "focused selection span highlights its background at the Flutter 0.2 alpha"
        );

        if let Some(mut state) = app.world_mut().get_mut::<CupertinoTextFieldState>(root) {
            state.clear_selection();
            state.preedit = "q".to_owned();
        }
        app.update();
        app.update();
        assert_eq!(main_text(&app, value), Some("hello".to_owned()));
        assert_eq!(
            span_texts(&app, value),
            ["q".to_owned(), " world".to_owned()]
        );
        let underlined = first_child(&app, value)
            .is_some_and(|span| app.world().get::<Underline>(span).is_some());
        assert!(underlined, "preedit span is underlined");
    }
}
