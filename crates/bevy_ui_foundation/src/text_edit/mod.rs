//! Grapheme-index text editing core shared by the design-system crates.
//!
//! `TextEditCore` owns a string plus a caret and an optional selection
//! anchor, all measured in extended grapheme clusters (UAX #29), never
//! bytes or Unicode scalar values. A combining sequence, a flag emoji,
//! and a ZWJ emoji sequence each move, delete, and count as one unit.
//!
//! This type is deliberately free of blink phases, events, focus flags,
//! and formatting pipelines. Wrappers own one persistent core, apply
//! operations to it directly, and mirror its state into their own pub
//! fields, stamping their own blink/event state only when an operation
//! reports a change.
//!
//! Keeping the core alive across operations (the pattern
//! [`crate::input::FormFieldState`] uses) is what lets undo span
//! keystrokes. Snapshotting pub fields via [`TextEditCore::from_parts`]
//! remains only for re-syncing after direct pub-field writes, with the
//! history stacks carried over through the crate-internal
//! take-and-restore-history helpers. Preferably use the in-place
//! [`TextEditCore::sync_from_parts_preserving_history`], which also
//! keeps the affinity, composing range, and history cap.
//!
//! On top of value/caret/anchor the core carries the rest of
//! Flutter's `TextEditingValue` model in grapheme coordinates:
//!
//! - the caret's [`TextAffinity`] (stored verbatim, set by
//!   layout-aware consumers),
//! - an optional IME [`ComposingRange`], and
//! - an explicit invalid state ([`TextEditCore::invalid`]) instead of
//!   Flutter's `-1` offset sentinel.
//!
//! Length limiting is policy-driven through [`MaxLengthEnforcement`]
//! on the `*_with_enforcement` inserts.

use crate::text::{
    grapheme_count, next_paragraph_boundary, next_word_boundary, prev_grapheme_boundary,
    prev_paragraph_boundary, prev_word_boundary, truncate_graphemes,
};
use crate::text_edit_history::{EditKind, TextEditHistory, TextEditSnapshot};
use std::collections::VecDeque;
use unicode_segmentation::UnicodeSegmentation;

mod expand;
pub mod filter;
mod visual_line;

pub use crate::text_edit_selection::{
    ComposingRange, DEFAULT_HISTORY_LIMIT, MaxLengthEnforcement, SelectionDirection, TextAffinity,
};
pub use filter::{
    FormattedTextValue, TextCapitalization, TextInputFormatter, TextInputFormatterFn,
};

/// Editing state for one text value: the string, a grapheme-cluster
/// caret, and an optional grapheme-cluster selection anchor.
///
/// Caret and anchor are always stored clamped into
/// `0..=grapheme_len()`. Construction through
/// [`TextEditCore::from_parts`] clamps an out-of-range caret or anchor
/// (for example a stale anchor left by a direct pub-field write in a
/// wrapper) instead of propagating it.
///
/// An anchor equal to the caret is an empty selection:
/// [`TextEditCore::has_selection`] is `false` and
/// [`TextEditCore::selection_range`] is `None`, but the anchor is kept
/// so extending from a boundary behaves like the wrappers do today.
///
/// # Affinity, composing, and validity
///
/// Besides value/caret/anchor the core stores:
///
/// - the caret's [`TextAffinity`] (default downstream; only
///   layout-aware consumers change it, through
///   [`TextEditCore::set_affinity`] or the `*_with_affinity` setters;
///   logical edits and movements preserve it),
/// - an optional IME [`ComposingRange`]
///   ([`TextEditCore::set_composing`] /
///   [`TextEditCore::commit_composing`] /
///   [`TextEditCore::clear_composing`], adjusted through edits), and
/// - an explicit validity flag.
///
/// A core built with [`TextEditCore::invalid`] mirrors Flutter's
/// `TextEditingValue.empty` (its selection collapsed at offset `-1`,
/// `services/text_input.dart:1006-1011`). Reads report an empty,
/// collapsed state, and every editing/movement operation is a no-op
/// until a concrete state is installed through
/// [`TextEditCore::from_parts`],
/// [`TextEditCore::sync_from_parts_preserving_history`], or
/// [`TextEditCore::set_value`], which mark the core valid.
///
/// # Undo/redo
///
/// Content-mutating operations record a snapshot of the pre-edit state
/// (value, caret, anchor, affinity, composing, validity) on the undo
/// stack and clear the redo stack. Each stack is capped at
/// [`DEFAULT_HISTORY_LIMIT`] entries by default, oldest dropped first
/// (off the front in O(1); see [`TextEditCore::set_history_limit`],
/// where `0` lifts the cap).
///
/// One refinement: consecutive single-grapheme inserts and
/// same-direction single-grapheme deletes coalesce into a single undo
/// step. The `*_at` variants take an injectable `now_ms` timestamp and
/// apply Flutter `UndoHistory`'s 500 ms throttle anchored at the first
/// edit of the group (`widgets/undo_history.dart:105,502-521`): an edit
/// past 500 ms since the group anchor starts a new undo group, so
/// sustained typing across the window boundary is never folded into one
/// step. The design-crate and bare production paths (keyboards, IME)
/// feed them the host `Time` clock, and tests a fake one. The plain
/// signatures remain as the timeless compatibility form (a typing burst
/// is one step regardless of wall-clock timing, the behaviour this core
/// has always had).
///
/// Every movement, selection, undo, or redo operation closes the
/// coalescing group. Multi-grapheme inserts (paste), edits that replace
/// a selection, delete-to-boundary operations, `clear`, and `set_value`
/// always record their own step. The redo stack is cleared by every
/// content change, coalesced or not.
///
/// [`TextEditCore::undo`] / [`TextEditCore::redo`] swap the current
/// state with the stacks. Caret/selection *movement* never records
/// history.
///
/// Wrappers keep this core alive persistently across operations so undo
/// spans them; that is the intended usage (see
/// [`crate::input::FormFieldState`]). A core built transiently via
/// [`TextEditCore::from_parts`] starts with empty stacks, and the
/// crate-internal history-transfer helpers exist for rebuilding a core
/// from externally written pub fields without losing them.
#[derive(Debug, Clone)]
pub struct TextEditCore {
    value: String,
    cursor: usize,
    anchor: Option<usize>,
    /// Caret affinity (see the type-level docs). Stored verbatim;
    /// only the explicit affinity setters change it.
    affinity: TextAffinity,
    /// Active IME composing range, clamped into the value on
    /// every set/read and adjusted through edits.
    composing: Option<ComposingRange>,
    /// Selection validity. `false` only for a core built with
    /// [`TextEditCore::invalid`] and not yet revived by an
    /// explicit state installation; every constructor that takes
    /// concrete caret/anchor parts sets it.
    valid: bool,
    /// Cached grapheme-cluster count of `value`.
    ///
    /// Plain (non-interior-mutable) on purpose: the core must stay
    /// `Send + Sync` for the Bevy components that embed it, so a
    /// `&self` read cannot refill the cache.
    ///
    /// Every mutating method therefore invalidates this at its
    /// value-write site and recomputes it exactly once before
    /// returning, keeping the invariant that it is `Some` whenever no
    /// method is running. `None` exists only transiently
    /// mid-mutation, and [`TextEditCore::grapheme_len`] falls back to a
    /// scan in that (internal) case so a read is still correct.
    cached_grapheme_len: Option<usize>,
    /// Undo/redo stacks, coalescing group, and the history cap
    /// (see [`crate::text_edit_history`]). Bookkeeping only —
    /// never part of a snapshot, and excluded from `PartialEq`.
    history: TextEditHistory,
}

// Equality compares editing state only. History is an implementation
// detail of undo bookkeeping: two cores holding the same text, caret,
// anchor, affinity, composing range, and validity are the same
// editing state regardless of how they got there, and wrappers that
// snapshot fields into a fresh core (empty stacks) must compare
// equal to a long-lived core in the same state.
impl PartialEq for TextEditCore {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
            && self.cursor == other.cursor
            && self.anchor == other.anchor
            && self.affinity == other.affinity
            && self.composing == other.composing
            && self.valid == other.valid
    }
}

impl Eq for TextEditCore {}

impl Default for TextEditCore {
    fn default() -> Self {
        Self::new()
    }
}

impl TextEditCore {
    /// Creates an empty core with the caret at `0` and no anchor.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            value: String::new(),
            cursor: 0,
            anchor: None,
            affinity: TextAffinity::Downstream,
            composing: None,
            valid: true,
            cached_grapheme_len: Some(0),
            history: TextEditHistory::new(),
        }
    }

    /// Creates an invalid core, the explicit-state form of Flutter's
    /// `TextEditingValue.empty`.
    ///
    /// Flutter's empty value has its selection collapsed at offset `-1`
    /// (`services/text_input.dart:1006-1011`) instead of a `-1` sentinel
    /// smuggled into a `usize`. The value is empty, there is no caret or
    /// anchor, no composing range, and downstream affinity. Reads report
    /// that empty collapsed state, and every editing/movement operation
    /// is a no-op while invalid (see [`TextEditCore::is_valid`]).
    ///
    /// Install a concrete state through [`TextEditCore::from_parts`],
    /// [`TextEditCore::sync_from_parts_preserving_history`], or
    /// [`TextEditCore::set_value`] to revive the core.
    #[must_use]
    pub const fn invalid() -> Self {
        Self {
            value: String::new(),
            cursor: 0,
            anchor: None,
            affinity: TextAffinity::Downstream,
            composing: None,
            valid: false,
            cached_grapheme_len: Some(0),
            history: TextEditHistory::new(),
        }
    }

    /// Creates a core holding `value` with the caret at the end and no
    /// anchor.
    #[must_use]
    pub fn with_value(value: String) -> Self {
        let cursor = grapheme_count(&value);
        Self {
            value,
            cursor,
            anchor: None,
            affinity: TextAffinity::Downstream,
            composing: None,
            valid: true,
            cached_grapheme_len: Some(cursor),
            history: TextEditHistory::new(),
        }
    }

    /// Creates a core from snapshot parts, clamping `cursor` and
    /// `anchor` to the grapheme length of `value`.
    ///
    /// This is the entry point wrappers use after their pub fields were
    /// written directly: an out-of-range caret or anchor (possibly
    /// past a value another wrapper shrank) snaps to the end instead
    /// of slicing out of bounds later.
    #[must_use]
    pub fn from_parts(value: String, cursor: usize, anchor: Option<usize>) -> Self {
        let len = grapheme_count(&value);
        Self {
            value,
            cursor: cursor.min(len),
            anchor: anchor.map(|anchor| anchor.min(len)),
            affinity: TextAffinity::Downstream,
            composing: None,
            valid: true,
            cached_grapheme_len: Some(len),
            history: TextEditHistory::new(),
        }
    }

    /// Takes both history stacks out of this core, leaving them empty.
    ///
    /// Crate-internal companion to [`TextEditCore::restore_history`]:
    /// pair a take from the old core with a restore into its rebuilt
    /// replacement so external pub-field writes re-base the text,
    /// caret, and anchor without destroying recorded undo/redo.
    /// Wrappers that re-sync in place should prefer
    /// [`TextEditCore::sync_from_parts_preserving_history`], which is
    /// built on this pair and additionally keeps the affinity,
    /// composing range, validity revival, and history cap.
    pub(crate) fn take_history(
        &mut self,
    ) -> (VecDeque<TextEditSnapshot>, VecDeque<TextEditSnapshot>) {
        // The stacks move to another core, so no group may stay open
        // here: a later edit must not skip its push against a stack
        // that is no longer ours.
        self.history.take_stacks()
    }

    /// Replaces both history stacks, dropping the oldest entries
    /// while a stack exceeds this core's configured history cap
    /// (same cap rule as the pushes, applied to foreign stacks).
    pub(crate) fn restore_history(
        &mut self,
        undo_stack: VecDeque<TextEditSnapshot>,
        redo_stack: VecDeque<TextEditSnapshot>,
    ) {
        self.history.restore_stacks(undo_stack, redo_stack);
    }

    /// Re-bases value, caret, and anchor (clamped exactly like
    /// [`TextEditCore::from_parts`]) while preserving the recorded
    /// undo/redo history.
    ///
    /// This is the public form of the crate-internal take/restore
    /// pair: wrappers that keep pub text/caret fields next to a
    /// persistent core call it when those fields were written
    /// directly, so the re-base does not silently discard undoable
    /// history. Wrappers that only mutate through the core never
    /// need it.
    ///
    /// The re-base installs a concrete caret, so it also marks an
    /// invalid core valid. The caret affinity and the history cap are
    /// preserved, and a composing range is kept but clamped into the
    /// new value (hosts that externally replaced the value wholesale
    /// should clear a stale range through
    /// [`TextEditCore::clear_composing`] themselves).
    pub fn sync_from_parts_preserving_history(
        &mut self,
        value: String,
        cursor: usize,
        anchor: Option<usize>,
    ) {
        let (undo_stack, redo_stack) = self.take_history();
        let len = grapheme_count(&value);
        self.value = value;
        self.cursor = cursor.min(len);
        self.anchor = anchor.map(|anchor| anchor.min(len));
        self.valid = true;
        self.composing = self.composing.map(|range| range.clamped(len));
        self.cached_grapheme_len = Some(len);
        self.restore_history(undo_stack, redo_stack);
    }

    /// Returns the current text value.
    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }

    /// Returns the caret position in grapheme clusters.
    #[must_use]
    pub const fn cursor(&self) -> usize {
        self.cursor
    }

    /// Returns the selection anchor in grapheme clusters, if set.
    #[must_use]
    pub const fn anchor(&self) -> Option<usize> {
        self.anchor
    }

    /// Returns `true` when this core carries a concrete selection
    /// (Flutter `TextSelection.isValid` / `TextRange.isValid` with
    /// non-negative offsets).
    ///
    /// Only a core built with [`TextEditCore::invalid`] and not yet
    /// revived by an explicit state installation reports `false`; every
    /// other constructor and [`TextEditCore::set_value`] /
    /// [`TextEditCore::sync_from_parts_preserving_history`] produce
    /// valid cores.
    #[must_use]
    pub const fn is_valid(&self) -> bool {
        self.valid
    }

    /// Returns the caret's affinity (see the type-level docs).
    #[must_use]
    pub const fn affinity(&self) -> TextAffinity {
        self.affinity
    }

    /// Sets the caret's affinity, the setter layout-aware consumers
    /// use when a visual move or hit-test lands the caret at an
    /// ambiguous offset.
    ///
    /// Ambiguity means end of the preceding line (upstream) versus
    /// start of the following line (downstream).
    ///
    /// Logical edits and movements preserve the affinity, so this (and
    /// the `*_with_affinity` setters) is the only way it changes
    /// besides undo/redo restores and the downstream reset in
    /// [`TextEditCore::set_value`] / [`TextEditCore::clear`]. A no-op
    /// on an invalid core.
    pub const fn set_affinity(&mut self, affinity: TextAffinity) {
        if self.valid {
            self.affinity = affinity;
        }
    }

    /// Returns the active IME composing range in grapheme
    /// clusters, clamped into the current value, or `None` when
    /// no composition is active.
    #[must_use]
    pub fn composing_range(&self) -> Option<ComposingRange> {
        self.composing
            .map(|range| range.clamped(self.grapheme_len()))
    }

    /// Returns `true` while a composing range is active (even a
    /// collapsed one), mirroring Flutter's
    /// `composing.isValid` check in the length formatter
    /// (`services/text_formatter.dart:597-599`).
    #[must_use]
    pub const fn is_composing(&self) -> bool {
        self.composing.is_some()
    }

    /// Returns the configured per-stack undo/redo snapshot cap
    /// (`0` = unbounded; default [`DEFAULT_HISTORY_LIMIT`]).
    #[must_use]
    pub const fn history_limit(&self) -> usize {
        self.history.limit
    }

    /// Sets the per-stack undo/redo snapshot cap; `0` lifts the
    /// cap entirely (Flutter's `UndoHistory` stack is unbounded —
    /// the bounded default is the documented deviation hosts can
    /// opt out of here). Lowering the cap below a stack's current
    /// length immediately drops its oldest snapshots.
    pub fn set_history_limit(&mut self, limit: usize) {
        self.history.set_limit(limit);
    }

    /// Maps the composing range through a replacement of
    /// `replace_start..replace_end` by `inserted_len` grapheme
    /// clusters (see [`ComposingRange::adjusted_for_replace`]),
    /// clamped into the new value. A no-op without a range.
    fn adjust_composing(&mut self, replace_start: usize, replace_end: usize, inserted_len: usize) {
        if let Some(range) = self.composing {
            self.composing = Some(
                range
                    .adjusted_for_replace(replace_start, replace_end, inserted_len)
                    .clamped(self.grapheme_len()),
            );
        }
    }

    /// Returns the number of grapheme clusters in the value.
    ///
    /// Served from the length cache (recomputed once per value
    /// mutation, see the `cached_grapheme_len` field), so repeated
    /// reads between edits are O(1) instead of rescanning the value.
    /// The scan fallback only runs if the cache is transiently
    /// invalidated — mid-mutation internal reads — and it cannot
    /// store back into a plain field through `&self`.
    #[must_use]
    pub fn grapheme_len(&self) -> usize {
        self.cached_grapheme_len
            .unwrap_or_else(|| grapheme_count(&self.value))
    }

    /// Invalidates the grapheme-length cache. Every value-write site
    /// calls this immediately after writing `value`; the enclosing
    /// mutating method recomputes the cache exactly once via
    /// [`TextEditCore::refresh_grapheme_len`] before returning
    /// (constructors, `clear`, `set_value`, and `restore` seed the
    /// cache directly from a length they already computed).
    const fn invalidate_grapheme_len(&mut self) {
        self.cached_grapheme_len = None;
    }

    /// Recomputes the grapheme-length cache from the current value
    /// after a mutation invalidated it, and returns the new length.
    fn refresh_grapheme_len(&mut self) -> usize {
        let len = grapheme_count(&self.value);
        self.cached_grapheme_len = Some(len);
        len
    }

    /// Returns the byte offset of the caret, always on a cluster
    /// boundary of the current value.
    #[must_use]
    pub fn byte_index(&self) -> usize {
        self.byte_index_of_grapheme(self.cursor)
    }

    /// Returns the grapheme-cluster index of `byte_idx`, snapped down:
    /// a byte inside a cluster maps to that cluster's index, a byte on
    /// a boundary maps to the cluster ending there, and a byte past
    /// the end maps to [`TextEditCore::grapheme_len`].
    #[must_use]
    pub fn grapheme_index_of_byte(&self, byte_idx: usize) -> usize {
        let target = byte_idx.min(self.value.len());
        // Past-the-end reads are answered from the cache when it is
        // populated instead of rescanning every cluster; skipped
        // (scan as before) while a mutation has it invalidated.
        if target >= self.value.len()
            && let Some(len) = self.cached_grapheme_len
        {
            return len;
        }
        let mut count = 0_usize;
        for (start, cluster) in self.value.grapheme_indices(true) {
            if start + cluster.len() <= target {
                count += 1;
            } else {
                break;
            }
        }
        count
    }

    /// Returns the byte offset of grapheme index `grapheme_idx`,
    /// clamped to the value length: an index at or past
    /// [`TextEditCore::grapheme_len`] maps to `value.len()`.
    #[must_use]
    pub fn byte_index_of_grapheme(&self, grapheme_idx: usize) -> usize {
        // An index at/past the cached length is the end of the value;
        // answer without the truncate scan (skipped while a mutation
        // has the cache invalidated, preserving the single-scan path).
        if let Some(len) = self.cached_grapheme_len
            && grapheme_idx >= len
        {
            return self.value.len();
        }
        truncate_graphemes(&self.value, grapheme_idx).len()
    }

    /// Returns `true` when the anchor is set and differs from the
    /// caret, i.e. a non-empty selection exists.
    #[must_use]
    pub fn has_selection(&self) -> bool {
        self.selection_range().is_some()
    }

    /// Returns the ordered `(start, end)` selection range in grapheme
    /// clusters, or `None` when no anchor is set or the selection is
    /// empty.
    #[must_use]
    pub fn selection_range(&self) -> Option<(usize, usize)> {
        let anchor = self.anchor?;
        let len = self.grapheme_len();
        let anchor = anchor.min(len);
        let cursor = self.cursor.min(len);
        (anchor != cursor).then_some((anchor.min(cursor), anchor.max(cursor)))
    }

    /// Returns the direction of the current selection, derived from
    /// anchor and caret: [`SelectionDirection::Forward`] when the
    /// anchor is before the caret, [`SelectionDirection::Backward`]
    /// when it is after. Returns `None` when there is no non-empty
    /// selection (no anchor, or anchor on the caret).
    ///
    /// [`TextEditCore::selection_range`] returns only the ordered
    /// range, so callers that need Flutter `TextSelection.isDirectional`
    /// semantics (anchor vs. extent) read the direction here instead
    /// of storing a separate flag that could drift from the pair.
    #[must_use]
    pub fn selection_direction(&self) -> Option<SelectionDirection> {
        let anchor = self.anchor?.min(self.grapheme_len());
        let cursor = self.cursor.min(self.grapheme_len());
        match anchor.cmp(&cursor) {
            std::cmp::Ordering::Less => Some(SelectionDirection::Forward),
            std::cmp::Ordering::Greater => Some(SelectionDirection::Backward),
            std::cmp::Ordering::Equal => None,
        }
    }

    /// Returns the selected substring, or `""` when nothing is
    /// selected.
    #[must_use]
    pub fn selected_text(&self) -> String {
        match self.selection_range() {
            Some((start, end)) => self
                .value
                .get(self.byte_index_of_grapheme(start)..self.byte_index_of_grapheme(end))
                .unwrap_or_default()
                .to_owned(),
            None => String::new(),
        }
    }

    /// Selects the whole value: the anchor becomes `0` and the caret
    /// moves to the end.
    ///
    /// On an empty value the anchor is `Some(0)` with the caret at `0`
    /// (an empty selection), matching the Cupertino wrapper; callers
    /// whose representation cannot express an empty anchor normalize
    /// that case themselves.
    pub fn select_all(&mut self) {
        if !self.valid {
            return;
        }
        self.close_undo_group();
        self.anchor = Some(0);
        self.cursor = self.grapheme_len();
    }

    /// Clears the selection anchor, leaving the caret where it is.
    pub const fn clear_selection(&mut self) {
        if !self.valid {
            return;
        }
        self.close_undo_group();
        self.anchor = None;
    }

    /// Places the caret at `grapheme_idx` (clamped to the grapheme
    /// length) and clears the anchor.
    pub fn set_cursor(&mut self, grapheme_idx: usize) {
        if !self.valid {
            return;
        }
        self.close_undo_group();
        self.cursor = grapheme_idx.min(self.grapheme_len());
        self.anchor = None;
    }

    /// Places the caret at `grapheme_idx` and sets its affinity in
    /// the same step — the setter visual caret placement (glyph
    /// hit-testing, above/below moves landing on a wrap) uses.
    /// A no-op on an invalid core.
    pub fn set_cursor_with_affinity(&mut self, grapheme_idx: usize, affinity: TextAffinity) {
        if !self.valid {
            return;
        }
        self.set_cursor(grapheme_idx);
        self.affinity = affinity;
    }

    /// Sets anchor and caret together (both clamped to the grapheme
    /// length), the selection-setting entry point for assistive
    /// technology (`SetTextSelection`).
    ///
    /// The anchor is stored exactly as given, even when it lands on the
    /// caret (an empty selection, like [`TextEditCore::select_all`] on
    /// an empty value); wrappers whose representation cannot express
    /// that normalize themselves.
    pub fn set_selection(&mut self, anchor: usize, cursor: usize) {
        if !self.valid {
            return;
        }
        self.close_undo_group();
        let len = self.grapheme_len();
        self.anchor = Some(anchor.min(len));
        self.cursor = cursor.min(len);
    }

    /// Sets anchor, caret, and caret affinity together; see
    /// [`TextEditCore::set_selection`] and
    /// [`TextEditCore::set_affinity`]. A no-op on an invalid core.
    pub fn set_selection_with_affinity(
        &mut self,
        anchor: usize,
        cursor: usize,
        affinity: TextAffinity,
    ) {
        if !self.valid {
            return;
        }
        self.set_selection(anchor, cursor);
        self.affinity = affinity;
    }

    /// Sets the IME composing range (clamped into the value),
    /// replacing any previous one. This is the setter preedit
    /// updates use: it records no history (the composing text
    /// itself changes the value through the ordinary edit
    /// operations, which adjust the range), but it closes the
    /// undo-coalescing group like every other selection change.
    /// A no-op on an invalid core.
    pub fn set_composing(&mut self, range: ComposingRange) {
        if !self.valid {
            return;
        }
        self.close_undo_group();
        self.composing = Some(range.clamped(self.grapheme_len()));
    }

    /// Sets the composing range from two grapheme indices; see
    /// [`TextEditCore::set_composing`].
    pub fn set_composing_range(&mut self, start: usize, end: usize) {
        self.set_composing(ComposingRange::new(start, end));
    }

    /// Clears the composing range, keeping the text it covered as
    /// ordinary value text. Records no history and, when a range
    /// was actually present, closes the coalescing group. A
    /// no-op on an invalid core.
    pub const fn clear_composing(&mut self) {
        if !self.valid || self.composing.is_none() {
            return;
        }
        self.close_undo_group();
        self.composing = None;
    }

    /// Commits the active composition by replacing the composing
    /// range's text with `replacement`, clearing the range, and
    /// resting the caret after the replacement as one undo step.
    ///
    /// With no active composition this behaves exactly like
    /// [`TextEditCore::insert_str`] with no grapheme budget.
    ///
    /// When `replacement` equals the text already in the range (the
    /// common IME shape: the committed string is the preedit text that
    /// is already in the value), only the range is cleared. The value
    /// does not change, no history is recorded, and the result is
    /// `false` (the return value reports a *value* change, like every
    /// other edit here). A committing replacement of an empty range
    /// inserts at its position.
    pub fn commit_composing(&mut self, replacement: &str) -> bool {
        self.commit_composing_inner(replacement, None)
    }

    /// Timed form of [`TextEditCore::commit_composing`]: `now_ms` is
    /// the injectable edit timestamp the `*_at` entry points feed
    /// (see the type-level undo/redo docs). It only matters on the
    /// no-active-composition branch, where the commit degrades to a
    /// timed insert that can join a typing burst; replacing an
    /// active composing range is its own undo step either way.
    pub fn commit_composing_at(&mut self, replacement: &str, now_ms: u64) -> bool {
        self.commit_composing_inner(replacement, Some(now_ms))
    }

    /// Shared implementation of [`TextEditCore::commit_composing`] and
    /// its timed form: replaces the active composing range (or inserts at
    /// the caret when there is none), optionally feeding `now_ms` to the
    /// undo-coalescing window.
    fn commit_composing_inner(&mut self, replacement: &str, now_ms: Option<u64>) -> bool {
        if !self.valid {
            return false;
        }
        let Some(range) = self.composing_range() else {
            return match now_ms {
                Some(now_ms) => self.insert_str_at(replacement, None, now_ms),
                None => self.insert_str(replacement, None),
            };
        };
        let start_byte = self.byte_index_of_grapheme(range.start());
        let end_byte = self.byte_index_of_grapheme(range.end());
        if self.value.get(start_byte..end_byte).unwrap_or_default() == replacement {
            self.composing = None;
            self.close_undo_group();
            return false;
        }
        self.push_history_kind_at(EditKind::Other, now_ms);
        self.value.replace_range(start_byte..end_byte, replacement);
        self.invalidate_grapheme_len();
        self.cursor = self.grapheme_index_of_byte(start_byte + replacement.len());
        self.anchor = None;
        self.composing = None;
        self.refresh_grapheme_len();
        true
    }

    /// Returns `true` when [`TextEditCore::undo`] would restore a
    /// previous state.
    ///
    /// Non-`const` because `VecDeque::is_empty` is not a const fn
    /// (the stacks moved from `Vec` to `VecDeque` for O(1) oldest-
    /// entry eviction); the signature is otherwise unchanged.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.history.undo_stack.is_empty()
    }

    /// Returns `true` when [`TextEditCore::redo`] would replay a state
    /// previously undone.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.history.redo_stack.is_empty()
    }

    /// Restores the state captured before the most recent content edit
    /// (value, caret, anchor, affinity, composing, and validity),
    /// pushing the current state onto the redo stack. Returns
    /// `false` (changing nothing) when there is no undo history.
    pub fn undo(&mut self) -> bool {
        let current = self.snapshot();
        let Some(snapshot) = self.history.pop_undo(current) else {
            self.close_undo_group();
            return false;
        };
        self.restore(snapshot);
        true
    }

    /// Replays the state undone by the most recent
    /// [`TextEditCore::undo`], pushing the current state back onto the
    /// undo stack. Returns `false` (changing nothing) when there is
    /// nothing to redo — in particular after any new content edit,
    /// which clears the redo stack.
    pub fn redo(&mut self) -> bool {
        let current = self.snapshot();
        let Some(snapshot) = self.history.pop_redo(current) else {
            self.close_undo_group();
            return false;
        };
        self.restore(snapshot);
        true
    }

    /// Captures the current editing state for the history stacks.
    /// The grapheme length comes from the cache (O(1) whenever no
    /// mutation is in flight, which is where snapshots are taken).
    fn snapshot(&self) -> TextEditSnapshot {
        let grapheme_len = self.grapheme_len();
        TextEditSnapshot {
            value: self.value.clone(),
            grapheme_len,
            cursor: self.cursor,
            anchor: self.anchor,
            affinity: self.affinity,
            composing: self.composing.map(|range| range.clamped(grapheme_len)),
            valid: self.valid,
        }
    }

    /// Restores a captured snapshot verbatim (it was clamped when
    /// captured, and the value it carries is the one it was clamped
    /// against). The length cache is restored from the snapshot, so
    /// undo/redo never rescans the value.
    fn restore(&mut self, snapshot: TextEditSnapshot) {
        self.value = snapshot.value;
        self.cached_grapheme_len = Some(snapshot.grapheme_len);
        self.cursor = snapshot.cursor;
        self.anchor = snapshot.anchor;
        self.affinity = snapshot.affinity;
        self.composing = snapshot.composing;
        self.valid = snapshot.valid;
    }

    /// Closes the coalescing group: the next content edit always
    /// records its own undo step. Called by every movement,
    /// selection, undo, and redo operation (see the type-level
    /// undo/redo docs).
    const fn close_undo_group(&mut self) {
        self.history.close_group();
    }

    /// Records the pre-edit state for an edit of class `kind`,
    /// coalescing into the open group when the class matches (and,
    /// for a timed edit, when it lands inside the coalescing
    /// window; see the type-level docs).
    ///
    /// Callers invoke this only once the edit is known to proceed, so
    /// rejected/no-op edits never create history entries — and never
    /// touch the open group either.
    fn push_history_kind(&mut self, kind: EditKind) {
        self.push_history_kind_at(kind, None);
    }

    /// Timed form of [`TextEditCore::push_history_kind`]: `now_ms`
    /// is the injectable edit timestamp the `*_at` entry points
    /// pass through. The snapshot (a full value clone) is only
    /// taken when the coalescing decision in
    /// `TextEditHistory::begin_edit` approves recording a step, so
    /// edits inside a typing burst never clone the value.
    fn push_history_kind_at(&mut self, kind: EditKind, now_ms: Option<u64>) {
        if self.history.begin_edit(kind, now_ms) {
            let snapshot = self.snapshot();
            self.history.record_edit(snapshot);
        }
    }

    /// Inserts `text` at the caret, replacing any active selection,
    /// enforcing `max_graphemes` as [`MaxLengthEnforcement::Enforced`],
    /// and returns `true` when the value changed. See
    /// [`TextEditCore::insert_str_with_enforcement`] for the full
    /// contract.
    pub fn insert_str(&mut self, text: &str, max_graphemes: Option<usize>) -> bool {
        self.insert_str_inner(text, max_graphemes, MaxLengthEnforcement::Enforced, None)
    }

    /// Inserts `text` at the caret, replacing any active selection,
    /// under an explicit [`MaxLengthEnforcement`] policy, and
    /// returns `true` when the value changed.
    ///
    /// Capacity is credited by the selection: with `max_graphemes`
    /// set, the clusters freed by replacing the selection count
    /// towards the limit, and `text` is truncated to the remaining
    /// budget in grapheme clusters of the inserted text itself
    /// (clusters at the insertion point are never split).
    ///
    /// An empty insert, or an insert truncated to nothing by a full
    /// budget, changes nothing and returns `false`. In particular value
    /// *and* active selection are kept (the reject-at-limit policy
    /// every wrapper shares; Flutter `LengthLimitingTextInputFormatter`
    /// likewise keeps the old value when already at the maximum,
    /// `services/text_formatter.dart:578-602`).
    ///
    /// With [`MaxLengthEnforcement::None`], with no `max_graphemes`, or
    /// with [`MaxLengthEnforcement::TruncateAfterCompositionEnds`]
    /// while a composing range is active, no truncation happens and the
    /// insert may exceed the limit until the composition ends. A no-op
    /// on an invalid core.
    ///
    /// On success the caret rests after the inserted prefix, counted
    /// in clusters of the new value, so text merging with a neighbour
    /// into one cluster (a combining mark after its base) leaves the
    /// caret on a real boundary at the merged cluster's end. A
    /// composing range is mapped through the replacement (see
    /// [`ComposingRange::adjusted_for_replace`]) and survives
    /// inserts outside, inside, and at the edges of the range.
    pub fn insert_str_with_enforcement(
        &mut self,
        text: &str,
        max_graphemes: Option<usize>,
        enforcement: MaxLengthEnforcement,
    ) -> bool {
        self.insert_str_inner(text, max_graphemes, enforcement, None)
    }

    /// Timed form of [`TextEditCore::insert_str`]: `now_ms` is an
    /// injectable millisecond timestamp (hosts pass their clock,
    /// tests a fake one) feeding the undo-coalescing window — see
    /// the type-level undo/redo docs. The plain signature is this
    /// method with the timeless burst behaviour.
    pub fn insert_str_at(&mut self, text: &str, max_graphemes: Option<usize>, now_ms: u64) -> bool {
        self.insert_str_with_enforcement_at(
            text,
            max_graphemes,
            MaxLengthEnforcement::Enforced,
            now_ms,
        )
    }

    /// Timed form of
    /// [`TextEditCore::insert_str_with_enforcement`]; see
    /// [`TextEditCore::insert_str_at`] for the timestamp contract.
    pub fn insert_str_with_enforcement_at(
        &mut self,
        text: &str,
        max_graphemes: Option<usize>,
        enforcement: MaxLengthEnforcement,
        now_ms: u64,
    ) -> bool {
        self.insert_str_inner(text, max_graphemes, enforcement, Some(now_ms))
    }

    /// Shared implementation of the insert family: replaces the
    /// selection, applies the length policy, records one undo step, and
    /// maps the composing range through the replacement.
    fn insert_str_inner(
        &mut self,
        text: &str,
        max_graphemes: Option<usize>,
        enforcement: MaxLengthEnforcement,
        now_ms: Option<u64>,
    ) -> bool {
        if !self.valid || text.is_empty() {
            return false;
        }
        let (replace_start, replace_end) = self.selection_range().unwrap_or_else(|| {
            let caret = self.cursor.min(self.grapheme_len());
            (caret, caret)
        });
        let selected_len = replace_end - replace_start;
        let exempt = enforcement == MaxLengthEnforcement::TruncateAfterCompositionEnds
            && self.is_composing();
        let inserted = match max_graphemes {
            Some(max) if enforcement != MaxLengthEnforcement::None && !exempt => {
                let len_without_selection = self.grapheme_len().saturating_sub(selected_len);
                let remaining = max.saturating_sub(len_without_selection);
                if remaining == 0 {
                    return false;
                }
                truncate_graphemes(text, remaining)
            }
            _ => text,
        };
        if inserted.is_empty() {
            return false;
        }
        let inserted_len = grapheme_count(inserted);
        // One undo step for the whole insert (including the selection
        // it replaces): snapshot before either half mutates.
        // `delete_selection_inner` invalidates the length cache; the
        // single refresh at the end recomputes it once for the whole
        // compound operation instead of once per half. Only a
        // single-grapheme insert with nothing selected coalesces with
        // a typing burst; a multi-grapheme insert (paste) or one
        // replacing a selection is always its own step. The
        // composing range is mapped through the whole replacement
        // in one step below, so it is parked (`None`) while the
        // delete-selection half runs its own adjustment-free path.
        let kind = if selected_len > 0 || inserted_len != 1 {
            EditKind::Other
        } else {
            EditKind::Insert
        };
        // Grapheme length without the replaced selection: the
        // post-insert delta against this base is the inserted span's
        // length in the *new* value's coordinates, which is what the
        // composing adjustment below must map through (a combining
        // insert that merges with its neighbour contributes zero
        // new clusters, so the pre-merge `inserted_len` would shift
        // a following range one cluster too far).
        let base_len = self.grapheme_len().saturating_sub(selected_len);
        let saved_composing = self.composing;
        self.push_history_kind_at(kind, now_ms);
        self.composing = None;
        let _ = self.delete_selection_inner();
        let byte_index = self.byte_index_of_grapheme(self.cursor);
        self.value.insert_str(byte_index, inserted);
        self.invalidate_grapheme_len();
        self.cursor = self.grapheme_index_of_byte(byte_index + inserted.len());
        self.anchor = None;
        let new_len = self.refresh_grapheme_len();
        let inserted_delta = new_len.saturating_sub(base_len);
        self.composing = saved_composing.map(|range| {
            range
                .adjusted_for_replace(replace_start, replace_end, inserted_delta)
                .clamped(new_len)
        });
        true
    }

    /// Inserts one character at the caret, replacing any active
    /// selection; see [`TextEditCore::insert_str`].
    pub fn insert_char(&mut self, ch: char, max_graphemes: Option<usize>) -> bool {
        let mut buffer = [0_u8; 4];
        self.insert_str(ch.encode_utf8(&mut buffer), max_graphemes)
    }

    /// Inserts one character under an explicit
    /// [`MaxLengthEnforcement`] policy; see
    /// [`TextEditCore::insert_str_with_enforcement`].
    pub fn insert_char_with_enforcement(
        &mut self,
        ch: char,
        max_graphemes: Option<usize>,
        enforcement: MaxLengthEnforcement,
    ) -> bool {
        let mut buffer = [0_u8; 4];
        self.insert_str_with_enforcement(ch.encode_utf8(&mut buffer), max_graphemes, enforcement)
    }

    /// Timed form of [`TextEditCore::insert_char`]; see
    /// [`TextEditCore::insert_str_at`].
    pub fn insert_char_at(&mut self, ch: char, max_graphemes: Option<usize>, now_ms: u64) -> bool {
        let mut buffer = [0_u8; 4];
        self.insert_str_at(ch.encode_utf8(&mut buffer), max_graphemes, now_ms)
    }

    /// Timed form of [`TextEditCore::insert_char_with_enforcement`];
    /// see [`TextEditCore::insert_str_with_enforcement_at`].
    pub fn insert_char_with_enforcement_at(
        &mut self,
        ch: char,
        max_graphemes: Option<usize>,
        enforcement: MaxLengthEnforcement,
        now_ms: u64,
    ) -> bool {
        let mut buffer = [0_u8; 4];
        self.insert_str_with_enforcement_at(
            ch.encode_utf8(&mut buffer),
            max_graphemes,
            enforcement,
            now_ms,
        )
    }

    /// Deletes the active selection, or the grapheme cluster before
    /// the caret. Returns `true` when anything was deleted.
    pub fn backspace(&mut self) -> bool {
        self.backspace_inner(None)
    }

    /// Timed form of [`TextEditCore::backspace`]; see
    /// [`TextEditCore::insert_str_at`] for the timestamp contract.
    /// The single-cluster delete coalesces with a same-direction
    /// burst inside the 500 ms window; a selection delete is
    /// always its own step.
    pub fn backspace_at(&mut self, now_ms: u64) -> bool {
        self.backspace_inner(Some(now_ms))
    }

    /// Shared implementation of [`TextEditCore::backspace`] and
    /// [`TextEditCore::backspace_at`]: deletes the selection, or the
    /// cluster before the caret, recording one history step.
    fn backspace_inner(&mut self, now_ms: Option<u64>) -> bool {
        if !self.valid {
            return false;
        }
        if self.selection_range().is_some() {
            self.push_history_kind_at(EditKind::Other, now_ms);
            let deleted = self.delete_selection_inner();
            if deleted {
                self.refresh_grapheme_len();
            }
            return deleted;
        }
        if self.cursor == 0 {
            return false;
        }
        let end_grapheme = self.cursor;
        let end_byte = self.byte_index_of_grapheme(self.cursor);
        let start_byte = prev_grapheme_boundary(&self.value, end_byte);
        if start_byte >= end_byte {
            return false;
        }
        let start_grapheme = self.grapheme_index_of_byte(start_byte);
        self.push_history_kind_at(EditKind::DeleteBackward, now_ms);
        self.value.replace_range(start_byte..end_byte, "");
        self.invalidate_grapheme_len();
        self.cursor = self.grapheme_index_of_byte(start_byte);
        self.anchor = None;
        self.refresh_grapheme_len();
        self.adjust_composing(start_grapheme, end_grapheme, 0);
        true
    }

    /// Deletes the active selection, or the grapheme cluster after
    /// the caret. Returns `true` when anything was deleted.
    pub fn delete_forward(&mut self) -> bool {
        self.delete_forward_inner(None)
    }

    /// Timed form of [`TextEditCore::delete_forward`]; see
    /// [`TextEditCore::backspace_at`].
    pub fn delete_forward_at(&mut self, now_ms: u64) -> bool {
        self.delete_forward_inner(Some(now_ms))
    }

    /// Shared implementation of [`TextEditCore::delete_forward`] and
    /// [`TextEditCore::delete_forward_at`]: deletes the selection, or the
    /// cluster after the caret, recording one history step.
    fn delete_forward_inner(&mut self, now_ms: Option<u64>) -> bool {
        if !self.valid {
            return false;
        }
        if self.selection_range().is_some() {
            self.push_history_kind_at(EditKind::Other, now_ms);
            let deleted = self.delete_selection_inner();
            if deleted {
                self.refresh_grapheme_len();
            }
            return deleted;
        }
        if self.cursor >= self.grapheme_len() {
            return false;
        }
        let start_grapheme = self.cursor;
        let start_byte = self.byte_index_of_grapheme(self.cursor);
        let end_byte = self
            .value
            .len()
            .min(self.byte_index_of_grapheme(self.cursor.saturating_add(1)));
        if end_byte <= start_byte {
            return false;
        }
        let end_grapheme = self.grapheme_index_of_byte(end_byte);
        self.push_history_kind_at(EditKind::DeleteForward, now_ms);
        self.value.replace_range(start_byte..end_byte, "");
        self.invalidate_grapheme_len();
        self.cursor = self.grapheme_index_of_byte(start_byte);
        self.anchor = None;
        self.refresh_grapheme_len();
        self.adjust_composing(start_grapheme, end_grapheme, 0);
        true
    }

    /// Deletes the selected grapheme clusters, if any, leaving the
    /// caret at the selection start. Returns `true` only when a
    /// selection was deleted.
    pub fn delete_selection(&mut self) -> bool {
        if !self.valid || self.selection_range().is_none() {
            return false;
        }
        self.push_history_kind(EditKind::Other);
        let deleted = self.delete_selection_inner();
        if deleted {
            self.refresh_grapheme_len();
        }
        deleted
    }

    /// Cuts the active selection: returns the selected text and deletes
    /// it as one undo step, or `None` when nothing is selected.
    ///
    /// This is the pure core half of clipboard cut; reading/writing the
    /// OS clipboard stays the host's job (Flutter's `Clipboard.setData`
    /// is a platform service, `services/clipboard.dart`). Policy gates
    /// (read-only, obscured) live on the wrappers that own them.
    pub fn cut_selection(&mut self) -> Option<String> {
        self.selection_range()?;
        let text = self.selected_text();
        self.delete_selection().then_some(text)
    }

    /// Pastes `text` at the caret, replacing any active selection — the
    /// pure core half of clipboard paste. Delegates to
    /// [`TextEditCore::insert_str`] with the caller's grapheme budget
    /// and returns whether the value changed; sanitizing the pasted
    /// text (line breaks, markup) is the host's responsibility.
    pub fn paste_text(&mut self, text: &str, max_graphemes: Option<usize>) -> bool {
        self.insert_str(text, max_graphemes)
    }

    /// Deletes from the caret to the next word boundary in the given
    /// direction.
    ///
    /// See [`next_word_boundary`] / [`prev_word_boundary`]: whitespace,
    /// punctuation, and symbol segments are skipped, so a backward
    /// delete over `",  "` removes it together with the word before it.
    ///
    /// An active selection takes precedence and is deleted instead,
    /// exactly as in [`TextEditCore::backspace`].
    ///
    /// The deletion is one history step and the range endpoints are
    /// snapped to grapheme boundaries of the new value (like
    /// [`TextEditCore::insert_str`]). Returns `false` (recording no
    /// history) when nothing lies between the caret and the boundary.
    pub fn delete_to_word_boundary(&mut self, forward: bool) -> bool {
        let target = if forward {
            next_word_boundary(&self.value, self.byte_index())
        } else {
            prev_word_boundary(&self.value, self.byte_index())
        };
        self.delete_to_byte_target(target)
    }

    /// Deletes from the caret to the next line (paragraph) break in
    /// the given direction.
    ///
    /// This core is layout-free, so a line break is a paragraph break
    /// (see [`prev_paragraph_boundary`] / [`next_paragraph_boundary`]):
    /// backward deletes to the start of the current paragraph, forward
    /// deletes through the terminator that ends it; a trailing `\n` or
    /// `\r\n` is deleted as part of the range.
    ///
    /// An active selection takes precedence and is deleted instead. One
    /// history step; returns `false` (recording no history) when the
    /// caret already sits on the target boundary.
    pub fn delete_to_line_break(&mut self, forward: bool) -> bool {
        let target = if forward {
            next_paragraph_boundary(&self.value, self.byte_index())
        } else {
            prev_paragraph_boundary(&self.value, self.byte_index())
        };
        self.delete_to_byte_target(target)
    }

    /// Transposes the two grapheme clusters around the caret.
    ///
    /// Flutter's `TransposeCharactersIntent`
    /// (`widgets/default_text_editing_shortcuts.dart:681-682` behind
    /// macOS Ctrl+T, action in `widgets/editable_text.dart:5590-5623`).
    ///
    /// Mid-text the clusters before and after the collapsed caret swap
    /// places and the caret advances past the pair; at the very end the
    /// last two clusters swap and the caret stays at the end.
    ///
    /// No-ops (returning `false`, recording no history) on an invalid
    /// core, a value of at most one cluster, a non-collapsed selection,
    /// or a caret at position `0` (`editable_text.dart:5591-5595`).
    ///
    /// One history step (`EditKind::Other`); the composing range is
    /// mapped through the length-neutral replacement.
    pub fn transpose_characters(&mut self) -> bool {
        if !self.valid || self.selection_range().is_some() || self.cursor == 0 {
            return false;
        }
        let len = self.grapheme_len();
        if len <= 1 {
            return false;
        }
        let start = if self.cursor >= len {
            len - 2
        } else {
            self.cursor - 1
        };
        let first_byte = self.byte_index_of_grapheme(start);
        let mid_byte = self.byte_index_of_grapheme(start + 1);
        let end_byte = self.byte_index_of_grapheme(start + 2);
        let mut swapped = self.value[mid_byte..end_byte].to_owned();
        swapped.push_str(&self.value[first_byte..mid_byte]);
        self.push_history_kind(EditKind::Other);
        self.value.replace_range(first_byte..end_byte, &swapped);
        self.invalidate_grapheme_len();
        self.anchor = None;
        self.cursor = (start + 2).min(self.refresh_grapheme_len());
        self.adjust_composing(start, start + 2, 2);
        true
    }

    /// Deletes the graphemes between the caret and `target_byte`
    /// (snapped to a grapheme boundary), or the active selection when
    /// one exists.
    ///
    /// Shared by the delete-to-boundary operations above so selection
    /// precedence, the single history step, and the caret's rest
    /// position (range start) stay identical for all of them. Boundary
    /// deletes are always `EditKind::Other`: each press is its own undo
    /// step and closes any typing group.
    fn delete_to_byte_target(&mut self, target_byte: usize) -> bool {
        if !self.valid {
            return false;
        }
        if self.selection_range().is_some() {
            self.push_history_kind(EditKind::Other);
            let deleted = self.delete_selection_inner();
            if deleted {
                self.refresh_grapheme_len();
            }
            return deleted;
        }
        let target = self.grapheme_index_of_byte(target_byte);
        if target == self.cursor {
            return false;
        }
        let (start, end) = if target < self.cursor {
            (target, self.cursor)
        } else {
            (self.cursor, target)
        };
        let start_byte = self.byte_index_of_grapheme(start);
        let end_byte = self.byte_index_of_grapheme(end);
        if end_byte <= start_byte {
            return false;
        }
        self.push_history_kind(EditKind::Other);
        self.value.replace_range(start_byte..end_byte, "");
        self.invalidate_grapheme_len();
        self.cursor = self.grapheme_index_of_byte(start_byte);
        self.anchor = None;
        self.refresh_grapheme_len();
        self.adjust_composing(start, end, 0);
        true
    }

    /// Deletes the selected clusters without recording history.
    ///
    /// Compound operations (insert-over-selection, selection-aware
    /// backspace/delete) call this after pushing a single snapshot for
    /// the whole operation, so one undo restores the exact
    /// pre-operation state including the selection.
    ///
    /// This helper only invalidates the length cache after its value
    /// write; the compound caller refreshes it once at the end of the
    /// whole operation.
    fn delete_selection_inner(&mut self) -> bool {
        let Some((start, end)) = self.selection_range() else {
            return false;
        };
        let start_byte = self.byte_index_of_grapheme(start);
        let end_byte = self.byte_index_of_grapheme(end);
        self.value.replace_range(start_byte..end_byte, "");
        self.invalidate_grapheme_len();
        self.cursor = start;
        self.anchor = None;
        // The length cache is invalidated, so the clamp inside
        // `adjust_composing` rescans the new value once; compound
        // callers that refresh afterwards (the insert path parks
        // the range instead) pay one extra user-paced scan rather
        // than a second mapping rule for the deletion half.
        self.adjust_composing(start, end, 0);
        true
    }

    /// Moves the caret one grapheme cluster left. With an active
    /// selection the caret collapses to the selection start without
    /// stepping further; otherwise it steps one cluster (an anchor
    /// sitting on the caret is just an empty selection and steps
    /// normally). The anchor is always cleared.
    pub fn move_left(&mut self) {
        if !self.valid {
            return;
        }
        self.close_undo_group();
        match self.selection_range() {
            Some((start, _end)) => self.cursor = start,
            None => self.cursor = self.cursor.saturating_sub(1),
        }
        self.anchor = None;
    }

    /// Moves the caret one grapheme cluster right. With an active
    /// selection the caret collapses to the selection end without
    /// stepping further; otherwise it steps one cluster. The anchor
    /// is always cleared.
    pub fn move_right(&mut self) {
        if !self.valid {
            return;
        }
        self.close_undo_group();
        if let Some((_start, end)) = self.selection_range() {
            self.cursor = end;
        } else {
            let len = self.grapheme_len();
            self.cursor = self.cursor.saturating_add(1).min(len);
        }
        self.anchor = None;
    }

    /// Extends the selection one grapheme cluster left: the anchor is
    /// preset to the caret when unset, then stays fixed while the
    /// caret (the focus) moves, possibly shrinking across it.
    pub const fn extend_left(&mut self) {
        if !self.valid {
            return;
        }
        self.close_undo_group();
        if self.anchor.is_none() {
            self.anchor = Some(self.cursor);
        }
        self.cursor = self.cursor.saturating_sub(1);
    }

    /// Extends the selection one grapheme cluster right: the anchor
    /// is preset to the caret when unset, then stays fixed while the
    /// caret (the focus) moves.
    pub fn extend_right(&mut self) {
        if !self.valid {
            return;
        }
        self.close_undo_group();
        if self.anchor.is_none() {
            self.anchor = Some(self.cursor);
        }
        let len = self.grapheme_len();
        self.cursor = self.cursor.saturating_add(1).min(len);
    }

    /// Moves the caret to the start of the value, clearing the anchor.
    pub const fn move_home(&mut self) {
        if !self.valid {
            return;
        }
        self.close_undo_group();
        self.cursor = 0;
        self.anchor = None;
    }

    /// Moves the caret to the end of the value, clearing the anchor.
    pub fn move_end(&mut self) {
        if !self.valid {
            return;
        }
        self.close_undo_group();
        self.cursor = self.grapheme_len();
        self.anchor = None;
    }

    /// Extends the selection to the start of the value, presetting
    /// the anchor to the caret when unset.
    pub const fn extend_home(&mut self) {
        if !self.valid {
            return;
        }
        self.close_undo_group();
        if self.anchor.is_none() {
            self.anchor = Some(self.cursor);
        }
        self.cursor = 0;
    }

    /// Extends the selection to the end of the value, presetting the
    /// anchor to the caret when unset.
    pub fn extend_end(&mut self) {
        if !self.valid {
            return;
        }
        self.close_undo_group();
        if self.anchor.is_none() {
            self.anchor = Some(self.cursor);
        }
        self.cursor = self.grapheme_len();
    }

    /// Moves the caret to the previous word boundary (see
    /// [`prev_word_boundary`]: whitespace, punctuation, and symbol
    /// segments are skipped).
    ///
    /// With `extend` the anchor stays fixed (preset to the caret when
    /// unset).
    ///
    /// Without it the anchor is cleared first, so the move starts from
    /// the caret (the focus) itself; even when a selection is active,
    /// this never collapses to a selection edge first (MD3 semantics).
    /// The anchor is left cleared either way when `extend` is `false`.
    pub fn move_word_left(&mut self, extend: bool) {
        if !self.valid {
            return;
        }
        self.close_undo_group();
        if extend {
            if self.anchor.is_none() {
                self.anchor = Some(self.cursor);
            }
        } else {
            self.anchor = None;
        }
        let target = prev_word_boundary(&self.value, self.byte_index());
        self.cursor = self.grapheme_index_of_byte(target);
    }

    /// Moves the caret to the next word boundary (see
    /// [`next_word_boundary`]); the `extend` contract matches
    /// [`TextEditCore::move_word_left`].
    pub fn move_word_right(&mut self, extend: bool) {
        if !self.valid {
            return;
        }
        self.close_undo_group();
        if extend {
            if self.anchor.is_none() {
                self.anchor = Some(self.cursor);
            }
        } else {
            self.anchor = None;
        }
        let target = next_word_boundary(&self.value, self.byte_index());
        self.cursor = self.grapheme_index_of_byte(target);
    }

    /// Moves the caret to the previous word boundary in secure
    /// (obscured) mode.
    ///
    /// Instead of the cleartext word structure, the move goes to the
    /// document start: with `extend`, the selection extends to the
    /// document start, otherwise the anchor is cleared and the caret
    /// lands at `0`. Flutter's obscured editing uses document/code-point
    /// boundaries rather than word boundaries
    /// (`widgets/editable_text.dart` › obscured boundary selection), so
    /// a secure word move never reveals where words begin or end.
    pub const fn move_word_left_secure(&mut self, extend: bool) {
        if extend {
            self.extend_home();
        } else {
            self.move_home();
        }
    }

    /// Moves the caret to the next word boundary in secure mode;
    /// see [`TextEditCore::move_word_left_secure`] (document end here).
    pub fn move_word_right_secure(&mut self, extend: bool) {
        if extend {
            self.extend_end();
        } else {
            self.move_end();
        }
    }

    /// Deletes from the caret to the next word boundary in secure
    /// (obscured) mode.
    ///
    /// Flutter's `_nextWordBoundary()` is the document boundary under
    /// `obscureText` (`widgets/editable_text.dart:5572-5573`), so a
    /// secure word-delete removes everything before (backward) or after
    /// (forward) the caret instead of one cleartext word: the caret
    /// position must never reveal where the secret's words begin or end
    /// (found-text-input WP-26-3/TXT-26).
    ///
    /// Selection precedence, the single history step, and the boundary
    /// no-op contract all match
    /// [`TextEditCore::delete_to_word_boundary`] via
    /// [`TextEditCore::delete_to_document_boundary`].
    pub fn delete_to_word_boundary_secure(&mut self, forward: bool) -> bool {
        self.delete_to_document_boundary(forward)
    }

    /// Selects the word around `grapheme_idx` (double-click selection):
    /// the anchor becomes the word's start and the caret its end.
    ///
    /// A position outside any word segment (whitespace/punctuation)
    /// selects the single grapheme cluster there; a position at the very
    /// end just places the caret (anchor cleared).
    ///
    /// With `obscured` the selection is document-wide regardless of
    /// position (anchor `0`, caret at the end): a secure field must not
    /// leak the cleartext word structure it is selecting over,
    /// mirroring Flutter's obscured document-boundary selection.
    pub fn select_word_at(&mut self, grapheme_idx: usize, obscured: bool) {
        if !self.valid {
            return;
        }
        self.close_undo_group();
        let len = self.grapheme_len();
        if obscured {
            self.anchor = Some(0);
            self.cursor = len;
            return;
        }
        let idx = grapheme_idx.min(len);
        let byte = self.byte_index_of_grapheme(idx);
        let end_byte = next_word_boundary(&self.value, byte);
        let start_byte = prev_word_boundary(&self.value, end_byte);
        if end_byte > start_byte && (start_byte..end_byte).contains(&byte) {
            let start = self.grapheme_index_of_byte(start_byte);
            let end = self.grapheme_index_of_byte(end_byte);
            self.anchor = Some(start);
            self.cursor = end;
        } else if idx < len {
            self.anchor = Some(idx);
            self.cursor = idx + 1;
        } else {
            self.anchor = None;
            self.cursor = idx;
        }
    }

    /// Selects the paragraph around `grapheme_idx` (triple-click
    /// selection, Flutter `widgets/text_selection.dart:3083`).
    ///
    /// The anchor becomes the paragraph's start (after the previous line
    /// break) and the caret the following paragraph's start, so a
    /// single-line value selects the whole text. The paragraph span
    /// includes its terminating break grapheme, matching the boundaries
    /// [`next_paragraph_boundary`] / [`prev_paragraph_boundary`] report.
    /// An empty paragraph span (empty value, or the position sits past
    /// the final break with nothing after it) just places the caret.
    ///
    /// With `obscured` the selection is document-wide regardless of
    /// position, mirroring [`TextEditCore::select_word_at`]: a secure
    /// field must not leak the cleartext paragraph structure.
    pub fn select_paragraph_at(&mut self, grapheme_idx: usize, obscured: bool) {
        if !self.valid {
            return;
        }
        self.close_undo_group();
        let len = self.grapheme_len();
        if obscured {
            self.anchor = Some(0);
            self.cursor = len;
            return;
        }
        let idx = grapheme_idx.min(len);
        let byte = self.byte_index_of_grapheme(idx);
        let end_byte = next_paragraph_boundary(&self.value, byte);
        let start_byte = prev_paragraph_boundary(&self.value, byte);
        let start = self.grapheme_index_of_byte(start_byte);
        let end = self.grapheme_index_of_byte(end_byte);
        if end > start {
            self.anchor = Some(start);
            self.cursor = end;
        } else {
            self.anchor = None;
            self.cursor = idx;
        }
    }

    /// Moves the caret to the next line (paragraph) break in the given
    /// direction (see [`prev_paragraph_boundary`] /
    /// [`next_paragraph_boundary`]).
    ///
    /// This core is layout-free, so a line break is a paragraph break.
    /// Backward lands on the current paragraph's start (pressing it
    /// again there stays put); forward lands on the following
    /// paragraph's start, i.e. just past the terminator (`\n` or
    /// `\r\n`) that ends the current paragraph. Soft-wrapped lines are
    /// not distinguished; that needs layout, which this core does not
    /// have. [`TextEditCore::move_home`] / [`TextEditCore::move_end`]
    /// remain the document-boundary moves.
    ///
    /// With `extend` the anchor stays fixed (preset to the caret when
    /// unset).
    ///
    /// Without `extend` the anchor is cleared first, so the move starts
    /// from the caret (the focus) itself; even when a selection is
    /// active, this never collapses to a selection edge first, matching
    /// [`TextEditCore::move_word_left`].
    pub fn move_to_line_break(&mut self, forward: bool, extend: bool) {
        if !self.valid {
            return;
        }
        self.close_undo_group();
        if extend {
            if self.anchor.is_none() {
                self.anchor = Some(self.cursor);
            }
        } else {
            self.anchor = None;
        }
        let target = if forward {
            next_paragraph_boundary(&self.value, self.byte_index())
        } else {
            prev_paragraph_boundary(&self.value, self.byte_index())
        };
        self.cursor = self.grapheme_index_of_byte(target);
    }

    /// Clears the value, resets the caret to `0`, clears the anchor,
    /// drops any composing range, and resets the affinity to downstream.
    ///
    /// Returns `true` when the value was non-empty. An already-empty
    /// value still normalizes caret, anchor, composing, and affinity but
    /// reports `false` because the text did not change. A no-op returning
    /// `false` on an invalid core.
    pub fn clear(&mut self) -> bool {
        if !self.valid {
            return false;
        }
        let changed = !self.value.is_empty();
        if changed {
            self.push_history_kind(EditKind::Other);
        }
        self.value.clear();
        self.cached_grapheme_len = Some(0);
        self.cursor = 0;
        self.anchor = None;
        self.composing = None;
        self.affinity = TextAffinity::Downstream;
        changed
    }

    /// Replaces the whole value, placing the caret at the end and
    /// clearing the anchor, any composing range, and resetting
    /// the affinity to downstream. This is an explicit state
    /// installation, so it also revives an invalid core (undoing
    /// the revival restores the invalid snapshot).
    pub fn set_value(&mut self, value: String) {
        // Record history only when the replacement actually changes
        // the editing state (text, validity, composing, affinity,
        // or the caret/anchor normalization it performs), so a
        // redundant `set_value` is not an undo step.
        let next_cursor = grapheme_count(&value);
        if self.value != value
            || self.cursor != next_cursor
            || self.anchor.is_some()
            || !self.valid
            || self.composing.is_some()
            || self.affinity != TextAffinity::Downstream
        {
            self.push_history_kind(EditKind::Other);
        }
        self.value = value;
        // The count computed above is the new cache entry and the
        // caret rest position — no second scan of the new value.
        self.cached_grapheme_len = Some(next_cursor);
        self.cursor = next_cursor;
        self.anchor = None;
        self.composing = None;
        self.affinity = TextAffinity::Downstream;
        self.valid = true;
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ComposingRange, MaxLengthEnforcement, SelectionDirection, TextAffinity, TextEditCore,
        TextEditSnapshot,
    };
    use std::collections::VecDeque;

    /// `x`, then `a` + combining acute (U+0301), then `b`: boundaries
    /// at bytes 0, 1, 4, and 5; three grapheme clusters.
    const COMBINING: &str = "xa\u{301}b";

    /// Family emoji: four emoji joined by ZWJ (U+200D). One extended
    /// grapheme cluster spanning 25 bytes.
    const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";

    /// Selects grapheme range `start..end` (anchor `start`, caret
    /// `end`) through the public movement surface.
    fn select_range(core: &mut TextEditCore, start: usize, end: usize) {
        core.set_cursor(start);
        for _ in start..end {
            core.extend_right();
        }
    }

    #[test]
    fn constructors_clamp_caret_and_anchor_to_grapheme_len() {
        let empty = TextEditCore::new();
        assert_eq!(empty.value(), "");
        assert_eq!(empty.cursor(), 0);
        assert_eq!(empty.anchor(), None);
        assert_eq!(empty.grapheme_len(), 0);
        assert_eq!(TextEditCore::default(), empty);

        let family = TextEditCore::with_value(format!("{FAMILY}x"));
        assert_eq!(family.grapheme_len(), 2);
        assert_eq!(family.cursor(), 2, "with_value rests the caret at the end");
        assert_eq!(family.anchor(), None);

        // Out-of-range caret and anchor (as a wrapper pub-field write
        // could leave behind) clamp to the grapheme length.
        let clamped = TextEditCore::from_parts("ab".to_owned(), 99, Some(99));
        assert_eq!(clamped.cursor(), 2);
        assert_eq!(clamped.anchor(), Some(2));
        assert!(
            !clamped.has_selection(),
            "anchor on the caret selects nothing"
        );
        assert_eq!(clamped.selection_range(), None);
        assert_eq!(clamped.selected_text(), "");

        let anchored = TextEditCore::from_parts(COMBINING.to_owned(), 99, Some(99));
        assert_eq!(anchored.cursor(), 3);
        assert_eq!(anchored.anchor(), Some(3));
        let wide_anchor = TextEditCore::from_parts("ab".to_owned(), 1, Some(99));
        assert_eq!(wide_anchor.anchor(), Some(2));
        assert_eq!(wide_anchor.selection_range(), Some((1, 2)));
        assert_eq!(wide_anchor.selected_text(), "b");
    }

    #[test]
    fn byte_and_grapheme_mapping_snap_down_and_clamp() {
        let core = TextEditCore::with_value(COMBINING.to_owned());
        assert_eq!(core.grapheme_len(), 3);
        assert_eq!(core.byte_index(), 5);
        for (grapheme, byte) in [(0, 0), (1, 1), (2, 4), (3, 5), (99, 5)] {
            assert_eq!(core.byte_index_of_grapheme(grapheme), byte, "{grapheme}");
        }
        // Interior bytes snap down to the containing cluster's index.
        for (byte, grapheme) in [(0, 0), (1, 1), (2, 1), (3, 1), (4, 2), (5, 3), (99, 3)] {
            assert_eq!(core.grapheme_index_of_byte(byte), grapheme, "{byte}");
        }

        // ZWJ sequence: only the endpoints are boundaries.
        let zwj = TextEditCore::with_value(FAMILY.to_owned());
        assert_eq!(zwj.grapheme_len(), 1);
        assert_eq!(zwj.byte_index_of_grapheme(0), 0);
        assert_eq!(zwj.byte_index_of_grapheme(1), FAMILY.len());
        assert_eq!(zwj.byte_index_of_grapheme(99), FAMILY.len());
        assert_eq!(zwj.grapheme_index_of_byte(10), 0);
        assert_eq!(zwj.grapheme_index_of_byte(FAMILY.len()), 1);
    }

    #[test]
    fn selection_ops_collapse_extend_and_shrink() {
        let mut core = TextEditCore::with_value("abcdef".to_owned());
        select_range(&mut core, 1, 3);
        assert_eq!(core.anchor(), Some(1));
        assert_eq!(core.cursor(), 3);
        assert!(core.has_selection());
        assert_eq!(core.selection_range(), Some((1, 3)));
        assert_eq!(core.selected_text(), "bc");

        // Plain moves collapse to the edge without an extra step.
        core.move_left();
        assert_eq!(core.cursor(), 1);
        assert_eq!(core.anchor(), None);

        select_range(&mut core, 1, 3);
        core.move_right();
        assert_eq!(core.cursor(), 3);
        assert_eq!(core.anchor(), None);

        // Extending presets the anchor, then shrinks across it.
        let mut core = TextEditCore::with_value("abcd".to_owned());
        core.set_cursor(2);
        core.extend_left();
        core.extend_left();
        assert_eq!(core.anchor(), Some(2));
        assert_eq!(core.selected_text(), "ab");
        core.extend_right();
        assert_eq!(core.selected_text(), "b");
        core.extend_right();
        assert_eq!(core.cursor(), 2);
        assert!(
            !core.has_selection(),
            "caret back on the anchor selects nothing"
        );
        assert_eq!(core.anchor(), Some(2), "an empty anchor is kept");
        // A plain move from an empty anchor steps normally.
        core.move_left();
        assert_eq!(core.cursor(), 1);
        assert_eq!(core.anchor(), None);

        // Extending at a boundary still presets the anchor.
        let mut edge = TextEditCore::with_value("ab".to_owned());
        edge.extend_right();
        assert_eq!(edge.anchor(), Some(2));
        assert_eq!(edge.cursor(), 2);

        // clear_selection leaves the caret in place.
        let mut core = TextEditCore::with_value("abcd".to_owned());
        select_range(&mut core, 1, 3);
        core.clear_selection();
        assert_eq!(core.anchor(), None);
        assert_eq!(core.cursor(), 3);
    }

    #[test]
    fn select_all_covers_zwj_and_combining_clusters() {
        let value = format!("a{FAMILY}e\u{301}b");
        let mut core = TextEditCore::with_value(value.clone());
        assert_eq!(core.grapheme_len(), 4);
        core.select_all();
        assert_eq!(core.anchor(), Some(0));
        assert_eq!(core.cursor(), 4);
        assert_eq!(core.selection_range(), Some((0, 4)));
        assert_eq!(core.selected_text(), value);

        let mut empty = TextEditCore::new();
        empty.select_all();
        assert_eq!(empty.anchor(), Some(0));
        assert_eq!(empty.cursor(), 0);
        assert!(!empty.has_selection());
        assert_eq!(empty.selected_text(), "");
    }

    #[test]
    fn home_end_and_extend_home_end() {
        let mut core = TextEditCore::with_value("abcd".to_owned());
        select_range(&mut core, 1, 3);
        core.move_home();
        assert_eq!(core.cursor(), 0);
        assert_eq!(core.anchor(), None);
        core.move_end();
        assert_eq!(core.cursor(), 4);
        assert_eq!(core.anchor(), None);

        core.set_cursor(2);
        core.extend_home();
        assert_eq!(core.anchor(), Some(2));
        assert_eq!(core.selected_text(), "ab");
        core.extend_end();
        assert_eq!(core.selected_text(), "cd");

        core.set_cursor(99);
        assert_eq!(core.cursor(), 4, "set_cursor clamps to the grapheme length");
        assert_eq!(core.anchor(), None);
    }

    #[test]
    fn word_moves_skip_punctuation_and_extend_or_collapse_to_focus() {
        let mut core = TextEditCore::with_value("hello,  world!  foo".to_owned());
        for expected in [16, 8, 0, 0] {
            core.move_word_left(false);
            assert_eq!(core.cursor(), expected);
            assert_eq!(core.anchor(), None);
        }
        for expected in [5, 13, 19, 19] {
            core.move_word_right(false);
            assert_eq!(core.cursor(), expected);
        }

        // extend=true keeps the anchor fixed across the move.
        let mut core = TextEditCore::with_value("hello,  world!  foo".to_owned());
        core.move_word_left(true);
        assert_eq!(core.anchor(), Some(19));
        assert_eq!(core.selected_text(), "foo");
        core.move_word_left(true);
        assert_eq!(core.selected_text(), "world!  foo");
        core.move_word_right(true);
        assert_eq!(core.selected_text(), "!  foo");
        // extend=false jumps from the focus (caret 13) by one word
        // boundary instead of collapsing to a selection edge first.
        core.move_word_left(false);
        assert_eq!(core.cursor(), 8);
        assert_eq!(core.anchor(), None);

        // Word moves land on grapheme indices over combining text.
        let mut core = TextEditCore::with_value("e\u{301}x foo".to_owned());
        assert_eq!(core.grapheme_len(), 6);
        core.move_word_left(false);
        assert_eq!(core.cursor(), 3);
        core.move_word_left(false);
        assert_eq!(core.cursor(), 0);
        core.move_word_right(false);
        assert_eq!(core.cursor(), 2);
    }

    #[test]
    fn selection_direction_is_derived_from_anchor_and_caret() {
        let mut core = TextEditCore::with_value("abcd".to_owned());
        assert_eq!(core.selection_direction(), None, "no anchor, no direction");

        select_range(&mut core, 1, 3);
        assert_eq!(
            core.selection_direction(),
            Some(SelectionDirection::Forward),
            "anchor before caret extends forward"
        );

        core.set_cursor(3);
        core.extend_left();
        core.extend_left();
        assert_eq!(core.anchor(), Some(3));
        assert_eq!(core.cursor(), 1);
        assert_eq!(
            core.selection_direction(),
            Some(SelectionDirection::Backward),
            "anchor after caret extends backward"
        );
        // Shrinking back across the anchor flips the direction.
        core.extend_right();
        core.extend_right();
        core.extend_right();
        assert_eq!(
            core.selection_direction(),
            Some(SelectionDirection::Forward),
            "caret past the anchor again reads forward"
        );

        let empty = TextEditCore::from_parts("ab".to_owned(), 1, Some(1));
        assert_eq!(
            empty.selection_direction(),
            None,
            "anchor on the caret selects nothing and has no direction"
        );
    }

    #[test]
    fn move_to_line_break_jumps_between_paragraphs_and_extends() {
        // Graphemes: a b \n c d \r\n e f (8); paragraph starts at
        // graphemes 0, 3, and 6.
        let mut core = TextEditCore::with_value("ab\ncd\r\nef".to_owned());
        assert_eq!(core.grapheme_len(), 8);

        core.set_cursor(4);
        core.move_to_line_break(false, false);
        assert_eq!(core.cursor(), 3, "back to the paragraph start");
        assert_eq!(core.anchor(), None);
        core.move_to_line_break(false, false);
        assert_eq!(core.cursor(), 3, "at the paragraph start it stays put");
        core.move_to_line_break(true, false);
        assert_eq!(core.cursor(), 6, "forward past the CRLF terminator");
        core.move_to_line_break(true, false);
        assert_eq!(core.cursor(), 8, "the last paragraph ends at the value end");

        // extend=true keeps the anchor fixed, preset when unset.
        core.set_cursor(1);
        core.move_to_line_break(true, true);
        assert_eq!(core.anchor(), Some(1));
        assert_eq!(core.cursor(), 3);
        assert_eq!(core.selected_text(), "b\n");
        // extend=false starts from the caret focus, like word moves:
        // the focus sits on the paragraph start (grapheme 3), so the
        // backward move stays there instead of collapsing to the
        // selection's anchor edge (grapheme 1) first.
        core.move_to_line_break(false, false);
        assert_eq!(core.cursor(), 3);
        assert_eq!(core.anchor(), None);

        // No terminator: forward lands on the end, backward on 0.
        let mut plain = TextEditCore::with_value("abc".to_owned());
        plain.set_cursor(1);
        plain.move_to_line_break(true, false);
        assert_eq!(plain.cursor(), 3);
        plain.move_to_line_break(false, false);
        assert_eq!(plain.cursor(), 0);
    }

    #[test]
    fn delete_to_word_boundary_uses_word_definition_and_selection_wins() {
        // Backward over the trailing word, then over punctuation and
        // spaces together with the word before them (the existing
        // word-boundary definition skips non-word segments).
        let mut core = TextEditCore::with_value("hello,  world!  foo".to_owned());
        assert!(core.delete_to_word_boundary(false));
        assert_eq!(core.value(), "hello,  world!  ");
        assert_eq!(core.cursor(), 16);
        assert!(core.delete_to_word_boundary(false));
        assert_eq!(core.value(), "hello,  ");
        assert_eq!(core.cursor(), 8);

        let mut core = TextEditCore::with_value("hello,  world!  foo".to_owned());
        core.set_cursor(0);
        assert!(core.delete_to_word_boundary(true));
        assert_eq!(core.value(), ",  world!  foo");
        assert_eq!(core.cursor(), 0);

        // From inside a word only the part up to its boundary goes.
        let mut core = TextEditCore::with_value("hello,  world!  foo".to_owned());
        core.set_cursor(10);
        assert!(core.delete_to_word_boundary(false));
        assert_eq!(core.value(), "hello,  rld!  foo");
        assert_eq!(core.cursor(), 8);
        let mut core = TextEditCore::with_value("hello,  world!  foo".to_owned());
        core.set_cursor(10);
        assert!(core.delete_to_word_boundary(true));
        assert_eq!(core.value(), "hello,  wo!  foo");
        assert_eq!(core.cursor(), 10);

        // Selection precedence: only the selection goes, as one step.
        let mut core = TextEditCore::with_value("hello,  world!  foo".to_owned());
        select_range(&mut core, 0, 5);
        assert!(core.delete_to_word_boundary(true));
        assert_eq!(core.value(), ",  world!  foo");
        assert_eq!(core.cursor(), 0);
        assert!(core.undo(), "one undo step");
        assert_eq!(core.value(), "hello,  world!  foo");
        assert_eq!(core.selected_text(), "hello");
        assert!(!core.can_undo(), "no second step was recorded");

        // At the boundary in each direction: no-op, no history.
        let mut core = TextEditCore::with_value("ab".to_owned());
        core.set_cursor(0);
        assert!(!core.delete_to_word_boundary(false));
        core.move_end();
        assert!(!core.delete_to_word_boundary(true));
        assert!(!core.can_undo());
    }

    #[test]
    fn delete_to_line_break_includes_terminator_and_selection_wins() {
        // Forward from mid-paragraph deletes through the \n.
        let mut core = TextEditCore::with_value("ab\ncd\r\nef".to_owned());
        core.set_cursor(1);
        assert!(core.delete_to_line_break(true));
        assert_eq!(core.value(), "acd\r\nef");
        assert_eq!(core.cursor(), 1);

        // Forward over a CRLF terminator deletes it as one unit.
        let mut core = TextEditCore::with_value("ab\ncd\r\nef".to_owned());
        core.set_cursor(4);
        assert!(core.delete_to_line_break(true));
        assert_eq!(core.value(), "ab\ncef");
        assert_eq!(core.cursor(), 4);
        assert!(core.undo(), "one history step for the boundary delete");
        assert_eq!(core.value(), "ab\ncd\r\nef");
        assert!(!core.can_undo());

        // Backward deletes to the paragraph start.
        let mut core = TextEditCore::with_value("ab\ncd\r\nef".to_owned());
        assert!(core.delete_to_line_break(false));
        assert_eq!(core.value(), "ab\ncd\r\n");
        assert_eq!(core.cursor(), 6);

        // Selection precedence: only the selection goes.
        let mut core = TextEditCore::with_value("ab\ncd".to_owned());
        select_range(&mut core, 0, 2);
        assert!(core.delete_to_line_break(true));
        assert_eq!(core.value(), "\ncd");
        assert_eq!(core.cursor(), 0);
        assert!(core.undo());
        assert_eq!(core.selected_text(), "ab");
        assert!(!core.can_undo());

        // On the boundary: no-op in both directions, no history.
        let mut core = TextEditCore::with_value("ab\ncd".to_owned());
        core.set_cursor(3);
        assert!(
            !core.delete_to_line_break(false),
            "already at paragraph start"
        );
        core.move_end();
        assert!(!core.delete_to_line_break(true), "already at value end");
        assert!(!core.can_undo());
        assert_eq!(core.value(), "ab\ncd");
    }

    #[test]
    fn transpose_characters_swaps_the_pair_around_the_caret() {
        // WP-25-6/TXT-04: Flutter `TransposeCharactersIntent`
        // (`editable_text.dart:5590-5623`) — mid-text swap, caret
        // advances past the pair; one history step.
        let mut core = TextEditCore::with_value("abc".to_owned());
        core.set_cursor(1);
        assert!(core.transpose_characters());
        assert_eq!(core.value(), "bac");
        assert_eq!(core.cursor(), 2);
        assert_eq!(core.anchor(), None);
        assert!(core.undo(), "transpose is one history step");
        assert_eq!(core.value(), "abc");
        assert_eq!(core.cursor(), 1);

        // At the end: the last two clusters swap, caret stays at end.
        let mut core = TextEditCore::with_value("abc".to_owned());
        assert!(core.transpose_characters(), "caret starts at the end");
        assert_eq!(core.value(), "acb");
        assert_eq!(core.cursor(), 3);

        // Grapheme clusters move whole (combining mark stays attached).
        let mut core = TextEditCore::with_value("e\u{301}x".to_owned());
        core.set_cursor(1);
        assert!(core.transpose_characters());
        assert_eq!(core.value(), "xe\u{301}");
        assert_eq!(core.cursor(), 2);
    }

    #[test]
    fn transpose_characters_noops_on_start_selection_and_short_values() {
        // Flutter guards: caret 0, non-collapsed selection, or at
        // most one character (`editable_text.dart:5591-5595`).
        let mut core = TextEditCore::with_value("abc".to_owned());
        core.set_cursor(0);
        assert!(!core.transpose_characters(), "caret 0 transposes nothing");
        assert_eq!(core.value(), "abc");
        assert!(!core.can_undo());

        let mut core = TextEditCore::with_value("abc".to_owned());
        select_range(&mut core, 0, 2);
        assert!(!core.transpose_characters(), "a selection blocks transpose");
        assert_eq!(core.value(), "abc");
        assert_eq!(core.selected_text(), "ab");

        let mut core = TextEditCore::with_value("a".to_owned());
        assert!(!core.transpose_characters(), "one cluster cannot swap");
        let mut core = TextEditCore::with_value(String::new());
        assert!(!core.transpose_characters(), "empty value cannot swap");
        assert!(!core.can_undo());
    }

    #[test]
    fn delete_to_document_boundary_spans_paragraphs_and_selection_wins() {
        // WP-25-6/TXT-05 rest: the obscured `_linebreak()` delete
        // runs to the document edge, not the paragraph break.
        let mut core = TextEditCore::with_value("ab\ncd\nef".to_owned());
        core.set_cursor(4);
        assert!(core.delete_to_document_boundary(false));
        assert_eq!(core.value(), "d\nef");
        assert_eq!(core.cursor(), 0);
        assert!(core.undo(), "one history step");
        assert_eq!(core.value(), "ab\ncd\nef");

        let mut core = TextEditCore::with_value("ab\ncd\nef".to_owned());
        core.set_cursor(1);
        assert!(core.delete_to_document_boundary(true));
        assert_eq!(core.value(), "a");
        assert_eq!(core.cursor(), 1);

        // Selection precedence with a caret inside the selection.
        let mut core = TextEditCore::with_value("ab\ncd".to_owned());
        select_range(&mut core, 1, 4);
        assert!(core.delete_to_document_boundary(true));
        assert_eq!(core.value(), "ad");
        assert_eq!(core.cursor(), 1);

        // On the boundary: no-op, no history.
        let mut core = TextEditCore::with_value("ab".to_owned());
        core.set_cursor(0);
        assert!(!core.delete_to_document_boundary(false));
        core.move_end();
        assert!(!core.delete_to_document_boundary(true));
        assert!(!core.can_undo());
        assert_eq!(core.value(), "ab");
    }

    #[test]
    fn insert_over_selection_credits_freed_capacity() {
        // Selection frees its clusters: "abc" minus "ab" leaves room
        // for exactly the inserted "de" under a limit of 3.
        let mut core = TextEditCore::with_value("abc".to_owned());
        select_range(&mut core, 0, 2);
        assert!(core.insert_str("de", Some(3)));
        assert_eq!(core.value(), "dec");
        assert_eq!(core.cursor(), 2);
        assert_eq!(core.anchor(), None);

        // No selection: the insert truncates to the remaining budget.
        let mut core = TextEditCore::with_value("abc".to_owned());
        assert!(core.insert_str("def", Some(4)));
        assert_eq!(core.value(), "abcd");
        assert_eq!(core.cursor(), 4);

        // A full budget rejects the insert and keeps the selection.
        let mut core = TextEditCore::with_value("abc".to_owned());
        select_range(&mut core, 0, 2);
        assert!(!core.insert_str("de", Some(1)));
        assert!(!core.insert_str("de", Some(0)));
        assert_eq!(core.value(), "abc");
        assert_eq!(
            core.selected_text(),
            "ab",
            "rejected inserts keep the selection"
        );

        // An empty insert is a no-op and keeps the selection too.
        assert!(!core.insert_str("", None));
        assert_eq!(core.selected_text(), "ab");
        assert!(core.insert_str("d", Some(2)));
        assert_eq!(core.value(), "dc");
        assert_eq!(core.cursor(), 1);
    }

    #[test]
    fn insert_rests_caret_after_merged_cluster_prefix() {
        // A combining mark after its base merges into one cluster:
        // the caret stays at grapheme index 1.
        let mut core = TextEditCore::with_value("e".to_owned());
        assert!(core.insert_char('\u{301}', None));
        assert_eq!(core.value(), "e\u{301}");
        assert_eq!(core.grapheme_len(), 1);
        assert_eq!(core.cursor(), 1);

        // Inserting between a base and a following cluster: the caret
        // rests after the merged prefix, before the next cluster.
        let mut core = TextEditCore::with_value("ex".to_owned());
        core.set_cursor(1);
        assert!(core.insert_str("\u{301}", None));
        assert_eq!(core.value(), "e\u{301}x");
        assert_eq!(core.cursor(), 1);
        assert_eq!(core.grapheme_len(), 2);

        // A ZWJ sequence is one inserted cluster.
        let mut core = TextEditCore::new();
        assert!(core.insert_str(FAMILY, None));
        assert_eq!(core.grapheme_len(), 1);
        assert_eq!(core.cursor(), 1);

        // insert_char honours capacity like insert_str.
        let mut core = TextEditCore::with_value("ab".to_owned());
        assert!(!core.insert_char('c', Some(2)));
        assert_eq!(core.value(), "ab");
        assert!(core.insert_char('c', Some(3)));
        assert_eq!(core.value(), "abc");
    }

    #[test]
    fn backspace_and_delete_forward_are_selection_aware_clusters() {
        let mut core = TextEditCore::with_value(format!("{FAMILY}x"));
        assert!(core.backspace());
        assert_eq!(core.value(), FAMILY);
        assert!(core.backspace(), "the ZWJ sequence deletes whole");
        assert_eq!(core.value(), "");
        assert!(!core.backspace());

        let mut core = TextEditCore::with_value(COMBINING.to_owned());
        core.set_cursor(0);
        assert!(core.delete_forward());
        assert_eq!(core.value(), "a\u{301}b");
        assert_eq!(core.cursor(), 0);
        core.move_end();
        assert!(!core.delete_forward());

        // With a selection both keys delete the selection and rest
        // the caret at its start.
        let mut core = TextEditCore::with_value("e\u{301}x".to_owned());
        core.move_left();
        core.extend_left();
        assert_eq!(core.selected_text(), "e\u{301}");
        assert!(core.backspace());
        assert_eq!(core.value(), "x");
        assert_eq!(core.cursor(), 0);
        assert_eq!(core.anchor(), None);

        let mut core = TextEditCore::with_value("abcdef".to_owned());
        select_range(&mut core, 1, 4);
        assert!(core.delete_forward());
        assert_eq!(core.value(), "aef");
        assert_eq!(core.cursor(), 1);
        assert!(!core.delete_selection());
        assert_eq!(core.value(), "aef");
    }

    #[test]
    fn clear_and_set_value_reset_caret_and_anchor() {
        let mut core = TextEditCore::with_value("abc".to_owned());
        core.select_all();
        assert!(core.clear());
        assert_eq!(core.value(), "");
        assert_eq!(core.cursor(), 0);
        assert_eq!(core.anchor(), None);
        assert!(!core.clear(), "clearing an empty value reports no change");

        core.set_value("e\u{301}x".to_owned());
        assert_eq!(core.cursor(), 2);
        assert_eq!(core.anchor(), None);
        core.select_all();
        core.set_value(FAMILY.to_owned());
        assert_eq!(core.cursor(), 1);
        assert_eq!(core.grapheme_len(), 1);
        assert_eq!(core.anchor(), None);
    }

    #[test]
    fn undo_redo_round_trip_insert_and_backspace() {
        let mut core = TextEditCore::new();
        assert!(!core.can_undo() && !core.can_redo());
        assert!(!core.undo() && !core.redo());

        assert!(core.insert_str("abc", None));
        assert!(core.can_undo());
        assert!(!core.can_redo());
        assert!(core.backspace());
        assert_eq!(core.value(), "ab");

        assert!(core.undo(), "undo the backspace");
        assert_eq!(core.value(), "abc");
        assert_eq!(core.cursor(), 3);
        assert!(core.can_redo());

        assert!(core.undo(), "undo the insert");
        assert_eq!(core.value(), "");
        assert_eq!(core.cursor(), 0);
        assert!(!core.can_undo());
        assert!(!core.undo(), "exhausted history is a no-op");

        assert!(core.redo(), "redo the insert");
        assert_eq!(core.value(), "abc");
        assert!(core.redo(), "redo the backspace");
        assert_eq!(core.value(), "ab");
        assert_eq!(core.cursor(), 2);
        assert!(!core.can_redo());
        assert!(!core.redo());
    }

    #[test]
    fn undo_restores_selection_replaced_by_insert_as_one_step() {
        let mut core = TextEditCore::with_value("abcdef".to_owned());
        select_range(&mut core, 1, 4);
        assert!(core.insert_str("X", None));
        assert_eq!(core.value(), "aXef");
        assert_eq!(core.cursor(), 2);
        assert_eq!(core.anchor(), None);

        assert!(core.undo(), "one undo covers delete-selection + insert");
        assert_eq!(core.value(), "abcdef");
        assert_eq!(core.anchor(), Some(1), "pre-edit selection restored");
        assert_eq!(core.cursor(), 4);
        assert_eq!(core.selected_text(), "bcd");
        assert!(!core.can_undo(), "no second step was recorded");

        assert!(core.redo());
        assert_eq!(core.value(), "aXef");
    }

    #[test]
    fn noop_and_rejected_edits_record_no_history() {
        let mut core = TextEditCore::new();
        assert!(!core.backspace());
        assert!(!core.delete_forward());
        assert!(!core.delete_selection());
        assert!(!core.clear());
        assert!(!core.insert_str("", None));
        assert!(!core.can_undo(), "no-ops must not create undo steps");

        let mut core = TextEditCore::with_value("ab".to_owned());
        assert!(!core.insert_char('c', Some(2)), "full budget rejects");
        assert!(!core.can_undo(), "rejected inserts record nothing");
        core.set_cursor(0);
        assert!(core.delete_forward());
        assert_eq!(core.value(), "b");
        assert!(core.undo());
        assert_eq!(core.value(), "ab");
        assert_eq!(core.cursor(), 0);
    }

    #[test]
    fn delete_clear_and_set_value_are_undoable() {
        let mut core = TextEditCore::with_value("e\u{301}x".to_owned());
        select_range(&mut core, 0, 1);
        assert!(core.delete_selection());
        assert_eq!(core.value(), "x");
        assert!(core.undo());
        assert_eq!(core.value(), "e\u{301}x");
        assert_eq!(core.selected_text(), "e\u{301}");

        assert!(core.clear());
        assert_eq!(core.value(), "");
        assert!(core.undo());
        assert_eq!(core.value(), "e\u{301}x");

        core.set_value(FAMILY.to_owned());
        assert_eq!(core.value(), FAMILY);
        assert!(core.undo());
        assert_eq!(core.value(), "e\u{301}x");
        assert!(core.redo());
        assert_eq!(core.value(), FAMILY);

        // A redundant set_value (same text, caret already at the end,
        // no anchor) is not an undo step.
        let mut settled = TextEditCore::with_value("ab".to_owned());
        settled.set_value("ab".to_owned());
        assert!(!settled.can_undo());
    }

    #[test]
    fn new_edit_clears_redo_and_movement_records_nothing() {
        let mut core = TextEditCore::with_value("ab".to_owned());
        assert!(core.insert_str("c", None));
        core.move_left();
        core.move_right();
        core.select_all();
        assert!(core.undo(), "movement added no steps; undo the insert");
        assert_eq!(core.value(), "ab");
        assert_eq!(core.anchor(), None, "pre-insert snapshot had no anchor");
        assert!(core.can_redo());

        assert!(core.insert_str("z", None), "a fresh edit invalidates redo");
        assert_eq!(core.value(), "abz");
        assert!(!core.can_redo());
        assert!(!core.redo());
    }

    #[test]
    fn typing_burst_coalesces_into_one_undo_step() {
        let mut core = TextEditCore::new();
        for ch in "hello".chars() {
            assert!(core.insert_char(ch, None));
        }
        assert_eq!(core.value(), "hello");
        assert_eq!(core.cursor(), 5);
        assert_eq!(
            core.history.undo_stack.len(),
            1,
            "five single-grapheme inserts record one snapshot"
        );

        assert!(core.undo(), "one undo reverts the whole burst");
        assert_eq!(core.value(), "");
        assert_eq!(core.cursor(), 0);
        assert!(!core.can_undo());

        assert!(core.redo(), "redo restores the burst end exactly");
        assert_eq!(core.value(), "hello");
        assert_eq!(core.cursor(), 5);
        assert!(!core.can_redo());
    }

    #[test]
    fn delete_direction_change_starts_a_new_undo_step() {
        let mut core = TextEditCore::with_value("abcdef".to_owned());
        core.set_cursor(3);
        assert!(core.backspace());
        assert!(core.backspace());
        assert_eq!(core.value(), "adef");
        assert_eq!(core.cursor(), 1);
        assert!(core.delete_forward());
        assert!(core.delete_forward());
        assert_eq!(core.value(), "af");
        assert_eq!(core.cursor(), 1);
        assert_eq!(
            core.history.undo_stack.len(),
            2,
            "backward burst and forward burst are separate steps"
        );

        assert!(core.undo(), "undo the forward-delete burst");
        assert_eq!(core.value(), "adef");
        assert_eq!(core.cursor(), 1);
        assert!(core.undo(), "undo the backward-delete burst");
        assert_eq!(core.value(), "abcdef");
        assert_eq!(core.cursor(), 3);
        assert!(!core.can_undo());
    }

    #[test]
    fn movement_and_selection_jump_break_the_group() {
        // A caret move between inserts splits the burst in two.
        let mut core = TextEditCore::new();
        assert!(core.insert_char('a', None));
        assert!(core.insert_char('b', None));
        core.move_left();
        assert!(core.insert_char('x', None));
        assert_eq!(core.value(), "axb");
        assert!(core.undo());
        assert_eq!(core.value(), "ab");
        assert_eq!(core.cursor(), 1, "snapshot taken after the move");
        assert!(core.undo());
        assert_eq!(core.value(), "");
        assert!(!core.can_undo());

        // A set-cursor jump does the same, even to the same spot.
        let mut core = TextEditCore::new();
        assert!(core.insert_char('a', None));
        assert!(core.insert_char('b', None));
        core.set_cursor(0);
        assert!(core.insert_char('x', None));
        assert_eq!(core.value(), "xab");
        assert!(core.undo());
        assert_eq!(core.value(), "ab");
        assert_eq!(core.cursor(), 0);
        assert!(core.undo());
        assert_eq!(core.value(), "");
        assert!(!core.can_undo());
    }

    #[test]
    fn paste_and_selection_replacing_inserts_are_their_own_steps() {
        // A multi-grapheme insert (the paste shape) never coalesces
        // with the typing around it, and closes the group after it.
        let mut core = TextEditCore::new();
        assert!(core.insert_char('a', None));
        assert!(core.insert_str("XYZ", None));
        assert!(core.insert_char('b', None));
        assert_eq!(core.value(), "aXYZb");
        assert_eq!(core.history.undo_stack.len(), 3);
        assert!(core.undo());
        assert_eq!(core.value(), "aXYZ");
        assert_eq!(core.cursor(), 4);
        assert!(core.undo(), "the paste is one step");
        assert_eq!(core.value(), "a");
        assert_eq!(core.cursor(), 1);
        assert!(core.undo());
        assert_eq!(core.value(), "");
        assert!(!core.can_undo());

        // Replacing a selection is its own step too, restoring the
        // selection on undo.
        let mut core = TextEditCore::new();
        assert!(core.insert_char('a', None));
        assert!(core.insert_char('b', None));
        select_range(&mut core, 0, 2);
        assert!(core.insert_char('x', None));
        assert_eq!(core.value(), "x");
        assert!(core.undo());
        assert_eq!(core.value(), "ab");
        assert_eq!(core.selected_text(), "ab");
        assert!(core.undo(), "then the typing burst as one step");
        assert_eq!(core.value(), "");
        assert!(!core.can_undo());
    }

    #[test]
    fn delete_to_boundary_is_its_own_step_each_press() {
        let mut core = TextEditCore::with_value("aa bb".to_owned());
        assert!(core.delete_to_word_boundary(false));
        assert_eq!(core.value(), "aa ");
        assert!(core.delete_to_word_boundary(false));
        assert_eq!(core.value(), "");
        assert_eq!(
            core.history.undo_stack.len(),
            2,
            "boundary deletes do not coalesce"
        );
        assert!(core.undo());
        assert_eq!(core.value(), "aa ");
        assert_eq!(core.cursor(), 3);
        assert!(core.undo());
        assert_eq!(core.value(), "aa bb");
        assert_eq!(core.cursor(), 5);
        assert!(!core.can_undo());
    }

    #[test]
    fn undo_history_is_capped_at_100_snapshots() {
        let mut core = TextEditCore::new();
        let chars: Vec<char> = (0..101_u32)
            .filter_map(|offset| char::from_u32(0x100 + offset))
            .collect();
        assert_eq!(chars.len(), 101);
        // Bare consecutive inserts would coalesce into one group (one
        // snapshot), so force one snapshot per insert with a caret
        // move between inserts — every movement closes the group.
        for &ch in &chars {
            assert!(core.insert_char(ch, None));
            core.set_cursor(core.cursor());
        }
        assert_eq!(core.grapheme_len(), 101);

        for step in 0..100 {
            assert!(core.undo(), "undo step {step} of the retained window");
        }
        assert!(
            !core.can_undo(),
            "the oldest snapshot was dropped by the cap"
        );
        assert!(!core.undo());
        assert_eq!(
            core.value(),
            chars[0].to_string(),
            "only the first insert remains beyond the retained window"
        );
        assert_eq!(core.grapheme_len(), 1);
    }

    #[test]
    fn undo_spans_grapheme_clusters_and_equality_ignores_history() {
        let mut core = TextEditCore::new();
        assert!(core.insert_str(FAMILY, None));
        assert!(core.backspace());
        assert_eq!(core.value(), "");
        assert!(core.undo());
        assert_eq!(core.value(), FAMILY, "ZWJ sequence restored whole");

        // Same editing state, different history: equal cores.
        let fresh = TextEditCore::from_parts(FAMILY.to_owned(), 1, None);
        assert_eq!(core, fresh);
        assert!(core.can_undo());
        assert!(!fresh.can_undo());
    }

    #[test]
    fn grapheme_len_cache_stays_correct_after_every_mutation() {
        // After each operation the cached length must equal an
        // independent scan of the value, including undo/redo
        // restores (which repopulate the cache from the snapshot).
        fn assert_cached(core: &TextEditCore, expected: usize) {
            assert_eq!(
                core.cached_grapheme_len,
                Some(expected),
                "cache after op on {:?}",
                core.value()
            );
            assert_eq!(core.grapheme_len(), expected);
            assert_eq!(core.grapheme_len(), expected, "repeated reads agree");
        }

        let mut core = TextEditCore::new();
        assert_cached(&core, 0);

        assert!(core.insert_str(COMBINING, None));
        assert_cached(&core, 3);

        assert!(core.insert_char('\u{301}', None));
        assert_cached(&core, 3);

        // Backspace removes the merged `b` + combining cluster whole.
        assert!(core.backspace());
        assert_cached(&core, 2);

        core.set_cursor(1);
        assert_cached(&core, 2);
        assert!(core.delete_forward());
        assert_cached(&core, 1);

        select_range(&mut core, 0, 1);
        assert!(core.delete_selection());
        assert_cached(&core, 0);

        assert!(core.undo(), "undo the selection delete");
        assert_cached(&core, 1);
        assert!(core.redo(), "redo the selection delete");
        assert_cached(&core, 0);

        core.set_value(FAMILY.to_owned());
        assert_cached(&core, 1);
        assert!(core.undo());
        assert_cached(&core, 0);
        assert!(core.redo());
        assert_cached(&core, 1);

        assert!(core.clear());
        assert_cached(&core, 0);
        assert!(core.undo());
        assert_cached(&core, 1);
    }

    #[test]
    fn history_transfer_preserves_undo_and_redo() {
        let mut core = TextEditCore::new();
        assert!(core.insert_str("ab", None));
        assert!(core.insert_char('c', None));
        assert_eq!(core.value(), "abc");

        // Take the stacks into a rebuilt core over a different value:
        // the recorded history must survive the re-base.
        let (undo_stack, redo_stack) = core.take_history();
        assert!(!core.can_undo() && !core.can_redo(), "take empties stacks");

        let mut rebuilt = TextEditCore::from_parts("xyz".to_owned(), 3, None);
        rebuilt.restore_history(undo_stack, redo_stack);
        assert_eq!(rebuilt.grapheme_len(), 3);
        assert_eq!(rebuilt.cached_grapheme_len, Some(3));
        assert!(rebuilt.can_undo());

        assert!(rebuilt.undo(), "undo reaches the pre-insert snapshot");
        assert_eq!(rebuilt.value(), "ab");
        assert_eq!(rebuilt.cursor(), 2);
        assert!(rebuilt.undo());
        assert_eq!(rebuilt.value(), "");
        assert!(!rebuilt.can_undo());
        assert!(rebuilt.can_redo());

        // restore_history onto a plain core replays the same stacks.
        let (undo_stack, redo_stack) = rebuilt.take_history();
        let mut target = TextEditCore::with_value("q".to_owned());
        target.restore_history(undo_stack, redo_stack);
        assert!(!target.can_undo());
        assert!(target.can_redo());
        assert!(target.redo());
        assert_eq!(target.value(), "ab");
    }

    #[test]
    fn restore_history_caps_stacks_like_pushes_do() {
        // Foreign stacks longer than the cap lose their oldest
        // entries, exactly as push_capped drops them one by one.
        let snapshots: VecDeque<TextEditSnapshot> = (0..105)
            .map(|n| {
                let value = format!("v{n}");
                TextEditSnapshot {
                    grapheme_len: value.chars().count(),
                    value,
                    cursor: 0,
                    anchor: None,
                    affinity: TextAffinity::Downstream,
                    composing: None,
                    valid: true,
                }
            })
            .collect();
        let mut core = TextEditCore::new();
        core.restore_history(snapshots, VecDeque::new());
        assert_eq!(core.history.undo_stack.len(), 100);
        assert_eq!(
            core.history
                .undo_stack
                .front()
                .map(|snapshot| snapshot.value.as_str()),
            Some("v5"),
            "the five oldest snapshots were dropped"
        );
        for _ in 0..100 {
            assert!(core.undo());
        }
        assert!(!core.can_undo());
        assert_eq!(core.value(), "v5");
    }

    #[test]
    fn sync_from_parts_preserving_history_rebases_and_keeps_undo() {
        let mut core = TextEditCore::from_parts("one".to_owned(), 3, None);
        assert!(core.insert_str(" two", None));
        assert_eq!(core.value(), "one two");
        // External pub-field write in a wrapper, re-based through the
        // public sync: history must survive the re-base.
        core.sync_from_parts_preserving_history("ONE".to_owned(), 99, Some(99));
        assert_eq!(core.value(), "ONE");
        assert_eq!(core.cursor(), 3, "caret clamped to the grapheme len");
        assert_eq!(core.anchor(), Some(3));
        assert_eq!(core.grapheme_len(), 3);
        assert!(core.can_undo(), "undo history survives the re-base");
        assert!(core.undo());
        assert_eq!(core.value(), "one");
    }

    #[test]
    fn cut_and_paste_selection_are_single_undo_steps() {
        let mut core = TextEditCore::with_value("hello world".to_owned());
        assert_eq!(core.cut_selection(), None, "no selection, no cut");
        core.set_cursor(5);
        core.extend_right();
        core.extend_right();
        assert_eq!(core.cut_selection(), Some(" w".to_owned()));
        assert_eq!(core.value(), "helloorld");
        assert_eq!(core.cursor(), 5);
        assert!(core.paste_text(" w", None));
        assert_eq!(core.value(), "hello world");
        assert!(!core.paste_text("", None));
        assert!(core.undo(), "paste is one step");
        assert_eq!(core.value(), "helloorld");
        assert!(core.undo(), "cut is one step");
        assert_eq!(core.value(), "hello world");
        assert!(!core.can_undo());
    }

    #[test]
    fn select_word_at_selects_word_single_grapheme_or_caret() {
        let mut core = TextEditCore::with_value("hello world".to_owned());
        // Inside `world` (grapheme 7): the whole word is selected.
        core.select_word_at(7, false);
        assert_eq!(core.anchor(), Some(6));
        assert_eq!(core.cursor(), 11);
        assert_eq!(core.selected_text(), "world");
        // On the space (grapheme 5, outside any word segment): the
        // single cluster there is selected.
        core.select_word_at(5, false);
        assert_eq!(core.anchor(), Some(5));
        assert_eq!(core.cursor(), 6);
        assert_eq!(core.selected_text(), " ");
        // At the very end: caret only, no anchor.
        core.select_word_at(11, false);
        assert_eq!(core.anchor(), None);
        assert_eq!(core.cursor(), 11);
        // Past the end clamps to the end caret.
        core.select_word_at(99, false);
        assert_eq!(core.cursor(), 11);
        assert_eq!(core.anchor(), None);
    }

    #[test]
    fn select_paragraph_at_selects_paragraph_document_or_caret() {
        // Triple-click selection (Flutter
        // `widgets/text_selection.dart:3083`): the paragraph around
        // the position, terminator grapheme included.
        let mut core = TextEditCore::with_value("ab\ncde\nf".to_owned());
        core.select_paragraph_at(4, false);
        assert_eq!(core.anchor(), Some(3));
        assert_eq!(core.cursor(), 7);
        assert_eq!(core.selected_text(), "cde\n");
        // First paragraph from inside it.
        core.select_paragraph_at(1, false);
        assert_eq!((core.anchor(), core.cursor()), (Some(0), 3));
        assert_eq!(core.selected_text(), "ab\n");
        // Single-line value: the whole text (the common field case).
        let mut core = TextEditCore::with_value("hello world".to_owned());
        core.select_paragraph_at(2, false);
        assert_eq!((core.anchor(), core.cursor()), (Some(0), 11));
        // Past the end clamps into the last paragraph.
        core.select_paragraph_at(99, false);
        assert_eq!((core.anchor(), core.cursor()), (Some(0), 11));
        // Empty value: caret only.
        let mut core = TextEditCore::new();
        core.select_paragraph_at(0, false);
        assert_eq!((core.anchor(), core.cursor()), (None, 0));
        // Obscured: document-wide, no paragraph structure leaked.
        let mut core = TextEditCore::with_value("ab\ncde".to_owned());
        core.select_paragraph_at(4, true);
        assert_eq!((core.anchor(), core.cursor()), (Some(0), 6));
    }

    #[test]
    fn set_selection_clamps_anchor_and_caret_to_the_value() {
        let mut core = TextEditCore::with_value("hello".to_owned());
        core.set_selection(1, 99);
        assert_eq!(core.anchor(), Some(1));
        assert_eq!(core.cursor(), 5);
        assert_eq!(core.selected_text(), "ello");
        core.set_selection(99, 0);
        assert_eq!(core.anchor(), Some(5));
        assert_eq!(core.cursor(), 0);
        assert_eq!(
            core.selection_direction(),
            Some(SelectionDirection::Backward)
        );
    }

    #[test]
    fn secure_word_ops_use_document_boundaries() {
        let mut core = TextEditCore::with_value("hello world".to_owned());
        // Secure word selection is document-wide from any position.
        core.select_word_at(7, true);
        assert_eq!(core.anchor(), Some(0));
        assert_eq!(core.cursor(), 11);
        assert_eq!(core.selected_text(), "hello world");

        // Secure word moves go to the document edges, not word edges.
        core.move_word_left_secure(false);
        assert_eq!((core.cursor(), core.anchor()), (0, None));
        core.set_cursor(5);
        core.move_word_right_secure(true);
        assert_eq!((core.cursor(), core.anchor()), (11, Some(5)));
        core.move_word_left_secure(true);
        assert_eq!((core.cursor(), core.anchor()), (0, Some(5)));
        core.move_word_right_secure(false);
        assert_eq!((core.cursor(), core.anchor()), (11, None));

        // WP-26-3/TXT-26: a secure word-delete goes to the document
        // boundary (`editable_text.dart:5572-5573`), never to the
        // cleartext word edge at 6 — backward from inside "world"
        // removes everything before the caret in one step.
        core.set_cursor(8);
        assert!(core.delete_to_word_boundary_secure(false));
        assert_eq!(core.value(), "rld");
        assert_eq!(core.cursor(), 0);
        // Forward removes everything after the caret.
        assert!(core.delete_to_word_boundary_secure(true));
        assert_eq!(core.value(), "");
        assert!(!core.delete_to_word_boundary_secure(false));
        assert!(!core.delete_to_word_boundary_secure(true));
        // An active selection still wins over the boundary, exactly
        // as in the cleartext word-delete.
        let mut core = TextEditCore::with_value("hello world".to_owned());
        core.set_selection(6, 11);
        assert!(core.delete_to_word_boundary_secure(false));
        assert_eq!(core.value(), "hello ");
        assert_eq!(core.cursor(), 6);
    }

    #[test]
    fn affinity_defaults_downstream_and_round_trips_through_undo() {
        // Flutter `TextSelection.collapsed` defaults to downstream
        // affinity (`services/text_editing.dart:30`); layout-aware
        // consumers set upstream at a soft wrap, and the snapshot
        // must carry the affinity through undo/redo (T12).
        let mut core = TextEditCore::with_value("ab".to_owned());
        assert_eq!(core.affinity(), TextAffinity::Downstream);
        core.set_cursor_with_affinity(1, TextAffinity::Upstream);
        assert_eq!(core.affinity(), TextAffinity::Upstream);
        assert!(core.insert_char('x', None));
        assert_eq!(core.value(), "axb");
        assert_eq!(
            core.affinity(),
            TextAffinity::Upstream,
            "logical edits preserve the stored affinity"
        );
        assert!(core.undo());
        assert_eq!(core.value(), "ab");
        assert_eq!(
            core.affinity(),
            TextAffinity::Upstream,
            "undo restores the pre-edit affinity"
        );
        assert!(core.redo());
        assert_eq!(core.affinity(), TextAffinity::Upstream);
        core.set_value("q".to_owned());
        assert_eq!(
            core.affinity(),
            TextAffinity::Downstream,
            "set_value resets to the Flutter collapsed default"
        );
    }

    #[test]
    fn visual_moves_apply_metrics_targets_with_affinity_and_extend() {
        // Layout snapshot for "aaa bbb ccc" soft-wrapped after each
        // trailing space (10px per grapheme, 20px lines) — the same
        // fixture shape as the metrics module tests. Flutter binds
        // ArrowUp/Down to the adjacent line and PageUp/Down to the
        // adjacent page (`default_text_editing_shortcuts.dart:199-291`).
        use crate::display::{TextLayoutCluster, TextLayoutLine, TextLayoutMetrics};
        let line = |start: usize, text: &str, top: f32, hard: bool| {
            let clusters: Vec<TextLayoutCluster> = text
                .chars()
                .enumerate()
                .map(|(offset, ch)| TextLayoutCluster {
                    grapheme_start: start + offset,
                    grapheme_end: start + offset + 1,
                    x: crate::numeric::usize_to_f32(offset) * 10.0,
                    advance: 10.0,
                    rtl: false,
                    is_space: ch == ' ',
                })
                .collect();
            TextLayoutLine {
                grapheme_start: start,
                grapheme_end: start + text.chars().count(),
                top,
                height: 20.0,
                left: 0.0,
                hard_break: hard,
                clusters,
            }
        };
        let metrics = TextLayoutMetrics::new(vec![
            line(0, "aaa ", 0.0, false),
            line(4, "bbb ", 20.0, false),
            line(8, "ccc", 40.0, false),
        ]);
        let mut core = TextEditCore::with_value("aaa bbb ccc".to_owned());
        core.set_cursor(2);
        assert!(core.move_vertically_visual(&metrics, true, false));
        assert_eq!((core.cursor(), core.anchor()), (6, None));
        // Shift+Down extends from the caret, anchor fixed at preset.
        assert!(core.move_vertically_visual(&metrics, true, true));
        assert_eq!((core.cursor(), core.anchor()), (10, Some(6)));
        // Page up over a one-row viewport from the last line.
        assert!(core.move_page_visual(&metrics, false, 2, false));
        assert_eq!(
            (core.cursor(), core.anchor(), core.affinity()),
            (2, None, TextAffinity::Downstream)
        );
        // Home/End ride the visual boundaries with continuesAtWrap.
        core.set_cursor(9);
        assert!(core.move_to_visual_line_start(&metrics, false));
        assert_eq!(core.cursor(), 8);
        assert!(core.move_to_visual_line_end(&metrics, true));
        assert_eq!((core.cursor(), core.anchor()), (11, Some(8)));
        // An empty snapshot reports not-handled so wrappers fall back.
        let empty = TextLayoutMetrics::new(Vec::new());
        assert!(!core.move_vertically_visual(&empty, true, false));
        assert_eq!(core.cursor(), 11, "unhandled move leaves the caret put");
    }

    #[test]
    fn visual_line_break_moves_and_deletes_use_the_line_not_the_paragraph() {
        // WP-24-1/TXT-03+05: Alt+arrows and delete-to-line-break ride
        // Flutter's layout-based `LineBoundary`
        // (`editable_text.dart:5574-5575`, inclusive fixed-point
        // boundaries), not the paragraph/document boundaries.
        use crate::display::{TextLayoutCluster, TextLayoutLine, TextLayoutMetrics};
        let line = |start: usize, text: &str, top: f32, hard: bool| {
            let clusters: Vec<TextLayoutCluster> = text
                .chars()
                .enumerate()
                .map(|(offset, ch)| TextLayoutCluster {
                    grapheme_start: start + offset,
                    grapheme_end: start + offset + 1,
                    x: crate::numeric::usize_to_f32(offset) * 10.0,
                    advance: 10.0,
                    rtl: false,
                    is_space: ch == ' ',
                })
                .collect();
            TextLayoutLine {
                grapheme_start: start,
                grapheme_end: start + text.chars().count(),
                top,
                height: 20.0,
                left: 0.0,
                hard_break: hard,
                clusters,
            }
        };
        // Soft-wrapped "aaa bbb ccc": line0 [0,4], line1 [4,8],
        // line2 [8,11].
        let metrics = TextLayoutMetrics::new(vec![
            line(0, "aaa ", 0.0, false),
            line(4, "bbb ", 20.0, false),
            line(8, "ccc", 40.0, false),
        ]);
        let mut core = TextEditCore::with_value("aaa bbb ccc".to_owned());
        // Alt+Left from mid-line-1 lands on line 1's start, not 0.
        core.set_cursor(6);
        assert!(core.move_to_visual_line_break(&metrics, false, false));
        assert_eq!(
            (core.cursor(), core.anchor(), core.affinity()),
            (4, None, TextAffinity::Downstream),
            "Alt+Left stops at the visual line start"
        );
        // A second Alt+Left at the downstream wrap start stays put
        // (the `LineBoundary` leading edge includes the caret),
        // unlike Home's continuesAtWrap.
        assert!(core.move_to_visual_line_break(&metrics, false, false));
        assert_eq!(core.cursor(), 4, "the leading boundary is a fixed point");
        // Shift+Alt+Right extends to the visual line end.
        core.set_cursor(6);
        assert!(core.move_to_visual_line_break(&metrics, true, true));
        assert_eq!(
            (core.cursor(), core.anchor(), core.affinity()),
            (8, Some(6), TextAffinity::Upstream),
            "Shift+Alt+Right extends to the visual line end"
        );

        // Backward visual delete from grapheme 6 removes only the
        // two graphemes back to line 1's start; the paragraph delete
        // would have removed everything back to 0.
        core.set_cursor(6);
        assert!(core.delete_to_visual_line_break(&metrics, false));
        assert_eq!(core.value(), "aaa b ccc");
        assert_eq!(core.cursor(), 4);
        // Forward visual delete stops at the line end (grapheme 8
        // of the original layout), terminator-free soft wrap edge.
        let mut core = TextEditCore::with_value("aaa bbb ccc".to_owned());
        core.set_cursor(6);
        assert!(core.delete_to_visual_line_break(&metrics, true));
        assert_eq!(core.value(), "aaa bbccc");
        assert_eq!(core.cursor(), 6);

        // At the upstream end of line 0 a forward visual delete is a
        // no-op (the trailing boundary is the caret itself), while
        // an active selection still wins over the boundary target.
        let mut core = TextEditCore::with_value("aaa bbb ccc".to_owned());
        core.set_cursor_with_affinity(4, TextAffinity::Upstream);
        assert!(!core.delete_to_visual_line_break(&metrics, true));
        assert_eq!(
            core.value(),
            "aaa bbb ccc",
            "nothing lies past the boundary"
        );
        assert!(!core.can_undo(), "a no-op delete records no history");
        core.set_selection(5, 6);
        assert!(core.delete_to_visual_line_break(&metrics, false));
        assert_eq!(core.value(), "aaa bb ccc", "the selection wins");
        assert_eq!(core.cursor(), 5);

        // Hard breaks: "ab\ncde\n" — line0 [0,2] hard, line1 [3,6]
        // hard. A forward visual delete stops before the terminator
        // instead of consuming it (the paragraph delete eats it).
        let hard_metrics =
            TextLayoutMetrics::new(vec![line(0, "ab", 0.0, true), line(3, "cde", 20.0, true)]);
        let mut core = TextEditCore::with_value("ab\ncde\n".to_owned());
        core.set_cursor(5);
        assert!(core.delete_to_visual_line_break(&hard_metrics, false));
        assert_eq!(core.value(), "ab\ne\n", "backward to the line start only");
        let mut core = TextEditCore::with_value("ab\ncde\n".to_owned());
        core.set_cursor(4);
        assert!(core.delete_to_visual_line_break(&hard_metrics, true));
        assert_eq!(core.value(), "ab\nc\n", "the hard terminator survives");

        // Empty or stale snapshots report unhandled so wrappers keep
        // their paragraph fallback; neither touches the value.
        let empty = TextLayoutMetrics::new(Vec::new());
        let mut core = TextEditCore::with_value("aaa bbb ccc".to_owned());
        core.set_cursor(6);
        assert!(!core.delete_to_visual_line_break(&empty, false));
        assert!(!core.move_to_visual_line_break(&empty, true, false));
        assert!(!core.delete_to_visual_line_break(&hard_metrics, false));
        assert_eq!(core.value(), "aaa bbb ccc");
        assert_eq!(core.cursor(), 6);
    }

    #[test]
    fn invalid_core_is_inert_until_a_concrete_state_is_installed() {
        // Flutter `TextEditingValue.empty` carries a selection
        // collapsed at offset `-1` (`services/text_input.dart:1006-1011`);
        // the core's explicit form is `TextEditCore::invalid()` (T12).
        let mut core = TextEditCore::invalid();
        assert!(!core.is_valid());
        assert_eq!(core.value(), "");
        assert_eq!(core.cursor(), 0);
        assert_eq!(core.anchor(), None);
        assert_eq!(core.affinity(), TextAffinity::Downstream);
        assert!(!core.is_composing());
        assert!(!core.insert_str("a", None));
        assert!(!core.backspace());
        assert!(!core.delete_forward());
        core.set_cursor(0);
        core.move_right();
        core.set_affinity(TextAffinity::Upstream);
        assert_eq!(
            core.affinity(),
            TextAffinity::Downstream,
            "set_affinity is a no-op while invalid"
        );
        assert!(!core.can_undo(), "inert operations record no history");

        core.set_value("ab".to_owned());
        assert!(core.is_valid(), "installing a value revives the core");
        assert_eq!(core.value(), "ab");
        assert!(core.undo(), "undoing the revival restores invalid");
        assert!(!core.is_valid());
        assert!(core.redo());
        assert!(core.is_valid());
        assert_eq!(core.value(), "ab");
    }

    #[test]
    fn composing_range_shifts_grows_and_commits_through_edits() {
        // The composing range lives in the value (Flutter
        // `TextEditingValue.composing`,
        // `services/text_input.dart:1047-1072`): inserts before it
        // shift it, inserts inside grow it, inserts at its end do
        // not, and undo restores it with the text (T12).
        let mut core = TextEditCore::with_value("abcd".to_owned());
        core.set_composing_range(2, 4);
        assert!(core.is_composing());
        assert_eq!(core.composing_range(), Some(ComposingRange::new(2, 4)));

        core.set_cursor(0);
        assert!(core.insert_char('X', None));
        assert_eq!(core.value(), "Xabcd");
        assert_eq!(
            core.composing_range(),
            Some(ComposingRange::new(3, 5)),
            "insert before the range shifts it right"
        );

        core.set_cursor(3);
        assert!(core.insert_char('Z', None));
        assert_eq!(core.value(), "XabZcd");
        assert_eq!(
            core.composing_range(),
            Some(ComposingRange::new(3, 6)),
            "insert at the range start grows it over the new text"
        );

        core.set_cursor(6);
        assert!(core.insert_char('Y', None));
        assert_eq!(core.value(), "XabZcdY");
        assert_eq!(
            core.composing_range(),
            Some(ComposingRange::new(3, 6)),
            "insert at the range end leaves it unchanged"
        );

        assert!(core.commit_composing("W"));
        assert_eq!(core.value(), "XabWY", "only the range is replaced");
        assert_eq!(core.cursor(), 4, "caret rests after the committed text");
        assert_eq!(core.composing_range(), None);
        assert!(core.undo(), "the commit is one undo step");
        assert_eq!(core.value(), "XabZcdY");
        assert_eq!(core.composing_range(), Some(ComposingRange::new(3, 6)));

        // Committing the text already in the range only clears the
        // range: no value change, no history step.
        assert!(!core.commit_composing("Zcd"));
        assert_eq!(core.value(), "XabZcdY");
        assert_eq!(core.composing_range(), None);

        // Clearing keeps the composed text as ordinary value.
        core.set_composing_range(0, 1);
        core.clear_composing();
        assert!(!core.is_composing());
        assert_eq!(core.value(), "XabZcdY");
    }

    #[test]
    fn composing_range_survives_a_merging_insert_before_it() {
        // Inserting a combining mark merges with the preceding base
        // cluster, so the grapheme length does not grow: a range
        // after the insertion point must stay on the same clusters
        // (the `d` at index 3), not shift one cluster right and
        // collapse against the clamped end.
        let mut core = TextEditCore::with_value("abcd".to_owned());
        core.set_composing_range(3, 4);
        core.set_cursor(1);
        assert!(core.insert_char('\u{301}', None));
        assert_eq!(core.value(), "a\u{301}bcd");
        assert_eq!(core.grapheme_len(), 4, "the combining insert merged");
        assert_eq!(
            core.composing_range(),
            Some(ComposingRange::new(3, 4)),
            "the range still covers exactly `d`"
        );
        assert_eq!(core.selected_text(), "");
        let start = core.byte_index_of_grapheme(3);
        let end = core.byte_index_of_grapheme(4);
        assert_eq!(&core.value()[start..end], "d");
    }

    #[test]
    fn enforcement_matrix_truncates_rejects_and_exempts_composing() {
        // Flutter `MaxLengthEnforcement`
        // (`services/text_formatter.dart:519-534,575-602`) (T18):
        // without an active composition both enforcing modes
        // truncate to the budget and reject at a full budget; with
        // one, only `TruncateAfterCompositionEnds` lets the value
        // exceed the limit temporarily.
        use MaxLengthEnforcement::{Enforced, None as Unenforced, TruncateAfterCompositionEnds};

        let mut core = TextEditCore::with_value("ab".to_owned());
        assert!(core.insert_str_with_enforcement("cde", Some(3), Enforced));
        assert_eq!(core.value(), "abc", "enforced truncates to the budget");
        assert!(!core.insert_str_with_enforcement("x", Some(3), Enforced));
        assert_eq!(core.value(), "abc", "enforced rejects at a full budget");

        let mut core = TextEditCore::with_value("ab".to_owned());
        assert!(core.insert_str_with_enforcement("cde", Some(3), TruncateAfterCompositionEnds));
        assert_eq!(
            core.value(),
            "abc",
            "no composition: truncates like Enforced"
        );
        assert!(!core.insert_str_with_enforcement("x", Some(3), TruncateAfterCompositionEnds));
        assert_eq!(core.value(), "abc", "no composition: rejects like Enforced");

        let mut core = TextEditCore::with_value("ab".to_owned());
        assert!(core.insert_str_with_enforcement("cde", Some(3), Unenforced));
        assert_eq!(core.value(), "abcde", "None never truncates");

        let mut core = TextEditCore::with_value("ab".to_owned());
        core.set_composing_range(0, 2);
        assert!(!core.insert_str_with_enforcement("x", Some(2), Enforced));
        assert_eq!(core.value(), "ab", "Enforced ignores the composition");

        let mut core = TextEditCore::with_value("ab".to_owned());
        core.set_cursor(2);
        core.set_composing_range(0, 2);
        assert!(core.insert_str_with_enforcement("xyz", Some(2), TruncateAfterCompositionEnds));
        assert_eq!(
            core.value(),
            "abxyz",
            "composing text may exceed the limit until composition ends"
        );
        assert!(core.is_composing());
    }

    #[test]
    fn reject_at_full_budget_keeps_value_and_selection() {
        // T19: Flutter `LengthLimitingTextInputFormatter` keeps the
        // old value at the maximum
        // (`services/text_formatter.dart:578-602`); the core is the
        // single reject policy every wrapper delegates to, so a
        // rejected insert never deletes the selection it would have
        // replaced.
        let mut core = TextEditCore::from_parts("abcd".to_owned(), 4, Some(3));
        assert_eq!(core.selected_text(), "d");
        assert!(
            !core.insert_str("x", Some(3)),
            "no budget remains once the selection is credited"
        );
        assert_eq!(core.value(), "abcd");
        assert_eq!(core.anchor(), Some(3), "selection survives the reject");
        assert_eq!(core.cursor(), 4);
        assert_eq!(core.selected_text(), "d");
        assert!(!core.can_undo(), "a reject records no history");

        // Below the budget the insert still truncates to what fits,
        // replacing (not preserving) the selection.
        let mut core = TextEditCore::with_value("ab".to_owned());
        core.set_cursor(0);
        core.extend_right();
        assert!(core.insert_str("xyz", Some(2)));
        assert_eq!(core.value(), "xb");
        assert_eq!(core.anchor(), None);
    }

    #[test]
    fn timed_inserts_and_deletes_split_the_burst_after_a_500ms_pause() {
        // Flutter `UndoHistory` throttles to one snapshot per 500 ms
        // window anchored at the first edit of the group
        // (`widgets/undo_history.dart:105,502-521`); the `*_at`
        // variants take the host clock so tests can fake it (T21).
        let mut core = TextEditCore::new();
        assert!(core.insert_char_at('a', None, 0));
        assert!(core.insert_char_at('b', None, 100));
        assert_eq!(
            core.history.undo_stack.len(),
            1,
            "inside the window the inserts still burst"
        );
        assert!(core.insert_char_at('c', None, 700));
        assert_eq!(core.value(), "abc");
        assert_eq!(
            core.history.undo_stack.len(),
            2,
            "an edit past the anchored window starts a new undo step"
        );
        assert!(core.undo());
        assert_eq!(core.value(), "ab");
        assert!(core.undo());
        assert_eq!(core.value(), "");
        assert!(!core.can_undo());

        // Sustained typing with gaps below 500 ms still splits once
        // the burst crosses 500 ms since its first edit: edits at
        // 0, 300, 600 and 900 ms form two groups (0/300 and 600/900).
        let mut core = TextEditCore::new();
        assert!(core.insert_char_at('a', None, 0));
        assert!(core.insert_char_at('b', None, 300));
        assert_eq!(core.history.undo_stack.len(), 1);
        assert!(core.insert_char_at('c', None, 600));
        assert_eq!(core.value(), "abc");
        assert_eq!(
            core.history.undo_stack.len(),
            2,
            "600 ms since the first edit starts a new group"
        );
        assert!(core.insert_char_at('d', None, 900));
        assert_eq!(core.history.undo_stack.len(), 2);
        assert!(core.undo());
        assert_eq!(core.value(), "ab", "first undo drops only the new group");
        assert!(core.undo());
        assert_eq!(core.value(), "");

        let mut core = TextEditCore::with_value("abcd".to_owned());
        assert!(core.backspace_at(0));
        assert!(core.backspace_at(100));
        assert_eq!(core.history.undo_stack.len(), 1);
        assert!(core.backspace_at(700));
        assert_eq!(core.history.undo_stack.len(), 2);
        assert!(core.undo());
        assert_eq!(core.value(), "ab");
        assert!(core.undo());
        assert_eq!(core.value(), "abcd");
        assert!(!core.can_undo());
    }

    #[test]
    fn expand_selection_grows_to_the_nearer_endpoint_and_never_shrinks() {
        // WP-27-1/TXT-04: Flutter `TextSelection.expandTo`
        // (`services/text_editing.dart:202-235`) behind macOS
        // Shift+Cmd expand — the endpoint closer to the boundary
        // moves, the selection only ever grows.
        let mut core = TextEditCore::with_value("alpha\nbeta\ngamma".to_owned());
        // Forward selection [6,10) ("beta"), caret at its end:
        // backward expand targets the base (start) and grows left
        // to the paragraph start, keeping the caret end fixed.
        core.set_selection(6, 10);
        core.expand_selection_to_line_break(false);
        assert_eq!(
            core.selection_range(),
            Some((6, 10)),
            "already at the boundary"
        );
        core.set_selection(7, 10);
        core.expand_selection_to_line_break(false);
        assert_eq!(core.selection_range(), Some((6, 10)));
        assert_eq!(core.anchor(), Some(6), "nearer (base) endpoint moved");
        assert_eq!(core.cursor(), 10, "far endpoint fixed");
        // Backward selection (anchor after caret): backward expand
        // moves the caret endpoint instead.
        core.set_selection(10, 7);
        core.expand_selection_to_line_break(false);
        assert_eq!(core.selection_range(), Some((6, 10)));
        assert_eq!(core.anchor(), Some(10));
        assert_eq!(core.cursor(), 6);
        // Forward expand to the document end takes the extent-at-
        // index shape: the start stays as the new anchor.
        core.set_selection(6, 10);
        core.expand_selection_to_document_boundary(true);
        assert_eq!(core.selection_range(), Some((6, 16)));
        assert_eq!(core.anchor(), Some(6));
        assert_eq!(core.cursor(), 16);
        // Backward document expand from a backward selection grows
        // the nearer (anchor) side all the way to 0.
        core.set_selection(10, 6);
        core.expand_selection_to_document_boundary(false);
        assert_eq!(core.selection_range(), Some((0, 10)));
        assert_eq!(core.anchor(), Some(10), "extent-at-index keeps the far end");
        assert_eq!(core.cursor(), 0);
        // Collapsed: expand behaves like extend from the caret.
        core.set_cursor(10);
        core.expand_selection_to_line_break(false);
        assert_eq!(core.selection_range(), Some((6, 10)));
        assert_eq!(core.anchor(), Some(10));
        assert_eq!(core.cursor(), 6);
    }

    #[test]
    fn extend_collapse_at_reversal_collapses_to_the_anchor_on_crossing() {
        // WP-27-1/TXT-04: Flutter `collapseAtReversal`
        // (`editable_text.dart:6763-6770`) behind macOS
        // Shift+Alt+arrow OrCaretLocation intents — extending
        // across the anchor collapses to it instead of reversing.
        let mut core = TextEditCore::with_value("alpha beta gamma".to_owned());
        // Forward selection anchor 6, caret 11 (gamma start):
        // extending left by word lands exactly on the anchor (no
        // cross, the empty selection keeps its anchor).
        core.set_selection(6, 11);
        core.extend_to_word_boundary_collapse_at_reversal(false);
        assert_eq!(core.cursor(), 6);
        assert_eq!(core.anchor(), Some(6), "landing on the anchor keeps it");
        // A non-crossing extend keeps the anchor fixed as before.
        core.set_selection(6, 11);
        core.extend_to_word_boundary_collapse_at_reversal(true);
        assert_eq!(core.anchor(), Some(6));
        assert_eq!(core.cursor(), 16);
        // One move whose word target jumps *over* the anchor (the
        // anchor sits mid-word) collapses to the anchor as a plain
        // caret instead of reversing the selection.
        core.set_selection(8, 6);
        core.extend_to_word_boundary_collapse_at_reversal(true);
        assert_eq!(core.cursor(), 8, "crossing collapses to the anchor");
        assert_eq!(core.anchor(), None, "collapsed: no anchor remains");
        // Paragraph form mirrors the word form: anchor mid-beta,
        // caret at its start, forward target (next paragraph) is
        // past the anchor.
        let mut core = TextEditCore::with_value("alpha\nbeta\ngamma".to_owned());
        core.set_selection(8, 6);
        core.extend_to_paragraph_boundary_collapse_at_reversal(true);
        assert_eq!(core.cursor(), 8, "reversal across the anchor collapses");
        assert_eq!(core.anchor(), None);
        // Without crossing, the paragraph extend is the ordinary
        // fixed-anchor extend.
        core.set_selection(6, 8);
        core.extend_to_paragraph_boundary_collapse_at_reversal(true);
        assert_eq!(core.anchor(), Some(6));
        assert_eq!(core.cursor(), 11);
    }

    #[test]
    fn timeless_typing_burst_is_one_undo_step() {
        // The untimed entry points coalesce while the group stays
        // open: typing three chars records one undo step, and the
        // begin/record split must not change that (the retained
        // snapshot is the pre-burst state).
        let mut core = TextEditCore::new();
        for ch in ['a', 'b', 'c'] {
            assert!(core.insert_char(ch, None));
        }
        assert_eq!(core.value(), "abc");
        assert_eq!(core.history.undo_stack.len(), 1, "one burst, one step");
        assert!(core.undo());
        assert_eq!(core.value(), "");
        assert!(!core.can_undo());
        assert!(core.redo());
        assert_eq!(core.value(), "abc");

        // A backspace burst behaves the same (own group class).
        let mut core = TextEditCore::with_value("abcd".to_owned());
        assert!(core.backspace());
        assert!(core.backspace());
        assert_eq!(core.value(), "ab");
        assert_eq!(core.history.undo_stack.len(), 1);
        assert!(core.undo());
        assert_eq!(core.value(), "abcd");
        assert!(!core.can_undo());
    }

    #[test]
    fn history_limit_is_configurable_with_zero_unbounded() {
        // Default 100 matches the pre-existing stack cap; hosts may
        // lift it (`0` = unbounded, Flutter's `UndoHistory` shape)
        // or tighten it (T21).
        let mut core = TextEditCore::new();
        assert_eq!(core.history_limit(), 100);
        core.set_history_limit(2);
        for ch in ['a', 'b', 'c'] {
            assert!(core.insert_char(ch, None));
            core.set_cursor(core.cursor());
        }
        assert_eq!(
            core.history.undo_stack.len(),
            2,
            "the cap keeps only the newest steps"
        );

        core.set_history_limit(0);
        assert_eq!(core.history_limit(), 0);
        for ch in ['d', 'e', 'f'] {
            assert!(core.insert_char(ch, None));
            core.set_cursor(core.cursor());
        }
        assert_eq!(core.history.undo_stack.len(), 5, "0 lifts the cap entirely");
    }
}
