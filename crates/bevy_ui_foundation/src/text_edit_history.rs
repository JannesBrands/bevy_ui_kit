//! Undo/redo bookkeeping of the grapheme-indexed editing core.
//!
//! Split out of `text_edit.rs` so the core itself stays focused on
//! editing operations while this module owns the history stacks, the
//! coalescing group, and the (injectable) time window that decides when
//! consecutive edits merge into one undo step.
//!
//! The public surface stays on
//! [`TextEditCore`](crate::text_edit::TextEditCore); everything here is
//! crate-internal.

use crate::text_edit_selection::{ComposingRange, DEFAULT_HISTORY_LIMIT, TextAffinity};
use std::collections::VecDeque;

/// Length of the coalescing throttle window for timed edits, in
/// milliseconds.
///
/// Matches Flutter `UndoHistory`'s 500 ms throttle duration
/// (`widgets/undo_history.dart:105`). The window is anchored at the
/// **first** edit of a group (Flutter's `_throttle` starts its timer on
/// the first call and only replaces the pending argument,
/// `widgets/undo_history.dart:502-521`): sustained typing past 500 ms
/// starts a new undo group even with gaps below the window.
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-internal undo bookkeeping for `TextEditCore`; the editing surface stays on the core type"
)]
pub(crate) const UNDO_COALESCE_WINDOW_MS: u64 = 500;

/// Class of a content edit, for undo grouping.
///
/// Consecutive edits of the same coalescible class (`Insert`, or
/// same-direction single-grapheme deletes) merge into one undo step
/// while they fall inside the coalescing window; everything else
/// is [`EditKind::Other`] and always records its own step while
/// closing any open group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-internal undo bookkeeping for `TextEditCore`; the editing surface stays on the core type"
)]
pub(crate) enum EditKind {
    /// Single-grapheme insert with no selection being replaced.
    Insert,
    /// Single-grapheme delete before the caret (backspace with no
    /// selection).
    DeleteBackward,
    /// Single-grapheme delete after the caret (forward-delete with
    /// no selection).
    DeleteForward,
    /// Anything that must not coalesce: multi-grapheme inserts
    /// (paste), inserts/deletes that replace a selection,
    /// delete-to-boundary operations, `clear`, and `set_value`.
    Other,
}

/// One restorable editing state: text plus caret, anchor, caret
/// affinity, composing range, and selection validity.
///
/// Storing the whole state (rather than a text-only diff) means an undo
/// restores the exact pre-edit selection, so redoing and re-undoing
/// never lose the caret/anchor the user had. The grapheme length travels
/// along so a restore can repopulate the length cache without rescanning
/// the value. `valid` is part of the snapshot so undoing the edit that
/// revived an invalid core restores the invalid state.
///
/// Crate-visible only so history stacks can be handed between cores
/// (`take_history` / `restore_history`); the fields stay crate-private.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-internal undo bookkeeping for `TextEditCore`; the editing surface stays on the core type"
)]
pub(crate) struct TextEditSnapshot {
    pub(crate) value: String,
    pub(crate) grapheme_len: usize,
    pub(crate) cursor: usize,
    pub(crate) anchor: Option<usize>,
    pub(crate) affinity: TextAffinity,
    pub(crate) composing: Option<ComposingRange>,
    pub(crate) valid: bool,
}

/// Undo/redo stacks plus the coalescing group state of one
/// [`TextEditCore`](crate::text_edit::TextEditCore).
///
/// The stacks hold snapshots newest-at-back. `limit` caps each stack
/// (`0` = unbounded); pushing past a positive cap drops the oldest entry
/// off the front in O(1) per excess entry.
///
/// The coalescing group is the class of the last coalescible edit plus,
/// for timed edits (which carry an injectable `now_ms`), the anchor
/// timestamp of the group. That anchor is the first edit that opened it,
/// mirroring Flutter `UndoHistory`'s anchored `_throttle`
/// (`widgets/undo_history.dart:502-521`).
///
/// Timeless edits (the pre-existing signatures, which delegate with
/// `None`) never consult the timestamp and simply coalesce while the
/// group is open.
#[derive(Debug, Clone)]
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-internal undo bookkeeping for `TextEditCore`; the editing surface stays on the core type"
)]
pub(crate) struct TextEditHistory {
    pub(crate) undo_stack: VecDeque<TextEditSnapshot>,
    pub(crate) redo_stack: VecDeque<TextEditSnapshot>,
    /// Coalescing group currently open (`Some(kind)` while
    /// consecutive edits of that class may skip their history
    /// push). Closed (`None`) by every movement/selection/undo/
    /// redo operation and by every `Other` edit. History
    /// bookkeeping only — never part of a snapshot, and excluded
    /// from the core's `PartialEq` like the stacks.
    pub(crate) group_open: Option<EditKind>,
    /// Anchor timestamp (`now_ms`) of the first edit in the open
    /// group, when the group was fed by timed edits. The 500 ms
    /// throttle window is measured from this anchor and is never
    /// restarted by coalescing edits (`undo_history.dart:502-521`).
    /// `None` for a timeless group (or no group).
    pub(crate) group_anchor_ms: Option<u64>,
    /// Per-stack snapshot cap; `0` means unbounded.
    pub(crate) limit: usize,
}

impl Default for TextEditHistory {
    fn default() -> Self {
        Self::new()
    }
}

impl TextEditHistory {
    /// Creates empty stacks with [`DEFAULT_HISTORY_LIMIT`] and no
    /// open coalescing group.
    #[must_use]
    pub(crate) const fn new() -> Self {
        Self {
            undo_stack: VecDeque::new(),
            redo_stack: VecDeque::new(),
            group_open: None,
            group_anchor_ms: None,
            limit: DEFAULT_HISTORY_LIMIT,
        }
    }

    /// Sets the per-stack cap, immediately dropping the oldest
    /// entries while a stack exceeds a positive new cap.
    pub(crate) fn set_limit(&mut self, limit: usize) {
        self.limit = limit;
        self.trim_stacks();
    }

    /// Drops oldest entries (front of each stack) while a stack
    /// exceeds the configured positive cap.
    fn trim_stacks(&mut self) {
        if self.limit == 0 {
            return;
        }
        while self.undo_stack.len() > self.limit {
            self.undo_stack.pop_front();
        }
        while self.redo_stack.len() > self.limit {
            self.redo_stack.pop_front();
        }
    }

    /// Pushes `snapshot` onto `stack` (newest at the back),
    /// dropping the oldest entry off the front in O(1) when the
    /// stack exceeds the configured cap.
    fn push_capped(
        stack: &mut VecDeque<TextEditSnapshot>,
        snapshot: TextEditSnapshot,
        limit: usize,
    ) {
        stack.push_back(snapshot);
        if limit > 0 {
            while stack.len() > limit {
                stack.pop_front();
            }
        }
    }

    /// Closes the coalescing group: the next content edit always
    /// records its own undo step.
    pub(crate) const fn close_group(&mut self) {
        self.group_open = None;
        self.group_anchor_ms = None;
    }

    /// Records the pre-edit state `snapshot` for an edit of class
    /// `kind`.
    ///
    /// The edit coalesces into the open group when the class matches
    /// and, for a timed edit (`now_ms` is `Some`), when it lands no more
    /// than [`UNDO_COALESCE_WINDOW_MS`] after the group's **anchor**.
    /// That anchor is the first edit that opened the group, mirroring
    /// Flutter `UndoHistory`'s anchored `_throttle`
    /// (`widgets/undo_history.dart:502-521`).
    ///
    /// The redo stack is cleared by every content change, including a
    /// coalesced edit whose push is skipped: the retained snapshot is
    /// the state from before the whole burst, so one undo returns there.
    ///
    /// An [`EditKind::Other`] edit always pushes and closes the group; a
    /// coalescible edit opens (or keeps open) its class. A timed edit
    /// that lands more than the window after the group anchor pushes its
    /// own snapshot and re-anchors a fresh window at its own timestamp,
    /// so sustained typing across the window boundary starts a new group
    /// even when consecutive edits stay close together.
    ///
    /// A timeless edit (`now_ms` is `None`) never splits on time and
    /// leaves any timed anchor untouched. A timed edit joining a timeless
    /// group anchors the window at its timestamp without splitting.
    ///
    /// Callers invoke this only once the edit is known to proceed, so
    /// rejected/no-op edits never create history entries, and never touch
    /// the open group either.
    #[allow(
        dead_code,
        reason = "snapshot-based convenience retained for the timed-history tests; hot paths use begin_edit/record_edit"
    )]
    pub(crate) fn push_before_edit(
        &mut self,
        snapshot: TextEditSnapshot,
        kind: EditKind,
        now_ms: Option<u64>,
    ) {
        if self.begin_edit(kind, now_ms) {
            self.record_edit(snapshot);
        }
    }

    /// Decides, and applies the group bookkeeping for, whether an edit
    /// of class `kind` records its own undo snapshot.
    ///
    /// This needs no snapshot itself. The redo stack is cleared by every
    /// content change, including a coalesced edit whose push is skipped.
    /// Returns `true` when the caller must snapshot the pre-edit state
    /// and hand it to [`Self::record_edit`]; `false` when the edit
    /// coalesces into the open group (the retained snapshot is the state
    /// from before the whole burst).
    ///
    /// Hot-path callers use this pair instead of
    /// [`Self::push_before_edit`] so a coalesced (burst) edit never pays
    /// for cloning the full value into a snapshot that would be
    /// discarded.
    pub(crate) fn begin_edit(&mut self, kind: EditKind, now_ms: Option<u64>) -> bool {
        self.redo_stack.clear();
        if kind != EditKind::Other && self.group_open == Some(kind) {
            match now_ms {
                None => return false,
                Some(now) => match self.group_anchor_ms {
                    // A timed edit joining a timeless group anchors
                    // the window at its timestamp without splitting.
                    None => {
                        self.group_anchor_ms = Some(now);
                        return false;
                    }
                    Some(anchor) => {
                        if now.saturating_sub(anchor) <= UNDO_COALESCE_WINDOW_MS {
                            return false;
                        }
                    }
                },
            }
        }
        if kind == EditKind::Other {
            self.close_group();
        } else {
            self.group_open = Some(kind);
            self.group_anchor_ms = now_ms;
        }
        true
    }

    /// Pushes a snapshot taken after [`Self::begin_edit`] approved
    /// the edit onto the undo stack (capped like every push).
    pub(crate) fn record_edit(&mut self, snapshot: TextEditSnapshot) {
        Self::push_capped(&mut self.undo_stack, snapshot, self.limit);
    }

    /// Pops the newest undo snapshot, pushing `current` onto the
    /// redo stack and closing the group. Returns `None` (changing
    /// nothing but the group bookkeeping of the caller) when
    /// there is no undo history.
    pub(crate) fn pop_undo(&mut self, current: TextEditSnapshot) -> Option<TextEditSnapshot> {
        let snapshot = self.undo_stack.pop_back()?;
        Self::push_capped(&mut self.redo_stack, current, self.limit);
        self.close_group();
        Some(snapshot)
    }

    /// Pops the newest redo snapshot, pushing `current` back onto
    /// the undo stack and closing the group.
    pub(crate) fn pop_redo(&mut self, current: TextEditSnapshot) -> Option<TextEditSnapshot> {
        let snapshot = self.redo_stack.pop_back()?;
        Self::push_capped(&mut self.undo_stack, current, self.limit);
        self.close_group();
        Some(snapshot)
    }

    /// Takes both stacks out, leaving them empty (and no group
    /// open, so a later edit never skips its push against a stack
    /// that is no longer ours). The configured limit stays with
    /// this history.
    pub(crate) fn take_stacks(
        &mut self,
    ) -> (VecDeque<TextEditSnapshot>, VecDeque<TextEditSnapshot>) {
        self.close_group();
        (
            std::mem::take(&mut self.undo_stack),
            std::mem::take(&mut self.redo_stack),
        )
    }

    /// Replaces both stacks, dropping the oldest entries while a
    /// stack exceeds the configured cap (same cap rule as
    /// [`TextEditHistory::push_capped`], applied to foreign
    /// stacks). Foreign stacks carry no live coalescing group.
    pub(crate) fn restore_stacks(
        &mut self,
        undo_stack: VecDeque<TextEditSnapshot>,
        redo_stack: VecDeque<TextEditSnapshot>,
    ) {
        self.undo_stack = undo_stack;
        self.redo_stack = redo_stack;
        self.trim_stacks();
        self.close_group();
    }
}

#[cfg(test)]
mod tests {
    use super::{EditKind, TextEditHistory, TextEditSnapshot, UNDO_COALESCE_WINDOW_MS};
    use crate::text_edit_selection::{ComposingRange, TextAffinity};
    use std::collections::VecDeque;

    fn snapshot(value: &str) -> TextEditSnapshot {
        TextEditSnapshot {
            grapheme_len: value.chars().count(),
            value: value.to_owned(),
            cursor: 0,
            anchor: None,
            affinity: TextAffinity::Downstream,
            composing: None,
            valid: true,
        }
    }

    #[test]
    fn timed_edits_split_after_the_window() {
        let mut history = TextEditHistory::new();
        history.push_before_edit(snapshot(""), EditKind::Insert, Some(0));
        history.push_before_edit(snapshot("a"), EditKind::Insert, Some(100));
        assert_eq!(history.undo_stack.len(), 1, "100 ms later still bursts");
        history.push_before_edit(snapshot("ab"), EditKind::Insert, Some(100));
        assert_eq!(
            history.undo_stack.len(),
            1,
            "staying inside the window keeps one step"
        );
        // 700 ms after the group anchor: a new step.
        history.push_before_edit(snapshot("abc"), EditKind::Insert, Some(700));
        assert_eq!(history.undo_stack.len(), 2, "the past-window edit splits");
        let split_at = 700 + UNDO_COALESCE_WINDOW_MS;
        history.push_before_edit(snapshot("abcd"), EditKind::Insert, Some(split_at));
        assert_eq!(
            history.undo_stack.len(),
            2,
            "exactly at the window still bursts"
        );
        history.push_before_edit(
            snapshot("abcde"),
            EditKind::Insert,
            Some(split_at + UNDO_COALESCE_WINDOW_MS + 1),
        );
        assert_eq!(history.undo_stack.len(), 3, "one ms past the window splits");
    }

    #[test]
    fn anchored_throttle_splits_sustained_typing_after_500ms() {
        // Flutter `UndoHistory._throttle` (`widgets/undo_history.dart:502-521`)
        // starts its timer at the first call and never restarts it:
        // edits at 0, 300, 600, 900 ms form two groups split at 600 ms
        // (600 > 500 since the group anchor 0), even though the gap
        // between consecutive edits stays below 500 ms.
        let mut history = TextEditHistory::new();
        history.push_before_edit(snapshot(""), EditKind::Insert, Some(0));
        history.push_before_edit(snapshot("a"), EditKind::Insert, Some(300));
        assert_eq!(history.undo_stack.len(), 1, "still inside the first window");
        history.push_before_edit(snapshot("ab"), EditKind::Insert, Some(600));
        assert_eq!(
            history.undo_stack.len(),
            2,
            "sustained typing past 500 ms from the anchor starts a new group"
        );
        history.push_before_edit(snapshot("abc"), EditKind::Insert, Some(900));
        assert_eq!(
            history.undo_stack.len(),
            2,
            "the new group's anchor is 600 ms, so 900 ms still coalesces"
        );
        // Exactly at the 500 ms anchor boundary coalesces; one ms
        // past it splits again.
        history.push_before_edit(snapshot("abcd"), EditKind::Insert, Some(1100));
        assert_eq!(
            history.undo_stack.len(),
            2,
            "1100 - 600 = 500 stays inside the second window"
        );
        history.push_before_edit(snapshot("abcde"), EditKind::Insert, Some(1101));
        assert_eq!(
            history.undo_stack.len(),
            3,
            "one ms past the anchored window splits again"
        );
    }

    #[test]
    fn limit_zero_is_unbounded_and_positive_limit_trims() {
        let mut history = TextEditHistory::new();
        history.set_limit(0);
        for n in 0..150 {
            history.push_before_edit(snapshot(&format!("v{n}")), EditKind::Other, None);
        }
        assert_eq!(history.undo_stack.len(), 150, "0 keeps every snapshot");

        history.set_limit(3);
        assert_eq!(history.undo_stack.len(), 3, "lowering the cap trims oldest");
        assert_eq!(
            history.undo_stack.front().map(|entry| entry.value.as_str()),
            Some("v147")
        );
    }

    #[test]
    fn restore_stacks_caps_to_the_configured_limit() {
        let mut history = TextEditHistory::new();
        history.set_limit(2);
        let stack: VecDeque<_> = (0..5).map(|n| snapshot(&format!("v{n}"))).collect();
        history.restore_stacks(stack, VecDeque::new());
        assert_eq!(history.undo_stack.len(), 2);
        assert_eq!(
            history.undo_stack.front().map(|entry| entry.value.as_str()),
            Some("v3")
        );
        assert_eq!(history.group_open, None);
    }

    #[test]
    fn composing_snapshot_round_trips() {
        let snap = TextEditSnapshot {
            composing: Some(ComposingRange::new(1, 3)),
            affinity: TextAffinity::Upstream,
            ..snapshot("abcd")
        };
        assert_eq!(snap.composing, Some(ComposingRange::new(1, 3)));
        assert_eq!(snap.affinity, TextAffinity::Upstream);
    }
}
