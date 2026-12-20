//! Property tests for pure text-selection range logic.

use bevy_ui_foundation::ComposingRange;
use proptest::prelude::*;

proptest! {
    #[test]
    fn clamped_composing_range_is_ordered_and_within_length(
        start in any::<usize>(),
        end in any::<usize>(),
        grapheme_len in any::<usize>(),
    ) {
        let range = ComposingRange::new(start, end).clamped(grapheme_len);
        prop_assert!(range.start() <= range.end());
        prop_assert!(range.end() <= grapheme_len);
        prop_assert_eq!(range.clamped(grapheme_len), range);
    }

    #[test]
    fn adjusted_composing_range_is_ordered_and_total(
        start in any::<usize>(),
        end in any::<usize>(),
        replace_start in any::<usize>(),
        replace_end in any::<usize>(),
        inserted_len in any::<usize>(),
    ) {
        let range = ComposingRange::new(start, end);
        let adjusted = range.adjusted_for_replace(replace_start, replace_end, inserted_len);
        prop_assert!(adjusted.start() <= adjusted.end());
        prop_assert_eq!(adjusted.len(), adjusted.end() - adjusted.start());
    }

    #[test]
    fn zero_length_replacement_does_not_move_composing_range(
        start in any::<usize>(),
        end in any::<usize>(),
        index in any::<usize>(),
    ) {
        let range = ComposingRange::new(start, end);
        prop_assert_eq!(range.adjusted_for_replace(index, index, 0), range);
    }
}
