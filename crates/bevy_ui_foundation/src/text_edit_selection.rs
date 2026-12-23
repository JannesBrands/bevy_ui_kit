//! Selection-state types of the grapheme-indexed editing core.
//!
//! [`TextEditCore`](crate::text_edit::TextEditCore) stores caret and
//! anchor as grapheme-cluster indices. This module carries the rest of
//! Flutter's selection value model that the core needs in order to stay
//! layout-free:
//!
//! - the caret's [`TextAffinity`] (which visual side of an ambiguous
//!   position, e.g. a soft line wrap, a collapsed caret belongs to),
//! - the IME [`ComposingRange`] in grapheme coordinates,
//! - and the [`MaxLengthEnforcement`] policy for length-limited inserts.
//!
//! Layout-aware consumers (visual up/down navigation, glyph hit-testing)
//! are the ones that *set* affinity; the core only stores it, carries it
//! through its snapshot/undo machinery, and reports it back.

use crate::input::TextEditShortcutProfile;

/// Default number of snapshots kept on each undo/redo stack of a
/// [`TextEditCore`](crate::text_edit::TextEditCore).
///
/// Older snapshots are dropped first, so undoing after a long editing
/// session returns to the state just outside the retained window
/// instead of the initial value. One snapshot is one undo *step*: a
/// coalesced typing/deleting burst counts once, not once per keystroke.
///
/// Hosts may change the cap (including `0` = unbounded) through
/// [`TextEditCore::set_history_limit`](crate::text_edit::TextEditCore::set_history_limit);
/// the cap is a deliberate, documented deviation from Flutter's
/// unbounded `UndoHistory` stack in favour of a bounded default (see
/// `widgets/undo_history.dart`).
pub const DEFAULT_HISTORY_LIMIT: usize = 100;

/// Direction of a non-empty selection, derived from anchor and caret.
///
/// `Forward` means the anchor sits before the caret (the caret is the
/// selection's extent and the selection grows rightwards from the
/// anchor); `Backward` is the mirror image. This is derived state, not a
/// stored field (see
/// [`TextEditCore::selection_direction`](crate::text_edit::TextEditCore::selection_direction)),
/// so it can never disagree with the anchor/caret pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SelectionDirection {
    /// Anchor before caret: the selection extends forward.
    Forward,
    /// Anchor after caret: the selection extends backward.
    Backward,
}

/// Which visual location a collapsed caret at an ambiguous offset
/// (one that occurs on two lines, e.g. at a soft wrap) belongs to.
///
/// Mirrors Flutter's `TextAffinity` from `dart:ui`
/// (`services/text_editing.dart:5,18,30`): a collapsed `TextSelection`
/// defaults to downstream affinity, and layout metrics report the
/// upstream position at the end of the preceding line and the downstream
/// position at the start of the following one.
///
/// This core is layout-free, so it cannot decide affinity itself. It
/// defaults to [`TextAffinity::Downstream`], stores what layout-aware
/// consumers set through
/// [`TextEditCore::set_affinity`](crate::text_edit::TextEditCore::set_affinity)
/// (or the `*_with_affinity` setters), and preserves it across edits,
/// logical movements, and undo/redo via its snapshots.
///
/// The affinity only has a visual meaning while the caret is collapsed.
/// With a non-empty selection it is still stored verbatim; the
/// selection's base/extent affinities are derivable from the anchor/caret
/// order, exactly as Flutter derives them in `text_editing.dart:91-122`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum TextAffinity {
    /// The caret belongs to the following line (Flutter
    /// `TextAffinity.downstream`, the collapsed-selection default).
    #[default]
    Downstream,
    /// The caret belongs to the preceding line (Flutter
    /// `TextAffinity.upstream`).
    Upstream,
}

/// A composing (IME preedit) range in grapheme-cluster coordinates.
///
/// Mirrors the `composing` field of Flutter's `TextEditingValue`
/// (`services/text_input.dart:1047-1072`): the span of the value that is
/// still being composed by an input method, as opposed to committed
/// text. The range is always stored ordered (`start <= end`); the
/// constructor [`ComposingRange::new`] normalizes a reversed pair.
///
/// A collapsed range (`start == end`) is a valid range of zero
/// clusters: hosts report "not composing" by storing no range at all on
/// the core, mirroring Flutter's invalid `TextRange.empty` composing
/// marker.
///
/// The core clamps the range into the value whenever it is set or read,
/// shifts it when text before it is inserted or deleted, and
/// grows/shrinks it when text inside it changes (see
/// [`ComposingRange::adjusted_for_replace`]).
///
/// Committing or clearing the composition is explicit
/// ([`TextEditCore::commit_composing`](crate::text_edit::TextEditCore::commit_composing) /
/// [`TextEditCore::clear_composing`](crate::text_edit::TextEditCore::clear_composing)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ComposingRange {
    start: usize,
    end: usize,
}

impl ComposingRange {
    /// Creates the ordered range between two grapheme indices,
    /// swapping them when they arrive reversed.
    #[must_use]
    pub const fn new(start: usize, end: usize) -> Self {
        if start <= end {
            Self { start, end }
        } else {
            Self {
                start: end,
                end: start,
            }
        }
    }

    /// Returns the first grapheme cluster of the range.
    #[must_use]
    pub const fn start(self) -> usize {
        self.start
    }

    /// Returns the grapheme index just past the last cluster of the
    /// range.
    #[must_use]
    pub const fn end(self) -> usize {
        self.end
    }

    /// Returns the number of grapheme clusters in the range.
    #[must_use]
    pub const fn len(self) -> usize {
        self.end - self.start
    }

    /// Returns `true` for a collapsed (zero-cluster) range.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.start == self.end
    }

    /// Returns `true` when `grapheme_idx` lies in
    /// `start..end` (the end itself is already committed context,
    /// not part of the composition).
    #[must_use]
    pub const fn contains(self, grapheme_idx: usize) -> bool {
        grapheme_idx >= self.start && grapheme_idx < self.end
    }

    /// Clamps both endpoints into `0..=grapheme_len`.
    #[must_use]
    pub const fn clamped(self, grapheme_len: usize) -> Self {
        let start = if self.start > grapheme_len {
            grapheme_len
        } else {
            self.start
        };
        let end = if self.end > grapheme_len {
            grapheme_len
        } else {
            self.end
        };
        Self { start, end }
    }

    /// Maps this range through a replacement of the grapheme span
    /// `replace_start..replace_end` by `inserted_len` clusters —
    /// the grapheme-coordinate form of the endpoint adjustment
    /// Flutter's `TextEditingValue.replaced` performs
    /// (`services/text_input.dart:1116-1153`).
    ///
    /// Endpoints at or before the replacement start stay put, so
    /// inserting exactly at the range start grows the range over the
    /// inserted text while inserting exactly at its end does not grow
    /// it.
    ///
    /// Endpoints strictly inside the replaced span collapse to the
    /// corresponding edge of the inserted text. Endpoints at or after
    /// the replacement end shift by the length delta.
    #[must_use]
    pub fn adjusted_for_replace(
        self,
        replace_start: usize,
        replace_end: usize,
        inserted_len: usize,
    ) -> Self {
        // Normalize an inverted span the way `ComposingRange::new`
        // does, so the length subtraction below cannot underflow.
        let (replace_start, replace_end) = (
            replace_start.min(replace_end),
            replace_start.max(replace_end),
        );
        let replaced_len = replace_end - replace_start;
        let shift = |index: usize| -> usize {
            if inserted_len >= replaced_len {
                index.saturating_add(inserted_len - replaced_len)
            } else {
                index.saturating_sub(replaced_len - inserted_len)
            }
        };
        let map_start = |index: usize| -> usize {
            if index <= replace_start {
                index
            } else if index >= replace_end {
                shift(index)
            } else {
                replace_start
            }
        };
        let map_end = |index: usize| -> usize {
            if index <= replace_start {
                index
            } else if index >= replace_end {
                shift(index)
            } else {
                replace_start.saturating_add(inserted_len)
            }
        };
        Self::new(map_start(self.start), map_end(self.end))
    }
}

/// How a length-limited insert reacts when it would exceed the
/// grapheme budget.
///
/// Mirrors Flutter's `MaxLengthEnforcement`
/// (`services/text_formatter.dart:519-534,575-602`): `Enforced`
/// truncates the inserted text to the remaining budget (rejecting the
/// insert outright when the budget is already exhausted),
/// `TruncateAfterCompositionEnds` additionally lets IME composing text
/// exceed the limit temporarily, and `None` never truncates.
///
/// The default is [`MaxLengthEnforcement::Enforced`], which is the
/// behaviour the core's plain inserts have always had.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum MaxLengthEnforcement {
    /// Always enforce the limit, even mid-composition (Flutter's
    /// Android/Windows default).
    #[default]
    Enforced,
    /// Let an active composition exceed the limit and truncate
    /// only once no composition is active (Flutter's
    /// iOS/macOS/Linux/Web default).
    TruncateAfterCompositionEnds,
    /// Never enforce the limit (Flutter's `none`).
    None,
}

impl MaxLengthEnforcement {
    /// Derives the enforcement from a [`TextEditShortcutProfile`], the
    /// project's existing platform-profile source.
    ///
    /// The macOS profile composes through the IME on Apple platforms,
    /// so it truncates after the composition ends (Flutter's macOS
    /// behaviour); the Windows/Linux profile enforces immediately
    /// (Flutter's Windows behaviour).
    ///
    /// This is the documented simplification of Flutter's per-platform
    /// `getDefaultMaxLengthEnforcement`
    /// (`services/text_formatter.dart:519-534`): the shortcut profile
    /// only distinguishes macOS from Windows/Linux, so Linux follows the
    /// enforced Windows behaviour here instead of Flutter's
    /// truncate-after-composition behaviour.
    #[must_use]
    pub const fn from_shortcut_profile(profile: TextEditShortcutProfile) -> Self {
        match profile {
            TextEditShortcutProfile::MacOs => Self::TruncateAfterCompositionEnds,
            TextEditShortcutProfile::WindowsLinux => Self::Enforced,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ComposingRange, MaxLengthEnforcement, SelectionDirection, TextAffinity};
    use crate::input::TextEditShortcutProfile;

    #[test]
    fn affinity_defaults_downstream() {
        // Flutter `TextSelection.collapsed` defaults its affinity to
        // downstream (`services/text_editing.dart:30`).
        assert_eq!(TextAffinity::default(), TextAffinity::Downstream);
    }

    #[test]
    fn composing_range_normalizes_and_reports() {
        let range = ComposingRange::new(4, 2);
        assert_eq!(range.start(), 2, "reversed construction normalizes");
        assert_eq!(range.end(), 4);
        assert_eq!(range.len(), 2);
        assert!(!range.is_empty());
        assert!(range.contains(2));
        assert!(range.contains(3));
        assert!(!range.contains(4), "the end is just past the composition");
        assert!(!range.contains(1));

        let empty = ComposingRange::new(3, 3);
        assert!(empty.is_empty());
        assert_eq!(empty.len(), 0);
        assert!(!empty.contains(3));

        let clamped = ComposingRange::new(2, 99).clamped(5);
        assert_eq!(clamped, ComposingRange::new(2, 5));
        assert_eq!(
            ComposingRange::new(7, 9).clamped(5),
            ComposingRange::new(5, 5)
        );
    }

    #[test]
    fn composing_range_adjusts_through_replacements() {
        let range = ComposingRange::new(3, 6);
        // Insert before the range: both endpoints shift.
        assert_eq!(
            range.adjusted_for_replace(1, 1, 2),
            ComposingRange::new(5, 8)
        );
        // Insert exactly at the start: the range grows over the
        // inserted text.
        assert_eq!(
            range.adjusted_for_replace(3, 3, 2),
            ComposingRange::new(3, 8)
        );
        // Insert exactly at the end: the range does not grow.
        assert_eq!(
            range.adjusted_for_replace(6, 6, 2),
            ComposingRange::new(3, 6)
        );
        // Insert strictly inside: the range grows.
        assert_eq!(
            range.adjusted_for_replace(4, 4, 2),
            ComposingRange::new(3, 8)
        );
        // Insert after the range: unchanged.
        assert_eq!(range.adjusted_for_replace(8, 8, 2), range);
        // Delete before the range: shifts left.
        assert_eq!(
            range.adjusted_for_replace(0, 2, 0),
            ComposingRange::new(1, 4)
        );
        // Delete the range itself: collapses to its start.
        assert_eq!(
            range.adjusted_for_replace(3, 6, 0),
            ComposingRange::new(3, 3)
        );
        // Replace the range with shorter text: endpoints at the
        // replacement edges follow the inserted text.
        assert_eq!(
            range.adjusted_for_replace(3, 6, 1),
            ComposingRange::new(3, 4)
        );
        // Delete a span overlapping the range start: the start
        // collapses to the deletion point, the end shifts.
        assert_eq!(
            range.adjusted_for_replace(1, 4, 0),
            ComposingRange::new(1, 3)
        );
    }

    #[test]
    fn composing_range_adjusted_for_replace_handles_inverted_span() {
        let range = ComposingRange::new(1, 4);
        let adjusted = range.adjusted_for_replace(3, 1, 2);
        assert!(adjusted.start() <= adjusted.end());
        // The span normalizes to `1..3`; replacing 2 clusters with 2
        // leaves endpoints at/after the span unshifted.
        assert_eq!(adjusted, ComposingRange::new(1, 4));
    }

    #[test]
    fn enforcement_defaults_and_profile_mapping() {
        assert_eq!(
            MaxLengthEnforcement::default(),
            MaxLengthEnforcement::Enforced
        );
        assert_eq!(
            MaxLengthEnforcement::from_shortcut_profile(TextEditShortcutProfile::MacOs),
            MaxLengthEnforcement::TruncateAfterCompositionEnds
        );
        assert_eq!(
            MaxLengthEnforcement::from_shortcut_profile(TextEditShortcutProfile::WindowsLinux),
            MaxLengthEnforcement::Enforced
        );
    }

    #[test]
    fn selection_direction_variants_are_distinct() {
        assert_ne!(SelectionDirection::Forward, SelectionDirection::Backward);
    }
}
