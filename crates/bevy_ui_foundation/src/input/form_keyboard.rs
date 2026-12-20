//! Headless keyboard drain and blur validation for bare
//! [`FormFieldState`] fields (found-text-input WP-26-3/TXT-10).
//!
//! A bare foundation field — one carrying only [`FormFieldState`],
//! with no design-crate shell and no Bevy `TextInputPlugin` — used
//! to be inert headlessly: nothing read its keystrokes, and
//! `OnUnfocus` validation only happened when a host called
//! [`FormGroupState::validate_field_on_blur`] by hand. Two systems
//! close that here, mirroring the design crates' headless contract
//! on the one persistent [`TextEditCore`] the field already owns:
//!
//! * [`handle_form_field_keyboard_system`] is the gated drain: it
//!   folds this frame's pressed keys (the shared
//!   `collect_pressed_key_events_with_modifiers` fold, so
//!   message-only hosts and `ButtonInput`-snapshot hosts resolve
//!   chords identically) and applies the profile-driven editing
//!   vocabulary — character insertion, backspace/delete, arrows,
//!   word/line/paragraph moves, select-all, undo/redo, and
//!   clipboard copy/cut/paste through Bevy's `Clipboard` when the
//!   resource exists. It stands down entirely (drain-only) while
//!   Bevy's native `TextInputPlugin` owns the focused entity
//!   ([`NativeTextInputActive`]), exactly like the headless `IME`
//!   drain, and it only ever edits the focused entity when that
//!   entity actually carries a [`FormFieldState`], so design-crate
//!   fields (whose focus sits on their own states) are untouched.
//!   Line/page motions without a layout snapshot use the
//!   paragraph-break fallback (the Md3 trait's no-metrics shape), and
//!   with a shaped `ComputedTextBlock` they use the visual-line moves
//!   (found-text WP-30-1). `Enter` inserts a line break (hosts observe
//!   value/`revision`), and editing/navigation keys are claimed in the
//!   shared focus frame state so the directional pass does not also
//!   move focus.
//!   Masked fields ride the secure word ops inside
//!   [`FormFieldState`] itself (WP-26-3/TXT-26), so the drain
//!   inherits the document-boundary word behaviour for free.
//! * [`validate_form_fields_on_blur_system`] watches [`InputFocus`]
//!   transitions: when the previously focused entity carried a
//!   [`FormFieldState`], it applies the blur contract
//!   (`FormGroupState::validate_field_on_blur` for the entity
//!   field, with the field's stored validator), mirrors the pass
//!   onto a [`FormGroupState`] resource copy of the same field id
//!   when one exists, and announces a resulting error assertively
//!   when the entity's effective media query supports announcements,
//!   through the shared platform delay policy (WP-26-3/TXT-09 +
//!   WP-28-1/TXT-09; Flutter `form.dart:405-431,887-905`). The
//!   group mode is read from the resource form; a field's own
//!   `OnUnfocus` override works without any group.

use super::focus_keys::{FocusKeyFrameState, collect_pressed_key_events_with_modifiers};
use super::forms::{AutovalidateMode, FormFieldState, FormGroupState};
use super::shortcuts::{Modifiers, TextEditShortcutProfile};
use super::text_ime::{
    NativeTextInputActive, edit_now_ms, edit_shortcut_character, effective_navigation_key_code,
};
use crate::ScrollViewState;
use crate::a11y::{AnnouncementPlatform, PendingAnnouncements, deliver_form_announcement};
use crate::display::TextLayoutMetrics;
use crate::media_query::{MediaQueryData, MediaQueryDataComponent, supports_announce_for};
use bevy::clipboard::Clipboard;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::message::MessageReader;
use bevy::ecs::system::{Commands, Local, Query, Res, ResMut};
use bevy::input::ButtonInput;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input_focus::InputFocus;
use bevy::text::ComputedTextBlock;
use bevy::time::Time;
use bevy::ui::{ComputedNode, ScrollPosition};

/// Applies one macOS scroll-only intent (WP-27-1/TXT-04) to the
/// bare field entity's own scroll view when the host attached one:
/// `page: Some(forward)` is a page jump, `None` a document-boundary
/// jump. The caret never moves; without a scroll view the intent
/// is a no-op, exactly like Flutter on a non-scrollable field.
fn apply_bare_scroll(
    scroll: Option<&mut ScrollViewState>,
    position: Option<&mut ScrollPosition>,
    page: Option<bool>,
    forward: bool,
) {
    let Some(state) = scroll else {
        return;
    };
    if let Some(page_forward) = page {
        state.scroll_by_page(page_forward);
    } else {
        state.scroll_to_document_boundary(forward);
    }
    if let Some(position) = position {
        position.0 = state.offset;
    }
}

/// Applies one pressed key to a bare field (the layout-free mirror
/// of the Md3 headless dispatch): command chords first
/// (select-all/copy/cut/paste/undo/redo through the one
/// [`TextSelectionPolicy`](super::TextSelectionPolicy)), then the
/// profile-routed word/line/plain motions, then character
/// insertion for unchorded character keys.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive one-key dispatch mirroring the Md3 apply_edit_key shape"
)]
fn apply_form_key(
    field: &mut FormFieldState,
    message: &KeyboardInput,
    modifiers: Modifiers,
    profile: TextEditShortcutProfile,
    clipboard: Option<&mut Clipboard>,
    now_ms: u64,
    scroll: Option<&mut ScrollViewState>,
    scroll_position: Option<&mut ScrollPosition>,
    metrics: Option<&TextLayoutMetrics>,
    viewport_height: f32,
) {
    let policy = field.selection_policy();
    let shift = modifiers.contains(Modifiers::SHIFT);
    let alt = modifiers.contains(Modifiers::ALT);
    let control = modifiers.contains(Modifiers::CONTROL);
    let super_key = modifiers.contains(Modifiers::SUPER);
    let command = profile.command_is_active(control, super_key);
    let word_mod = profile.word_is_active(control, super_key, alt);
    let line_mod = profile.line_is_active(control, super_key, alt);
    let letter = edit_shortcut_character(message);
    let nav_code = effective_navigation_key_code(message, shift);

    // macOS Emacs movements under plain Ctrl (found-text F01, MD3
    // parity): Ctrl+A/E line boundaries, Ctrl+F/B chars, Ctrl+N/P
    // adjacent lines, Ctrl+T transpose. Bare fields follow the
    // layout-aware visual paths when a shaped block is attached and
    // keep the paragraph/line fallbacks otherwise.
    if profile.is_mac_os() && control && !super_key {
        let handled = match letter {
            Some('a') => {
                if let Some(metrics) = metrics {
                    let _ = field.move_to_visual_line_break(metrics, false, shift);
                } else {
                    field.move_to_line_break(false, shift);
                }
                true
            }
            Some('e') => {
                if let Some(metrics) = metrics {
                    let _ = field.move_to_visual_line_break(metrics, true, shift);
                } else {
                    field.move_to_line_break(true, shift);
                }
                true
            }
            Some('f') => {
                field.move_right(shift);
                true
            }
            Some('b') => {
                field.move_left(shift);
                true
            }
            Some('n') => {
                if let Some(metrics) = metrics {
                    let _ = field.move_vertically_visual(metrics, true, shift);
                } else {
                    field.move_to_line_break(true, shift);
                }
                true
            }
            Some('p') => {
                if let Some(metrics) = metrics {
                    let _ = field.move_vertically_visual(metrics, false, shift);
                } else {
                    field.move_to_line_break(false, shift);
                }
                true
            }
            Some('t') => {
                let _ = field.transpose_characters();
                true
            }
            _ => false,
        };
        if handled {
            return;
        }
    }

    if command {
        match letter {
            Some('a') => {
                if policy.can_select_all {
                    field.select_all();
                }
                return;
            }
            Some('c') => {
                if policy.can_copy
                    && let Some(clipboard) = clipboard
                {
                    let selected = field.copy_selection();
                    if !selected.is_empty()
                        && let Err(error) = clipboard.set_text(selected)
                    {
                        bevy::log::warn!("form field: clipboard copy failed: {error}");
                    }
                }
                return;
            }
            Some('x') => {
                // Write first, cut only on success (WP-8/T23 shape):
                // a failed write keeps value and selection.
                if policy.can_cut
                    && let Some(clipboard) = clipboard
                {
                    let selected = field.copy_selection();
                    if !selected.is_empty() {
                        match clipboard.set_text(selected) {
                            Ok(()) => {
                                field.cut_selection();
                            }
                            Err(error) => {
                                bevy::log::warn!("form field: clipboard cut failed: {error}");
                            }
                        }
                    }
                }
                return;
            }
            Some('v') => {
                if policy.can_paste
                    && let Some(clipboard) = clipboard
                    && let Some(Ok(text)) = clipboard.fetch_text().poll_result()
                {
                    field.paste_text_at(&text, now_ms);
                }
                return;
            }
            Some('z') if shift => {
                field.redo();
                return;
            }
            Some('z') => {
                field.undo();
                return;
            }
            Some('y') => {
                field.redo();
                return;
            }
            _ => {}
        }
    }

    // Found-text WP-7/T22: Super+navigation is inert on
    // Windows/Linux profiles, guarded before the arrow branches.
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
        return;
    }

    match nav_code {
        KeyCode::Backspace if word_mod => field.delete_to_word_boundary(false),
        KeyCode::Backspace if line_mod => {
            if let Some(metrics) = metrics {
                let _ = field.delete_to_visual_line_break(metrics, false);
            } else {
                field.delete_to_line_break(false);
            }
        }
        KeyCode::Backspace => field.backspace_at(now_ms),
        KeyCode::Delete if word_mod => field.delete_to_word_boundary(true),
        KeyCode::Delete if line_mod => {
            if let Some(metrics) = metrics {
                let _ = field.delete_to_visual_line_break(metrics, true);
            } else {
                field.delete_to_line_break(true);
            }
        }
        KeyCode::Delete => field.delete_forward_at(now_ms),
        KeyCode::ArrowLeft if shift && line_mod && !word_mod => {
            // WP-27-1/TXT-04: macOS Shift+Cmd+Left expands to the
            // line break (the selection only grows); every other
            // profile keeps the fixed-anchor line extend.
            if profile.is_mac_os() && super_key {
                if let Some(metrics) = metrics {
                    let _ = field.expand_selection_to_visual_line_break(metrics, false);
                } else {
                    field.expand_selection_to_line_break(false);
                }
            } else if let Some(metrics) = metrics {
                let _ = field.move_to_visual_line_break(metrics, false, true);
            } else {
                field.move_to_line_break(false, true);
            }
        }
        KeyCode::ArrowLeft if shift && word_mod => {
            // WP-27-1/TXT-04: macOS Shift+Alt+Left collapses at the
            // anchor on reversal (OrCaretLocation).
            if profile.is_mac_os() && alt {
                field.extend_to_word_boundary_collapse_at_reversal(false);
            } else {
                field.move_word_left(true);
            }
        }
        KeyCode::ArrowLeft if shift => field.move_left(true),
        KeyCode::ArrowLeft if line_mod && !word_mod => {
            if let Some(metrics) = metrics {
                let _ = field.move_to_visual_line_break(metrics, false, false);
            } else {
                field.move_to_line_break(false, false);
            }
        }
        KeyCode::ArrowLeft if word_mod => field.move_word_left(false),
        KeyCode::ArrowLeft => field.move_left(false),
        KeyCode::ArrowRight if shift && line_mod && !word_mod => {
            if profile.is_mac_os() && super_key {
                if let Some(metrics) = metrics {
                    let _ = field.expand_selection_to_visual_line_break(metrics, true);
                } else {
                    field.expand_selection_to_line_break(true);
                }
            } else if let Some(metrics) = metrics {
                let _ = field.move_to_visual_line_break(metrics, true, true);
            } else {
                field.move_to_line_break(true, true);
            }
        }
        KeyCode::ArrowRight if shift && word_mod => {
            if profile.is_mac_os() && alt {
                field.extend_to_word_boundary_collapse_at_reversal(true);
            } else {
                field.move_word_right(true);
            }
        }
        KeyCode::ArrowRight if shift => field.move_right(true),
        KeyCode::ArrowRight if line_mod && !word_mod => {
            if let Some(metrics) = metrics {
                let _ = field.move_to_visual_line_break(metrics, true, false);
            } else {
                field.move_to_line_break(true, false);
            }
        }
        KeyCode::ArrowRight if word_mod => field.move_word_right(false),
        KeyCode::ArrowRight => field.move_right(false),
        // Up/Down without a layout snapshot: the paragraph-break
        // move (the Md3 trait's no-metrics paragraph fallback),
        // except the command chord, which keeps its document
        // meaning, and macOS Alt+Up/Down, which is the line-break
        // chord (WP-25-6/TXT-04) — the same paragraph move here.
        KeyCode::ArrowUp if command || (alt && !word_mod && !profile.is_mac_os()) => {
            // WP-27-1/TXT-04: macOS Shift+Cmd+Up expands to the
            // document boundary; the plain command chord keeps its
            // document move, and other profiles keep the extend.
            if shift && profile.is_mac_os() && super_key {
                field.expand_selection_to_document_boundary(false);
            } else if shift {
                field.extend_home();
            } else {
                field.move_home();
            }
        }
        KeyCode::ArrowDown if command || (alt && !word_mod && !profile.is_mac_os()) => {
            if shift && profile.is_mac_os() && super_key {
                field.expand_selection_to_document_boundary(true);
            } else if shift {
                field.extend_end();
            } else {
                field.move_end();
            }
        }
        // WP-27-1/TXT-04: macOS Shift+Alt+Up/Down extends to the
        // paragraph boundary, collapsing at the anchor on reversal.
        KeyCode::ArrowUp if profile.is_mac_os() && alt && shift => {
            field.extend_to_paragraph_boundary_collapse_at_reversal(false);
        }
        KeyCode::ArrowDown if profile.is_mac_os() && alt && shift => {
            field.extend_to_paragraph_boundary_collapse_at_reversal(true);
        }
        // WP-27-1/TXT-04 (WP-25-6 caret no-op rest): plain
        // PageUp/PageDown on macOS only scroll the field viewport
        // (the caret stays put); plain Home/End likewise scroll to
        // the document boundary, while Shift+Home/End *expands* to
        // the document boundary there (`editable_text.dart:5651-5687`).
        KeyCode::PageUp if profile.is_mac_os() && !shift => {
            if !super_key && !control {
                apply_bare_scroll(scroll, scroll_position, Some(false), false);
            }
        }
        KeyCode::PageDown if profile.is_mac_os() && !shift => {
            if !super_key && !control {
                apply_bare_scroll(scroll, scroll_position, Some(true), true);
            }
        }
        KeyCode::Home if profile.is_mac_os() => {
            if shift && !super_key && !control {
                field.expand_selection_to_document_boundary(false);
            } else if !shift && !super_key && !control {
                apply_bare_scroll(scroll, scroll_position, None, false);
            }
        }
        KeyCode::End if profile.is_mac_os() => {
            if shift && !super_key && !control {
                field.expand_selection_to_document_boundary(true);
            } else if !shift && !super_key && !control {
                apply_bare_scroll(scroll, scroll_position, None, true);
            }
        }
        KeyCode::Home if shift && command => field.extend_home(),
        KeyCode::Home if command => field.move_home(),
        KeyCode::End if shift && command => field.extend_end(),
        KeyCode::End if command => field.move_end(),
        // Vertical motions use the layout-aware visual moves when a
        // shaped block is attached, and the paragraph-break fallback
        // otherwise (the Md3 trait's no-metrics shape).
        KeyCode::ArrowUp if (profile.is_mac_os() || word_mod || !alt) && !command => {
            if let Some(metrics) = metrics {
                let _ = field.move_vertically_visual(metrics, false, shift);
            } else {
                field.move_to_line_break(false, shift);
            }
        }
        KeyCode::ArrowDown if (profile.is_mac_os() || word_mod || !alt) && !command => {
            if let Some(metrics) = metrics {
                let _ = field.move_vertically_visual(metrics, true, shift);
            } else {
                field.move_to_line_break(true, shift);
            }
        }
        KeyCode::PageUp => {
            if let Some(metrics) = metrics {
                let rows = metrics.page_rows(viewport_height);
                let _ = field.move_page_visual(metrics, false, rows, shift);
            } else {
                field.move_to_line_break(false, shift);
            }
        }
        KeyCode::PageDown => {
            if let Some(metrics) = metrics {
                let rows = metrics.page_rows(viewport_height);
                let _ = field.move_page_visual(metrics, true, rows, shift);
            } else {
                field.move_to_line_break(true, shift);
            }
        }
        KeyCode::Home => {
            if let Some(metrics) = metrics {
                let _ = field.move_to_visual_line_boundary(metrics, false, shift);
            } else {
                field.move_to_line_break(false, shift);
            }
        }
        KeyCode::End => {
            if let Some(metrics) = metrics {
                let _ = field.move_to_visual_line_boundary(metrics, true, shift);
            } else {
                field.move_to_line_break(true, shift);
            }
        }
        KeyCode::Enter | KeyCode::NumpadEnter => {
            // Bare fields carry no submit contract; a drained Enter
            // commits a line break into the value (hosts observe the
            // value/revision), matching the core's newline support.
            field.insert_str_at("\n", now_ms);
        }
        _ => {
            if control || super_key {
                return;
            }
            match &message.logical_key {
                Key::Character(text) if !text.chars().any(char::is_control) => {
                    field.insert_str_at(text, now_ms);
                }
                // Headless `ButtonInput`-only presses synthesize an
                // unidentified logical key; fall back to the one
                // physical-letter derivation (never under Alt, where
                // the produced character is layout-specific).
                Key::Unidentified(_) if !alt => {
                    if let Some(ch) = letter {
                        field.insert_char_at(ch, now_ms);
                    }
                }
                _ => {}
            }
        }
    }
}

/// Whether a pressed key belongs to the bare-field keyboard drain
/// (found-text WP-30-1): editing/navigation keys, unmodified text
/// characters, command chords, and macOS Emacs chords are claimed in
/// [`FocusKeyFrameState`] so the directional pass does not also move
/// focus. Tab/Escape and unrelated function keys stay unclaimed.
fn form_key_owned_by_drain(
    message: &KeyboardInput,
    modifiers: Modifiers,
    profile: TextEditShortcutProfile,
) -> bool {
    let shift = modifiers.contains(Modifiers::SHIFT);
    let control = modifiers.contains(Modifiers::CONTROL);
    let super_key = modifiers.contains(Modifiers::SUPER);
    let nav_code = effective_navigation_key_code(message, shift);
    if matches!(
        nav_code,
        KeyCode::Backspace
            | KeyCode::Delete
            | KeyCode::ArrowLeft
            | KeyCode::ArrowRight
            | KeyCode::ArrowUp
            | KeyCode::ArrowDown
            | KeyCode::Home
            | KeyCode::End
            | KeyCode::PageUp
            | KeyCode::PageDown
            | KeyCode::Enter
            | KeyCode::NumpadEnter
    ) {
        return true;
    }
    if profile.command_is_active(control, super_key) {
        return edit_shortcut_character(message).is_some();
    }
    if profile.is_mac_os()
        && control
        && !super_key
        && matches!(
            edit_shortcut_character(message),
            Some('a' | 'e' | 'f' | 'b' | 'n' | 'p' | 't')
        )
    {
        return true;
    }
    !control
        && !super_key
        && matches!(&message.logical_key, Key::Character(text) if !text.chars().any(char::is_control))
}

/// Headless keyboard drain for bare [`FormFieldState`] fields.
///
/// WP-26-3/TXT-10; see the module docs. Registered by
/// `register_interaction_primitives` in `Update`, drain-only
/// while Bevy's native `TextInputPlugin` probe
/// ([`NativeTextInputActive`]) is on.
#[allow(
    clippy::too_many_arguments,
    reason = "ECS system signature: each Option preserves the optional-input contract of the sibling dispatch systems"
)]
pub fn handle_form_field_keyboard_system(
    focus: Option<Res<InputFocus>>,
    time: Option<Res<Time>>,
    native: Option<Res<NativeTextInputActive>>,
    profile: Option<Res<TextEditShortcutProfile>>,
    mut frame: Option<ResMut<FocusKeyFrameState>>,
    mut messages: Option<MessageReader<KeyboardInput>>,
    keyboard: Option<Res<ButtonInput<KeyCode>>>,
    mut clipboard: Option<ResMut<Clipboard>>,
    mut tracked: Local<Modifiers>,
    mut fields: Query<(
        &mut FormFieldState,
        Option<&mut ScrollViewState>,
        Option<&mut ScrollPosition>,
        Option<&ComputedTextBlock>,
        Option<&ComputedNode>,
    )>,
) {
    // WP-27-1/TXT-07: the drain feeds the 500 ms undo window with
    // the host clock (0 without a `Time` resource).
    let now_ms = edit_now_ms(time.as_deref());
    // Collect (and thereby drain) first, whatever the gates below
    // decide: the shared fold must never miss a release, and this
    // reader's cursor stays current in native mode too.
    let events =
        collect_pressed_key_events_with_modifiers(&mut messages, keyboard.as_deref(), &mut tracked);
    if native.as_deref().is_some_and(|active| active.0) {
        return;
    }
    let Some(focused) = focus.as_deref().and_then(InputFocus::get) else {
        return;
    };
    let Ok((mut field, mut scroll_state, mut scroll_position, block, computed)) =
        fields.get_mut(focused)
    else {
        return;
    };
    let profile = profile.as_deref().copied().unwrap_or_default();
    for (message, modifiers) in &events {
        // WP-22-5/F-03: a key a focus handler stopped or a shortcut
        // consumed this frame is not also edited here.
        if frame.as_deref().is_some_and(|frame| {
            frame.stops(message.key_code)
                || frame.shortcut_consumed(message.key_code)
                || frame.traversal_consumed(message.key_code)
        }) {
            continue;
        }
        let metrics = block.and_then(|block| {
            TextLayoutMetrics::from_computed_text_block(block, field.value.as_str())
                .filter(|metrics| !metrics.is_empty())
        });
        // `ComputedTextBlock` line metrics and `ComputedNode` extents are
        // both in physical pixels, like the Md3 field dispatch.
        let viewport_height = computed.map_or(0.0, |node| node.size().y.max(0.0));
        apply_form_key(
            &mut field,
            message,
            *modifiers,
            profile,
            clipboard.as_deref_mut(),
            now_ms,
            scroll_state.as_deref_mut(),
            scroll_position.as_deref_mut(),
            metrics.as_ref(),
            viewport_height,
        );
        // WP-30-1: claim editing/navigation keys in the shared frame
        // state so the foundation directional pass (running after
        // this drain) does not also move focus away from the field.
        if form_key_owned_by_drain(message, *modifiers, profile)
            && let Some(frame) = frame.as_deref_mut()
        {
            frame.mark_stopped(message.key_code);
        }
    }
}

/// Blur validation for bare [`FormFieldState`] fields.
///
/// WP-26-3/TXT-10; see the module docs. Runs every frame,
/// comparing [`InputFocus`] against the previous frame's target:
/// the transition away from a field entity applies its blur
/// contract and announces a resulting error assertively when the
/// entity's effective media query supports announcements, through
/// the shared platform delay policy (WP-26-3/TXT-09 +
/// WP-28-1/TXT-09). Registered by `register_interaction_primitives`
/// in `Update`.
#[allow(
    clippy::too_many_arguments,
    reason = "ECS system signature: optional media/platform/pending resources preserve the standalone host contract"
)]
pub fn validate_form_fields_on_blur_system(
    mut commands: Commands,
    focus: Option<Res<InputFocus>>,
    media: Option<Res<MediaQueryData>>,
    media_components: Query<&MediaQueryDataComponent>,
    parents: Query<&ChildOf>,
    platform: Option<Res<AnnouncementPlatform>>,
    mut pending_announcements: Option<ResMut<PendingAnnouncements>>,
    mut group: Option<ResMut<FormGroupState>>,
    mut fields: Query<&mut FormFieldState>,
    mut previous_focused: Local<Option<Entity>>,
) {
    let current = focus.as_deref().and_then(InputFocus::get);
    let blurred = (*previous_focused).filter(|entity| Some(*entity) != current);
    *previous_focused = current;
    let Some(blurred_entity) = blurred else {
        return;
    };
    let group_mode = group
        .as_deref()
        .map_or(AutovalidateMode::Disabled, |group| group.autovalidate_mode);
    let (field_id, stored, announced) = {
        let Ok(mut field) = fields.get_mut(blurred_entity) else {
            return;
        };
        let mode = field.effective_autovalidate_mode(group_mode);
        let stored = field.stored_validator();
        field.validate_on_blur(group_mode);
        let announced = (mode == AutovalidateMode::OnUnfocus)
            .then(|| field.error.clone())
            .flatten()
            .filter(|message| !message.is_empty());
        (field.id.clone(), stored, announced)
    };
    // Mirror the pass onto the resource group's copy of the same
    // field, when the host keeps its form there.
    if let Some(group) = group.as_deref_mut()
        && group.field(&field_id).is_some()
    {
        match stored {
            Some(validator) => {
                group.validate_field_on_blur(&field_id, validator);
            }
            None => {
                group.validate_field_on_blur(&field_id, |_| None);
            }
        }
    }
    if let Some(message) = announced
        && supports_announce_for(
            blurred_entity,
            media.as_deref(),
            &media_components,
            &parents,
        )
    {
        deliver_form_announcement(
            &mut commands,
            pending_announcements.as_deref_mut(),
            platform.as_deref().copied().unwrap_or_default(),
            blurred_entity,
            &message,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::apply_form_key;
    use crate::input::{FormFieldState, Modifiers, TextEditShortcutProfile};
    use bevy::ecs::entity::Entity;
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};

    fn ctrl_letter(key_code: KeyCode, letter: &str) -> KeyboardInput {
        KeyboardInput {
            key_code,
            logical_key: Key::Character(letter.into()),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        }
    }

    #[test]
    fn macos_emacs_ctrl_n_and_ctrl_p_fallbacks_go_to_expected_line_edges() {
        let mut field = FormFieldState::new("field", "").with_value("hello\nworld");

        // Without `TextLayoutMetrics`: Ctrl+N moves forward to the
        // next paragraph break (the end of "world" at grapheme 11).
        field.cursor_char = 8;
        apply_form_key(
            &mut field,
            &ctrl_letter(KeyCode::KeyN, "n"),
            Modifiers::CONTROL,
            TextEditShortcutProfile::MacOs,
            None,
            0,
            None,
            None,
            None,
            0.0,
        );
        assert_eq!(field.cursor_char, 11);

        // Ctrl+P moves backward to the previous paragraph break
        // (the start of "world" at grapheme 6).
        field.cursor_char = 8;
        apply_form_key(
            &mut field,
            &ctrl_letter(KeyCode::KeyP, "p"),
            Modifiers::CONTROL,
            TextEditShortcutProfile::MacOs,
            None,
            0,
            None,
            None,
            None,
            0.0,
        );
        assert_eq!(field.cursor_char, 6);
    }
}
