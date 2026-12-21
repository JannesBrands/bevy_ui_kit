//! Property tests for the obscured-field native pull reconstruction in
//! `bevy_ui_foundation::input::native_text`.

use std::str::from_utf8;

use bevy_ui_foundation::obscured_value_after_pull;
use bevy_ui_foundation::text::{grapheme_count, truncate_graphemes};
use proptest::prelude::*;

/// Arbitrary text plus tokens covering ASCII, combining marks, ZWJ and
/// flag emoji, multi-byte scripts, CRLF/newlines, controls, spaces, and
/// mask bullets.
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
        "🇺🇸",
        "👨‍👩‍👧‍👦",
        "\r\n",
        "\n",
        "\r",
        "\u{0}",
        "\u{7f}",
        "\u{2028}",
        " ",
        "•",
    ]);
    prop_oneof![
        any::<String>(),
        prop::collection::vec(tokens, 0..24).prop_map(|parts| parts.concat()),
    ]
}

/// Indices covering zero, the text-end neighborhood, and saturation.
fn any_index() -> impl Strategy<Value = usize> {
    prop_oneof![
        Just(0usize),
        Just(1usize),
        Just(usize::MAX),
        any::<usize>(),
        0usize..=64,
    ]
}

/// Tokens that start with a base scalar and never contain the bullet
/// mask, so splicing them between mask clusters cannot merge grapheme
/// clusters across the boundary.
fn inserted_token() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec![
        "a",
        "Z",
        "0",
        "é",
        "e\u{301}",
        "ß",
        "中",
        "🙂",
        "🇺🇸",
        "👨‍👩‍👧‍👦",
        "\r\n",
        "\n",
        "\r",
        "\u{0}",
        "\u{7f}",
        "\u{2028}",
        " ",
    ])
}

/// Grapheme-safe inserted fragments, including the empty fragment.
fn any_inserted_text() -> impl Strategy<Value = String> {
    prop_oneof![
        Just(String::new()),
        prop::collection::vec(inserted_token(), 1..12).prop_map(|parts| parts.concat()),
    ]
}

/// Non-empty grapheme-safe inserted fragments.
fn any_nonempty_inserted_text() -> impl Strategy<Value = String> {
    prop::collection::vec(inserted_token(), 1..12).prop_map(|parts| parts.concat())
}

fn bullet_string(count: usize) -> String {
    "•".repeat(count)
}

/// Splits `text` at grapheme index `index`, clamping past the end.
fn grapheme_split(text: &str, index: usize) -> (&str, &str) {
    let prefix = truncate_graphemes(text, index);
    text.split_at(prefix.len())
}

/// A raw value and an ordered grapheme replacement range within it,
/// plus a grapheme-safe inserted fragment.
fn raw_edit_case() -> impl Strategy<Value = (String, usize, usize, String)> {
    (any_text(), any_inserted_text()).prop_flat_map(|(raw, inserted)| {
        let len = grapheme_count(&raw);
        (Just(raw), Just(inserted), 0usize..=len, 0usize..=len).prop_map(
            |(raw, inserted, first, second)| (raw, first.min(second), first.max(second), inserted),
        )
    })
}

/// A raw value, caret index, and a pure mask deletion with
/// `0 <= native_len < synced_len`.
fn deletion_case() -> impl Strategy<Value = (String, usize, usize, usize)> {
    (any_text(), any_index(), 1usize..=8).prop_flat_map(|(raw, caret, synced_len)| {
        (Just(raw), Just(caret), Just(synced_len), 0usize..synced_len)
    })
}

proptest! {
    #[test]
    fn pull_is_total_for_arbitrary_strings_and_caret_indices(
        raw in any_text(),
        synced in any_text(),
        native in any_text(),
        caret in any_index(),
    ) {
        let output = obscured_value_after_pull(&raw, &synced, &native, caret);
        prop_assert!(
            from_utf8(output.as_bytes()).is_ok(),
            "output must remain valid UTF-8: output={output:?}"
        );
        let output_len = output.len();
        let raw_len = raw.len();
        let native_len = native.len();
        prop_assert!(
            output_len <= raw_len.saturating_add(native_len),
            "output_len={output_len}, raw_len={raw_len}, native_len={native_len}"
        );
        let output_graphemes = grapheme_count(&output);
        let raw_graphemes = grapheme_count(&raw);
        let native_graphemes = grapheme_count(&native);
        prop_assert!(
            output_graphemes <= raw_graphemes.saturating_add(native_graphemes),
            "output_graphemes={output_graphemes}, raw_graphemes={raw_graphemes}, native_graphemes={native_graphemes}"
        );
    }

    #[test]
    fn no_change_pull_returns_raw_value_unchanged(
        raw in any_text(),
        caret in any_index(),
    ) {
        let masked = bullet_string(grapheme_count(&raw));
        let output = obscured_value_after_pull(&raw, &masked, &masked, caret);
        prop_assert_eq!(output.as_str(), raw.as_str());
    }

    #[test]
    fn structured_masked_edit_reconstructs_raw_splice(case in raw_edit_case()) {
        let (raw, start, end, inserted) = case;
        let count = grapheme_count(&raw);
        let synced = bullet_string(count);
        let native = format!(
            "{}{inserted}{}",
            bullet_string(start),
            bullet_string(count - end),
        );
        let (prefix, _) = grapheme_split(&raw, start);
        let (_, suffix) = grapheme_split(&raw, end);
        let expected = format!("{prefix}{inserted}{suffix}");

        // The caret after a replacement/backspace deletion rests at
        // `start`; an unchanged value is identical to the raw splice.
        let output = obscured_value_after_pull(&raw, &synced, &native, start);
        prop_assert_eq!(output.as_str(), expected.as_str(), "raw={:?}, start={}, end={}, inserted={:?}", raw, start, end, inserted);
    }

    #[test]
    fn inserted_edit_clamps_prefix_and_suffix_into_raw(
        raw in any_text(),
        synced_len in 0usize..=8,
        first in 0usize..=8,
        second in 0usize..=8,
        inserted in any_nonempty_inserted_text(),
        caret in any_index(),
    ) {
        let low = first.min(synced_len);
        let high = second.min(synced_len);
        let start = low.min(high);
        let end = low.max(high);
        let synced = bullet_string(synced_len);
        let native = format!(
            "{}{inserted}{}",
            bullet_string(start),
            bullet_string(synced_len - end),
        );

        let raw_count = grapheme_count(&raw);
        let raw_prefix = start.min(raw_count);
        let raw_suffix = (synced_len - end).min(raw_count - raw_prefix);
        let (prefix, _) = grapheme_split(&raw, raw_prefix);
        let (_, suffix) = grapheme_split(&raw, raw_count - raw_suffix);
        let expected = format!("{prefix}{inserted}{suffix}");

        let output = obscured_value_after_pull(&raw, &synced, &native, caret);
        prop_assert_eq!(output.as_str(), expected.as_str(), "raw={:?}, start={}, end={}, synced_len={}, inserted={:?}", raw, start, end, synced_len, inserted);
    }

    #[test]
    fn pure_deletion_uses_caret_and_clamps_to_raw_bounds(case in deletion_case()) {
        let (raw, caret, synced_len, native_len) = case;
        let synced = bullet_string(synced_len);
        let native = bullet_string(native_len);
        let deleted = synced_len - native_len;
        let raw_count = grapheme_count(&raw);
        let expected = if deleted >= raw_count {
            String::new()
        } else {
            let delete_at = caret.min(raw_count - deleted);
            let (prefix, _) = grapheme_split(&raw, delete_at);
            let (_, suffix) = grapheme_split(&raw, delete_at + deleted);
            format!("{prefix}{suffix}")
        };

        let output = obscured_value_after_pull(&raw, &synced, &native, caret);
        // A pure deletion removes `deleted` graphemes, but deleting between
        // CR and LF can merge the neighbours into one CRLF cluster, so the
        // output's grapheme count is bounded by (not always equal to) the
        // remaining raw count. The exact string check below pins the edit.
        prop_assert!(
            grapheme_count(&output) <= raw_count.saturating_sub(deleted),
            "raw={:?}, synced_len={}, native_len={}, caret={}",
            raw,
            synced_len,
            native_len,
            caret
        );
        prop_assert_eq!(output.as_str(), expected.as_str(), "raw={:?}, synced_len={}, native_len={}, caret={}", raw, synced_len, native_len, caret);
    }
}
