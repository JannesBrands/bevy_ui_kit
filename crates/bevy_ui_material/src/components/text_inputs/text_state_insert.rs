//! User-insert pipeline of [`Md3TextFieldState`] (found-text-input
//! WP-8/T26), split out of `text_state.rs` for the file-size limit
//! and to keep the insert preparation in one place.
//!
//! Every user-entered fragment (typed characters, pastes, `IME`
//! commits) is prepared before it reaches the shared `*_in` core
//! helpers in `text_state`: smart dashes/quotes curl through the
//! foundation transform ([`bevy_ui_foundation::apply_smart_punctuation`],
//! forced off while obscured) and the state's capitalization mode
//! applies with the caret context.
//!
//! Programmatic writes ([`Md3TextFieldState::set_value`]) bypass the
//! preparation, as in Flutter.
//!
//! The native pull path is likewise prepared: the native pull diffs
//! the buffer against the controller value and runs smart punctuation and
//! capitalization over the inserted fragment with the
//! insertion-point context (WP-30-1), so a raw IME/native edit
//! matches the headless insert preparation.

use bevy::ecs::entity::Entity;
use bevy_ui_foundation::apply_smart_punctuation;
use bevy_ui_foundation::text::{grapheme_count, truncate_graphemes};
use bevy_ui_foundation::text_edit::filter::apply_text_capitalization;

use crate::core::events::Md3TextChanged;

use super::editing_value::Md3EditingValue;
use super::text_state::{
    Md3TextFieldState, delete_in, format_with, grapheme_index_of_byte, insert_char_in,
    insert_str_in,
};

/// Length in bytes of the longest common prefix of `left` and
/// `right` ending on a UTF-8 character boundary.
fn common_prefix_bytes(left: &str, right: &str) -> usize {
    let mut prefix = 0;
    for (a, b) in left.chars().zip(right.chars()) {
        if a != b {
            break;
        }
        prefix += a.len_utf8();
    }
    prefix
}

/// Length in bytes of the longest common suffix of `left` and
/// `right` not overlapping `prefix` bytes.
fn common_suffix_bytes(left: &str, right: &str, prefix: usize) -> usize {
    let mut suffix = 0;
    let left_rest = left[prefix..].chars().rev();
    let right_rest = right[prefix..].chars().rev();
    for (a, b) in left_rest.zip(right_rest) {
        if a != b {
            break;
        }
        suffix += a.len_utf8();
    }
    suffix
}

/// Truncates a formatter result to `max` graphemes, clamping the
/// caret and dropping a selection that no longer fits (the same
/// effective-limit rule `finish_edit` applies to user edits).
fn truncate_editing_value(value: Md3EditingValue, max: Option<usize>) -> Md3EditingValue {
    let Some(max) = max else {
        return value;
    };
    if grapheme_count(&value.text) <= max {
        return value;
    }
    let text = truncate_graphemes(&value.text, max).to_owned();
    let cursor = truncate_graphemes(&text, grapheme_index_of_byte(&text, value.cursor)).len();
    let selection = value
        .selection
        .filter(|&(start, end)| end <= text.len() && start < end);
    Md3EditingValue {
        text,
        cursor,
        selection,
    }
}

impl Md3TextFieldState {
    /// Whether smart dashes are in effect: the [`Self::smart_dashes`]
    /// flag, forced off while obscured (WP-8/T26; Flutter defaults
    /// smart dashes off for obscured fields,
    /// `editable_text.dart:946-947`).
    #[must_use]
    pub const fn smart_dashes_enabled(&self) -> bool {
        self.smart_dashes && !self.obscure_text
    }

    /// Whether smart quotes are in effect: the [`Self::smart_quotes`]
    /// flag, forced off while obscured (WP-8/T26; Flutter
    /// `editable_text.dart:948-949`).
    #[must_use]
    pub const fn smart_quotes_enabled(&self) -> bool {
        self.smart_quotes && !self.obscure_text
    }

    /// Whether autocorrection is in effect for this field: the
    /// [`Self::autocorrect`] flag, forced off while obscured
    /// (WP-8/T26; password-style fields never autocorrect, the
    /// Cupertino precedent). Stored hint only — see the field docs.
    #[must_use]
    pub const fn autocorrect_enabled(&self) -> bool {
        self.autocorrect && !self.obscure_text
    }

    /// Whether suggestions are in effect: the
    /// [`Self::enable_suggestions`] flag, forced off while obscured
    /// (WP-8/T26). Stored hint only — see the field docs.
    #[must_use]
    pub const fn suggestions_enabled(&self) -> bool {
        self.enable_suggestions && !self.obscure_text
    }

    /// The character logically before the insertion point (the
    /// selection start when a selection is being replaced, else the
    /// caret), used as context for smart-quote curling and
    /// capitalization. Reads the pub byte-offset fields, floored to
    /// a char boundary.
    fn char_before_caret(&self) -> Option<char> {
        let byte = self.selection.map_or(self.cursor, |(start, _end)| start);
        let floored = self.value.floor_char_boundary(byte.min(self.value.len()));
        self.value[..floored].chars().next_back()
    }

    /// Prepares a pulled native insertion (md-inputs WP-30-1):
    /// `old_raw` is the controller value before the pull and
    /// `new_raw` the candidate reconstructed from the native buffer.
    ///
    /// The inserted grapheme run between the common prefix/suffix is
    /// run through the same smart-punctuation and capitalization
    /// preparation as headless user inserts, using the character
    /// before the insertion as context, so a native editor that hands
    /// over raw IME text obtains identical text to the headless path.
    /// A deletion (empty inserted run) returns `new_raw` unchanged.
    ///
    /// **Diff-heuristic limitation (TXT-04):** the inserted run is
    /// inferred from the longest common prefix/suffix of the two
    /// strings, not from an explicit native selection/range. For
    /// repeat-character insertions (e.g. `"aa" -> "aaa"`) the
    /// longest common prefix consumes the repeated characters, so
    /// the insertion is attributed to the end of the run even when
    /// the native editor inserted at the start.
    ///
    /// The smart punctuation/capitalization context (the character
    /// before the insertion) can then differ from the headless path,
    /// and edits whose changed run shares characters with its
    /// neighbours can be misattributed the same way.
    ///
    /// When a native backend can report its selection/range, hosts
    /// should use that explicit range instead of this string diff;
    /// until then this heuristic is the documented pull-path behaviour.
    pub(super) fn prepare_pulled_text(&self, old_raw: &str, new_raw: &str) -> String {
        let prefix = common_prefix_bytes(old_raw, new_raw);
        let suffix = common_suffix_bytes(old_raw, new_raw, prefix);
        let inserted = &new_raw[prefix..new_raw.len() - suffix];
        if inserted.is_empty() {
            return new_raw.to_owned();
        }
        let before = old_raw[..prefix].chars().next_back();
        let prepared = self.prepare_insert_context(inserted, before);
        let mut result = String::with_capacity(
            old_raw
                .len()
                .saturating_sub(inserted.len())
                .saturating_add(prepared.len()),
        );
        result.push_str(&old_raw[..prefix]);
        result.push_str(&prepared);
        result.push_str(&old_raw[old_raw.len() - suffix..]);
        result
    }

    /// Splits the smart-punctuation and capitalization preparation out
    /// of [`Self::prepare_insert`] so the native pull can supply the
    /// insertion-point context of its diff explicitly.
    fn prepare_insert_context(&self, text: &str, before: Option<char>) -> String {
        let smart = apply_smart_punctuation(
            text,
            self.smart_dashes_enabled(),
            self.smart_quotes_enabled(),
            before,
        );
        apply_text_capitalization(&smart, self.text_capitalization, before)
    }

    /// Prepares user-entered `text` for insertion (WP-8/T26).
    ///
    /// Smart punctuation curls when enabled (see
    /// [`Self::smart_dashes_enabled`]/[`Self::smart_quotes_enabled`]),
    /// then the state's capitalization mode applies with the pre-insert
    /// caret context.
    ///
    /// Line-break policy and the formatter pipeline stay with the
    /// shared `*_in` helpers the callers feed the prepared text into.
    ///
    /// The transform mirrors the Cupertino insert preparation: a
    /// `--` typed as two separate keystrokes does not merge into an
    /// en dash (only a fragment containing `--` curls), while a
    /// quote typed after existing text still curls by context.
    fn prepare_insert(&self, text: &str) -> String {
        self.prepare_insert_context(text, self.char_before_caret())
    }

    /// Inserts one character at the cursor.
    ///
    /// A non-empty selection is replaced first. The insertion is rejected when
    /// it would push the grapheme count past the effective limit
    /// ([`Self::effective_max_chars`] with no composition active —
    /// `EnforcementNone` fields accept overlong input,
    /// md-inputs WP-5/T10); replacing a selection still succeeds
    /// because it frees capacity first.
    ///
    /// Line breaks are accepted only when the field is multiline (`\n` is kept,
    /// `\r` is always ignored). The character passes the insert preparation
    /// first (WP-8/T26): a typed quote curls by its context and capitalization
    /// may expand it, in which case the prepared fragment takes the string path.
    ///
    /// Returns `None` when nothing changed, otherwise the [`Md3TextChanged`]
    /// payload to trigger on `entity`.
    #[must_use]
    pub fn insert_char(&mut self, entity: Entity, ch: char) -> Option<Md3TextChanged> {
        self.insert_char_timed(entity, ch, None)
    }

    /// Timed form of [`Self::insert_char`]: `now_ms` feeds the
    /// 500 ms undo-coalescing window (WP-27-1/TXT-07); the plain
    /// signature remains the timeless compatibility form.
    #[must_use]
    pub fn insert_char_at(
        &mut self,
        entity: Entity,
        ch: char,
        now_ms: u64,
    ) -> Option<Md3TextChanged> {
        self.insert_char_timed(entity, ch, Some(now_ms))
    }

    /// Shared timed/untimed insert behind [`Self::insert_char`] and
    /// [`Self::insert_char_at`].
    ///
    /// Prepares the character, then feeds it to [`insert_char_in`] (or
    /// [`insert_str_in`] when capitalization expanded it) with the
    /// effective limit, and finishes the edit through the formatter
    /// pipeline. `now_ms` feeds the undo-coalescing window.
    fn insert_char_timed(
        &mut self,
        entity: Entity,
        ch: char,
        now_ms: Option<u64>,
    ) -> Option<Md3TextChanged> {
        // WP-5/T8: line breaks only enter multiline fields (md-inputs
        // WP-1/T03: effective multiline also covers the explicit hint).
        if matches!(ch, '\n' | '\r') && !self.effective_multiline() {
            return None;
        }
        if ch == '\r' {
            return None;
        }
        let mut buffer = [0_u8; 4];
        let prepared = self.prepare_insert(ch.encode_utf8(&mut buffer));
        if prepared.is_empty() {
            return None;
        }
        self.clear_ime_composition();
        let old = self.editing_snapshot();
        let multiline = self.effective_multiline();
        let mut prepared_chars = prepared.chars();
        let single = match (prepared_chars.next(), prepared_chars.next()) {
            (Some(prepared_ch), None) => Some(prepared_ch),
            _ => None,
        };
        let effective = self.effective_max_chars(false);
        let changed = match single {
            Some(prepared_ch) => insert_char_in(
                &mut self.core,
                &mut self.value,
                &mut self.cursor,
                &mut self.selection,
                effective,
                &self.formatters,
                prepared_ch,
                now_ms,
            ),
            None => insert_str_in(
                &mut self.core,
                &mut self.value,
                &mut self.cursor,
                &mut self.selection,
                effective,
                &self.formatters,
                &prepared,
                multiline,
                now_ms,
            ),
        };
        self.finish_edit(&old, changed);
        changed.then(|| self.changed_event(entity))
    }

    /// Inserts a string at the cursor, for example from paste or `IME` commit.
    ///
    /// A non-empty selection is replaced first. Text is truncated so that
    /// the effective limit ([`Self::effective_max_chars`]) is never
    /// exceeded — except under `EnforcementNone`, where paste may
    /// exceed it (md-inputs WP-5/T10).
    ///
    /// The text passes the insert preparation first (WP-8/T26 smart
    /// punctuation and capitalization, with the caret context).
    ///
    /// Returns `None` when nothing changed.
    #[must_use]
    pub fn insert_str(&mut self, entity: Entity, text: &str) -> Option<Md3TextChanged> {
        self.insert_str_timed(entity, text, None)
    }

    /// Timed form of [`Self::insert_str`]; see [`Self::insert_char_at`].
    #[must_use]
    pub fn insert_str_at(
        &mut self,
        entity: Entity,
        text: &str,
        now_ms: u64,
    ) -> Option<Md3TextChanged> {
        self.insert_str_timed(entity, text, Some(now_ms))
    }

    /// Shared timed/untimed string insert behind [`Self::insert_str`] and
    /// [`Self::insert_str_at`].
    ///
    /// Prepares the text, then delegates to [`insert_str_in`] with the
    /// effective limit and the field's multiline mode, and finishes the
    /// edit through the formatter pipeline. `now_ms` feeds the
    /// undo-coalescing window.
    fn insert_str_timed(
        &mut self,
        entity: Entity,
        text: &str,
        now_ms: Option<u64>,
    ) -> Option<Md3TextChanged> {
        let prepared = self.prepare_insert(text);
        self.clear_ime_composition();
        let old = self.editing_snapshot();
        let effective = self.effective_max_chars(false);
        let multiline = self.effective_multiline();
        let changed = insert_str_in(
            &mut self.core,
            &mut self.value,
            &mut self.cursor,
            &mut self.selection,
            effective,
            &self.formatters,
            &prepared,
            multiline,
            now_ms,
        );
        self.finish_edit(&old, changed);
        changed.then(|| self.changed_event(entity))
    }

    /// Commits a platform `IME` composition string.
    ///
    /// The preedit is cleared and `text` is inserted at the cursor, replacing a
    /// selection and respecting the effective limit
    /// ([`Self::effective_max_chars`]).
    ///
    /// Committing ends the composition, so a
    /// `TruncateAfterCompositionEnds` field truncates the committed
    /// text to the limit here (md-inputs WP-5/T10) while
    /// `EnforcementNone` keeps it whole. The committed text passes the
    /// same insert preparation as typed input (WP-8/T26).
    ///
    /// Returns `None` when the composition does not change the value.
    #[must_use]
    pub fn commit_ime(&mut self, entity: Entity, text: &str) -> Option<Md3TextChanged> {
        self.insert_str_timed(entity, text, None)
    }

    /// Timed form of [`Self::commit_ime`]; see [`Self::insert_char_at`]
    /// (the Md3 `IME` drains pass the host clock, WP-27-1/TXT-07).
    #[must_use]
    pub fn commit_ime_at(
        &mut self,
        entity: Entity,
        text: &str,
        now_ms: u64,
    ) -> Option<Md3TextChanged> {
        self.insert_str_timed(entity, text, Some(now_ms))
    }

    /// Transposes the two grapheme clusters around the caret
    /// (macOS Ctrl+T, WP-25-6/TXT-04) *through the whole formatter
    /// pipeline* (WP-27-1 + WP-28-1/TXT-04 rest).
    ///
    /// The swap runs on a probe core, the legacy `fn(&str)` formatters
    /// then judge the transposed value (with the insert path's
    /// prefix-based cursor mapping and effective limit), and the
    /// selection-aware `editing_formatters` run after them — mirroring
    /// Flutter's transpose going through `userUpdateTextEditingValue`
    /// and its formatter fold (`editable_text.dart:5610-5622,4785-4792`).
    ///
    /// A chain that maps the swap back to the old value leaves the field
    /// untouched (no history, no event); otherwise the result is
    /// committed as one undo step and the obscured reveal is judged on
    /// the final value.
    ///
    /// Returns `None` on the core's no-op contract (see
    /// [`bevy_ui_foundation::TextEditCore::transpose_characters`]).
    #[must_use]
    pub fn transpose_characters(&mut self, entity: Entity) -> Option<Md3TextChanged> {
        self.clear_ime_composition();
        let old = self.editing_snapshot();
        self.sync_core_from_fields();
        // Probe first: the live core keeps its history if the
        // formatter chain rejects the swap.
        let mut probe = self.core.clone();
        if !probe.transpose_characters() {
            return None;
        }
        let swapped_text = probe.value().to_owned();
        let swapped_cursor = probe.byte_index_of_grapheme(probe.cursor());
        let mut candidate = Md3EditingValue {
            text: swapped_text,
            cursor: swapped_cursor,
            selection: None,
        };
        if !self.formatters.is_empty() {
            let prefix_end = candidate.text.floor_char_boundary(candidate.cursor);
            let formatted_prefix = format_with(&self.formatters, &candidate.text[..prefix_end]);
            let formatted = format_with(&self.formatters, &candidate.text);
            let cursor_grapheme = grapheme_index_of_byte(&formatted, formatted_prefix.len());
            let cursor = truncate_graphemes(&formatted, cursor_grapheme).len();
            candidate = Md3EditingValue {
                text: formatted,
                cursor,
                selection: None,
            };
        }
        let effective = self.effective_max_chars(false);
        candidate = truncate_editing_value(candidate, effective);
        if !self.editing_formatters.is_empty() {
            let mut new = candidate;
            for formatter in &self.editing_formatters {
                new = formatter(&old, &new);
            }
            // Selection-aware formatter results are user edits: the
            // effective limit re-applies (`finish_edit` semantics).
            candidate = truncate_editing_value(new, effective);
        }
        if candidate.text == old.text
            && candidate.cursor == old.cursor
            && candidate.selection == old.selection
        {
            return None;
        }
        // One undo step: `set_value` snapshots the pre-transpose state;
        // the cursor/selection restore are movement writes (no history).
        self.core.set_value(candidate.text.clone());
        let cursor_grapheme = self.core.grapheme_index_of_byte(candidate.cursor);
        if let Some((start, end)) = candidate.selection {
            let anchor_byte = if candidate.cursor >= end { start } else { end };
            let anchor_grapheme = self.core.grapheme_index_of_byte(anchor_byte);
            self.core.set_selection(anchor_grapheme, cursor_grapheme);
        } else {
            self.core.set_cursor(cursor_grapheme);
        }
        self.sync_fields_from_core();
        // MAT-05: judge the reveal on the final (formatted) value.
        let before_caret = grapheme_index_of_byte(&old.text, old.cursor);
        self.refresh_obscure_reveal(grapheme_count(&old.text), before_caret);
        Some(self.changed_event(entity))
    }

    /// Deletes only the active selection, leaving the caret at its
    /// start (found-text-input WP-9/T28: the empty `ReplaceSelectedText`
    /// assistive-technology action).
    ///
    /// Unlike [`Self::backspace`] a collapsed caret is a no-op — nothing
    /// is deleted and no [`Md3TextChanged`] payload is produced. Returns
    /// `None` when there is no non-empty selection.
    #[must_use]
    pub fn delete_selection(&mut self, entity: Entity) -> Option<Md3TextChanged> {
        if self.selected_text().is_none_or(str::is_empty) {
            return None;
        }
        self.clear_ime_composition();
        let old = self.editing_snapshot();
        let effective = self.effective_max_chars(false);
        let changed = delete_in(
            &mut self.core,
            &mut self.value,
            &mut self.cursor,
            &mut self.selection,
            effective,
            &self.formatters,
            true,
            true,
            None,
        );
        self.finish_edit(&old, changed);
        changed.then(|| self.changed_event(entity))
    }

    /// Deletes the selection or the grapheme cluster before the cursor.
    ///
    /// Returns `None` when there is nothing to delete.
    #[must_use]
    pub fn backspace(&mut self, entity: Entity) -> Option<Md3TextChanged> {
        self.delete_timed(entity, true, None)
    }

    /// Timed form of [`Self::backspace`]: `now_ms` feeds the
    /// 500 ms undo-coalescing window (WP-27-1/TXT-07); the plain
    /// signature above remains the timeless compatibility form.
    #[must_use]
    pub fn backspace_at(&mut self, entity: Entity, now_ms: u64) -> Option<Md3TextChanged> {
        self.delete_timed(entity, true, Some(now_ms))
    }

    /// Deletes the selection or the grapheme cluster after the cursor.
    ///
    /// Returns `None` when there is nothing to delete.
    #[must_use]
    pub fn delete_forward(&mut self, entity: Entity) -> Option<Md3TextChanged> {
        self.delete_timed(entity, false, None)
    }

    /// Timed form of [`Self::delete_forward`]; see
    /// [`Self::backspace_at`].
    #[must_use]
    pub fn delete_forward_at(&mut self, entity: Entity, now_ms: u64) -> Option<Md3TextChanged> {
        self.delete_timed(entity, false, Some(now_ms))
    }

    /// Shared timed/untimed delete behind [`Self::backspace`] /
    /// [`Self::delete_forward`] and their `*_at` forms.
    fn delete_timed(
        &mut self,
        entity: Entity,
        backward: bool,
        now_ms: Option<u64>,
    ) -> Option<Md3TextChanged> {
        self.clear_ime_composition();
        let old = self.editing_snapshot();
        // WP-5/T10: a delete re-runs the formatters, but under
        // `EnforcementNone` it must not drag an overlong value back
        // to the limit — the effective limit decides.
        let effective = self.effective_max_chars(false);
        let changed = delete_in(
            &mut self.core,
            &mut self.value,
            &mut self.cursor,
            &mut self.selection,
            effective,
            &self.formatters,
            backward,
            true,
            now_ms,
        );
        self.finish_edit(&old, changed);
        changed.then(|| self.changed_event(entity))
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::entity::Entity;

    use super::super::text_state::{Md3TextCapitalization, Md3TextFieldState};

    const fn placeholder_entity() -> Entity {
        Entity::PLACEHOLDER
    }

    /// WP-8/T26: Flutter defaults (`editable_text.dart:860-891,946-949`):
    /// smart dashes/quotes, autocorrect, and suggestions on;
    /// capitalization none. The effective getters mirror the flags
    /// on a plain field.
    #[test]
    fn insert_hints_default_to_flutter_values() {
        let state = Md3TextFieldState::new();
        assert!(state.smart_dashes && state.smart_quotes);
        assert!(state.autocorrect && state.enable_suggestions);
        assert_eq!(state.text_capitalization, Md3TextCapitalization::None);
        assert!(state.smart_dashes_enabled() && state.smart_quotes_enabled());
        assert!(state.autocorrect_enabled() && state.suggestions_enabled());
    }

    /// WP-8/T26: smart quotes/dashes curl on the Md3 insert path,
    /// context included — dialogue opening/closing, contraction
    /// apostrophe, and a quote after a hyphen closing (the hyphen
    /// is not opening punctuation).
    #[test]
    fn smart_punctuation_curls_on_insert() {
        let entity = placeholder_entity();
        let mut state = Md3TextFieldState::new();
        assert!(state.insert_str(entity, "\"don't\" -- wait---").is_some());
        assert_eq!(
            state.value,
            "\u{201c}don\u{2019}t\u{201d} \u{2013} wait\u{2014}"
        );

        let mut state = Md3TextFieldState::with_value("a-");
        assert!(state.insert_str(entity, "\"x\"").is_some());
        assert_eq!(state.value, "a-\u{201d}x\u{201d}");
    }

    /// WP-8/T26: disabling the flags keeps inserts verbatim, and an
    /// obscured field forces every effective getter off (secure
    /// gating, `editable_text.dart:946-949`) while the stored flags
    /// stay set.
    #[test]
    fn smart_punctuation_gates_off_when_disabled_or_obscured() {
        let entity = placeholder_entity();
        let mut state = Md3TextFieldState::new();
        state.smart_quotes = false;
        state.smart_dashes = false;
        assert!(state.insert_str(entity, "\"a\"--b").is_some());
        assert_eq!(state.value, "\"a\"--b");

        let mut state = Md3TextFieldState::new();
        state.obscure_text = true;
        assert!(!state.smart_dashes_enabled() && !state.smart_quotes_enabled());
        assert!(!state.autocorrect_enabled() && !state.suggestions_enabled());
        assert!(
            state.smart_dashes && state.smart_quotes,
            "stored flags stay"
        );
        assert!(state.insert_str(entity, "\"--\"").is_some());
        assert_eq!(state.value, "\"--\"", "obscured inserts stay verbatim");
    }

    /// md-inputs WP-30-1: the native pull applies the same smart
    /// punctuation and capitalization preparation to the inserted run
    /// (with the pre-insert character as opening context) as the
    /// headless insert paths.
    #[test]
    fn native_pull_prepares_inserted_fragment() {
        let state = Md3TextFieldState::with_value("say ");
        let pulled = state.prepare_pulled_text("say ", "say \"hi\" --");
        assert_eq!(pulled, "say \u{201c}hi\u{201d} \u{2013}");

        let mut state = Md3TextFieldState::new();
        state.text_capitalization = Md3TextCapitalization::Words;
        let pulled = state.prepare_pulled_text("", "hello world");
        assert_eq!(pulled, "Hello World");

        // Obscured fields gate smart punctuation off but keep the
        // capitalization mode.
        let mut state = Md3TextFieldState::new();
        state.obscure_text = true;
        state.text_capitalization = Md3TextCapitalization::Words;
        assert_eq!(state.prepare_pulled_text("", "\"hi\" --"), "\"hi\" --");
        assert_eq!(state.prepare_pulled_text("", "hi --"), "Hi --");

        // Deletions and unchanged pulls pass through untouched.
        let state = Md3TextFieldState::with_value("abc");
        assert_eq!(state.prepare_pulled_text("abc", "ac"), "ac");
        assert_eq!(state.prepare_pulled_text("abc", "abc"), "abc");
    }

    /// WP-8/T26: capitalization transforms inserted fragments with
    /// the caret context (Words at a word start, Characters
    /// everywhere) and never touches programmatic `set_value`
    /// writes (Flutter controller semantics).
    #[test]
    fn capitalization_applies_on_insert_only() {
        let entity = placeholder_entity();
        let mut state = Md3TextFieldState::new();
        state.text_capitalization = Md3TextCapitalization::Words;
        assert!(state.insert_str(entity, "hello world").is_some());
        assert_eq!(state.value, "Hello World");

        // Mid-word inserts keep their case under Words.
        let mut state = Md3TextFieldState::with_value("ab");
        state.text_capitalization = Md3TextCapitalization::Words;
        assert!(state.insert_str(entity, "cd").is_some());
        assert_eq!(state.value, "abcd");

        let mut state = Md3TextFieldState::new();
        state.text_capitalization = Md3TextCapitalization::Characters;
        assert!(state.insert_char(entity, 'a').is_some());
        assert_eq!(state.value, "A");

        let mut state = Md3TextFieldState::new();
        state.text_capitalization = Md3TextCapitalization::Characters;
        assert!(state.set_value(entity, "abc").is_some());
        assert_eq!(state.value, "abc", "programmatic writes bypass transforms");

        // Smart punctuation also bypasses `set_value`.
        let mut state = Md3TextFieldState::new();
        assert!(state.set_value(entity, "\"a\"--b").is_some());
        assert_eq!(state.value, "\"a\"--b");
    }

    /// md-inputs WP-5/T10: `EnforcementNone` lets every user-edit
    /// path (typing, paste, `IME` commit, delete re-format) exceed
    /// the limit — Flutter `MaxLengthEnforcement.none`
    /// (`services/text_formatter.dart:55-58,575-578`) — while the
    /// programmatic `set_value` write stays truncating (the
    /// documented simplification).
    #[test]
    fn enforcement_none_allows_overlong_user_edits_only() {
        use crate::components::text_inputs::decoration::Md3CounterMode;

        let entity = placeholder_entity();
        let mut state = Md3TextFieldState::new();
        state.counter_mode = Md3CounterMode::EnforcementNone;
        state.max_chars = Some(3);

        assert!(state.insert_char(entity, 'a').is_some());
        assert!(state.insert_char(entity, 'b').is_some());
        assert!(state.insert_char(entity, 'c').is_some());
        assert!(state.is_at_limit());
        // Typing past the limit is accepted (would be `None` enforced).
        assert!(state.insert_char(entity, 'd').is_some());
        assert_eq!(state.value, "abcd");
        assert!(state.is_over_limit());
        assert_eq!(state.remaining_chars(), Some(0));
        assert_eq!(state.counter_text().as_deref(), Some("4/3"));

        // Paste and IME commits past the limit are kept whole.
        assert!(state.insert_str(entity, "efg").is_some());
        assert_eq!(state.value, "abcdefg");
        assert!(state.commit_ime(entity, "hi").is_some());
        assert_eq!(state.value, "abcdefghi");

        // A delete re-runs the formatters but must not drag the
        // overlong value back down to the limit.
        assert!(state.backspace(entity).is_some());
        assert_eq!(state.value, "abcdefgh");

        // Programmatic writes still truncate (documented restriction).
        assert!(state.set_value(entity, "abcdefghij").is_some());
        assert_eq!(state.value, "abc");
    }

    /// md-inputs WP-5/T10: `TruncateAfterCompositionEnds` lets a live
    /// composition exceed the limit (uncapped preedit/display) and
    /// truncates only when the composition commits — Flutter
    /// `services/text_formatter.dart:64-67,593-602`. The enforced
    /// `Limit` mode caps the preedit at the remaining budget.
    #[test]
    fn truncate_after_composition_ends_defers_truncation_to_commit() {
        use crate::components::text_inputs::decoration::Md3CounterMode;

        let entity = placeholder_entity();
        let mut state = Md3TextFieldState::with_value("ab");
        state.counter_mode = Md3CounterMode::TruncateAfterCompositionEnds;
        state.max_chars = Some(3);

        state.set_ime_preedit("にににに");
        assert!(state.is_composing());
        assert_eq!(state.ime_preedit.as_deref(), Some("にににに"));
        assert_eq!(
            state.display_text(),
            "abにににに",
            "the composition displays past the limit"
        );
        assert_eq!(state.value, "ab", "the preedit is not committed yet");

        assert!(state.commit_ime(entity, "にににに").is_some());
        assert_eq!(state.value, "abに", "commit truncates to the limit");
        assert!(!state.is_composing());

        // Without a composition the mode enforces like `Limit`.
        assert!(state.insert_char(entity, 'x').is_none());
        assert_eq!(state.value, "abに");

        // Enforced fields cap the live preedit at the budget instead.
        let mut enforced = Md3TextFieldState::with_value("ab");
        enforced.max_chars = Some(3);
        enforced.set_ime_preedit("にににに");
        assert_eq!(enforced.ime_preedit.as_deref(), Some("に"));
        assert_eq!(enforced.display_text(), "abに");
    }

    /// WP-27-1/TXT-04 rest: transpose runs through `finish_edit`,
    /// so the selection-aware formatter pipeline judges the swapped
    /// value (Flutter's transpose goes through
    /// `userUpdateTextEditingValue` and its formatter fold,
    /// `editable_text.dart:5610-5622,4785-4792`) — the raw core swap
    /// of "aB" would be "Ba", the formatted result is "BA".
    #[test]
    fn transpose_runs_through_the_formatter_pipeline() {
        use super::super::editing_value::uppercase_editing;

        let entity = placeholder_entity();
        let mut state = Md3TextFieldState::with_value("aB");
        state.editing_formatters = vec![uppercase_editing];
        assert!(state.transpose_characters(entity).is_some());
        assert_eq!(
            state.value, "BA",
            "formatter uppercases the transposed value"
        );
        assert_eq!(state.cursor, 2);
        // One undo step restores the pre-transpose value.
        assert!(state.undo(entity).is_some());
        assert_eq!(state.value, "aB");

        // Without formatters the plain core swap stands.
        let mut state = Md3TextFieldState::with_value("aB");
        assert!(state.transpose_characters(entity).is_some());
        assert_eq!(state.value, "Ba");
    }

    /// WP-28-1/TXT-04 rest: transpose additionally runs through the
    /// legacy `fn(&str)` formatter chain (`input_formatter`); a chain
    /// that maps the swap back to the old value rejects it cleanly
    /// (no value change, no event, no history).
    #[test]
    fn transpose_runs_through_legacy_formatters() {
        use super::super::text_state::{lowercase, uppercase};

        fn sorted(value: &str) -> String {
            let mut chars: Vec<char> = value.chars().collect();
            chars.sort_unstable();
            chars.into_iter().collect()
        }

        let entity = placeholder_entity();
        let mut state = Md3TextFieldState::with_value("aB");
        state.formatters = vec![uppercase];
        assert!(state.transpose_characters(entity).is_some());
        assert_eq!(
            state.value, "BA",
            "legacy formatter uppercases the transposed value"
        );
        assert_eq!(state.cursor, 2);
        // One undo step restores the pre-transpose value.
        assert!(state.undo(entity).is_some());
        assert_eq!(state.value, "aB");

        // Legacy and selection-aware chains compose in order.
        let mut state = Md3TextFieldState::with_value("aB");
        state.formatters = vec![uppercase];
        state.editing_formatters = vec![super::super::editing_value::lowercase_editing];
        assert!(state.transpose_characters(entity).is_some());
        assert_eq!(state.value, "ba", "both formatter stages ran");
        assert_eq!(state.cursor, 2);

        // A chain rejecting the swap restores the old text and leaves
        // cursor, history, and change event untouched.
        let mut state = Md3TextFieldState::with_value("ab");
        state.formatters = vec![sorted];
        assert!(
            state.transpose_characters(entity).is_none(),
            "sorted(ba) == ab rejects the swap"
        );
        assert_eq!(state.value, "ab");
        assert_eq!(state.cursor, 2);
        assert!(
            state.undo(entity).is_none(),
            "rejected swap records no step"
        );

        // Lowercase keeps the swap but normalises the text.
        let mut state = Md3TextFieldState::with_value("AB");
        state.formatters = vec![lowercase];
        assert!(state.transpose_characters(entity).is_some());
        assert_eq!(state.value, "ba");
        assert_eq!(state.cursor, 2);
    }

    /// WP-8/T26: a single typed quote curls by the existing-value
    /// context (after a letter it closes, at the start it opens).
    #[test]
    fn typed_quote_curls_by_caret_context() {
        let entity = placeholder_entity();
        let mut state = Md3TextFieldState::with_value("say ");
        assert!(state.insert_char(entity, '"').is_some());
        assert_eq!(state.value, "say \u{201c}");

        let mut state = Md3TextFieldState::with_value("x");
        assert!(state.insert_char(entity, '"').is_some());
        assert_eq!(state.value, "x\u{201d}");
    }
}
