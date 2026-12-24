//! Consolidated headless `IME` handling on Bevy's `Ime` messages
//! (found-text-input WP-5/T17).
//!
//! Flutter keeps one editing value whose composing range is part of
//! the text (`services/text_input.dart:1047-1072`). Bevy 0.20 delivers
//! the same stream as `bevy::window::Ime` messages (`Preedit` /
//! `Commit` / `Enabled` / `Disabled`) and, with `TextInputPlugin`
//! installed, already drains them into the focused `EditableText`.
//!
//! This module is the one headless drain: it reads `Ime` with its own
//! [`MessageReader`] cursor (coexisting with Bevy's), applies each
//! message to the focused foundation-owned [`FormFieldState`]'s
//! persistent [`TextEditCore`], and synthesises a
//! [`TextEditingDelta`] per value change.
//!
//! Design crates apply the same helpers to their own states (Md3's
//! headless drain, Cupertino's keyboard system), so there is exactly
//! one place that knows how a preedit cursor maps into grapheme
//! coordinates.
//!
//! The native gate: when both `bevy::text::TextPlugin` and
//! `bevy::ui_widgets::TextInputPlugin` are registered, Bevy's
//! `on_ime_input` is the sole `IME` owner and this drain only consumes
//! (drops) its messages — applying them again would double-insert
//! every commit.
//!
//! [`NativeTextInputActive`] latches that probe in
//! [`crate::UiFoundationPlugin`]'s `build`/`finish`, the same pattern
//! as [`super::NativeTabNavigationActive`].
//!
//! Value models, two layers (WP-20-1/A-01): at the pure core level the
//! composing text is materialised into the value (Flutter's model).
//!
//! [`apply_ime_preedit_to_core`] replaces the active composing range
//! — or the selection, or the caret position — with the preedit text
//! and records no undo step for the transient composition; the commit
//! is the one recorded edit.
//!
//! [`cancel_ime_composing_in_core`] removes the composing text again
//! (`Ime::Disabled` / cancel semantics).
//!
//! Every *field* layer — the foundation `FormFieldState`, the
//! design-crate wrappers, and the native `EditableText` mirror — uses
//! Bevy's model instead.
//!
//! The preedit stays outside the published value in an `ime_preedit`
//! mirror (with a collapsed composing range recorded on the backing
//! core), and only the commit lands in the value.
//!
//! The apply/commit/cancel vocabulary is shared; only the
//! materialisation point differs.

use super::forms::FormFieldState;
use crate::text_edit::{ComposingRange, TextEditCore};
use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::message::{Message, MessageReader, MessageWriter};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, Res};
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input_focus::InputFocus;
use bevy::time::Time;
use bevy::window::Ime;
use unicode_segmentation::UnicodeSegmentation;

/// One synthesised editing delta: how a value changed between two
/// states, in grapheme-cluster coordinates.
///
/// Bevy's `Ime` delivers only whole preedit/commit strings, so the
/// incremental deltas Flutter streams through its delta model
/// (`services/text_editing_delta.dart:58,299-359` —
/// `TextEditingDeltaInsertion` / `Deletion` / `Replacement`) are
/// derived here by diffing the value before and after an applied
/// `IME` step ([`diff_text_editing_delta`]).
///
/// This is the documented simplification of M04: a delta is a
/// *description* of an applied change (see
/// [`TextEditingDeltaApplied`]), not a transport the engine feeds us.
///
/// Selection/composing-only updates (which Flutter reports as
/// `TextEditingDeltaNonTextUpdate`) carry no value change and
/// therefore produce no delta here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextEditingDelta {
    /// Text was inserted at grapheme index `start`.
    Insert {
        /// Grapheme index the insertion begins at.
        start: usize,
        /// The inserted text.
        text: String,
    },
    /// `count` grapheme clusters were deleted at grapheme index `start`.
    Delete {
        /// Grapheme index the deletion begins at.
        start: usize,
        /// Number of grapheme clusters removed.
        count: usize,
    },
    /// The grapheme span `start..start + count` was replaced by `text`.
    Replace {
        /// Grapheme index the replaced span begins at.
        start: usize,
        /// Number of grapheme clusters replaced.
        count: usize,
        /// The replacement text.
        text: String,
    },
}

/// An applied [`TextEditingDelta`] on one field entity.
///
/// Emitted by the headless `IME` drains (foundation and Md3) for
/// every value change an `Ime::Commit` (or a materialising preedit at
/// the core level) produced.
///
/// Hosts that need Flutter-style incremental updates
/// (`DeltaTextInputClient`, `text_editing_delta.dart:58`) read these
/// instead of diffing values themselves.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct TextEditingDeltaApplied {
    /// The field entity whose value changed.
    pub entity: Entity,
    /// How its value changed.
    pub delta: TextEditingDelta,
}

/// Diffs `old` and `new` into the single [`TextEditingDelta`] between them.
///
/// Over their common grapheme prefix and suffix: an insertion when
/// nothing was removed, a deletion when nothing was inserted, a
/// replacement otherwise, and `None` when the values are equal.
#[must_use]
pub fn diff_text_editing_delta(old: &str, new: &str) -> Option<TextEditingDelta> {
    if old == new {
        return None;
    }
    let old_clusters: Vec<&str> = old.grapheme_indices(true).map(|(_, c)| c).collect();
    let new_clusters: Vec<&str> = new.grapheme_indices(true).map(|(_, c)| c).collect();
    let mut prefix = 0_usize;
    while prefix < old_clusters.len()
        && prefix < new_clusters.len()
        && old_clusters[prefix] == new_clusters[prefix]
    {
        prefix += 1;
    }
    let mut suffix = 0_usize;
    while suffix < old_clusters.len() - prefix
        && suffix < new_clusters.len() - prefix
        && old_clusters[old_clusters.len() - 1 - suffix]
            == new_clusters[new_clusters.len() - 1 - suffix]
    {
        suffix += 1;
    }
    let removed = old_clusters.len() - prefix - suffix;
    let inserted: String = new_clusters[prefix..new_clusters.len() - suffix].concat();
    if removed == 0 {
        // `old != new` was checked above, so an empty removal here
        // carries inserted text; the empty arm is unreachable but
        // stays total instead of panicking.
        (!inserted.is_empty()).then_some(TextEditingDelta::Insert {
            start: prefix,
            text: inserted,
        })
    } else if inserted.is_empty() {
        Some(TextEditingDelta::Delete {
            start: prefix,
            count: removed,
        })
    } else {
        Some(TextEditingDelta::Replace {
            start: prefix,
            count: removed,
            text: inserted,
        })
    }
}

/// Whether Bevy's native text-editing pipeline is registered in this app.
///
/// When it is (`TextPlugin` + `TextInputPlugin`), Bevy's
/// `on_ime_input` drain is the sole `IME` owner and every headless
/// drain in this workspace must stand down (see the module docs).
///
/// Set by [`crate::UiFoundationPlugin`] in `build` and re-evaluated in
/// `finish` against the final plugin set; the resource is absent for
/// standalone `register_interaction_primitives` users, whose drains
/// then apply (headless-first default, like
/// [`super::NativeTabNavigationActive`]).
///
/// This is the workspace's single native-editing probe (WP-A03/A03):
/// the design crates alias their historical probe resources to this
/// type and refresh it through [`refresh_native_text_input_active`]
/// instead of re-probing `TextPlugin && TextInputPlugin` themselves.
///
/// So every headless drain in the workspace gates on one latch
/// (Flutter keeps one `TextEditingController` as the sole editing
/// owner, `editable_text.dart:231`).
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct NativeTextInputActive(pub bool);

/// Whether Bevy's native `EditableText` pipeline is installed in `app`.
///
/// `true` exactly when both `bevy::text::TextPlugin` and
/// `bevy::ui_widgets::TextInputPlugin` are present: Bevy's native
/// editor then owns keyboard/`IME`/clipboard/pointer input while its
/// entity is focused, and every headless drain in this workspace
/// stands down for fields it owns.
///
/// Headless hosts (`MinimalPlugins`, tests) have neither plugin and
/// keep the foundation/design-crate state machines as the editors.
#[must_use]
pub fn native_text_input_enabled(app: &App) -> bool {
    app.is_plugin_added::<bevy::text::TextPlugin>()
        && app.is_plugin_added::<bevy::ui_widgets::TextInputPlugin>()
}

/// Re-evaluates [`NativeTextInputActive`] against the app's current
/// plugin set and inserts it.
///
/// Called from [`crate::UiFoundationPlugin`]'s `build` and again from
/// `finish`, and by the design-crate text-input plugins from their
/// own `build`/`finish`, so registration order against the host's
/// `DefaultPlugins` does not matter.
///
/// Whichever plugin finishes last leaves the one shared latch
/// reflecting the final plugin set.
///
/// The first call also registers the observer that keeps the selection of a
/// native editor while its focus moves through the field around it.
pub fn refresh_native_text_input_active(app: &mut App) {
    if !app.world().contains_resource::<NativeTextInputActive>() {
        app.add_observer(super::native_text::keep_selection_on_refocus);
    }
    app.insert_resource(NativeTextInputActive(native_text_input_enabled(app)));
}

/// Applies one `Ime::Preedit` to `core`.
///
/// `text` replaces the active composing range (or the selection, or
/// the caret position when neither exists), the composing range is
/// re-set over the inserted text, and the caret/anchor rest at
/// `cursor`.
///
/// `cursor` is Bevy's preedit cursor `(anchor, focus)` as byte offsets
/// inside `text`, converted to grapheme indices of the new value
/// (`None` rests the caret at the end of the inserted text).
///
/// An empty `text` cancels the composition (the composing text leaves
/// the value), mirroring Bevy's `clear_ime_compose`.
///
/// No undo step is recorded for the transient composition (the commit
/// records the one step, through
/// [`TextEditCore::commit_composing`]); history stacks are preserved.
///
/// Returns the value delta, or `None` when the value did not change
/// (including on an invalid core).
#[must_use]
pub fn apply_ime_preedit_to_core(
    core: &mut TextEditCore,
    text: &str,
    cursor: Option<(usize, usize)>,
) -> Option<TextEditingDelta> {
    if !core.is_valid() {
        return None;
    }
    let before = core.value().to_owned();
    let (span_start, span_end) = core.composing_range().map_or_else(
        || {
            core.selection_range()
                .unwrap_or_else(|| (core.cursor(), core.cursor()))
        },
        |range| (range.start(), range.end()),
    );
    let start_byte = core.byte_index_of_grapheme(span_start);
    let end_byte = core.byte_index_of_grapheme(span_end);
    let mut new_value = String::with_capacity(before.len() - (end_byte - start_byte) + text.len());
    new_value.push_str(&before[..start_byte]);
    new_value.push_str(text);
    new_value.push_str(&before[end_byte..]);
    // Caret/anchor in the new value, through a transient probe core so
    // cluster merging at the insertion edges snaps exactly like the
    // core's own byte↔grapheme mapping.
    let probe = TextEditCore::with_value(new_value.clone());
    let text_grapheme_at = |byte_in_text: usize| -> usize {
        let byte = byte_in_text.min(text.len());
        let byte = floor_char_boundary(text, byte);
        probe.grapheme_index_of_byte(start_byte + byte)
    };
    let (anchor_byte, focus_byte) = cursor.unwrap_or((text.len(), text.len()));
    let caret = text_grapheme_at(focus_byte);
    let anchor = text_grapheme_at(anchor_byte);
    let anchor = (anchor != caret).then_some(anchor);
    let range_start = probe.grapheme_index_of_byte(start_byte);
    let range_end = probe.grapheme_index_of_byte(start_byte + text.len());
    core.sync_from_parts_preserving_history(new_value, caret, anchor);
    if text.is_empty() {
        core.clear_composing();
    } else {
        core.set_composing_range(range_start, range_end);
    }
    diff_text_editing_delta(&before, core.value())
}

/// Discards the active composition.
///
/// The composing text leaves the value, the caret rests at the
/// composing start, and no undo step is recorded. This is the
/// `Ime::Disabled` (and cancel) step — Bevy's native drain likewise
/// clears the in-progress composition instead of committing it.
///
/// Returns the value delta, or `None` when no composition was active.
#[must_use]
pub fn cancel_ime_composing_in_core(core: &mut TextEditCore) -> Option<TextEditingDelta> {
    let range = core.composing_range()?;
    let before = core.value().to_owned();
    let start_byte = core.byte_index_of_grapheme(range.start());
    let end_byte = core.byte_index_of_grapheme(range.end());
    let mut new_value = String::with_capacity(before.len() - (end_byte - start_byte));
    new_value.push_str(&before[..start_byte]);
    new_value.push_str(&before[end_byte..]);
    core.sync_from_parts_preserving_history(new_value, range.start(), None);
    core.clear_composing();
    diff_text_editing_delta(&before, core.value())
}

/// Commits `text` through the core's composing commit.
///
/// The composing range's text is replaced by `text` as one undo step
/// (or, with no active composition, `text` is inserted at the caret
/// replacing any selection).
///
/// Returns the value delta, or `None` when the value did not change —
/// in particular when `text` equals the text already in the composing
/// range, the common shape where the committed string is the preedit
/// text.
#[must_use]
pub fn commit_ime_to_core(core: &mut TextEditCore, text: &str) -> Option<TextEditingDelta> {
    let before = core.value().to_owned();
    if !core.commit_composing(text) {
        return None;
    }
    diff_text_editing_delta(&before, core.value())
}

/// Timed form of [`commit_ime_to_core`]: `now_ms` feeds the 500 ms
/// undo-coalescing window on the no-composition insert branch (see
/// [`TextEditCore::commit_composing_at`]; WP-27-1/TXT-07).
#[must_use]
pub fn commit_ime_to_core_at(
    core: &mut TextEditCore,
    text: &str,
    now_ms: u64,
) -> Option<TextEditingDelta> {
    let before = core.value().to_owned();
    if !core.commit_composing_at(text, now_ms) {
        return None;
    }
    diff_text_editing_delta(&before, core.value())
}

/// Wall-clock milliseconds for the timed undo window.
///
/// The elapsed `Time` of the running app, or `0` on hosts without
/// a `Time` resource (every edit then shares one timestamp and
/// bursts together, the timeless fallback). Saturates at
/// `u64::MAX`.
#[must_use]
pub fn edit_now_ms(time: Option<&Time>) -> u64 {
    time.map_or(0, |time| {
        u64::try_from(time.elapsed().as_millis()).unwrap_or(u64::MAX)
    })
}

/// Records a collapsed composing range at `caret` on `core` for the
/// design-crate preedit-mirror model (WP-A03/A03).
///
/// The Md3/Cupertino states keep their preedit text outside the
/// committed value (mirroring Bevy's native `EditableText`, whose
/// preedit is likewise excluded from its value) in a pub mirror
/// field, while the backing [`TextEditCore`] only carries the
/// collapsed composing range at the caret.
///
/// This helper is the one place that knows that mapping, so the
/// design states cannot drift from each other or from the core-level
/// helpers above.
pub fn set_ime_preedit_mirror(core: &mut TextEditCore, caret: usize) {
    core.set_composing_range(caret, caret);
}

/// Clears the composing range recorded by [`set_ime_preedit_mirror`].
pub const fn clear_ime_preedit_mirror(core: &mut TextEditCore) {
    core.clear_composing();
}

/// The composing range for a preedit mirror, in grapheme clusters.
///
/// `None` when the mirror is absent (`has_preedit` is `false`);
/// otherwise the core's recorded range, synthesised as a collapsed
/// range at `caret` for mirrors written directly to the pub field
/// of a design-crate state (which the core cannot have seen).
#[must_use]
pub fn ime_mirror_composing_range(
    core: &TextEditCore,
    caret: usize,
    has_preedit: bool,
) -> Option<ComposingRange> {
    if !has_preedit {
        return None;
    }
    Some(
        core.composing_range()
            .unwrap_or_else(|| ComposingRange::new(caret, caret)),
    )
}

/// One `Ime` message classified for headless application.
///
/// This is the shared vocabulary of every headless `IME` drain in
/// the workspace (foundation, Md3, Cupertino; WP-A03/A03).
///
/// The drains differ only in *when* they apply each step relative to
/// same-frame `KeyboardInput` handling and in how the target state
/// publishes the edit (materialised core value vs. preedit mirror,
/// design-crate change events, formatter vetoes), never in how a
/// message is classified.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeadlessImeStep {
    /// `Ime::Preedit`: composing text plus Bevy's preedit cursor
    /// `(anchor, focus)` byte offsets inside `text`.
    Preedit {
        /// The composing string.
        text: String,
        /// Byte-offset cursor inside `text`, when the platform sends one.
        cursor: Option<(usize, usize)>,
    },
    /// `Ime::Commit`: the text the `IME` committed.
    Commit {
        /// The committed string.
        text: String,
    },
    /// `Ime::Disabled`: the platform ended composition.
    Disabled,
    /// `Ime::Enabled`: the platform (re-)enabled composition.
    Enabled,
}

/// The `Ime` messages drained from one frame, in arrival order.
///
/// Build with [`HeadlessImeBatch::drain`], which consumes every
/// queued message even when the caller then decides not to apply
/// any of them (native-owned `IME`, no focused field, read-only
/// target).
///
/// A stale preedit/commit must never replay into a later focus (the
/// drain-first contract of Bevy's own `on_ime_input` and of every
/// drain here).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct HeadlessImeBatch {
    steps: Vec<HeadlessImeStep>,
}

impl HeadlessImeBatch {
    /// Drains every queued `Ime` message from `reader`, in arrival order.
    #[must_use]
    pub fn drain(reader: &mut MessageReader<Ime>) -> Self {
        Self {
            steps: reader
                .read()
                .map(|message| match message {
                    Ime::Preedit { value, cursor, .. } => HeadlessImeStep::Preedit {
                        text: value.clone(),
                        cursor: *cursor,
                    },
                    Ime::Commit { value, .. } => HeadlessImeStep::Commit {
                        text: value.clone(),
                    },
                    Ime::Disabled { .. } => HeadlessImeStep::Disabled,
                    Ime::Enabled { .. } => HeadlessImeStep::Enabled,
                })
                .collect(),
        }
    }

    /// Whether the batch holds no steps.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    /// All steps in arrival order.
    #[must_use]
    pub fn steps(&self) -> &[HeadlessImeStep] {
        &self.steps
    }

    /// The `Preedit` steps as `(text, cursor)` pairs, in arrival order.
    pub fn preedits(&self) -> impl Iterator<Item = (&str, Option<(usize, usize)>)> {
        self.steps.iter().filter_map(|step| match step {
            HeadlessImeStep::Preedit { text, cursor } => Some((text.as_str(), *cursor)),
            HeadlessImeStep::Commit { .. }
            | HeadlessImeStep::Disabled
            | HeadlessImeStep::Enabled => None,
        })
    }

    /// The `Commit` steps' texts, in arrival order.
    pub fn commits(&self) -> impl Iterator<Item = &str> {
        self.steps.iter().filter_map(|step| match step {
            HeadlessImeStep::Commit { text } => Some(text.as_str()),
            HeadlessImeStep::Preedit { .. }
            | HeadlessImeStep::Disabled
            | HeadlessImeStep::Enabled => None,
        })
    }

    /// Whether any step is `Ime::Disabled` (composition ended by the platform).
    #[must_use]
    pub fn saw_disabled(&self) -> bool {
        self.steps
            .iter()
            .any(|step| matches!(step, HeadlessImeStep::Disabled))
    }

    /// Whether any step ends a composition (`Disabled` or `Enabled` — the
    /// drains that treat both as a cancel use this view).
    #[must_use]
    pub fn saw_cancel(&self) -> bool {
        self.steps
            .iter()
            .any(|step| matches!(step, HeadlessImeStep::Disabled | HeadlessImeStep::Enabled))
    }
}

/// Applies one [`HeadlessImeStep`] to a materialised editing `core`.
///
/// This is the core-level (materialising) dispatch for hosts driving
/// a [`TextEditCore`] directly: preedits materialise into the value,
/// commits replace the composition as one undo step, and both
/// `Disabled`/`Enabled` discard the composition.
///
/// [`FormFieldState`](super::FormFieldState) and the design-crate
/// states instead route the same steps through their outside-the-value
/// preedit mirrors (see [`set_ime_preedit_mirror`]).
///
/// The foundation headless drain applies the field methods, the native
/// mirror (`super::native_text`) projects Bevy's own compose state.
#[must_use]
pub fn apply_headless_ime_step_to_core(
    core: &mut TextEditCore,
    step: &HeadlessImeStep,
) -> Option<TextEditingDelta> {
    match step {
        HeadlessImeStep::Preedit { text, cursor } => apply_ime_preedit_to_core(core, text, *cursor),
        HeadlessImeStep::Commit { text } => commit_ime_to_core(core, text),
        HeadlessImeStep::Disabled | HeadlessImeStep::Enabled => cancel_ime_composing_in_core(core),
    }
}

/// Timed form of [`apply_headless_ime_step_to_core`]: commits ride
/// [`commit_ime_to_core_at`] with the host timestamp
/// (WP-27-1/TXT-07); preedit/cancel steps record no history and are
/// identical in both forms.
#[must_use]
pub fn apply_headless_ime_step_to_core_at(
    core: &mut TextEditCore,
    step: &HeadlessImeStep,
    now_ms: u64,
) -> Option<TextEditingDelta> {
    match step {
        HeadlessImeStep::Commit { text } => commit_ime_to_core_at(core, text, now_ms),
        HeadlessImeStep::Preedit { text, cursor } => apply_ime_preedit_to_core(core, text, *cursor),
        HeadlessImeStep::Disabled | HeadlessImeStep::Enabled => cancel_ime_composing_in_core(core),
    }
}

/// Writes the synthesised [`TextEditingDeltaApplied`] for a commit
/// that changed `entity`'s value from `before` to `after`, when
/// there is a writer and the values differ.
///
/// The one delta-emission shape shared by the foundation, Md3, and
/// Cupertino headless drains (WP-A03/A03): each drain snapshots the
/// value before applying its commit and calls this afterwards, so
/// the diffing and the absent-writer no-op cannot drift apart.
pub fn write_text_editing_delta(
    writer: Option<&mut MessageWriter<TextEditingDeltaApplied>>,
    entity: Entity,
    before: &str,
    after: &str,
) {
    if let (Some(delta), Some(writer)) = (diff_text_editing_delta(before, after), writer) {
        writer.write(TextEditingDeltaApplied { entity, delta });
    }
}

/// The layout-aware shortcut letter of a keyboard message, if any.
///
/// The logical ASCII character wins (AZERTY `Ctrl+A` arrives as the
/// character `a` on physical `KeyQ`; found-text-input WP-2/T21),
/// lower-cased; for non-Latin logical keys the physical A–Z key code
/// is the fallback.
///
/// This is the one shortcut-letter derivation of the workspace's
/// headless keyboard dispatch (WP-A03/A03) — modifiers resolve
/// through
/// [`super::Modifiers::from_keyboard`]/[`super::Modifiers::from_logical_keys`]
/// and [`super::Modifiers::observe_keyboard_input`].
#[must_use]
pub fn edit_shortcut_character(message: &KeyboardInput) -> Option<char> {
    if let Key::Character(text) = &message.logical_key
        && text.is_ascii()
    {
        return text.chars().next().map(|ch| ch.to_ascii_lowercase());
    }
    Some(match message.key_code {
        KeyCode::KeyA => 'a',
        KeyCode::KeyB => 'b',
        KeyCode::KeyC => 'c',
        KeyCode::KeyD => 'd',
        KeyCode::KeyE => 'e',
        KeyCode::KeyF => 'f',
        KeyCode::KeyG => 'g',
        KeyCode::KeyH => 'h',
        KeyCode::KeyI => 'i',
        KeyCode::KeyJ => 'j',
        KeyCode::KeyK => 'k',
        KeyCode::KeyL => 'l',
        KeyCode::KeyM => 'm',
        KeyCode::KeyN => 'n',
        KeyCode::KeyO => 'o',
        KeyCode::KeyP => 'p',
        KeyCode::KeyQ => 'q',
        KeyCode::KeyR => 'r',
        KeyCode::KeyS => 's',
        KeyCode::KeyT => 't',
        KeyCode::KeyU => 'u',
        KeyCode::KeyV => 'v',
        KeyCode::KeyW => 'w',
        KeyCode::KeyX => 'x',
        KeyCode::KeyY => 'y',
        KeyCode::KeyZ => 'z',
        _ => return None,
    })
}

/// Whether `message` matches an editing-shortcut character.
///
/// Mirrors `bevy_ui_widgets`: the layout-aware logical key wins for
/// ASCII (`character` compares case-insensitively), the physical
/// key code is the fallback for non-Latin layouts, and any other
/// logical key never matches.
#[must_use]
pub fn matches_edit_shortcut(message: &KeyboardInput, character: &str, key_code: KeyCode) -> bool {
    match &message.logical_key {
        Key::Character(text) if text.is_ascii() => text.eq_ignore_ascii_case(character),
        Key::Character(_) => message.key_code == key_code,
        _ => false,
    }
}

/// Effective navigation key code of a keyboard message (found-text
/// WP-7/T22, simplified from Flutter's Linux numpad tables,
/// `default_text_editing_shortcuts.dart:386-544`).
///
/// Bevy/winit do not expose `NumLock` state: with `NumLock` off the
/// numpad navigation keys arrive with arrow/Home/End/Page logical
/// keys, so a logical navigation key always wins over the physical
/// code.
///
/// With `NumLock` on they arrive as digit characters — except under
/// Shift, where Flutter's locked table binds them to the
/// extend-selection navigation intents, so a Shift-held numpad
/// navigation code resolves to its navigation code here.
///
/// (Digit insertion with Shift held is therefore not available on the
/// numpad, exactly as in Flutter's Linux map.)
///
/// `NumpadDecimal` resolves to Delete in both cases when its logical
/// key is Delete or Shift is held.
#[must_use]
pub fn effective_navigation_key_code(message: &KeyboardInput, shift: bool) -> KeyCode {
    match &message.logical_key {
        Key::ArrowLeft => return KeyCode::ArrowLeft,
        Key::ArrowRight => return KeyCode::ArrowRight,
        Key::ArrowUp => return KeyCode::ArrowUp,
        Key::ArrowDown => return KeyCode::ArrowDown,
        Key::Home => return KeyCode::Home,
        Key::End => return KeyCode::End,
        Key::PageUp => return KeyCode::PageUp,
        Key::PageDown => return KeyCode::PageDown,
        Key::Delete if message.key_code == KeyCode::NumpadDecimal => return KeyCode::Delete,
        _ => {}
    }
    if shift {
        match message.key_code {
            KeyCode::Numpad4 => KeyCode::ArrowLeft,
            KeyCode::Numpad6 => KeyCode::ArrowRight,
            KeyCode::Numpad8 => KeyCode::ArrowUp,
            KeyCode::Numpad2 => KeyCode::ArrowDown,
            KeyCode::Numpad7 => KeyCode::Home,
            KeyCode::Numpad1 => KeyCode::End,
            KeyCode::Numpad9 => KeyCode::PageUp,
            KeyCode::Numpad3 => KeyCode::PageDown,
            KeyCode::NumpadDecimal => KeyCode::Delete,
            code => code,
        }
    } else {
        message.key_code
    }
}

/// Floors `byte` (already clamped to `text.len()`) to a char boundary.
fn floor_char_boundary(text: &str, byte: usize) -> usize {
    let mut floored = byte.min(text.len());
    while floored > 0 && !text.is_char_boundary(floored) {
        floored -= 1;
    }
    floored
}

/// Drains Bevy `Ime` messages into the focused [`FormFieldState`].
///
/// Every message is consumed each frame — including while the native
/// pipeline owns `IME` ([`NativeTextInputActive`]) or nothing is
/// focused.
///
/// So a preedit/commit produced without a focused field can never
/// replay stale text into a later focus (the same drain-first contract
/// Cupertino's keyboard system and Bevy's own `on_ime_input` follow).
///
/// Application order is arrival order within the frame; design-crate
/// keyboard systems that also edit on keystrokes order their drains
/// after their key handling so commits land after same-frame
/// keystrokes (WP-5 step 2).
///
/// Read-only/disabled fields refuse preedits and commits exactly like
/// the other user-edit paths. Each value change emits one
/// [`TextEditingDeltaApplied`].
pub fn drain_ime_messages_system(
    focus: Option<Res<InputFocus>>,
    time: Option<Res<Time>>,
    native: Option<Res<NativeTextInputActive>>,
    mut messages: Option<MessageReader<Ime>>,
    mut deltas: Option<MessageWriter<TextEditingDeltaApplied>>,
    mut fields: Query<&mut FormFieldState>,
) {
    // WP-27-1/TXT-07: IME commits feed the 500 ms undo window with
    // the host clock (0 when the host runs without `Time`).
    let now_ms = edit_now_ms(time.as_deref());
    let Some(reader) = messages.as_mut() else {
        return;
    };
    // The shared headless batch (WP-A03/A03): the queue is consumed
    // up front, so every early exit below still satisfies the
    // drain-first contract above without applying anything.
    let batch = HeadlessImeBatch::drain(reader);
    if native.as_deref().is_some_and(|active| active.0) {
        return;
    }
    let Some(focused) = focus.as_deref().and_then(InputFocus::get) else {
        return;
    };
    let Ok(mut field) = fields.get_mut(focused) else {
        return;
    };
    for step in batch.steps() {
        let delta = match step {
            HeadlessImeStep::Preedit { text, cursor } => field.apply_ime_preedit(text, *cursor),
            HeadlessImeStep::Commit { text } => field.commit_ime_at(text, now_ms),
            HeadlessImeStep::Disabled | HeadlessImeStep::Enabled => field.cancel_ime_composing(),
        };
        if let (Some(delta), Some(writer)) = (delta, deltas.as_mut()) {
            writer.write(TextEditingDeltaApplied {
                entity: focused,
                delta,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        TextEditingDelta, apply_ime_preedit_to_core, cancel_ime_composing_in_core,
        commit_ime_to_core, diff_text_editing_delta,
    };
    use crate::text_edit::{ComposingRange, TextEditCore};

    #[test]
    fn delta_diff_covers_insert_delete_replace_and_noop() {
        // Flutter delta model (`text_editing_delta.dart:299-359`):
        // insertion at a collapsed offset, deletion of a range, and
        // replacement of a non-empty range.
        assert_eq!(diff_text_editing_delta("abc", "abc"), None);
        assert_eq!(
            diff_text_editing_delta("abc", "abxc"),
            Some(TextEditingDelta::Insert {
                start: 2,
                text: "x".to_owned(),
            })
        );
        assert_eq!(
            diff_text_editing_delta("abc", "ac"),
            Some(TextEditingDelta::Delete { start: 1, count: 1 })
        );
        assert_eq!(
            diff_text_editing_delta("abc", "axc"),
            Some(TextEditingDelta::Replace {
                start: 1,
                count: 1,
                text: "x".to_owned(),
            })
        );
        assert_eq!(
            diff_text_editing_delta("", "x"),
            Some(TextEditingDelta::Insert {
                start: 0,
                text: "x".to_owned(),
            })
        );
        assert_eq!(
            diff_text_editing_delta("x", ""),
            Some(TextEditingDelta::Delete { start: 0, count: 1 })
        );
        // Grapheme coordinates: a ZWJ family emoji is one cluster, so
        // replacing it is a count-1 replacement, never a byte span.
        assert_eq!(
            diff_text_editing_delta("a👨‍👩‍👦b", "aXb"),
            Some(TextEditingDelta::Replace {
                start: 1,
                count: 1,
                text: "X".to_owned(),
            })
        );
        // Prefix/suffix never overlap: appending a repeat of the tail
        // is an insertion after the whole old value.
        assert_eq!(
            diff_text_editing_delta("aa", "aaa"),
            Some(TextEditingDelta::Insert {
                start: 2,
                text: "a".to_owned(),
            })
        );
    }

    #[test]
    fn preedit_materialises_composing_and_commit_lands_once() {
        // Flutter IME flow (`text_input.dart:1047-1072`): preedits
        // update the composing range in place; the commit replaces it
        // as the single recorded edit. Bevy `Ime::Preedit` for にほ
        // carries the full composing string each time.
        let mut core = TextEditCore::with_value("ab".to_owned());
        let delta = apply_ime_preedit_to_core(&mut core, "にほ", None);
        assert_eq!(core.value(), "abにほ");
        assert_eq!(
            core.composing_range(),
            Some(ComposingRange::new(2, 4)),
            "the composing range covers the preedit in graphemes"
        );
        assert_eq!(core.cursor(), 4, "caret rests after the preedit text");
        assert_eq!(
            delta,
            Some(TextEditingDelta::Insert {
                start: 2,
                text: "にほ".to_owned(),
            })
        );
        assert!(!core.can_undo(), "a preedit alone records no undo step");

        // A longer preedit replaces the previous composing text.
        let delta = apply_ime_preedit_to_core(&mut core, "日本", Some((0, 3)));
        assert_eq!(core.value(), "ab日本");
        assert_eq!(core.composing_range(), Some(ComposingRange::new(2, 4)));
        assert_eq!(
            core.cursor(),
            3,
            "the preedit cursor focus (byte 3 = one grapheme) positions the caret"
        );
        assert_eq!(
            delta,
            Some(TextEditingDelta::Replace {
                start: 2,
                count: 2,
                text: "日本".to_owned(),
            })
        );
        // Commit with the preedit text itself: range clears, value and
        // undo stacks stay untouched (no phantom step).
        assert_eq!(commit_ime_to_core(&mut core, "日本"), None);
        assert_eq!(core.composing_range(), None);
        assert_eq!(core.value(), "ab日本");
        assert!(!core.can_undo());

        // A differing commit is the one recorded edit. (The same-text
        // commit above left the preedit-cursor selection in place, so
        // collapse it to the end first.)
        core.set_cursor(core.grapheme_len());
        let _ = apply_ime_preedit_to_core(&mut core, "に", None);
        assert_eq!(core.value(), "ab日本に");
        let delta = commit_ime_to_core(&mut core, "日");
        assert_eq!(core.value(), "ab日本日");
        assert_eq!(
            delta,
            Some(TextEditingDelta::Replace {
                start: 4,
                count: 1,
                text: "日".to_owned(),
            })
        );
        assert!(core.can_undo(), "the commit recorded its undo step");
        assert!(core.undo());
        assert_eq!(core.value(), "ab日本に");
    }

    #[test]
    fn preedit_replaces_selection_and_empty_preedit_cancels() {
        let mut core = TextEditCore::from_parts("abcd".to_owned(), 3, Some(1));
        let _ = apply_ime_preedit_to_core(&mut core, "に", None);
        assert_eq!(core.value(), "aにd", "the selection is replaced");
        assert_eq!(core.composing_range(), Some(ComposingRange::new(1, 2)));

        // Disabled/cancel: the composing text leaves the value.
        let delta = cancel_ime_composing_in_core(&mut core);
        assert_eq!(core.value(), "ad");
        assert_eq!(core.composing_range(), None);
        assert_eq!(core.cursor(), 1, "caret rests at the composition start");
        assert_eq!(delta, Some(TextEditingDelta::Delete { start: 1, count: 1 }));
        assert_eq!(cancel_ime_composing_in_core(&mut core), None);

        // An empty preedit cancels the same way.
        let _ = apply_ime_preedit_to_core(&mut core, "にほ", None);
        let _ = apply_ime_preedit_to_core(&mut core, "", None);
        assert_eq!(core.value(), "ad");
        assert_eq!(core.composing_range(), None);
    }

    #[test]
    fn preedit_cursor_selection_maps_anchor_and_focus() {
        // PreeditCursor (anchor, focus) byte offsets inside the
        // preedit: both bounds rest the caret/anchor inside it.
        let mut core = TextEditCore::new();
        let _ = apply_ime_preedit_to_core(&mut core, "abcd", Some((3, 6)));
        assert_eq!(core.value(), "abcd");
        assert_eq!(core.composing_range(), Some(ComposingRange::new(0, 4)));
        assert_eq!(
            core.cursor(),
            4,
            "focus byte 6 clamps to the text end (grapheme 4)"
        );
        assert_eq!(core.anchor(), Some(3), "anchor byte 3 is grapheme 3");
        assert_eq!(core.selection_range(), Some((3, 4)));
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "a missing field/message store is a test-setup failure, not a production panic"
    )]
    fn drain_applies_ime_to_focused_form_field_and_emits_delta() {
        use crate::input::{AppInteractionUiExt, FormFieldState, TextEditingDeltaApplied};
        use bevy::app::App;
        use bevy::ecs::entity::Entity;
        use bevy::ecs::message::{MessageCursor, Messages};
        use bevy::input_focus::{FocusCause, InputFocus};
        use bevy::prelude::MinimalPlugins;
        use bevy::window::Ime;

        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .register_interaction_primitives()
            .init_resource::<InputFocus>();
        let field = app
            .world_mut()
            .spawn(FormFieldState::new("name", "").with_value("ab"))
            .id();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(field, FocusCause::Pressed);
        let window = Entity::PLACEHOLDER;

        // Preedit stays outside the value in the unified model
        // (WP-20-1/A-01, Bevy's `EditableText` shape): the mirror
        // carries the composing text, the collapsed core range sits
        // at the caret, and neither value nor caret move.
        app.world_mut()
            .write_message(Ime::Preedit {
                window,
                value: "にほ".to_owned(),
                cursor: None,
            })
            .expect("Ime messages registered by the drain registration");
        app.update();
        let state = app.world().get::<FormFieldState>(field).expect("field");
        assert_eq!(state.value, "ab");
        assert_eq!(state.ime_preedit.as_deref(), Some("にほ"));
        assert_eq!(state.cursor_char, 2);
        assert_eq!(state.composing_range(), Some(ComposingRange::new(2, 2)));

        // The commit lands once (an insertion at the caret — the
        // preedit was never in the value) and emits the delta.
        app.world_mut()
            .write_message(Ime::Commit {
                window,
                value: "日本".to_owned(),
            })
            .expect("Ime messages registered");
        app.update();
        let state = app.world().get::<FormFieldState>(field).expect("field");
        assert_eq!(state.value, "ab日本");
        assert_eq!(state.ime_preedit, None);
        assert_eq!(state.composing_range(), None);
        let mut cursor = MessageCursor::<TextEditingDeltaApplied>::default();
        let messages = app.world().resource::<Messages<TextEditingDeltaApplied>>();
        let deltas: Vec<TextEditingDeltaApplied> = cursor.read(messages).cloned().collect();
        assert!(
            deltas.iter().any(|applied| {
                applied.entity == field
                    && applied.delta
                        == TextEditingDelta::Insert {
                            start: 2,
                            text: "日本".to_owned(),
                        }
            }),
            "the commit emits one insertion delta, got {deltas:?}"
        );

        // Disabled discards a fresh composition without touching the
        // committed value.
        app.world_mut()
            .write_message(Ime::Preedit {
                window,
                value: "に".to_owned(),
                cursor: None,
            })
            .expect("Ime messages registered");
        app.update();
        app.world_mut()
            .write_message(Ime::Disabled { window })
            .expect("Ime messages registered");
        app.update();
        let state = app.world().get::<FormFieldState>(field).expect("field");
        assert_eq!(state.value, "ab日本");
        assert_eq!(state.composing_range(), None);
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "a missing field/message store is a test-setup failure, not a production panic"
    )]
    fn drain_stands_down_when_native_text_input_active() {
        use crate::input::{AppInteractionUiExt, FormFieldState, NativeTextInputActive};
        use bevy::app::App;
        use bevy::ecs::entity::Entity;
        use bevy::input_focus::{FocusCause, InputFocus};
        use bevy::prelude::MinimalPlugins;
        use bevy::window::Ime;

        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .register_interaction_primitives()
            .init_resource::<InputFocus>();
        // The native gate: with TextInputPlugin live, Bevy owns IME
        // and the headless drain must apply nothing (no double insert).
        app.insert_resource(NativeTextInputActive(true));
        let field = app
            .world_mut()
            .spawn(FormFieldState::new("name", "").with_value("ab"))
            .id();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(field, FocusCause::Pressed);
        app.world_mut()
            .write_message(Ime::Commit {
                window: Entity::PLACEHOLDER,
                value: "日本".to_owned(),
            })
            .expect("Ime messages registered");
        app.update();
        let state = app.world().get::<FormFieldState>(field).expect("field");
        assert_eq!(state.value, "ab", "native-owned IME is never re-applied");
        assert_eq!(state.composing_range(), None);
    }

    #[test]
    fn invalid_core_refuses_preedits() {
        let mut core = TextEditCore::invalid();
        assert_eq!(apply_ime_preedit_to_core(&mut core, "に", None), None);
        assert_eq!(core.value(), "");
        assert!(
            !core.is_valid(),
            "a refused preedit must not revive validity"
        );
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "a missing text plugin in the fixture is a test-setup failure"
    )]
    fn central_probe_requires_both_native_plugins() {
        // WP-A03/A03: the one `TextPlugin && TextInputPlugin` probe
        // every headless drain gates on. Flutter keeps a single
        // `TextEditingController` as the sole editing owner
        // (`editable_text.dart:231`); Bevy's native `EditableText`
        // is the mirror owner, live only with both plugins.
        use super::{
            NativeTextInputActive, native_text_input_enabled, refresh_native_text_input_active,
        };
        use bevy::app::App;
        use bevy::prelude::MinimalPlugins;

        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        refresh_native_text_input_active(&mut app);
        assert!(
            !native_text_input_enabled(&app),
            "headless hosts have neither plugin"
        );
        assert!(!app.world().resource::<NativeTextInputActive>().0);

        // One plugin alone is not enough, in either combination.
        app.add_plugins(bevy::ui_widgets::TextInputPlugin);
        refresh_native_text_input_active(&mut app);
        assert!(!app.world().resource::<NativeTextInputActive>().0);

        app.add_plugins((bevy::asset::AssetPlugin::default(), bevy::text::TextPlugin));
        refresh_native_text_input_active(&mut app);
        assert!(
            native_text_input_enabled(&app),
            "both plugins latch the probe"
        );
        assert!(app.world().resource::<NativeTextInputActive>().0);
    }

    /// Capture sink for the batch-drain test below: the drain writes
    /// its batch here from a real system, so the `MessageReader`
    /// carries the world-bound cursor a production drain would have.
    #[derive(bevy::ecs::resource::Resource, Default)]
    struct BatchSink(super::HeadlessImeBatch);

    use bevy::window::Ime;

    fn capture_batch_system(
        mut reader: bevy::ecs::message::MessageReader<Ime>,
        mut sink: bevy::ecs::system::ResMut<BatchSink>,
    ) {
        sink.0 = super::HeadlessImeBatch::drain(&mut reader);
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "a missing Ime store in the fixture is a test-setup failure"
    )]
    fn headless_batch_classifies_and_applies_in_arrival_order() {
        use super::{HeadlessImeStep, apply_headless_ime_step_to_core};
        use bevy::app::App;
        use bevy::app::Update;
        use bevy::ecs::entity::Entity;
        use bevy::prelude::MinimalPlugins;
        use bevy::window::Ime;

        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_message::<Ime>();
        app.init_resource::<BatchSink>();
        app.add_systems(Update, capture_batch_system);
        let window = Entity::PLACEHOLDER;
        app.world_mut()
            .write_message(Ime::Preedit {
                window,
                value: "に".to_owned(),
                cursor: None,
            })
            .expect("Ime messages registered");
        app.world_mut()
            .write_message(Ime::Commit {
                window,
                value: "日本".to_owned(),
            })
            .expect("Ime messages registered");
        app.world_mut()
            .write_message(Ime::Disabled { window })
            .expect("Ime messages registered");
        app.world_mut()
            .write_message(Ime::Enabled { window })
            .expect("Ime messages registered");
        app.update();
        let batch = app.world().resource::<BatchSink>().0.clone();
        assert_eq!(
            batch.steps(),
            [
                HeadlessImeStep::Preedit {
                    text: "に".to_owned(),
                    cursor: None,
                },
                HeadlessImeStep::Commit {
                    text: "日本".to_owned(),
                },
                HeadlessImeStep::Disabled,
                HeadlessImeStep::Enabled,
            ]
        );
        let preedits: Vec<(&str, Option<(usize, usize)>)> = batch.preedits().collect();
        assert_eq!(preedits, [("に", None)]);
        let commits: Vec<&str> = batch.commits().collect();
        assert_eq!(commits, ["日本"]);
        assert!(batch.saw_disabled());
        assert!(batch.saw_cancel());
        assert!(!batch.is_empty());

        // The materialised-core dispatch lands the same sequence the
        // foundation drain applies to a `FormFieldState` (Flutter
        // composing-in-text model, `text_input.dart:1047-1072`).
        let mut core = TextEditCore::with_value("ab".to_owned());
        for step in batch.steps() {
            let _ = apply_headless_ime_step_to_core(&mut core, step);
        }
        assert_eq!(core.value(), "ab日本");
        assert_eq!(core.composing_range(), None);
    }

    #[test]
    fn shortcut_helpers_follow_bevy_layout_rules() {
        use super::{edit_shortcut_character, matches_edit_shortcut};
        use bevy::ecs::entity::Entity;
        use bevy::input::ButtonState;
        use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};

        fn message(key_code: KeyCode, logical_key: Key) -> KeyboardInput {
            KeyboardInput {
                key_code,
                logical_key,
                state: ButtonState::Pressed,
                text: None,
                repeat: false,
                window: Entity::PLACEHOLDER,
            }
        }

        // AZERTY: logical `a` on physical `KeyQ` is the Ctrl+A chord
        // (found-text-input WP-2/T21).
        let azerty_a = message(KeyCode::KeyQ, Key::Character("a".into()));
        assert_eq!(edit_shortcut_character(&azerty_a), Some('a'));
        assert!(matches_edit_shortcut(&azerty_a, "A", KeyCode::KeyQ));

        // Non-Latin logical: the physical key code is the fallback.
        let cyrillic_a = message(KeyCode::KeyA, Key::Character("ф".into()));
        assert_eq!(edit_shortcut_character(&cyrillic_a), Some('a'));
        assert!(matches_edit_shortcut(&cyrillic_a, "a", KeyCode::KeyA));

        // Non-character logical keys never match a letter shortcut,
        // and non-letter physical keys have no shortcut character.
        let escape = message(KeyCode::Escape, Key::Escape);
        assert_eq!(edit_shortcut_character(&escape), None);
        assert!(!matches_edit_shortcut(&escape, "a", KeyCode::KeyA));
    }

    #[test]
    fn effective_navigation_follows_logical_keys_and_locked_shift() {
        // Found-text WP-7/T22: `NumLock`-off numpad keys arrive with
        // arrow logical keys (Flutter Linux unlocked table,
        // `default_text_editing_shortcuts.dart:446-544`); the locked
        // table binds Shift+digit to extend-selection navigation
        // (`:386-444`), while a bare locked digit stays a digit.
        use super::effective_navigation_key_code;
        use bevy::ecs::entity::Entity;
        use bevy::input::ButtonState;
        use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};

        fn message(key_code: KeyCode, logical_key: Key) -> KeyboardInput {
            KeyboardInput {
                key_code,
                logical_key,
                state: ButtonState::Pressed,
                text: None,
                repeat: false,
                window: Entity::PLACEHOLDER,
            }
        }

        let numpad_down = message(KeyCode::Numpad2, Key::ArrowDown);
        assert_eq!(
            effective_navigation_key_code(&numpad_down, false),
            KeyCode::ArrowDown
        );
        let numpad_home = message(KeyCode::Numpad7, Key::Home);
        assert_eq!(
            effective_navigation_key_code(&numpad_home, false),
            KeyCode::Home
        );
        let locked_digit = message(KeyCode::Numpad8, Key::Character("8".into()));
        assert_eq!(
            effective_navigation_key_code(&locked_digit, false),
            KeyCode::Numpad8,
            "a bare `NumLock`-on digit keeps its physical code (digit insert)"
        );
        assert_eq!(
            effective_navigation_key_code(&locked_digit, true),
            KeyCode::ArrowUp,
            "Shift+`NumLock`-on navigation code extends (Flutter locked table)"
        );
        let decimal = message(KeyCode::NumpadDecimal, Key::Delete);
        assert_eq!(
            effective_navigation_key_code(&decimal, false),
            KeyCode::Delete
        );
        // Ordinary keys pass through untouched.
        let plain = message(KeyCode::KeyA, Key::Character("a".into()));
        assert_eq!(effective_navigation_key_code(&plain, true), KeyCode::KeyA);
    }

    #[test]
    fn preedit_mirror_helpers_record_and_clear_the_collapsed_range() {
        use super::{clear_ime_preedit_mirror, ime_mirror_composing_range, set_ime_preedit_mirror};

        let mut core = TextEditCore::with_value("ab".to_owned());
        core.set_cursor(1);
        assert_eq!(ime_mirror_composing_range(&core, 1, false), None);
        set_ime_preedit_mirror(&mut core, 1);
        assert_eq!(
            ime_mirror_composing_range(&core, 1, true),
            Some(ComposingRange::new(1, 1)),
            "a present mirror records the collapsed range at the caret"
        );
        // A mirror written directly (core never saw it) synthesises
        // the same collapsed range at the pub caret.
        let fresh = TextEditCore::with_value("ab".to_owned());
        assert_eq!(
            ime_mirror_composing_range(&fresh, 2, true),
            Some(ComposingRange::new(2, 2))
        );
        clear_ime_preedit_mirror(&mut core);
        assert_eq!(
            ime_mirror_composing_range(&core, 1, true),
            Some(ComposingRange::new(1, 1))
        );
        assert_eq!(
            core.composing_range(),
            None,
            "the clear really emptied the core"
        );
    }
}
