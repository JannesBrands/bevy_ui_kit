//! Form field and form group validation state.

use super::form_policy::TextSelectionPolicy;
use super::portal::PopScope;
use super::text_ime::{
    TextEditingDelta, clear_ime_preedit_mirror, diff_text_editing_delta, set_ime_preedit_mirror,
};
use crate::text::{grapheme_count, truncate_graphemes};
use crate::text_edit::{ComposingRange, SelectionDirection, TextEditCore};
use bevy::ecs::component::Component;
use bevy::ecs::resource::Resource;

/// UTF-8-safe editing state for one form text field.
///
/// Caret positions and selection anchors are measured in extended
/// grapheme clusters, never bytes or Unicode scalar values, so slicing
/// is safe for arbitrary user input and editing never splits a cluster
/// (a combining sequence or a ZWJ emoji sequence moves and deletes as
/// one unit). All mutating methods clamp the caret into
/// `0..=char_len()`, where [`Self::char_len`] counts grapheme clusters
/// despite its historical name.
///
/// Editing mutators delegate to one persistent [`TextEditCore`] kept
/// in this type, so undo/redo span operations; before each operation
/// the core is re-synced from the pub fields when they were written
/// directly (`sync_core_from_fields`, history preserved), and
/// afterwards the pub fields are written back from the core
/// (`sync_fields_from_core`).
///
/// Validation, autovalidation, and display stay local.
///
/// User-edit mutators (insert/delete) refuse to run while
/// [`Self::read_only`] or [`Self::disabled`] is set — without marking
/// the field dirty — while programmatic paths ([`Self::set_value`],
/// [`Self::did_change`], [`Self::reset_to_initial`]) and caret
/// movement/selection stay available, matching Flutter/MD3's
/// `readOnly` contract.
#[derive(Component, Debug, Clone, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "masked/read_only/disabled/dirty/touched are independent pub flags mirroring Flutter's FormField state and the pre-existing field surface; grouping them into enums would break direct field assignment downstream"
)]
pub struct FormFieldState {
    /// Stable identifier used by [`FormGroupState`] and focus scopes.
    pub id: String,
    /// Hint shown while [`Self::value`] is empty.
    pub placeholder: String,
    /// Current text value.
    pub value: String,
    /// Whether [`Self::display_text`] renders bullets instead of the value.
    pub masked: bool,
    /// When `true`, user-edit mutators (insert/delete) are refused
    /// without marking the field dirty; movement, selection, and the
    /// programmatic paths stay available (Flutter's `readOnly`).
    pub read_only: bool,
    /// When `true`, user-edit mutators are refused exactly like
    /// [`Self::read_only`]. The headless keyboard drain
    /// (`super::handle_form_field_keyboard_system`) and the native
    /// mirror both honour it; it does not gate focus or rendering
    /// here.
    pub disabled: bool,
    /// Maximum number of extended grapheme clusters accepted through
    /// the user insert paths ([`Self::insert_str`] / [`Self::insert_char`]),
    /// credited by any replaced selection, or `None` for unlimited.
    /// Programmatic [`Self::set_value`] is not truncated by it.
    pub max_length: Option<usize>,
    /// Caret position in extended grapheme clusters (`0..=char_len()`).
    ///
    /// Despite the field name, this is a grapheme-cluster index: it
    /// advances by one per cluster (so a family emoji is one step), not
    /// per Unicode scalar value.
    pub cursor_char: usize,
    /// Anchor of an active selection in extended grapheme clusters.
    pub selection_anchor: Option<usize>,
    /// Active `IME` preedit (composing) text, kept *outside*
    /// [`Self::value`] — the one preedit model of this workspace,
    /// mirroring Bevy's native `EditableText` (whose preedit is
    /// likewise excluded from its value) and the design-crate states
    /// (WP-20-1/A-01). Paint splices it at the caret for display; the
    /// commit ([`Self::commit_ime`]) is what lands it in the value.
    ///
    /// Flutter's `TextEditingValue.composing` instead sits inside
    /// the text (`services/text_input.dart:1000`); that shape lives
    /// only in the pure core helpers
    /// (`apply_ime_preedit_to_core` and friends) for hosts driving a
    /// [`TextEditCore`] directly.
    pub ime_preedit: Option<String>,
    /// Set after the first user edit until the field is reset.
    pub dirty: bool,
    /// Set after the first user interaction until the field is reset.
    pub touched: bool,
    /// Current validation message, if validation failed.
    pub error: Option<String>,
    /// Value restored by [`Self::reset_to_initial`] (Flutter's `initialValue`).
    pub initial_value: String,
    /// Forced error text that overrides validation
    /// (Flutter's `FormField.forceErrorText`).
    pub force_error_text: Option<String>,
    /// Per-field automatic-validation override (Flutter's
    /// `FormField.autovalidateMode`, `form.dart:606-614`): when set, it
    /// replaces the group's [`AutovalidateMode`] for this field in
    /// automatic passes only; `None` inherits the group mode.
    ///
    /// Explicit validation ([`FormGroupState::validate_with`] /
    /// [`FormGroupState::validate_granularly`]) ignores it, exactly
    /// like Flutter's mode which only gates build-time auto passes.
    pub autovalidate_mode: Option<AutovalidateMode>,
    /// Stored validator for automatic validation without a caller-supplied
    /// closure (found-text-input WP-26-3/TXT-10): the headless blur
    /// system (`super::validate_form_fields_on_blur_system`) runs it
    /// when the field loses focus under effective
    /// [`AutovalidateMode::OnUnfocus`], mirroring Flutter's
    /// `wrapWithFocus` wiring (`form.dart:887-905`).
    ///
    /// A plain `fn` pointer (never a capturing closure) keeps the state
    /// `Clone`; explicit passes keep taking their validator as a
    /// parameter and ignore this field. Private like the editing core:
    /// install it through [`Self::validator`].
    validator: Option<fn(&Self) -> Option<String>>,
    /// Monotone change counter (Flutter's `Form.onChanged` stand-in):
    /// bumped by [`Self::did_change`], [`Self::reset_to_initial`], and
    /// [`Self::clear_error`]. Private like the editing core, and
    /// excluded from equality for the same reason; read it through
    /// [`Self::revision`].
    ///
    /// Hosts poll instead of registering a callback, which a
    /// `PartialEq` resource component cannot hold.
    revision: u64,
    /// Error produced by the last explicit [`Self::validate_with`]
    /// call, waiting for the foundation validation-announcement sync
    /// (found-text-input WP-28-1/TXT-09).
    ///
    /// Private and excluded from equality like the other bookkeeping
    /// fields: the sync consumes it under the `supports_announce` /
    /// first-error / platform-delay policy so the pure method stays
    /// free of ECS handles.
    pending_announcement: Option<String>,
    /// Persistent editing core backing every edit operation.
    ///
    /// Private because the pub fields above remain the writable
    /// compatibility surface: direct writes to [`Self::value`],
    /// [`Self::cursor_char`], or [`Self::selection_anchor`] are
    /// detected by comparing against this core and re-synced (with
    /// the undo history carried over) before the next operation.
    pub(super) core: TextEditCore,
}

// Equality compares the pub fields only, exactly as before the core
// became persistent. The private core is derived editing state plus
// undo bookkeeping, the private `revision` counter is change
// bookkeeping, and the private stored `validator` is validation
// configuration rather than field state: two fields with the same
// pub state are the same form field regardless of recorded history
// (or of a stale core a direct pub-field write has not been synced
// into yet), mirroring `TextEditCore`'s own history-insensitive
// `PartialEq`.
impl PartialEq for FormFieldState {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.placeholder == other.placeholder
            && self.value == other.value
            && self.masked == other.masked
            && self.read_only == other.read_only
            && self.disabled == other.disabled
            && self.max_length == other.max_length
            && self.cursor_char == other.cursor_char
            && self.selection_anchor == other.selection_anchor
            && self.ime_preedit == other.ime_preedit
            && self.dirty == other.dirty
            && self.touched == other.touched
            && self.error == other.error
            && self.initial_value == other.initial_value
            && self.force_error_text == other.force_error_text
            && self.autovalidate_mode == other.autovalidate_mode
    }
}

impl Eq for FormFieldState {}

impl FormFieldState {
    /// Creates an empty field with an optional placeholder.
    #[must_use]
    pub fn new(id: impl Into<String>, placeholder: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            placeholder: placeholder.into(),
            ..Self::default()
        }
    }

    /// Starts from `value` with the caret placed at the end.
    #[must_use]
    pub fn with_value(mut self, value: impl Into<String>) -> Self {
        self.value = value.into();
        self.initial_value = self.value.clone();
        self.cursor_char = self.char_len();
        self.selection_anchor = None;
        self.sync_core_from_fields();
        self
    }

    /// Enables or disables masked display.
    #[must_use]
    pub const fn masked(mut self, masked: bool) -> Self {
        self.masked = masked;
        self
    }

    /// Sets whether user edits are refused (`readOnly`); see
    /// [`Self::read_only`].
    #[must_use]
    pub const fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// Sets whether the field is disabled for user edits; see
    /// [`Self::disabled`].
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Flutter-spelling builder for [`Self::disabled`]: `enabled(false)`
    /// is `disabled(true)` (Flutter's `FormField.enabled`,
    /// `form.dart:596-601`). There is deliberately only the one stored
    /// flag, so the two spellings can never diverge.
    #[must_use]
    pub const fn enabled(self, enabled: bool) -> Self {
        self.disabled(!enabled)
    }

    /// Returns `true` when automatic validation may touch this field:
    /// Flutter's `enabled` (`form.dart:596-601,910`), stored here in
    /// its inverse [`Self::disabled`] spelling.
    #[must_use]
    pub const fn is_enabled(&self) -> bool {
        !self.disabled
    }

    /// Sets the per-field automatic-validation override; see
    /// [`Self::autovalidate_mode`]. `None` inherits the group mode.
    #[must_use]
    pub const fn autovalidate_mode(mut self, autovalidate_mode: Option<AutovalidateMode>) -> Self {
        self.autovalidate_mode = autovalidate_mode;
        self
    }

    /// Stores the validator the headless blur system runs on focus
    /// loss (see the `validator` field): a plain `fn` pointer
    /// returning the error message, if any — Flutter's
    /// `validator` parameter (`form.dart:596-601`) in the only shape
    /// a `Clone` component can carry. Explicit passes
    /// ([`Self::validate_with`], [`FormGroupState::validate_with`])
    /// still take their own validator and ignore this one.
    #[must_use]
    pub const fn validator(mut self, validator: fn(&Self) -> Option<String>) -> Self {
        self.validator = Some(validator);
        self
    }

    /// Returns the stored blur validator, if one was installed.
    #[must_use]
    pub const fn stored_validator(&self) -> Option<fn(&Self) -> Option<String>> {
        self.validator
    }

    /// Resolves the automatic-validation mode for this field: the
    /// per-field [`Self::autovalidate_mode`] override when set, else
    /// the group mode (Flutter's field-level mode wins over the
    /// form-level one in the field's own build pass,
    /// `form.dart:910-926`).
    #[must_use]
    pub const fn effective_autovalidate_mode(
        &self,
        group_mode: AutovalidateMode,
    ) -> AutovalidateMode {
        match self.autovalidate_mode {
            Some(mode) => mode,
            None => group_mode,
        }
    }

    /// Returns the monotone change counter; see the `revision` field.
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    /// Bumps the change counter by one (wrapping, so a poll comparing
    /// `!=` never has to reason about overflow).
    const fn bump_revision(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    /// Sets the grapheme-cluster budget for user inserts; see
    /// [`Self::max_length`].
    #[must_use]
    pub const fn max_length(mut self, max_length: Option<usize>) -> Self {
        self.max_length = max_length;
        self
    }

    /// Returns `true` when user-edit mutators must refuse to run
    /// ([`Self::read_only`] or [`Self::disabled`]).
    pub(super) const fn user_edits_blocked(&self) -> bool {
        self.read_only || self.disabled
    }

    /// Returns the central flag-level selection/clipboard policy for
    /// this field (found-text-input WP-3/T24); see
    /// [`TextSelectionPolicy`] for the Flutter derivation. The design
    /// crates ask this same policy instead of re-deriving the matrix.
    #[must_use]
    pub const fn selection_policy(&self) -> TextSelectionPolicy {
        TextSelectionPolicy::new(self.masked, self.read_only, self.disabled)
    }

    /// Returns `true` when the current selection may be copied:
    /// the policy allows it and the selection is non-empty (Flutter's
    /// collapsed-selection refusal, `editable_text.dart:2821-2823`).
    #[must_use]
    pub fn can_copy(&self) -> bool {
        self.selection_policy().can_copy
            && self.selected_text().is_some_and(|text| !text.is_empty())
    }

    /// Returns `true` when the current selection may be cut: the
    /// policy allows it and the selection is non-empty.
    #[must_use]
    pub fn can_cut(&self) -> bool {
        self.selection_policy().can_cut && self.selected_text().is_some_and(|text| !text.is_empty())
    }

    /// Returns `true` when clipboard text may be pasted into this
    /// field (policy-level; masked fields may paste).
    #[must_use]
    pub const fn can_paste(&self) -> bool {
        self.selection_policy().can_paste
    }

    /// Returns `true` when select-all is allowed: never for a
    /// read-only masked field, otherwise always (including while
    /// [`Self::disabled`], which only gates edits here).
    #[must_use]
    pub const fn can_select_all(&self) -> bool {
        self.selection_policy().can_select_all
    }

    /// Returns `true` when interactive selection is allowed at all:
    /// false only for `read_only && masked`.
    #[must_use]
    pub const fn can_select(&self) -> bool {
        self.selection_policy().can_select
    }

    /// Returns the number of extended grapheme clusters in [`Self::value`].
    ///
    /// The historical name is retained for API compatibility; the unit
    /// is the grapheme cluster, matching [`Self::cursor_char`] and the
    /// selection indices, so a combining sequence or a ZWJ emoji
    /// sequence counts as one. Use `self.value.chars().count()` directly
    /// if a Unicode scalar count is ever needed.
    #[must_use]
    pub fn char_len(&self) -> usize {
        // Fast path on the synced core (cached grapheme length); a
        // diverged field set (direct pub writes not yet synced by a
        // mutator — this `&self` read cannot sync in place) scans the
        // field value directly, as before.
        if self.core_is_synced() {
            self.core.grapheme_len()
        } else {
            grapheme_count(&self.value)
        }
    }

    /// Returns the ordered `(start, end)` selection range.
    ///
    /// Both indices are extended grapheme-cluster indices in the same
    /// units as [`Self::cursor_char`]. Returns `None` when no anchor is
    /// set or the selection is empty.
    #[must_use]
    pub fn selection_range(&self) -> Option<(usize, usize)> {
        if self.core_is_synced() {
            self.core.selection_range()
        } else {
            // The pub fields were written directly, so fields and core
            // diverged; this `&self` read cannot store a sync back,
            // so it delegates to a one-off core clamped from the
            // fields (clone cost only on this diverged path, never in
            // steady-state API use).
            TextEditCore::from_parts(self.value.clone(), self.cursor_char, self.selection_anchor)
                .selection_range()
        }
    }

    /// Returns the direction of the current selection, derived from
    /// [`Self::selection_anchor`] and [`Self::cursor_char`] exactly as
    /// in [`TextEditCore::selection_direction`]: `None` when there is
    /// no non-empty selection.
    #[must_use]
    pub fn selection_direction(&self) -> Option<SelectionDirection> {
        if self.core_is_synced() {
            self.core.selection_direction()
        } else {
            TextEditCore::from_parts(self.value.clone(), self.cursor_char, self.selection_anchor)
                .selection_direction()
        }
    }

    /// Returns the currently selected substring, if any.
    ///
    /// Selection indices are grapheme-cluster indices, so the returned
    /// slice always starts and ends on cluster boundaries.
    #[must_use]
    pub fn selected_text(&self) -> Option<&str> {
        if self.core_is_synced() {
            // The core holds the same string as `value`, so its byte
            // offsets slice this field directly (lifetime-correct).
            let (start, end) = self.core.selection_range()?;
            self.value
                .get(self.core.byte_index_of_grapheme(start)..self.core.byte_index_of_grapheme(end))
        } else {
            // Diverged fields: one-off clamped core over a clone of
            // the field value, offsets applied to `value` itself.
            let core = TextEditCore::from_parts(
                self.value.clone(),
                self.cursor_char,
                self.selection_anchor,
            );
            let (start, end) = core.selection_range()?;
            self.value
                .get(core.byte_index_of_grapheme(start)..core.byte_index_of_grapheme(end))
        }
    }

    /// Selects the entire value.
    pub fn select_all(&mut self) {
        self.sync_core_from_fields();
        self.core.select_all();
        self.sync_fields_from_core();
        // Preserve this type's historical empty-value contract: no
        // anchor is recorded when there is nothing to select (the
        // shared core keeps `Some(0)` for its Cupertino wrapper).
        // Clearing the core anchor too keeps fields and core synced.
        if self.value.is_empty() {
            self.selection_anchor = None;
            self.core.clear_selection();
        }
    }

    /// Sets anchor and caret together (both clamped to the grapheme
    /// length), the selection-setting entry point for assistive
    /// technology; see [`TextEditCore::set_selection`]. A degenerate
    /// selection (anchor on the caret) and the empty-value case are
    /// normalized to no anchor, matching [`Self::select_all`]'s
    /// contract.
    pub fn set_selection(&mut self, anchor: usize, cursor: usize) {
        self.sync_core_from_fields();
        self.core.set_selection(anchor, cursor);
        self.sync_fields_from_core();
        if self.value.is_empty() || self.selection_anchor == Some(self.cursor_char) {
            self.selection_anchor = None;
            self.core.clear_selection();
        }
    }

    /// Moves the caret one grapheme cluster left, optionally extending
    /// selection.
    pub fn move_left(&mut self, extend: bool) {
        self.sync_core_from_fields();
        if extend {
            self.core.extend_left();
        } else {
            self.core.move_left();
        }
        self.sync_fields_from_core();
    }

    /// Moves the caret one grapheme cluster right, optionally extending
    /// selection.
    pub fn move_right(&mut self, extend: bool) {
        self.sync_core_from_fields();
        if extend {
            self.core.extend_right();
        } else {
            self.core.move_right();
        }
        self.sync_fields_from_core();
    }

    /// Moves the caret to the previous word boundary, optionally
    /// extending selection (see [`TextEditCore::move_word_left`]).
    ///
    /// A [`Self::masked`] field rides the secure op instead
    /// (found-text-input WP-26-3/TXT-26): Flutter's
    /// `_nextWordBoundary()` is the document boundary under
    /// `obscureText` (`widgets/editable_text.dart:5572-5573`), so the
    /// caret never reveals the secret's word edges.
    pub fn move_word_left(&mut self, extend: bool) {
        self.sync_core_from_fields();
        if self.masked {
            self.core.move_word_left_secure(extend);
        } else {
            self.core.move_word_left(extend);
        }
        self.sync_fields_from_core();
    }

    /// Moves the caret to the next word boundary, optionally extending
    /// selection (see [`TextEditCore::move_word_right`]); masked
    /// fields ride the secure op (see [`Self::move_word_left`]).
    pub fn move_word_right(&mut self, extend: bool) {
        self.sync_core_from_fields();
        if self.masked {
            self.core.move_word_right_secure(extend);
        } else {
            self.core.move_word_right(extend);
        }
        self.sync_fields_from_core();
    }

    /// Moves the caret to the previous word boundary in secure mode
    /// (see [`TextEditCore::move_word_left_secure`]): the move goes to
    /// the document start instead of revealing a cleartext word edge.
    pub fn move_word_left_secure(&mut self, extend: bool) {
        self.sync_core_from_fields();
        self.core.move_word_left_secure(extend);
        self.sync_fields_from_core();
    }

    /// Moves the caret to the next word boundary in secure mode; see
    /// [`TextEditCore::move_word_right_secure`] (document end here).
    pub fn move_word_right_secure(&mut self, extend: bool) {
        self.sync_core_from_fields();
        self.core.move_word_right_secure(extend);
        self.sync_fields_from_core();
    }

    /// Selects the word around `grapheme_idx` (see
    /// [`TextEditCore::select_word_at`]); with `obscured` the selection
    /// is document-wide. On an empty value no anchor is recorded,
    /// matching [`Self::select_all`]'s historical contract.
    pub fn select_word_at(&mut self, grapheme_idx: usize, obscured: bool) {
        self.sync_core_from_fields();
        self.core.select_word_at(grapheme_idx, obscured);
        self.sync_fields_from_core();
        if self.value.is_empty() {
            self.selection_anchor = None;
            self.core.clear_selection();
        }
    }

    /// Moves the caret to the next line (paragraph) break in the given
    /// direction, optionally extending selection (see
    /// [`TextEditCore::move_to_line_break`]).
    pub fn move_to_line_break(&mut self, forward: bool, extend: bool) {
        self.sync_core_from_fields();
        self.core.move_to_line_break(forward, extend);
        self.sync_fields_from_core();
    }

    /// Expands the selection to the next line (paragraph) break in
    /// the given direction (see
    /// [`TextEditCore::expand_selection_to_line_break`]; macOS
    /// Shift+Cmd+Left/Right, WP-27-1/TXT-04).
    pub fn expand_selection_to_line_break(&mut self, forward: bool) {
        self.sync_core_from_fields();
        self.core.expand_selection_to_line_break(forward);
        self.sync_fields_from_core();
    }

    /// Expands the selection to the document boundary in the given
    /// direction (see
    /// [`TextEditCore::expand_selection_to_document_boundary`];
    /// macOS Shift+Cmd+Up/Down and Shift+Home/End, WP-27-1/TXT-04).
    pub fn expand_selection_to_document_boundary(&mut self, forward: bool) {
        self.sync_core_from_fields();
        self.core.expand_selection_to_document_boundary(forward);
        self.sync_fields_from_core();
    }

    /// Extends the selection to the next word boundary, collapsing
    /// at the anchor on reversal (see
    /// [`TextEditCore::extend_to_word_boundary_collapse_at_reversal`];
    /// macOS Shift+Alt+Left/Right, WP-27-1/TXT-04). A masked field
    /// rides the document-boundary form, like its plain word moves
    /// (WP-26-3/TXT-26).
    pub fn extend_to_word_boundary_collapse_at_reversal(&mut self, forward: bool) {
        self.sync_core_from_fields();
        if self.masked {
            self.core
                .extend_to_document_boundary_collapse_at_reversal(forward);
        } else {
            self.core
                .extend_to_word_boundary_collapse_at_reversal(forward);
        }
        self.sync_fields_from_core();
    }

    /// Extends the selection to the next paragraph boundary,
    /// collapsing at the anchor on reversal (see
    /// [`TextEditCore::extend_to_paragraph_boundary_collapse_at_reversal`];
    /// macOS Shift+Alt+Up/Down, WP-27-1/TXT-04).
    pub fn extend_to_paragraph_boundary_collapse_at_reversal(&mut self, forward: bool) {
        self.sync_core_from_fields();
        self.core
            .extend_to_paragraph_boundary_collapse_at_reversal(forward);
        self.sync_fields_from_core();
    }

    /// Moves the caret to the start of the value, clearing the anchor.
    pub fn move_home(&mut self) {
        self.sync_core_from_fields();
        self.core.move_home();
        self.sync_fields_from_core();
    }

    /// Moves the caret to the end of the value, clearing the anchor.
    pub fn move_end(&mut self) {
        self.sync_core_from_fields();
        self.core.move_end();
        self.sync_fields_from_core();
    }

    /// Extends the selection to the start of the value, presetting
    /// the anchor to the caret when unset.
    pub fn extend_home(&mut self) {
        self.sync_core_from_fields();
        self.core.extend_home();
        self.sync_fields_from_core();
    }

    /// Extends the selection to the end of the value, presetting the
    /// anchor to the caret when unset.
    pub fn extend_end(&mut self) {
        self.sync_core_from_fields();
        self.core.extend_end();
        self.sync_fields_from_core();
    }

    /// Inserts one character at the caret, replacing any active selection.
    ///
    /// The caret advances past the inserted scalar, snapped to a
    /// grapheme boundary of the new value (inserting a combining mark
    /// after its base character therefore leaves the caret at the same
    /// grapheme index). Delegates to [`Self::insert_str`], so it is
    /// refused while edits are blocked and honours
    /// [`Self::max_length`].
    pub fn insert_char(&mut self, ch: char) {
        let mut buffer = [0_u8; 4];
        self.insert_str(ch.encode_utf8(&mut buffer));
    }

    /// Inserts a string at the caret, replacing any active selection.
    ///
    /// The caret is placed immediately after the inserted text, counted
    /// in grapheme clusters of the new value, so text that merges with
    /// its neighbours into a single cluster does not leave the caret
    /// past the end of the value.
    ///
    /// The insert is truncated to the
    /// [`Self::max_length`] budget (credited by any replaced
    /// selection) by the core, and refused entirely — without marking
    /// the field dirty — while [`Self::read_only`] or
    /// [`Self::disabled`] is set.
    pub fn insert_str(&mut self, text: &str) {
        if text.is_empty() || self.user_edits_blocked() {
            return;
        }
        self.sync_core_from_fields();
        let changed = self.core.insert_str(text, self.max_length);
        self.sync_fields_from_core();
        if changed {
            self.mark_edited();
        }
    }

    /// Timed form of [`Self::insert_str`]: `now_ms` feeds the
    /// 500 ms undo-coalescing window (see
    /// [`TextEditCore::insert_str_at`]); the bare keyboard and `IME`
    /// drains in this crate pass the host `Time` clock
    /// (WP-27-1/TXT-07), while the plain signature above remains
    /// the timeless compatibility form.
    pub fn insert_str_at(&mut self, text: &str, now_ms: u64) {
        if text.is_empty() || self.user_edits_blocked() {
            return;
        }
        self.sync_core_from_fields();
        let changed = self.core.insert_str_at(text, self.max_length, now_ms);
        self.sync_fields_from_core();
        if changed {
            self.mark_edited();
        }
    }

    /// Timed form of [`Self::insert_char`]; see
    /// [`Self::insert_str_at`].
    pub fn insert_char_at(&mut self, ch: char, now_ms: u64) {
        let mut buffer = [0_u8; 4];
        self.insert_str_at(ch.encode_utf8(&mut buffer), now_ms);
    }

    /// Deletes the active selection, or the whole grapheme cluster
    /// before the caret. Refused without marking the field dirty
    /// while [`Self::read_only`] or [`Self::disabled`] is set.
    pub fn backspace(&mut self) {
        if self.user_edits_blocked() {
            return;
        }
        self.sync_core_from_fields();
        let changed = self.core.backspace();
        self.sync_fields_from_core();
        if changed {
            self.mark_edited();
        }
    }

    /// Timed form of [`Self::backspace`]; see [`Self::insert_str_at`].
    pub fn backspace_at(&mut self, now_ms: u64) {
        if self.user_edits_blocked() {
            return;
        }
        self.sync_core_from_fields();
        let changed = self.core.backspace_at(now_ms);
        self.sync_fields_from_core();
        if changed {
            self.mark_edited();
        }
    }

    /// Deletes the active selection, or the whole grapheme cluster
    /// after the caret. Refused without marking the field dirty
    /// while [`Self::read_only`] or [`Self::disabled`] is set.
    pub fn delete_forward(&mut self) {
        if self.user_edits_blocked() {
            return;
        }
        self.sync_core_from_fields();
        let changed = self.core.delete_forward();
        self.sync_fields_from_core();
        if changed {
            self.mark_edited();
        }
    }

    /// Timed form of [`Self::delete_forward`]; see
    /// [`Self::insert_str_at`].
    pub fn delete_forward_at(&mut self, now_ms: u64) {
        if self.user_edits_blocked() {
            return;
        }
        self.sync_core_from_fields();
        let changed = self.core.delete_forward_at(now_ms);
        self.sync_fields_from_core();
        if changed {
            self.mark_edited();
        }
    }

    /// Deletes the active selection, or the graphemes from the caret
    /// to the next word boundary in the given direction (see
    /// [`TextEditCore::delete_to_word_boundary`]). Refused without
    /// marking the field dirty while edits are blocked.
    ///
    /// A [`Self::masked`] field deletes to the document boundary
    /// instead (found-text-input WP-26-3/TXT-26; Flutter's
    /// `_nextWordBoundary()` under `obscureText` is
    /// `_documentBoundary()`, `widgets/editable_text.dart:5572-5573,
    /// 5779-5785`), so a secure word-delete removes everything on
    /// the caret's side of the document rather than one cleartext
    /// word.
    pub fn delete_to_word_boundary(&mut self, forward: bool) {
        if self.user_edits_blocked() {
            return;
        }
        self.sync_core_from_fields();
        let changed = if self.masked {
            self.core.delete_to_word_boundary_secure(forward)
        } else {
            self.core.delete_to_word_boundary(forward)
        };
        self.sync_fields_from_core();
        if changed {
            self.mark_edited();
        }
    }

    /// Deletes to the next word boundary in secure mode regardless
    /// of [`Self::masked`] (see [`TextEditCore::delete_to_word_boundary_secure`]):
    /// the explicit counterpart of [`Self::move_word_left_secure`]
    /// for hosts driving secure ops directly. Refused without
    /// marking the field dirty while edits are blocked.
    pub fn delete_to_word_boundary_secure(&mut self, forward: bool) {
        if self.user_edits_blocked() {
            return;
        }
        self.sync_core_from_fields();
        let changed = self.core.delete_to_word_boundary_secure(forward);
        self.sync_fields_from_core();
        if changed {
            self.mark_edited();
        }
    }

    /// Deletes the active selection, or the graphemes from the caret
    /// to the next line (paragraph) break in the given direction (see
    /// [`TextEditCore::delete_to_line_break`]). Refused without
    /// marking the field dirty while edits are blocked.
    pub fn delete_to_line_break(&mut self, forward: bool) {
        if self.user_edits_blocked() {
            return;
        }
        self.sync_core_from_fields();
        let changed = self.core.delete_to_line_break(forward);
        self.sync_fields_from_core();
        if changed {
            self.mark_edited();
        }
    }

    /// Deletes the active selection, if any, leaving the caret at its
    /// start. Refused without marking the field dirty while edits
    /// are blocked.
    pub fn delete_selection(&mut self) {
        if self.user_edits_blocked() {
            return;
        }
        self.sync_core_from_fields();
        let changed = self.core.delete_selection();
        self.sync_fields_from_core();
        if changed {
            self.mark_edited();
        }
    }

    /// Returns the selected text for a clipboard copy, or `""` when
    /// nothing is selected.
    ///
    /// Pure core op (Flutter's `Clipboard.setData` is a platform
    /// service the host drives with this string): only a
    /// [`Self::masked`] field refuses the copy — [`Self::read_only`]
    /// and [`Self::disabled`] fields may still copy, matching
    /// Flutter's `copySelection`, which guards only on `obscureText`
    /// and a collapsed selection (`widgets/editable_text.dart:2819-2823`;
    /// found-text-input WP-3/T24, replacing the former edit-blocked
    /// refusal).
    ///
    /// An obscured field never hands its cleartext to the clipboard.
    #[must_use]
    pub fn copy_selection(&self) -> String {
        if !self.selection_policy().can_copy {
            return String::new();
        }
        self.selected_text().unwrap_or_default().to_owned()
    }

    /// Cuts the active selection: returns the cut text and deletes it
    /// (one undo step, field marked edited), or `None` when nothing is
    /// selected or the policy refuses the cut ([`Self::read_only`],
    /// [`Self::disabled`], or [`Self::masked`]; see
    /// [`TextSelectionPolicy`] and Flutter's `cutSelection`,
    /// `editable_text.dart:2854-2857`).
    pub fn cut_selection(&mut self) -> Option<String> {
        if !self.selection_policy().can_cut {
            return None;
        }
        self.sync_core_from_fields();
        let cut = self.core.cut_selection();
        self.sync_fields_from_core();
        if cut.is_some() {
            self.mark_edited();
        }
        cut
    }

    /// Pastes `text` at the caret, replacing any active selection, and
    /// returns whether the value changed.
    ///
    /// The insert honours
    /// [`Self::max_length`] (credited by the replaced selection) and is
    /// refused — without marking the field dirty — while the policy
    /// refuses paste ([`Self::read_only`] or [`Self::disabled`];
    /// masked fields may paste).
    ///
    /// Sanitizing the pasted text for the
    /// field (single-line fields strip line breaks) is the host's
    /// responsibility; this core only guarantees grapheme-safe
    /// insertion.
    pub fn paste_text(&mut self, text: &str) -> bool {
        if text.is_empty() || !self.selection_policy().can_paste {
            return false;
        }
        let before = self.value.clone();
        self.insert_str(text);
        self.value != before
    }

    /// Timed form of [`Self::paste_text`]; see [`Self::insert_str_at`].
    pub fn paste_text_at(&mut self, text: &str, now_ms: u64) -> bool {
        if text.is_empty() || !self.selection_policy().can_paste {
            return false;
        }
        let before = self.value.clone();
        self.insert_str_at(text, now_ms);
        self.value != before
    }

    /// Applies one `IME` preedit (composing update) in the unified
    /// outside-the-value model (WP-20-1/A-01): `text` becomes
    /// [`Self::ime_preedit`] and a collapsed composing range is
    /// recorded at the caret on the core (the same mirror mapping the
    /// design-crate states use).
    ///
    /// [`Self::value`] is untouched until [`Self::commit_ime`] —
    /// exactly Bevy's native `EditableText`, whose preedit is likewise
    /// excluded from its value.
    ///
    /// `_cursor` is Bevy's preedit cursor `(anchor, focus)` byte
    /// offsets inside `text`; the pub caret stays at the insertion
    /// point while composing (a caret inside the preedit has no value
    /// coordinate — visual placement inside the composition belongs to
    /// the glyph caret paint, as in Md3).
    ///
    /// An empty `text` clears the composition. Refused — without
    /// marking the field dirty — while edits are blocked; a preedit
    /// alone never marks the field edited (the commit does) and never
    /// changes the value, so this always returns `None` (the return
    /// keeps the drain's delta shape).
    pub fn apply_ime_preedit(
        &mut self,
        text: &str,
        _cursor: Option<(usize, usize)>,
    ) -> Option<TextEditingDelta> {
        if self.user_edits_blocked() {
            return None;
        }
        self.sync_core_from_fields();
        if text.is_empty() {
            self.ime_preedit = None;
            clear_ime_preedit_mirror(&mut self.core);
        } else {
            self.ime_preedit = Some(text.to_owned());
            let caret = self.core.cursor();
            set_ime_preedit_mirror(&mut self.core, caret);
        }
        self.sync_fields_from_core();
        None
    }

    /// Sets or clears the `IME` preedit mirror without touching the
    /// value (see [`Self::apply_ime_preedit`]); the entry point the
    /// native-mirror projection uses for Bevy's compose state.
    pub fn set_ime_preedit(&mut self, text: impl Into<String>) {
        let text = text.into();
        self.sync_core_from_fields();
        if text.is_empty() {
            self.ime_preedit = None;
            clear_ime_preedit_mirror(&mut self.core);
        } else {
            self.ime_preedit = Some(text);
            let caret = self.core.cursor();
            set_ime_preedit_mirror(&mut self.core, caret);
        }
        self.sync_fields_from_core();
    }

    /// Commits an `IME` composition (see [`Self::apply_ime_preedit`]):
    /// `text` is inserted at the caret — replacing any active
    /// selection — as one undo step, the preedit mirror clears, and
    /// the field is marked edited when the value actually changed.
    ///
    /// The insert honours [`Self::max_length`] credited by the
    /// replaced selection (the preedit was never in the value, so it
    /// credits nothing), so a commit can never push the value past
    /// the limit.
    ///
    /// Refused while edits are blocked. Returns the synthesised value
    /// delta.
    pub fn commit_ime(&mut self, text: &str) -> Option<TextEditingDelta> {
        if self.user_edits_blocked() {
            return None;
        }
        self.sync_core_from_fields();
        let before = self.core.value().to_owned();
        self.ime_preedit = None;
        clear_ime_preedit_mirror(&mut self.core);
        let changed = self.core.insert_str(text, self.max_length);
        self.sync_fields_from_core();
        if changed {
            self.mark_edited();
        }
        diff_text_editing_delta(&before, &self.value)
    }

    /// Timed form of [`Self::commit_ime`]; see [`Self::insert_str_at`]
    /// (the foundation `IME` drain passes the host clock,
    /// WP-27-1/TXT-07).
    pub fn commit_ime_at(&mut self, text: &str, now_ms: u64) -> Option<TextEditingDelta> {
        if self.user_edits_blocked() {
            return None;
        }
        self.sync_core_from_fields();
        let before = self.core.value().to_owned();
        self.ime_preedit = None;
        clear_ime_preedit_mirror(&mut self.core);
        let changed = self.core.insert_str_at(text, self.max_length, now_ms);
        self.sync_fields_from_core();
        if changed {
            self.mark_edited();
        }
        diff_text_editing_delta(&before, &self.value)
    }

    /// Discards the active `IME` composition: the preedit mirror and
    /// the core's composing range clear; the value and selection are
    /// untouched (the preedit was never in the value — the
    /// `Ime::Disabled`/cancel step). Does not mark the field edited
    /// and always returns `None` (no value change to describe).
    pub fn cancel_ime_composing(&mut self) -> Option<TextEditingDelta> {
        self.sync_core_from_fields();
        self.ime_preedit = None;
        clear_ime_preedit_mirror(&mut self.core);
        self.sync_fields_from_core();
        None
    }

    /// Returns the active `IME` composing range in grapheme clusters:
    /// the core's collapsed composing range at the caret while an
    /// [`Self::ime_preedit`] mirror is present (synthesised at the
    /// pub caret for mirrors written directly to the field), else
    /// `None` — the mirror mapping of
    /// [`ime_mirror_composing_range`](super::text_ime::ime_mirror_composing_range)
    /// the design-crate states share.
    #[must_use]
    pub fn composing_range(&self) -> Option<ComposingRange> {
        super::text_ime::ime_mirror_composing_range(
            &self.core,
            self.cursor_char,
            self.ime_preedit.is_some(),
        )
    }

    /// Installs a native-editor pull (value, caret, anchor in grapheme
    /// clusters, plus the projected preedit mirror) into the field and
    /// core, preserving undo history (WP-20-1/A-01).
    ///
    /// Crate-private half of the native `EditableText` mirror in
    /// `super::native_text`: the pull phase has already sanitised and
    /// limited `value` for this field's policy, so this only re-bases
    /// the core in place (`sync_from_parts_preserving_history`, which
    /// also clamps caret/anchor) and writes the pub fields back.
    ///
    /// A value change is a user edit: the field is marked edited and
    /// its [`Self::revision`] bumped (the polling stand-in for
    /// Flutter's `onChanged`); a selection/preedit-only pull bumps
    /// nothing. Returns whether the value changed.
    pub(crate) fn apply_native_pull(
        &mut self,
        value: String,
        cursor: usize,
        anchor: Option<usize>,
        preedit: Option<String>,
    ) -> bool {
        let changed = self.value != value;
        self.sync_core_from_fields();
        self.core
            .sync_from_parts_preserving_history(value, cursor, anchor);
        self.ime_preedit.clone_from(&preedit);
        if preedit.is_some() {
            let caret = self.core.cursor();
            set_ime_preedit_mirror(&mut self.core, caret);
        } else {
            clear_ime_preedit_mirror(&mut self.core);
        }
        self.sync_fields_from_core();
        if changed {
            self.mark_edited();
            self.bump_revision();
        }
        changed
    }

    /// Replaces the whole value and places the caret at the end.
    ///
    /// Delegates to the persistent core's `set_value`, so the
    /// replacement is one undoable step (recorded by the core only
    /// when the editing state actually changes) and earlier history
    /// survives.
    ///
    /// The field is marked edited only when the text itself changed,
    /// as before.
    pub fn set_value(&mut self, next: impl Into<String>) {
        let next = next.into();
        let changed = self.value != next;
        self.sync_core_from_fields();
        self.core.set_value(next);
        // A programmatic replacement ends any composition (the core
        // clears its range in `set_value`); the mirror follows.
        self.ime_preedit = None;
        self.sync_fields_from_core();
        if changed {
            self.mark_edited();
        }
    }

    /// Undoes the most recent edit, restoring value, caret, and
    /// selection anchor. Returns `false` (changing nothing beyond
    /// caret/anchor normalization from a pending field sync) when
    /// there is no undo history. A successful undo is a user edit:
    /// it marks the field dirty and touched.
    pub fn undo(&mut self) -> bool {
        self.sync_core_from_fields();
        let changed = self.core.undo();
        self.sync_fields_from_core();
        if changed {
            self.mark_edited();
        }
        changed
    }

    /// Replays the most recent undo. Returns `false` when there is
    /// nothing to redo — in particular after any new edit. A
    /// successful redo is a user edit: it marks the field dirty and
    /// touched.
    pub fn redo(&mut self) -> bool {
        self.sync_core_from_fields();
        let changed = self.core.redo();
        self.sync_fields_from_core();
        if changed {
            self.mark_edited();
        }
        changed
    }

    /// Returns `true` when [`Self::undo`] would restore a previous
    /// state.
    ///
    /// Reads the core directly without a field sync: syncing
    /// transfers the history stacks verbatim, so the answer is the
    /// same before and after the next mutator syncs — and this
    /// `&self` read cannot sync in place anyway.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.core.can_undo()
    }

    /// Returns `true` when [`Self::redo`] would replay a state
    /// previously undone. See [`Self::can_undo`] for why no sync is
    /// needed for this read.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.core.can_redo()
    }

    /// Clears the current validation message and the interaction flag.
    ///
    /// Mirrors Flutter's `_clearErrorInternal`
    /// (`widgets/form.dart:727-730`): `errorText` goes to null and
    /// `hasInteractedByUser` to false, so `OnUserInteraction` auto
    /// validation stops until the next [`Self::did_change`] — the
    /// former behaviour kept `touched`, re-arming validation
    /// immediately (found-text-input WP-3/T25).
    ///
    /// [`Self::force_error_text`] is a widget property and is
    /// retained; the next validation pass re-applies it. Bumps
    /// [`Self::revision`], like Flutter's `FormState.clearError`
    /// firing `onChanged` (`form.dart:345-350`).
    pub fn clear_error(&mut self) {
        self.error = None;
        self.touched = false;
        self.pending_announcement = None;
        self.bump_revision();
    }

    /// Returns `true` when this field currently has a validation error.
    #[must_use]
    pub const fn has_error(&self) -> bool {
        self.error.is_some()
    }

    /// Passively checks validity with `validator` without storing an error.
    ///
    /// Mirrors Flutter's `FormFieldState.isValid`: a present
    /// [`Self::force_error_text`] always makes the field invalid and the
    /// validator is not called.
    #[must_use]
    pub fn is_valid_with(&self, validator: impl Fn(&Self) -> Option<String>) -> bool {
        self.force_error_text.is_none() && validator(self).is_none()
    }

    /// Runs `validator`, stores the resulting message, and reports validity.
    ///
    /// A present [`Self::force_error_text`] overrides the validator and skips it,
    /// matching Flutter's `FormFieldState.validate`.
    pub fn validate_with(&mut self, validator: impl Fn(&Self) -> Option<String>) -> bool {
        self.validate_with_inner(validator, true)
    }

    /// Shared validation core: stores the resulting error and, for
    /// explicit calls, arms the pending announcement consumed by the
    /// foundation validation sync (found-text-input WP-28-1/TXT-09).
    /// Internal blur/group passes clear the pending slot instead
    /// because their own systems announce the first error with the
    /// same gating/delay policy.
    fn validate_with_inner(
        &mut self,
        validator: impl Fn(&Self) -> Option<String>,
        record_announcement: bool,
    ) -> bool {
        let forced = self.force_error_text.clone();
        let error = forced.map_or_else(|| validator(self), Some);
        self.error = error;
        if record_announcement {
            self.pending_announcement = self.error.clone().filter(|message| !message.is_empty());
        } else {
            self.pending_announcement = None;
        }
        !self.has_error()
    }

    /// Reads the error armed by an explicit validation pass without
    /// mutating the field (found-text-input WP-28-1/TXT-09).
    pub(crate) fn pending_announcement(&self) -> Option<&str> {
        self.pending_announcement.as_deref()
    }

    /// Takes the error armed by an explicit validation pass, if any
    /// (found-text-input WP-28-1/TXT-09).
    pub(crate) const fn take_pending_announcement(&mut self) -> Option<String> {
        self.pending_announcement.take()
    }

    /// Applies the blur-validation contract to this single field
    /// (found-text-input WP-26-3/TXT-10; the entity-component half
    /// of [`FormGroupState::validate_field_on_blur`]).
    ///
    /// Under the effective mode for `group_mode`, an
    /// [`AutovalidateMode::OnUnfocus`] blur marks the field touched
    /// and validates it with the stored [`Self::validator`] (or,
    /// without one, only a present [`Self::force_error_text`]), while
    /// any other mode only arms `touched` when the field was already
    /// edited ([`Self::dirty`]).
    ///
    /// Flutter's `wrapWithFocus` installs its unfocus validation only
    /// for `onUnfocus` (`form.dart:887-905`). Returns the resulting
    /// validity.
    pub(crate) fn validate_on_blur(&mut self, group_mode: AutovalidateMode) -> bool {
        let mode = self.effective_autovalidate_mode(group_mode);
        if mode == AutovalidateMode::OnUnfocus || self.dirty {
            self.touched = true;
        }
        if mode == AutovalidateMode::OnUnfocus {
            return match self.validator {
                Some(validator) => self.validate_with_inner(validator, false),
                None => self.validate_with_inner(|_| None, false),
            };
        }
        self.force_error_text.is_none() && !self.has_error()
    }

    /// Sets or clears the forced error text (Flutter's `forceErrorText`).
    ///
    /// The error is applied immediately; a subsequent validation pass keeps it
    /// until the forced text is cleared.
    pub fn force_error(&mut self, message: Option<impl Into<String>>) -> &mut Self {
        self.force_error_text = message.map(Into::into);
        self.error = self.force_error_text.clone();
        self.pending_announcement = None;
        self
    }

    /// Records a user-driven value change (Flutter's `FormFieldState.didChange`).
    ///
    /// Unlike [`Self::set_value`], the field is marked touched even when the
    /// value did not change. Bumps [`Self::revision`] — the polling
    /// stand-in for the `Form.onChanged` callback Flutter fires from
    /// `didChange` (`form.dart:751-757`).
    pub fn did_change(&mut self, value: impl Into<String>) {
        self.set_value(value);
        self.dirty = true;
        self.touched = true;
        self.bump_revision();
    }

    /// Restores [`Self::initial_value`] and clears the visible error
    /// and interaction flags.
    ///
    /// Mirrors Flutter's `FormFieldState.reset`
    /// (`widgets/form.dart:687-694`), which restores `initialValue`
    /// and runs `_clearErrorInternal`: the visible `errorText` clears
    /// and interaction resets, but the `forceErrorText` *widget
    /// property* survives.
    ///
    /// As a result, the next validation pass shows the forced message
    /// again (found-text-input WP-3/T25; the former behaviour deleted
    /// the forced text permanently). The reset installs a fresh
    /// editing core, so undo/redo history is cleared rather than
    /// recording the reset as an undoable edit (matching the
    /// pre-persistence behaviour, where resets discarded the transient
    /// core and its — always empty — stacks). Bumps [`Self::revision`].
    pub fn reset_to_initial(&mut self) {
        self.core = TextEditCore::with_value(self.initial_value.clone());
        self.ime_preedit = None;
        self.sync_fields_from_core();
        self.dirty = false;
        self.touched = false;
        self.error = None;
        self.pending_announcement = None;
        self.bump_revision();
    }

    /// Resets the field to its [`Self::initial_value`].
    ///
    /// The short name for [`Self::reset_to_initial`], mirroring Flutter's
    /// `FormFieldState.reset` (`widgets/form.dart` › `reset`), which restores
    /// `initialValue` rather than clearing to empty.
    pub fn reset(&mut self) {
        self.reset_to_initial();
    }

    /// Returns the text to render, replacing every grapheme cluster with
    /// a bullet when [`Self::masked`] is `true`.
    #[must_use]
    pub fn display_text(&self) -> String {
        if self.masked {
            "\u{2022}".repeat(self.char_len())
        } else {
            self.value.clone()
        }
    }

    /// Returns the masked rendering with an optional cleartext echo of
    /// the last grapheme cluster (Flutter's briefly-visible latest
    /// character in obscured fields, `widgets/editable_text.dart` ›
    /// `obscureText`): one bullet per grapheme cluster, except that
    /// with `show_latest` the final cluster renders verbatim.
    ///
    /// This helper is purely presentational and ignores
    /// [`Self::masked`]: callers decide when to echo (the design-system
    /// fields time it from their caret phase — Cupertino shows the last
    /// grapheme while `caret_phase_ms < 1500`) and keep using
    /// [`Self::display_text`] otherwise. The echo split lands on the
    /// last cluster boundary via [`truncate_graphemes`], so combining
    /// sequences and ZWJ emoji echo whole.
    #[must_use]
    pub fn masked_display_with_echo(&self, show_latest: bool) -> String {
        let count = self.char_len();
        if !show_latest || count == 0 {
            return "\u{2022}".repeat(count);
        }
        let prefix_len = truncate_graphemes(&self.value, count - 1).len();
        let mut rendered = "\u{2022}".repeat(count - 1);
        rendered.push_str(&self.value[prefix_len..]);
        rendered
    }

    /// Returns `true` when the pub fields still match the core.
    ///
    /// The core only ever holds clamped caret/anchor values, so a
    /// stale out-of-range pub index also counts as diverged.
    fn core_is_synced(&self) -> bool {
        self.core.value() == self.value
            && self.core.cursor() == self.cursor_char
            && self.core.anchor() == self.selection_anchor
    }

    /// Re-syncs the core from the pub fields when they were written
    /// directly since the last operation, carrying the recorded
    /// undo/redo stacks over to the re-based core so external writes
    /// re-base the editing state without destroying history.
    ///
    /// The re-sync runs in place through
    /// [`TextEditCore::sync_from_parts_preserving_history`] (the
    /// same path the design-system wrappers use), so besides the
    /// stacks it also keeps the core's caret affinity, composing
    /// range (clamped into the new value), and configured history
    /// cap — rebuilding a fresh core from parts would silently
    /// reset all three to their defaults.
    ///
    /// Cost: the synced check is an O(n) string comparison per
    /// operation (plus a clone only on the diverged path itself).
    /// That is accepted deliberately — it replaces the previous
    /// clone-plus-scan on *every* operation, it is not on any
    /// per-frame path, and keystrokes are user-paced.
    ///
    /// The sync clamps caret/anchor into the value's grapheme length
    /// while re-basing.
    pub(super) fn sync_core_from_fields(&mut self) {
        if self.core_is_synced() {
            return;
        }
        self.core.sync_from_parts_preserving_history(
            self.value.clone(),
            self.cursor_char,
            self.selection_anchor,
        );
    }

    /// Writes the core's editing state back into the pub fields
    /// (normalizing any stale out-of-range caret/anchor the sync
    /// clamped). Validation, masking, and interaction flags are not
    /// part of the core and stay untouched here.
    pub(super) fn sync_fields_from_core(&mut self) {
        self.core.value().clone_into(&mut self.value);
        self.cursor_char = self.core.cursor();
        self.selection_anchor = self.core.anchor();
    }

    /// Marks the field dirty and touched after a user edit.
    pub(super) const fn mark_edited(&mut self) {
        self.dirty = true;
        self.touched = true;
    }
}

/// When a [`FormGroupState`] re-runs validation, mirroring Flutter's
/// `AutovalidateMode`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AutovalidateMode {
    /// No automatic validation (`Form`'s default).
    #[default]
    Disabled,
    /// Validate on every build / pass, regardless of interaction.
    Always,
    /// Validate after any field has been edited.
    OnUserInteraction,
    /// Validate a field when it loses focus.
    OnUnfocus,
    /// Validate after interaction, but only while the form already has errors.
    OnUserInteractionIfError,
}

impl AutovalidateMode {
    /// Decides whether an automatic pass should run.
    ///
    /// `interacted` is `true` when any field was edited, `has_error` when the
    /// form currently shows an error. `onUnfocus` is driven by
    /// [`FormGroupState::validate_field_on_blur`] instead and returns `false`.
    #[must_use]
    pub const fn should_validate(self, interacted: bool, has_error: bool) -> bool {
        match self {
            Self::Disabled | Self::OnUnfocus => false,
            Self::Always => true,
            Self::OnUserInteraction => interacted,
            Self::OnUserInteractionIfError => interacted && has_error,
        }
    }
}

/// Grouped state for a set of validated form fields.
///
/// The group owns copies of its field states, so [`Self::validate_with`] can
/// write error messages in place and callers can read [`Self::first_error`]
/// afterwards. Attach the same state as a component on a form root or keep it
/// as a resource for panel-wide forms.
///
/// Validation follows Flutter's `Form` / `FormField` split: [`Self::validate_with`]
/// is an explicit submit-style pass, [`Self::validate_auto_with`] applies
/// [`Self::autovalidate_mode`], and [`Self::is_valid`] reads validity passively
/// without writing errors.
#[derive(Resource, Debug, Clone)]
pub struct FormGroupState {
    /// Fields in submission and validation order.
    pub fields: Vec<FormFieldState>,
    /// Set once the user submitted the form.
    pub submitted: bool,
    /// Result of the most recent validation pass.
    pub valid: bool,
    /// Automatic validation policy (Flutter's `autovalidateMode`).
    pub autovalidate_mode: AutovalidateMode,
    /// Pop guard for the form as a unit (Flutter's `Form.canPop`).
    pub pop_scope: PopScope,
    /// First invalid `(field id, error message)` of the last explicit
    /// validation pass, waiting for the foundation validation
    /// announcement sync (found-text-input WP-28-1/TXT-09). Private
    /// bookkeeping like the field's core/revision and excluded from
    /// equality.
    pending_announcement: Option<(String, String)>,
}

impl PartialEq for FormGroupState {
    fn eq(&self, other: &Self) -> bool {
        self.fields == other.fields
            && self.submitted == other.submitted
            && self.valid == other.valid
            && self.autovalidate_mode == other.autovalidate_mode
            && self.pop_scope == other.pop_scope
    }
}

impl Eq for FormGroupState {}

impl FormGroupState {
    /// Creates a group from the given fields, treating existing errors as the
    /// initial validity state.
    ///
    /// A field whose [`FormFieldState::force_error_text`] is set starts
    /// with that text as its visible error, mirroring Flutter's
    /// `initState` seeding `_errorText` from `widget.forceErrorText`
    /// (`widgets/form.dart:793`; found-text-input WP-3/T25, re-audit
    /// TXT-08).
    ///
    /// A forced field therefore makes the group initially invalid
    /// even when a host wrote the pub field directly instead of going
    /// through [`FormFieldState::force_error`].
    #[must_use]
    pub fn new(fields: impl Into<Vec<FormFieldState>>) -> Self {
        let mut fields = fields.into();
        for field in &mut fields {
            if let Some(forced) = &field.force_error_text {
                field.error = Some(forced.clone());
            }
        }
        let valid = fields.iter().all(|field| field.error.is_none());
        Self {
            fields,
            submitted: false,
            valid,
            autovalidate_mode: AutovalidateMode::Disabled,
            pop_scope: PopScope::default(),
            pending_announcement: None,
        }
    }

    /// Returns the group's monotone change counter: the sum of the
    /// per-field [`FormFieldState::revision`] counters.
    ///
    /// This is the polling stand-in for Flutter's `Form.onChanged`
    /// (`widgets/form.dart:251-252`): it rises whenever any field
    /// reports a change through [`FormFieldState::did_change`]
    /// (including via [`Self::did_change`]), [`FormGroupState::reset`],
    /// [`Self::clear_errors`], or [`Self::clear_all`].
    ///
    /// It is a sum over the current field set, so adding or removing
    /// fields shifts it; poll it with a stable field set, as hosts do
    /// with a mounted `Form`. Validation passes never bump it,
    /// matching Flutter, where `validate()` rebuilds without calling
    /// `onChanged`.
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.fields
            .iter()
            .fold(0_u64, |acc, field| acc.wrapping_add(field.revision()))
    }

    /// Records a user-driven change on the field `id` (Flutter's
    /// `FormFieldState.didChange` routed through the group, which is
    /// what fires `Form.onChanged` in Flutter).
    ///
    /// Delegates to [`FormFieldState::did_change`] — bumping both the
    /// field counter and, through it, [`Self::revision`] — and returns
    /// `false` without changing anything when no field carries `id`.
    pub fn did_change(&mut self, id: &str, value: impl Into<String>) -> bool {
        self.field_mut(id).is_some_and(|field| {
            field.did_change(value);
            true
        })
    }

    /// Sets the automatic validation policy.
    #[must_use]
    pub const fn with_autovalidate(mut self, mode: AutovalidateMode) -> Self {
        self.autovalidate_mode = mode;
        self
    }

    /// Sets whether the form may be popped as a unit (Flutter's `Form.canPop`).
    #[must_use]
    pub const fn with_can_pop(mut self, can_pop: bool) -> Self {
        self.pop_scope.can_pop = can_pop;
        self
    }

    /// Returns whether the form currently allows a pop.
    #[must_use]
    pub const fn can_pop(&self) -> bool {
        self.pop_scope.can_pop
    }

    /// Returns the field with `id`, if present.
    #[must_use]
    pub fn field(&self, id: &str) -> Option<&FormFieldState> {
        self.fields.iter().find(|field| field.id == id)
    }

    /// Returns a mutable field with `id`, if present.
    #[must_use]
    pub fn field_mut(&mut self, id: &str) -> Option<&mut FormFieldState> {
        self.fields.iter_mut().find(|field| field.id == id)
    }

    /// Returns `true` when any field was edited since the last reset.
    #[must_use]
    pub fn any_touched(&self) -> bool {
        self.fields.iter().any(|field| field.touched)
    }

    /// Returns `true` when any field currently holds a validation error.
    #[must_use]
    pub fn has_error(&self) -> bool {
        self.fields.iter().any(FormFieldState::has_error)
    }

    /// Passively checks whether every field validates, without storing errors.
    #[must_use]
    pub fn is_valid(&self, validator: impl Fn(&FormFieldState) -> Option<String>) -> bool {
        self.fields
            .iter()
            .all(|field| field.is_valid_with(&validator))
    }

    /// One validation pass over the fields; the shared core of the
    /// explicit and automatic entry points (found-text-input WP-3/T25).
    ///
    /// `submit` marks the form [`submitted`](Self::submitted): the
    /// explicit gesture (`FormState.validate` sets its
    /// interacted-by-user flag, `form.dart:360-363`), never an
    /// automatic build-time pass, which in Flutter only re-runs the
    /// field validators (`form.dart:280-294`).
    ///
    /// `auto` applies the automatic gates per field: a disabled field
    /// ([`FormFieldState::is_enabled`] `false`) is skipped entirely —
    /// Flutter's field build validates only `enabled` fields
    /// (`form.dart:598-601,910`) — and each field's effective mode
    /// ([`FormFieldState::effective_autovalidate_mode`]) must allow
    /// the pass under the pre-pass any-touched / has-error snapshot.
    ///
    /// Explicit passes validate every field, disabled ones included,
    /// exactly like `FormState.validate` calling `field.validate()`
    /// unconditionally (`form.dart:389-394`).
    ///
    /// Fields with a forced error keep it and skip `validator`.
    /// Returns the ids of the fields this pass left invalid, in field
    /// order. Updates [`Self::valid`] to "no field shows an error"
    /// (skipped fields keep whatever error they already showed).
    fn validate_inner(
        &mut self,
        validator: &impl Fn(&FormFieldState) -> Option<String>,
        submit: bool,
        auto: bool,
    ) -> Vec<String> {
        if submit {
            self.submitted = true;
        }
        let interacted = self.any_touched();
        let had_error = self.has_error();
        let group_mode = self.autovalidate_mode;
        let mut invalid = Vec::new();
        let mut first_error: Option<(String, String)> = None;
        for field in &mut self.fields {
            if auto
                && (!field.is_enabled()
                    || !field
                        .effective_autovalidate_mode(group_mode)
                        .should_validate(interacted, had_error))
            {
                continue;
            }
            let forced = field.force_error_text.clone();
            let error = forced.map_or_else(|| validator(field), Some);
            if let Some(message) = &error {
                invalid.push(field.id.clone());
                if first_error.is_none() && !message.is_empty() {
                    first_error = Some((field.id.clone(), message.clone()));
                }
            }
            field.error = error;
        }
        if submit {
            // Explicit validate/validateGranularly arms the first
            // invalid message for the announcement sync
            // (`widgets/form.dart:395-431`, WP-28-1/TXT-09); automatic
            // passes leave announcement to the field syncs.
            self.pending_announcement = first_error;
        }
        self.valid = self.fields.iter().all(|field| field.error.is_none());
        invalid
    }

    /// Whether an explicit validation pass armed an announcement
    /// (found-text-input WP-28-1/TXT-09), readable without mutating
    /// the group.
    pub(crate) const fn has_pending_announcement(&self) -> bool {
        self.pending_announcement.is_some()
    }

    /// Takes the first invalid `(field id, message)` armed by the last
    /// explicit validation pass, if any (found-text-input
    /// WP-28-1/TXT-09).
    pub(crate) const fn take_pending_announcement(&mut self) -> Option<(String, String)> {
        self.pending_announcement.take()
    }

    /// Validates every field with `validator`, storing the returned messages
    /// and updating [`Self::valid`].
    ///
    /// Marks the form [`submitted`](Self::submitted) — an explicit validation
    /// pass is the submit gesture (Flutter's `FormState.validate` sets its
    /// interacted-by-user flag the same way).
    ///
    /// Fields with a forced error keep it and skip `validator`. Returns `true`
    /// when no field produced an error.
    pub fn validate_with(&mut self, validator: impl Fn(&FormFieldState) -> Option<String>) -> bool {
        self.validate_inner(&validator, true, false).is_empty()
    }

    /// Validates every field explicitly and returns the ids of the
    /// invalid ones, in field order (Flutter's
    /// `FormState.validateGranularly`, `form.dart:376-382`, mapped to
    /// field ids because this group owns plain state copies, not
    /// `FormFieldState` objects; found-text-input WP-3/M06).
    ///
    /// Like [`Self::validate_with`] it marks the form
    /// [`submitted`](Self::submitted) and validates disabled fields;
    /// the difference is only the return value, for hosts that want
    /// to highlight exactly the failing fields.
    pub fn validate_granularly(
        &mut self,
        validator: impl Fn(&FormFieldState) -> Option<String>,
    ) -> Vec<String> {
        self.validate_inner(&validator, true, false)
    }

    /// Applies the automatic-validation policy and validates the
    /// fields it allows.
    ///
    /// The pass runs when at least one enabled field's effective mode
    /// ([`FormFieldState::effective_autovalidate_mode`]) allows it
    /// under the current any-touched / has-error state; it never
    /// marks the form [`submitted`](Self::submitted) (found-text-input
    /// WP-3/T25) and it skips disabled fields, whose visible error is
    /// left untouched.
    ///
    /// Returns `Some(valid)` when a pass ran, `None` when the policy
    /// skipped it entirely — mirroring Flutter's build-time
    /// `FormState` validation switch (`form.dart:280-294`).
    pub fn validate_auto_with(
        &mut self,
        validator: impl Fn(&FormFieldState) -> Option<String>,
    ) -> Option<bool> {
        let interacted = self.any_touched();
        let had_error = self.has_error();
        let group_mode = self.autovalidate_mode;
        // An empty group has no field to make eligible; it still runs
        // (and trivially passes) when the group mode allows a pass,
        // as the former unconditional pass did.
        let eligible = (self.fields.is_empty()
            && group_mode.should_validate(interacted, had_error))
            || self.fields.iter().any(|field| {
                field.is_enabled()
                    && field
                        .effective_autovalidate_mode(group_mode)
                        .should_validate(interacted, had_error)
            });
        if !eligible {
            return None;
        }
        let _ = self.validate_inner(&validator, false, true);
        Some(self.valid)
    }

    /// Validates one field when it loses focus, honoring
    /// [`AutovalidateMode::OnUnfocus`] — the field's effective mode,
    /// so a per-field `OnUnfocus` override also validates on blur.
    ///
    /// Blur marks the field touched only under effective `OnUnfocus`,
    /// or when the field was already edited
    /// ([`FormFieldState::dirty`]): Flutter installs its unfocus
    /// validation only for `onUnfocus` and otherwise arms interaction
    /// through edits (`didChange`), so a blur without an edit must not
    /// arm a later [`Self::validate_auto_with`] pass in other modes.
    ///
    /// Reports the current validity either way.
    pub fn validate_field_on_blur(
        &mut self,
        id: &str,
        validator: impl Fn(&FormFieldState) -> Option<String>,
    ) -> bool {
        let group_mode = self.autovalidate_mode;
        if let Some(field) = self.fields.iter_mut().find(|field| field.id == id) {
            let mode = field.effective_autovalidate_mode(group_mode);
            if mode == AutovalidateMode::OnUnfocus || field.dirty {
                field.touched = true;
            }
            if mode == AutovalidateMode::OnUnfocus {
                let _ = field.validate_with_inner(validator, false);
            }
        }
        self.valid = self.fields.iter().all(|field| field.error.is_none());
        self.valid
    }

    /// Invokes `save` with every field, mirroring Flutter's `FormState.save`.
    pub fn save_with(&self, mut save: impl FnMut(&FormFieldState)) {
        for field in &self.fields {
            save(field);
        }
    }

    /// Returns the first field error message, if any.
    #[must_use]
    pub fn first_error(&self) -> Option<&str> {
        self.fields.iter().find_map(|field| field.error.as_deref())
    }

    /// Clears the visible error and interaction flag on every field.
    ///
    /// Mirrors Flutter's `FormState.clearError`
    /// (`widgets/form.dart:345-350`), which runs `_clearErrorInternal`
    /// per field: `errorText` clears and `hasInteractedByUser` resets
    /// (so `OnUserInteraction` auto validation stops), while values
    /// and the `forceErrorText` widget property survive.
    ///
    /// The next validation pass re-applies a forced message
    /// (found-text-input WP-3/T25). Bumps each field's revision, which
    /// is what fires `onChanged` in Flutter after a form-wide clear.
    pub fn clear_errors(&mut self) {
        for field in &mut self.fields {
            field.clear_error();
        }
        self.pending_announcement = None;
        self.valid = true;
    }

    /// Clears values, errors, and interaction flags on every field, regardless
    /// of each field's initial value.
    ///
    /// Each field also gets a fresh empty editing core, so — like
    /// [`FormFieldState::reset_to_initial`] — clearing discards undo/redo
    /// history instead of making it undoable. This was [`Self::reset`]'s
    /// behaviour before WP-12; Flutter's `FormState.reset` restores initial
    /// values instead, so emptying now lives under this explicit name.
    ///
    /// Unlike [`Self::clear_errors`], this wipe also drops each field's
    /// forced error text. Bumps each field's revision.
    pub fn clear_all(&mut self) {
        for field in &mut self.fields {
            field.value.clear();
            field.cursor_char = 0;
            field.selection_anchor = None;
            field.core = TextEditCore::default();
            field.dirty = false;
            field.touched = false;
            field.error = None;
            field.pending_announcement = None;
            field.force_error_text = None;
            field.bump_revision();
        }
        self.submitted = false;
        self.pending_announcement = None;
        self.valid = true;
    }

    /// Restores every field to its initial value (Flutter's `FormState.reset`).
    ///
    /// Clears [`submitted`](Self::submitted) and recomputes validity from the
    /// restored fields. For emptying every field instead, see
    /// [`Self::clear_all`].
    pub fn reset_to_initial(&mut self) {
        for field in &mut self.fields {
            field.reset_to_initial();
        }
        self.submitted = false;
        self.pending_announcement = None;
        self.valid = self.fields.iter().all(|field| field.error.is_none());
    }

    /// Restores every field to its initial value.
    ///
    /// The short name for [`Self::reset_to_initial`], mirroring Flutter's
    /// `FormState.reset` (`widgets/form.dart`: every field goes back to its
    /// `initialValue`).
    ///
    /// **Behaviour change (WP-12):** `reset()` used to empty
    /// every field; use [`Self::clear_all`] for that.
    pub fn reset(&mut self) {
        self.reset_to_initial();
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::assert_is_empty)]
mod tests {
    use super::{AutovalidateMode, FormFieldState, FormGroupState};

    /// Family emoji: four emoji joined by ZWJ (U+200D), one grapheme
    /// cluster spanning 25 bytes and 7 scalar values.
    const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";

    #[test]
    fn char_len_counts_grapheme_clusters() {
        let field = FormFieldState::new("name", "").with_value("e\u{301}x");
        assert_eq!(field.char_len(), 2);
        assert_eq!(field.cursor_char, 2);
        let family = FormFieldState::new("name", "").with_value(FAMILY);
        assert_eq!(family.char_len(), 1);
        assert_eq!(family.cursor_char, 1);
    }

    #[test]
    fn backspace_deletes_whole_combining_and_zwj_clusters() {
        let mut field = FormFieldState::new("name", "").with_value("e\u{301}x");
        field.backspace();
        assert_eq!(field.value, "e\u{301}");
        assert_eq!(field.cursor_char, 1);
        field.backspace();
        assert_eq!(field.value, "");
        assert_eq!(field.cursor_char, 0);
        field.backspace();
        assert_eq!(field.value, "");

        let mut family = FormFieldState::new("name", "").with_value(format!("{FAMILY}x"));
        assert_eq!(family.cursor_char, 2);
        family.backspace();
        assert_eq!(family.value, FAMILY);
        family.backspace();
        assert_eq!(family.value, "");
        assert_eq!(family.cursor_char, 0);
    }

    #[test]
    fn delete_forward_deletes_cluster_after_caret() {
        let mut field = FormFieldState::new("name", "").with_value("e\u{301}x");
        field.cursor_char = 0;
        field.delete_forward();
        assert_eq!(field.value, "x");
        assert_eq!(field.cursor_char, 0);
        field.delete_forward();
        assert_eq!(field.value, "");
        field.delete_forward();
        assert_eq!(field.value, "");
    }

    #[test]
    fn movement_steps_by_grapheme_and_selection_snaps_to_clusters() {
        let mut field = FormFieldState::new("name", "").with_value("e\u{301}x");
        field.move_left(false);
        assert_eq!(field.cursor_char, 1);
        field.move_right(false);
        assert_eq!(field.cursor_char, 2);
        field.move_left(true);
        assert_eq!(field.cursor_char, 1);
        assert_eq!(field.selected_text(), Some("x"));
        field.move_left(true);
        assert_eq!(field.cursor_char, 0);
        assert_eq!(field.selected_text(), Some("e\u{301}x"));
        field.move_right(false);
        assert_eq!(field.cursor_char, 2);
        assert_eq!(field.selected_text(), None);
    }

    #[test]
    fn masked_display_counts_grapheme_clusters() {
        let field = FormFieldState::new("pass", "")
            .masked(true)
            .with_value(format!("{FAMILY}ab"));
        assert_eq!(field.display_text(), "\u{2022}\u{2022}\u{2022}");
        let combining = FormFieldState::new("pass", "")
            .masked(true)
            .with_value("e\u{301}x");
        assert_eq!(combining.display_text(), "\u{2022}\u{2022}");
    }

    #[test]
    fn insert_advances_caret_by_graphemes_of_result() {
        let mut field = FormFieldState::new("name", "").with_value("e");
        field.insert_str("\u{301}");
        assert_eq!(field.value, "e\u{301}");
        assert_eq!(field.cursor_char, 1);
        assert_eq!(field.char_len(), 1);

        let mut empty = FormFieldState::new("name", "");
        empty.insert_str(FAMILY);
        assert_eq!(empty.value, FAMILY);
        assert_eq!(empty.cursor_char, 1);

        let mut replaced = FormFieldState::new("name", "").with_value("e\u{301}x");
        replaced.select_all();
        assert_eq!(replaced.selected_text(), Some("e\u{301}x"));
        replaced.insert_str(FAMILY);
        assert_eq!(replaced.value, FAMILY);
        assert_eq!(replaced.cursor_char, 1);
    }

    #[test]
    fn selection_backspace_deletes_selected_clusters() {
        let mut field = FormFieldState::new("name", "").with_value("e\u{301}x");
        field.move_left(true);
        assert_eq!(field.selected_text(), Some("x"));
        field.backspace();
        assert_eq!(field.value, "e\u{301}");
        assert_eq!(field.cursor_char, 1);
        assert_eq!(field.selected_text(), None);
    }

    #[test]
    fn undo_redo_span_operations_on_the_persistent_core() {
        let mut field = FormFieldState::new("name", "").with_value("ab");
        assert!(!field.can_undo() && !field.can_redo());
        assert!(!field.undo() && !field.redo());

        field.insert_char('c');
        assert_eq!(field.value, "abc");
        assert!(field.can_undo());
        assert!(!field.can_redo());

        assert!(field.undo());
        assert_eq!(field.value, "ab");
        assert_eq!(field.cursor_char, 2);
        assert!(field.can_redo());

        assert!(field.redo());
        assert_eq!(field.value, "abc");
        assert_eq!(field.cursor_char, 3);
        assert!(!field.can_redo());

        // A fresh edit after undo invalidates redo.
        assert!(field.undo());
        field.insert_char('z');
        assert_eq!(field.value, "abz");
        assert!(!field.can_redo());
    }

    #[test]
    fn external_field_writes_preserve_history_and_reads_delegate() {
        let mut field = FormFieldState::new("name", "").with_value("ab");
        field.insert_char('c');
        field.insert_char('d');
        assert_eq!(field.value, "abcd");

        // Direct pub writes diverge fields from the core: &self
        // reads must still resolve against the written fields.
        field.value = "e\u{301}x".to_owned();
        field.cursor_char = 2;
        field.selection_anchor = Some(0);
        assert_eq!(field.selection_range(), Some((0, 2)));
        assert_eq!(field.selected_text(), Some("e\u{301}x"));
        assert_eq!(field.char_len(), 2);
        assert!(field.can_undo(), "history survives diverged fields");

        // The next mutator syncs the core from the fields, keeping
        // the stacks: backspace deletes the selection, the first
        // undo restores the synced external state, and the second
        // undo reaches the snapshot recorded before the grouped
        // `c`/`d` typing burst (one coalesced undo step).
        field.backspace();
        assert_eq!(field.value, "");
        assert!(field.undo());
        assert_eq!(field.value, "e\u{301}x");
        assert_eq!(field.selection_anchor, Some(0));
        assert_eq!(field.selected_text(), Some("e\u{301}x"));
        assert!(field.undo());
        assert_eq!(field.value, "ab");
        assert_eq!(field.cursor_char, 2);
    }

    #[test]
    fn timed_insert_and_backspace_split_the_burst_after_500ms() {
        // WP-27-1/TXT-07: the bare field's `*_at` forms feed the
        // core's 500 ms window (Flutter `undo_history.dart:105`) —
        // a pause splits typing and backspace bursts into separate
        // undo steps, and the plain forms stay timeless.
        let mut field = FormFieldState::new("name", "");
        field.insert_char_at('a', 0);
        field.insert_char_at('b', 100);
        field.insert_char_at('c', 700);
        assert_eq!(field.value, "abc");
        assert!(field.undo());
        assert_eq!(field.value, "ab", "the post-pause insert is its own step");
        assert!(field.undo());
        assert_eq!(field.value, "", "the in-window burst is one step");
        assert!(!field.undo());

        let mut field = FormFieldState::new("name", "").with_value("abcd");
        field.backspace_at(0);
        field.backspace_at(100);
        field.backspace_at(700);
        assert_eq!(field.value, "a");
        assert!(field.undo());
        assert_eq!(field.value, "ab");
        assert!(field.undo());
        assert_eq!(field.value, "abcd");
        assert!(!field.undo());

        // Plain forms remain the timeless compatibility path.
        let mut field = FormFieldState::new("name", "");
        field.insert_char('a');
        field.insert_char('b');
        field.insert_char('c');
        assert!(field.undo());
        assert_eq!(field.value, "", "plain inserts burst into one step");
    }

    #[test]
    fn external_field_writes_keep_affinity_composing_and_history_limit() {
        use crate::text_edit::{ComposingRange, TextAffinity};

        let mut field = FormFieldState::new("name", "").with_value("abcd");
        field.core.set_history_limit(7);
        field.core.set_affinity(TextAffinity::Upstream);
        field.core.set_composing_range(1, 3);

        // Direct pub writes diverge fields from the core; the next
        // mutator re-syncs in place, so the affinity, the composing
        // range (mapped through the selection delete: 1..3 overlaps
        // the deleted 0..2 and collapses to 0..1), and the
        // configured cap all survive instead of resetting to the
        // defaults a rebuilt core would carry.
        field.value = "wxyz".to_owned();
        field.cursor_char = 2;
        field.selection_anchor = Some(0);
        field.backspace();
        assert_eq!(field.value, "yz");
        assert_eq!(field.core.affinity(), TextAffinity::Upstream);
        assert_eq!(field.core.history_limit(), 7);
        assert_eq!(
            field.core.composing_range(),
            Some(ComposingRange::new(0, 1)),
            "the composing range maps through the synced selection delete"
        );
    }

    #[test]
    fn set_value_is_undoable_but_reset_clears_history() {
        let mut field = FormFieldState::new("name", "").with_value("ab");
        field.set_value("cd");
        assert_eq!(field.value, "cd");
        assert!(field.can_undo(), "set_value records one core step");
        assert!(field.undo());
        assert_eq!(field.value, "ab");

        field.insert_char('c');
        assert!(field.can_undo());
        field.reset_to_initial();
        assert_eq!(field.value, "ab");
        assert_eq!(field.initial_value, "ab");
        assert!(!field.can_undo() && !field.can_redo(), "reset is fresh");
        assert!(!field.undo());
    }

    #[test]
    fn ime_preedit_lives_outside_the_value_until_commit() {
        use crate::input::TextEditingDelta;
        use crate::text_edit::ComposingRange;
        // WP-20-1/A-01 unified model (Bevy `EditableText`): a preedit
        // mirrors outside the value with a collapsed composing range
        // at the caret; only the commit lands in the value, as one
        // undoable insertion marked edited.
        let mut field = FormFieldState::new("name", "").with_value("ab");
        assert_eq!(field.apply_ime_preedit("にほ", None), None);
        assert_eq!(field.value, "ab", "the preedit is not materialised");
        assert_eq!(field.ime_preedit.as_deref(), Some("にほ"));
        assert_eq!(field.cursor_char, 2);
        assert_eq!(
            field.composing_range(),
            Some(ComposingRange::new(2, 2)),
            "collapsed mirror range at the caret"
        );
        assert!(
            !field.dirty && !field.can_undo(),
            "a preedit alone edits nothing"
        );

        // A freshened preedit replaces the mirror, still value-free.
        assert_eq!(field.apply_ime_preedit("日本", None), None);
        assert_eq!(field.ime_preedit.as_deref(), Some("日本"));
        assert_eq!(field.value, "ab");

        let delta = field.commit_ime("日本");
        assert_eq!(field.value, "ab日本");
        assert_eq!(field.ime_preedit, None);
        assert_eq!(field.composing_range(), None);
        assert_eq!(field.cursor_char, 4);
        assert!(field.dirty && field.touched, "the commit is the user edit");
        assert_eq!(
            delta,
            Some(TextEditingDelta::Insert {
                start: 2,
                text: "日本".to_owned(),
            })
        );
        assert!(field.undo(), "the commit recorded its undo step");
        assert_eq!(field.value, "ab");

        // Cancel discards the mirror without touching the value.
        let _ = field.apply_ime_preedit("に", None);
        assert_eq!(field.cancel_ime_composing(), None);
        assert_eq!(field.value, "ab");
        assert_eq!(field.ime_preedit, None);
        assert_eq!(field.composing_range(), None);
    }

    #[test]
    fn max_length_truncates_inserts_with_selection_credit() {
        // Full budget: the insert is a no-op and marks nothing.
        let mut field = FormFieldState::new("name", "").with_value("abc");
        field.max_length = Some(3);
        field.insert_str("def");
        assert_eq!(field.value, "abc");
        assert!(!field.dirty && !field.touched);

        // Partial budget: truncated to the remaining clusters.
        let mut field = FormFieldState::new("name", "").with_value("abc");
        field.max_length = Some(4);
        field.insert_str("def");
        assert_eq!(field.value, "abcd");
        assert!(field.dirty);

        // Selection credit: replacing "abc" frees all three clusters.
        let mut field = FormFieldState::new("name", "").with_value("abc");
        field.max_length = Some(3);
        field.select_all();
        field.insert_str("de");
        assert_eq!(field.value, "de");
        assert_eq!(field.cursor_char, 2);

        // The builder form sets the same budget.
        let built = FormFieldState::new("name", "").max_length(Some(2));
        assert_eq!(built.max_length, Some(2));
    }

    #[test]
    fn read_only_and_disabled_refuse_user_edits_but_not_programmatic_paths() {
        for blocked in [
            FormFieldState::new("name", "").read_only(true),
            FormFieldState::new("name", "").disabled(true),
        ] {
            let mut field = blocked.with_value("ab\ncd");
            field.insert_str("x");
            field.insert_char('x');
            field.backspace();
            field.delete_forward();
            field.delete_to_word_boundary(false);
            field.delete_to_line_break(true);
            field.delete_selection();
            assert_eq!(field.value, "ab\ncd", "every user edit refused");
            assert!(!field.dirty && !field.touched, "refusals mark nothing");
            assert!(!field.can_undo(), "refusals record no history");

            // Movement and selection still work.
            field.move_home();
            assert_eq!(field.cursor_char, 0);
            field.move_to_line_break(true, false);
            assert_eq!(field.cursor_char, 3);
            field.select_all();
            assert_eq!(field.selected_text(), Some("ab\ncd"));

            // Programmatic paths still apply (MD3 read_only contract).
            field.set_value("zz");
            assert_eq!(field.value, "zz");
            assert!(field.dirty, "set_value is a real change");
            field.did_change("qy");
            assert_eq!(field.value, "qy");
            assert!(field.dirty && field.touched);
        }
    }

    #[test]
    fn word_line_and_home_end_wrappers_sync_the_pub_fields() {
        // Graphemes: a b \n c d ' ' e f (8).
        let mut field = FormFieldState::new("name", "").with_value("ab\ncd ef");
        field.move_word_left(false);
        assert_eq!(field.cursor_char, 6, "start of `ef`");
        assert_eq!(field.selection_anchor, None);
        field.move_word_left(true);
        assert_eq!(field.selection_anchor, Some(6));
        assert_eq!(field.selected_text(), Some("cd "));
        assert_eq!(
            field.selection_direction(),
            Some(crate::text_edit::SelectionDirection::Backward)
        );
        field.move_home();
        assert_eq!((field.cursor_char, field.selection_anchor), (0, None));
        field.extend_end();
        assert_eq!(field.selected_text(), Some("ab\ncd ef"));
        field.move_end();
        assert_eq!((field.cursor_char, field.selection_anchor), (8, None));
        field.move_to_line_break(false, false);
        assert_eq!(field.cursor_char, 3, "start of the second paragraph");

        // Delete wrappers go through the same field sync and marking.
        field.delete_to_line_break(false);
        assert_eq!(field.value, "ab\ncd ef", "at the paragraph start: no-op");
        assert!(!field.dirty, "a no-op delete marks nothing");
        field.delete_to_word_boundary(true);
        assert_eq!(field.value, "ab\n ef", "only `cd` up to its word end");
        assert_eq!(field.cursor_char, 3);
        assert!(field.dirty && field.touched);
        field.delete_to_line_break(true);
        assert_eq!(field.value, "ab\n", "through the paragraph terminator");
        assert_eq!(field.cursor_char, 3);
    }

    #[test]
    fn copy_cut_paste_selection_round_trip() {
        let mut field = FormFieldState::new("name", "").with_value("hello world");
        // No selection: copy is empty, cut is None, nothing changes.
        assert_eq!(field.copy_selection(), "");
        assert_eq!(field.cut_selection(), None);
        assert_eq!(field.value, "hello world");
        assert!(!field.dirty);

        // Select " world" (caret at end, extend left six clusters).
        for _ in 0..6 {
            field.move_left(true);
        }
        assert_eq!(field.selected_text(), Some(" world"));
        assert_eq!(field.copy_selection(), " world");
        assert_eq!(field.value, "hello world", "copy never mutates");
        assert!(!field.dirty, "copy marks nothing");

        // Paste replaces the selection as one edit.
        assert!(field.paste_text(" there"));
        assert_eq!(field.value, "hello there");
        assert_eq!(field.cursor_char, 11);
        assert!(field.dirty && field.touched);
        assert!(!field.paste_text(""), "empty paste is a refused no-op");

        // Cut returns the text, deletes it, and stays one undo step.
        field.select_all();
        assert_eq!(field.cut_selection(), Some("hello there".to_owned()));
        assert_eq!(field.value, "");
        assert!(field.undo());
        assert_eq!(field.value, "hello there");
    }

    // Found-text-input WP-3/T24 (Flutter `editable_text.dart:2819-2893`):
    // copy refuses only masked fields — read-only and disabled fields
    // may still copy — while cut and paste stay edit-gated.
    #[test]
    fn clipboard_ops_follow_the_selection_policy_and_honour_max_length() {
        for blocked in [
            FormFieldState::new("name", "").read_only(true),
            FormFieldState::new("name", "").disabled(true),
        ] {
            let mut field = blocked.with_value("secret");
            field.select_all();
            assert_eq!(
                field.copy_selection(),
                "secret",
                "read-only/disabled fields may copy (Flutter copySelection)"
            );
            assert!(field.can_copy());
            assert!(!field.can_cut());
            assert!(!field.can_paste());
            assert_eq!(field.cut_selection(), None, "blocked cut refuses");
            assert!(!field.paste_text("x"), "blocked paste refuses");
            assert_eq!(field.value, "secret");
            assert!(!field.dirty && !field.touched);
        }

        // Masked (obscured) fields never hand cleartext to the clipboard,
        // but still accept a paste like typed input.
        let mut masked = FormFieldState::new("pass", "")
            .masked(true)
            .with_value("secret");
        masked.select_all();
        assert_eq!(masked.copy_selection(), "");
        assert_eq!(masked.cut_selection(), None);
        assert!(masked.paste_text("x"));
        assert_eq!(masked.value, "x");
        assert_eq!(masked.display_text(), "\u{2022}");

        // Paste respects max_length with selection credit, like insert.
        let mut limited = FormFieldState::new("name", "")
            .max_length(Some(5))
            .with_value("abc");
        assert!(limited.paste_text("defgh"));
        assert_eq!(limited.value, "abcde");
        limited.select_all();
        assert!(limited.paste_text("xy"));
        assert_eq!(limited.value, "xy");
    }

    #[test]
    fn masked_display_with_echo_reveals_only_the_last_grapheme() {
        let field = FormFieldState::new("pass", "")
            .masked(true)
            .with_value("abc");
        assert_eq!(
            field.masked_display_with_echo(false),
            "\u{2022}\u{2022}\u{2022}"
        );
        assert_eq!(field.masked_display_with_echo(true), "\u{2022}\u{2022}c");
        // display_text is unchanged: echo timing is the caller's call.
        assert_eq!(field.display_text(), "\u{2022}\u{2022}\u{2022}");

        let empty = FormFieldState::new("pass", "").masked(true);
        assert_eq!(empty.masked_display_with_echo(true), "");

        let single = FormFieldState::new("pass", "").masked(true).with_value("x");
        assert_eq!(single.masked_display_with_echo(true), "x");

        // The echo split is grapheme-safe: a combining sequence and a
        // ZWJ family each echo whole, never split.
        let combining = FormFieldState::new("pass", "")
            .masked(true)
            .with_value("a e\u{301}");
        assert_eq!(
            combining.masked_display_with_echo(true),
            "\u{2022}\u{2022}e\u{301}"
        );
        let family = FormFieldState::new("pass", "")
            .masked(true)
            .with_value(format!("x{FAMILY}"));
        assert_eq!(
            family.masked_display_with_echo(true),
            format!("\u{2022}{FAMILY}")
        );
    }

    #[test]
    fn secure_word_selection_and_moves_use_document_boundaries() {
        let mut field = FormFieldState::new("name", "").with_value("hello world");
        field.select_word_at(7, false);
        assert_eq!(field.selected_text(), Some("world"));
        assert_eq!(field.selection_anchor, Some(6));
        assert_eq!(field.cursor_char, 11);

        // Obscured: word selection is document-wide from any position.
        field.select_word_at(7, true);
        assert_eq!(field.selected_text(), Some("hello world"));
        assert_eq!(field.selection_anchor, Some(0));

        // Obscured word moves jump to the document edges.
        field.move_word_left_secure(false);
        assert_eq!((field.cursor_char, field.selection_anchor), (0, None));
        field.cursor_char = 5;
        field.move_word_right_secure(true);
        assert_eq!((field.cursor_char, field.selection_anchor), (11, Some(5)));
    }

    #[test]
    fn masked_field_word_ops_ride_the_document_boundary() {
        // WP-26-3/TXT-26: the plain word vocabulary on a masked
        // field is the secure vocabulary (`editable_text.dart:5572-5573`).
        let mut field = FormFieldState::new("pass", "")
            .masked(true)
            .with_value("one two three");
        field.cursor_char = 5;
        field.move_word_left(false);
        assert_eq!(field.cursor_char, 0, "masked word-left goes to the start");
        field.cursor_char = 5;
        field.move_word_right(true);
        assert_eq!(
            (field.cursor_char, field.selection_anchor),
            (13, Some(5)),
            "masked word-right extends to the document end"
        );
        field.set_selection(5, 5);
        field.delete_to_word_boundary(false);
        assert_eq!(field.value, "wo three");
        assert_eq!(field.cursor_char, 0);

        // The explicit secure delete matches on an unmasked field,
        // and read-only still refuses it.
        let mut plain = FormFieldState::new("pass", "").with_value("one two three");
        plain.cursor_char = 5;
        plain.delete_to_word_boundary_secure(true);
        assert_eq!(plain.value, "one t");
        plain.read_only = true;
        plain.cursor_char = 5;
        plain.delete_to_word_boundary_secure(false);
        assert_eq!(plain.value, "one t", "read-only refuses the delete");
    }

    // Found-text-input WP-3/T24 matrix (Flutter
    // `editable_text.dart:960-981,2701-2723,2819-2893`): copy refuses
    // only masked, cut is editable-only, paste refuses read-only /
    // disabled, and selection/select-all vanish only for
    // read-only + masked.
    #[test]
    fn selection_policy_matrix_on_the_field() {
        // (masked, read_only, disabled) ->
        // (can_copy, can_cut, can_paste, can_select_all, can_select)
        let cases = [
            ((false, false, false), (true, true, true, true, true)),
            ((false, true, false), (true, false, false, true, true)),
            ((true, false, false), (false, false, true, true, true)),
            ((true, true, false), (false, false, false, false, false)),
            ((false, false, true), (true, false, false, true, true)),
            ((true, false, true), (false, false, false, true, true)),
        ];
        for ((masked, read_only, disabled), expected) in cases {
            let mut field = FormFieldState::new("name", "")
                .masked(masked)
                .read_only(read_only)
                .disabled(disabled)
                .with_value("secret");
            field.select_all();
            assert_eq!(
                (
                    field.can_copy(),
                    field.can_cut(),
                    field.can_paste(),
                    field.can_select_all(),
                    field.can_select()
                ),
                expected,
                "masked={masked} read_only={read_only} disabled={disabled}"
            );
            let policy = field.selection_policy();
            assert_eq!(
                (
                    policy.can_copy,
                    policy.can_cut,
                    policy.can_paste,
                    policy.can_select_all,
                    policy.can_select
                ),
                expected,
                "policy mirrors the field helpers"
            );
            assert_eq!(
                field.copy_selection().is_empty(),
                !policy.can_copy,
                "copy_selection follows can_copy"
            );
        }

        // Read-only + masked: copying is refused even though a
        // programmatic select_all still recorded the selection.
        let mut locked = FormFieldState::new("pass", "")
            .masked(true)
            .read_only(true)
            .with_value("secret");
        locked.select_all();
        assert_eq!(locked.copy_selection(), "");
        assert_eq!(locked.cut_selection(), None);
        assert_eq!(locked.value, "secret");
    }

    // Found-text-input WP-3/T25 (Flutter `form.dart:687-730`): reset
    // and clearError clear the visible error and the interaction
    // flag, but the forceErrorText widget property survives until a
    // host clears it explicitly.
    #[test]
    fn reset_and_clear_error_keep_forced_text_until_next_validation() {
        let mut field = FormFieldState::new("email", "").with_value("a@example.com");
        field.force_error(Some("forced"));
        field.did_change("other@example.com");
        assert!(field.touched);

        field.clear_error();
        assert_eq!(field.error, None);
        assert!(!field.touched, "clearError resets hasInteractedByUser");
        assert_eq!(field.force_error_text.as_deref(), Some("forced"));

        field.did_change("third@example.com");
        field.reset_to_initial();
        assert_eq!(field.value, "a@example.com");
        assert_eq!(field.error, None, "reset clears the visible error");
        assert!(!field.dirty && !field.touched);
        assert_eq!(
            field.force_error_text.as_deref(),
            Some("forced"),
            "reset keeps the forceErrorText property"
        );

        assert!(!field.validate_with(|_| None), "next validation re-forces");
        assert_eq!(field.error.as_deref(), Some("forced"));
    }

    // Found-text-input WP-3/T25 + re-audit TXT-08 (Flutter
    // `form.dart:793`): a group seeds the visible error from a
    // directly written forceErrorText, like initState seeding
    // `_errorText` from `widget.forceErrorText`.
    #[test]
    fn group_new_seeds_forced_errors_and_initial_validity() {
        let mut forced = FormFieldState::new("email", "").with_value("a@example.com");
        forced.force_error_text = Some("forced".to_owned());
        let ok = FormFieldState::new("name", "").with_value("Ada");
        let group = FormGroupState::new(vec![forced, ok]);
        assert!(!group.valid);
        assert_eq!(
            group.field("email").unwrap().error.as_deref(),
            Some("forced")
        );
        assert!(group.field("name").unwrap().error.is_none());
    }

    fn required(field: &FormFieldState) -> Option<String> {
        field.value.is_empty().then(|| "required".to_owned())
    }

    // Found-text-input WP-3/T25 + re-audit TXT-08/TXT-09: the
    // automatic pass never marks submitted, skips disabled fields,
    // and honors per-field autovalidate overrides; the explicit
    // pass validates everything and marks submitted.
    #[test]
    fn validate_auto_skips_disabled_without_submitting() {
        let mut group = FormGroupState::new(vec![
            FormFieldState::new("locked", "").disabled(true),
            FormFieldState::new("name", ""),
        ])
        .with_autovalidate(AutovalidateMode::Always);

        assert_eq!(group.validate_auto_with(required), Some(false));
        assert!(!group.submitted, "auto passes never submit");
        assert_eq!(
            group.field("name").unwrap().error.as_deref(),
            Some("required")
        );
        assert!(
            group.field("locked").unwrap().error.is_none(),
            "disabled fields are skipped by auto validation"
        );

        assert!(!group.validate_with(required));
        assert!(group.submitted, "explicit validation submits");
        assert_eq!(
            group.field("locked").unwrap().error.as_deref(),
            Some("required"),
            "explicit validation still covers disabled fields"
        );
    }

    #[test]
    fn validate_auto_on_an_empty_group_follows_the_group_mode() {
        let mut group = FormGroupState::new(Vec::<FormFieldState>::new())
            .with_autovalidate(AutovalidateMode::Always);
        assert_eq!(group.validate_auto_with(required), Some(true));
        assert!(!group.submitted);

        let mut group = FormGroupState::new(Vec::<FormFieldState>::new());
        assert_eq!(group.validate_auto_with(required), None);
    }

    #[test]
    fn per_field_autovalidate_override_wins_over_the_group_mode() {
        // Group disabled, one field Always: only that field auto-runs.
        let mut group = FormGroupState::new(vec![
            FormFieldState::new("loud", "").autovalidate_mode(Some(AutovalidateMode::Always)),
            FormFieldState::new("quiet", ""),
        ]);
        assert_eq!(group.validate_auto_with(required), Some(false));
        assert_eq!(
            group.field("loud").unwrap().error.as_deref(),
            Some("required")
        );
        assert!(group.field("quiet").unwrap().error.is_none());
        assert!(!group.submitted);

        // Group Always, one field Disabled: that field is skipped.
        let mut group = FormGroupState::new(vec![
            FormFieldState::new("muted", "").autovalidate_mode(Some(AutovalidateMode::Disabled)),
            FormFieldState::new("name", ""),
        ])
        .with_autovalidate(AutovalidateMode::Always);
        assert_eq!(group.validate_auto_with(required), Some(false));
        assert!(group.field("muted").unwrap().error.is_none());
        assert_eq!(
            group.field("name").unwrap().error.as_deref(),
            Some("required")
        );
    }

    // Found-text-input WP-3/M06 (Flutter `form.dart:251-252,376-382`):
    // validateGranularly returns the invalid field ids and, like
    // validate(), marks the form submitted; revision tracks changes.
    #[test]
    fn validate_granularly_returns_invalid_ids() {
        let mut group = FormGroupState::new(vec![
            FormFieldState::new("name", ""),
            FormFieldState::new("mail", "").with_value("a@example.com"),
            FormFieldState::new("age", ""),
        ]);
        let invalid = group.validate_granularly(required);
        assert_eq!(invalid, vec!["name".to_owned(), "age".to_owned()]);
        assert!(group.submitted);
        assert!(!group.valid);

        let mut group =
            FormGroupState::new(vec![FormFieldState::new("name", "").with_value("Ada")]);
        assert!(group.validate_granularly(required).is_empty());
        assert!(group.valid);
    }

    #[test]
    fn revision_rises_on_change_reset_clear_and_not_on_validate() {
        let mut group =
            FormGroupState::new(vec![FormFieldState::new("name", "").with_value("initial")]);
        assert_eq!(group.revision(), 0);

        assert!(group.did_change("name", "edited"));
        assert!(!group.did_change("missing", "nope"));
        let after_edit = group.revision();
        assert_eq!(after_edit, 1, "didChange bumps the onChanged stand-in");
        assert_eq!(group.field("name").unwrap().revision(), 1);

        let _ = group.validate_with(required);
        assert_eq!(
            group.revision(),
            after_edit,
            "validate never fires onChanged"
        );

        group.reset();
        assert_eq!(group.revision(), after_edit + 1, "reset bumps revision");

        group.field_mut("name").unwrap().did_change("again");
        let before_clear = group.revision();
        group.clear_all();
        assert_eq!(
            group.revision(),
            before_clear + 1,
            "clear_all bumps revision"
        );
        assert_eq!(group.field("name").unwrap().value, "");
    }

    #[test]
    fn clear_errors_resets_touched_and_keeps_forced_text() {
        let mut field = FormFieldState::new("email", "").with_value("a@example.com");
        field.force_error(Some("forced"));
        field.did_change("b@example.com");
        let mut group = FormGroupState::new(vec![field]);
        assert!(group.field("email").unwrap().touched);

        group.clear_errors();
        let cleared = group.field("email").unwrap();
        assert_eq!(cleared.error, None);
        assert!(!cleared.touched, "clearError stops onUserInteraction");
        assert_eq!(cleared.force_error_text.as_deref(), Some("forced"));
        assert!(group.valid, "no visible error after clearing");

        assert!(!group.validate_with(required), "forced text re-applies");
        assert_eq!(
            group.field("email").unwrap().error.as_deref(),
            Some("forced")
        );
    }

    #[test]
    fn equality_ignores_core_history() {
        // Same pub fields, different recorded history: equal, as
        // before the core became a persistent field.
        let mut edited = FormFieldState::new("name", "").with_value("ab");
        edited.insert_char('c');
        assert!(edited.undo());
        edited.dirty = false;
        edited.touched = false;
        let fresh = FormFieldState::new("name", "").with_value("ab");
        assert_eq!(edited, fresh);
        // The insert+undo left a redo entry on `edited` only.
        assert!(edited.can_redo());
        assert!(!fresh.can_redo());
    }
}
