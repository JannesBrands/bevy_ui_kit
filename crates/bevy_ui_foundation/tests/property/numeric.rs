//! Property tests for shared numeric, text-index, and sanitizer helpers.

use bevy_ui_foundation::numeric::{clamp_or, fraction_or, interval_progress};
use bevy_ui_foundation::text::grapheme_count;
use bevy_ui_foundation::{char_to_byte_index, truncate_chars};
use proptest::prelude::*;

fn any_f32() -> impl Strategy<Value = f32> {
    prop_oneof![
        Just(f32::NAN),
        Just(f32::INFINITY),
        Just(f32::NEG_INFINITY),
        Just(0.0_f32),
        Just(-0.0_f32),
        Just(f32::MIN),
        Just(f32::MAX),
        -1.0e12_f32..1.0e12_f32,
        -1.0_f32..1.0_f32,
    ]
}

fn finite_f32() -> impl Strategy<Value = f32> {
    prop_oneof![
        Just(0.0_f32),
        Just(-0.0_f32),
        Just(f32::MIN),
        Just(f32::MAX),
        -1.0e12_f32..1.0e12_f32,
        -1.0_f32..1.0_f32,
    ]
}

fn any_text() -> impl Strategy<Value = String> {
    let tokens = prop::sample::select(vec![
        "a",
        "Z",
        "0",
        "é",
        "e\u{301}",
        "ß",
        "中",
        "🙂",
        "👨‍👩‍👧‍👦",
        "\r\n",
        "\n",
        "\r",
        "\u{0}",
        " ",
    ]);
    prop_oneof![
        any::<String>(),
        prop::collection::vec(tokens, 0..24).prop_map(|parts| parts.concat()),
    ]
}

proptest! {
    #[test]
    fn interval_progress_is_total_and_bounded(
        t in any_f32(),
        start in any_f32(),
        end in any_f32(),
    ) {
        let progress = interval_progress(t, start, end);
        prop_assert!(
            progress.is_finite(),
            "progress={progress} for t={t}, start={start}, end={end}"
        );
        prop_assert!((0.0..=1.0).contains(&progress));
    }

    #[test]
    fn interval_progress_degenerate_interval_is_a_step(
        t in any_f32(),
        edge in any_f32(),
    ) {
        let expected: f32 = if t >= edge { 1.0 } else { 0.0 };
        prop_assert_eq!(interval_progress(t, edge, edge).to_bits(), expected.to_bits());
    }

    #[test]
    fn clamp_or_keeps_ordered_finite_bounds(
        value in finite_f32(),
        bound_a in finite_f32(),
        bound_b in finite_f32(),
        fallback in finite_f32(),
    ) {
        let (min, max) = if bound_a <= bound_b {
            (bound_a, bound_b)
        } else {
            (bound_b, bound_a)
        };
        let result = clamp_or(value, min, max, fallback);
        prop_assert!(result >= min && result <= max);
        prop_assert_eq!(result.to_bits(), value.clamp(min, max).to_bits());
    }

    #[test]
    fn clamp_or_returns_fallback_for_non_finite_values(
        value in any_f32(),
        bound_a in finite_f32(),
        bound_b in finite_f32(),
        fallback in any_f32(),
    ) {
        prop_assume!(!value.is_finite());
        let (min, max) = if bound_a <= bound_b {
            (bound_a, bound_b)
        } else {
            (bound_b, bound_a)
        };
        let result = clamp_or(value, min, max, fallback);
        prop_assert_eq!(result.to_bits(), fallback.to_bits());
    }

    #[test]
    fn fraction_or_is_finite_and_bounded_for_finite_values(
        value in finite_f32(),
        fallback in finite_f32(),
    ) {
        let result = fraction_or(value, fallback);
        prop_assert!(result.is_finite());
        prop_assert!((0.0..=1.0).contains(&result));
    }

    #[test]
    fn fraction_or_returns_fallback_for_non_finite_values(
        value in any_f32(),
        fallback in finite_f32(),
    ) {
        prop_assume!(!value.is_finite());
        let result = fraction_or(value, fallback);
        prop_assert_eq!(result.to_bits(), fallback.to_bits());
    }

    #[test]
    fn char_to_byte_index_returns_a_valid_boundary(
        text in any_text(),
        char_index in any::<usize>(),
    ) {
        let byte = char_to_byte_index(&text, char_index);
        prop_assert!(byte <= text.len());
        prop_assert!(text.is_char_boundary(byte));
        if char_index >= text.chars().count() {
            prop_assert_eq!(byte, text.len());
        }
    }

    #[test]
    fn truncate_chars_returns_a_bounded_grapheme_prefix(
        text in any_text(),
        max in 0usize..32,
    ) {
        let truncated = truncate_chars(&text, max);
        prop_assert!(text.starts_with(truncated));
        prop_assert!(truncated.len() <= text.len());
        prop_assert!(grapheme_count(truncated) <= max);
    }
}
