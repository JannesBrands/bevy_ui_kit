//! Property tests for the selection-aware text formatter pipeline in
//! `bevy_ui_foundation::text_edit::filter`.

use bevy_ui_foundation::text::{grapheme_count, truncate_graphemes};
use bevy_ui_foundation::text_edit::filter::{
    apply_text_capitalization, apply_text_formatters_to_insert, apply_text_formatters_to_value,
};
use bevy_ui_foundation::{
    FormattedTextValue, MaxLengthEnforcement, TextCapitalization, TextInputFormatter,
};
use proptest::prelude::*;

/// Arbitrary text plus tokens covering ASCII, combining marks, ZWJ
/// emoji, multi-byte scripts, CRLF/newlines, controls, spaces, and
/// non-ASCII digits.
fn any_text() -> impl Strategy<Value = String> {
    let tokens = prop::sample::select(vec![
        "a",
        "Z",
        "0",
        "7",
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
        "\u{7f}",
        "\u{2028}",
        " ",
        "١",
        "１",
    ]);
    prop_oneof![
        any::<String>(),
        prop::collection::vec(tokens, 0..24).prop_map(|parts| parts.concat()),
    ]
}

/// Indices that reliably include the boundaries and saturation cases.
fn any_index() -> impl Strategy<Value = usize> {
    prop_oneof![
        Just(0usize),
        Just(1usize),
        Just(usize::MAX),
        any::<usize>(),
        0usize..=64,
    ]
}

/// Grapheme indices relative to a text of length `len`, including
/// `0`, `len`, `len + 1`, and `usize::MAX`.
fn indices_for_len(len: usize) -> impl Strategy<Value = usize> {
    prop_oneof![
        Just(0usize),
        Just(len),
        Just(len.saturating_add(1)),
        Just(usize::MAX),
        0usize..=len.saturating_add(2),
        any::<usize>(),
    ]
}

/// A text plus cursor and optional anchor indices relative to its
/// grapheme length, so both collapsed and extended selections appear.
fn text_and_indices() -> impl Strategy<Value = (String, usize, Option<usize>)> {
    any_text().prop_flat_map(|text| {
        let len = grapheme_count(&text);
        (
            Just(text),
            indices_for_len(len),
            prop_oneof![Just(None::<usize>), indices_for_len(len).prop_map(Some)],
        )
    })
}

/// A well-formed value built through [`FormattedTextValue::new`].
fn any_value() -> impl Strategy<Value = FormattedTextValue> {
    (text_and_indices(), any::<bool>()).prop_map(|((text, cursor, anchor), composing)| {
        FormattedTextValue::new(text, cursor, anchor, composing)
    })
}

/// A value built with raw public fields, bypassing constructor clamping.
fn arbitrary_formatted_value() -> impl Strategy<Value = FormattedTextValue> {
    (
        any_text(),
        any_index(),
        prop::option::of(any_index()),
        any::<bool>(),
    )
        .prop_map(|(text, cursor, anchor, composing)| FormattedTextValue {
            text,
            cursor,
            anchor,
            composing,
        })
}

fn any_enforcement() -> impl Strategy<Value = MaxLengthEnforcement> {
    prop_oneof![
        Just(MaxLengthEnforcement::Enforced),
        Just(MaxLengthEnforcement::TruncateAfterCompositionEnds),
        Just(MaxLengthEnforcement::None),
    ]
}

fn any_max_length() -> impl Strategy<Value = usize> {
    prop_oneof![
        Just(0usize),
        Just(1usize),
        Just(usize::MAX),
        0usize..=16,
        any::<usize>(),
    ]
}

fn any_formatter() -> impl Strategy<Value = TextInputFormatter> {
    prop_oneof![
        Just(TextInputFormatter::DigitsOnly),
        Just(TextInputFormatter::SingleLine),
        (any_max_length(), any_enforcement()).prop_map(|(max_length, enforcement)| {
            TextInputFormatter::LengthLimiting {
                max_length,
                enforcement,
            }
        }),
    ]
}

fn any_formatter_chain() -> impl Strategy<Value = Vec<TextInputFormatter>> {
    prop::collection::vec(any_formatter(), 0..6)
}

fn has_valid_selection(value: &FormattedTextValue) -> bool {
    let len = grapheme_count(&value.text);
    value.cursor <= len && value.anchor.is_none_or(|anchor| anchor <= len)
}

proptest! {
    #[test]
    fn formatted_value_new_clamps_cursor_and_anchor(
        indices in text_and_indices(),
        composing in any::<bool>(),
    ) {
        let (text, cursor, anchor) = indices;
        let value = FormattedTextValue::new(text.clone(), cursor, anchor, composing);
        let len = grapheme_count(&value.text);
        prop_assert_eq!(&value.text, &text);
        prop_assert_eq!(value.cursor, cursor.min(len));
        prop_assert_eq!(value.anchor, anchor.map(|anchor| anchor.min(len)));
        prop_assert_eq!(value.composing, composing);
        prop_assert!(has_valid_selection(&value), "value={value:?}");
    }

    #[test]
    fn digits_only_keeps_only_ascii_digits_and_valid_selection(
        old in any_value(),
        new in any_value(),
    ) {
        let out = TextInputFormatter::DigitsOnly.format(&old, &new);
        prop_assert!(
            out.text.chars().all(|ch| ch.is_ascii_digit()),
            "DigitsOnly output must contain only ASCII digits: out={out:?}"
        );
        prop_assert!(has_valid_selection(&out), "out={out:?}");
    }

    #[test]
    fn single_line_removes_carriage_returns_and_newlines(
        old in any_value(),
        new in any_value(),
    ) {
        let out = TextInputFormatter::SingleLine.format(&old, &new);
        prop_assert!(
            !out.text.chars().any(|ch| ch == '\n' || ch == '\r'),
            "SingleLine output still contains a line break: out={out:?}"
        );
        prop_assert!(has_valid_selection(&out), "out={out:?}");
    }

    #[test]
    fn length_limiting_follows_documented_enforcement_rules(
        old in any_value(),
        new in any_value(),
        max_length in any_max_length(),
        enforcement in any_enforcement(),
    ) {
        let formatter = TextInputFormatter::LengthLimiting {
            max_length,
            enforcement,
        };
        let out = formatter.format(&old, &new);
        let old_len = grapheme_count(&old.text);
        let new_len = grapheme_count(&new.text);
        let out_len = grapheme_count(&out.text);

        prop_assert!(has_valid_selection(&out), "out={out:?}");
        if new_len <= max_length {
            prop_assert_eq!(&out, &new);
        }
        match enforcement {
            MaxLengthEnforcement::None => {
                prop_assert_eq!(&out, &new);
            }
            MaxLengthEnforcement::Enforced => {
                prop_assert!(
                    out_len <= max_length,
                    "Enforced output exceeded {max_length} graphemes: out_len={out_len}, out={out:?}"
                );
                if new_len > max_length {
                    let old_collapsed = old.anchor.is_none_or(|anchor| anchor == old.cursor);
                    if old_len == max_length && old_collapsed {
                        prop_assert_eq!(&out, &old);
                    } else {
                        prop_assert_eq!(
                            out.text.as_str(),
                            truncate_graphemes(&new.text, max_length),
                            "Enforced truncation keeps a grapheme prefix"
                        );
                    }
                }
            }
            MaxLengthEnforcement::TruncateAfterCompositionEnds => {
                if new.composing && new_len > max_length {
                    let rejected_by_old = old_len == max_length && !old.composing;
                    if rejected_by_old {
                        prop_assert_eq!(&out, &old);
                    } else {
                        prop_assert_eq!(&out, &new);
                    }
                } else {
                    prop_assert!(
                        out_len <= max_length,
                        "non-composing output exceeded {max_length} graphemes: out_len={out_len}, out={out:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn formatter_chains_preserve_valid_selection_and_apply_in_order(
        chain in any_formatter_chain(),
        old in any_value(),
        new in any_value(),
    ) {
        let out = apply_text_formatters_to_value(&chain, &old, new.clone());
        prop_assert!(has_valid_selection(&out), "out={out:?}");

        let mut folded = new;
        for formatter in &chain {
            folded = formatter.format(&old, &folded);
        }
        prop_assert_eq!(&out, &folded);
    }

    #[test]
    fn empty_chain_insert_splices_at_selection_and_clamps_cursor(
        old in any_value(),
        inserted in any_text(),
    ) {
        let len = grapheme_count(&old.text);
        let (start, end) = match old.anchor {
            Some(anchor) if anchor != old.cursor => {
                let anchor = anchor.min(len);
                let cursor = old.cursor.min(len);
                (anchor.min(cursor), anchor.max(cursor))
            }
            _ => {
                let caret = old.cursor.min(len);
                (caret, caret)
            }
        };
        let start_byte = truncate_graphemes(&old.text, start).len();
        let end_byte = truncate_graphemes(&old.text, end).len();
        let (prefix, rest) = old.text.split_at(start_byte);
        let (_, suffix) = rest.split_at(end_byte - start_byte);
        let expected_text = format!("{prefix}{inserted}{suffix}");
        let expected_cursor = grapheme_count(&expected_text[..prefix.len() + inserted.len()]);

        let output = apply_text_formatters_to_insert(&[], &old, &inserted);
        prop_assert_eq!(output.text.as_str(), expected_text.as_str());
        prop_assert_eq!(output.cursor, expected_cursor);
        prop_assert_eq!(output.anchor, None);
        prop_assert_eq!(output.composing, old.composing);
        prop_assert!(has_valid_selection(&output), "output={output:?}");
    }

    #[test]
    fn insert_formatter_chain_outputs_bounded_selection(
        old in any_value(),
        inserted in any_text(),
        chain in any_formatter_chain(),
    ) {
        let out = apply_text_formatters_to_insert(&chain, &old, &inserted);
        prop_assert!(has_valid_selection(&out), "out={out:?}");
    }

    #[test]
    fn enforced_length_limited_insert_stays_within_budget(
        old in any_value(),
        inserted in any_text(),
        max_length in any_max_length(),
    ) {
        let formatter = TextInputFormatter::LengthLimiting {
            max_length,
            enforcement: MaxLengthEnforcement::Enforced,
        };
        let out = apply_text_formatters_to_insert(&[formatter], &old, &inserted);
        prop_assert!(
            grapheme_count(&out.text) <= max_length,
            "max_length={max_length}, out={out:?}"
        );
        prop_assert!(has_valid_selection(&out), "out={out:?}");
    }

    #[test]
    fn pipelines_are_total_for_unclamped_indices_and_large_limits(
        old in arbitrary_formatted_value(),
        new in arbitrary_formatted_value(),
        inserted in any_text(),
        chain in any_formatter_chain(),
        max_length in any_max_length(),
    ) {
        // Raw struct literals bypass `FormattedTextValue::new`, so
        // `LengthLimiting`'s reject-old branch may return an unclamped
        // value verbatim; the pipeline must still stay total and never
        // grow text beyond its inputs.
        let formatters = [
            TextInputFormatter::DigitsOnly,
            TextInputFormatter::SingleLine,
            TextInputFormatter::LengthLimiting {
                max_length,
                enforcement: MaxLengthEnforcement::Enforced,
            },
            TextInputFormatter::LengthLimiting {
                max_length,
                enforcement: MaxLengthEnforcement::TruncateAfterCompositionEnds,
            },
            TextInputFormatter::LengthLimiting {
                max_length,
                enforcement: MaxLengthEnforcement::None,
            },
        ];
        for formatter in &formatters {
            let output = formatter.format(&old, &new);
            if matches!(
                *formatter,
                TextInputFormatter::DigitsOnly | TextInputFormatter::SingleLine
            ) {
                prop_assert!(
                    has_valid_selection(&output),
                    "filters clamp unclamped inputs: output={output:?}"
                );
            }
        }

        let from_value = apply_text_formatters_to_value(&chain, &old, new.clone());
        prop_assert!(
            from_value.text.len() <= old.text.len().max(new.text.len()),
            "from_value={from_value:?}"
        );
        let from_insert = apply_text_formatters_to_insert(&chain, &old, &inserted);
        prop_assert!(
            from_insert.text.len() <= old.text.len().saturating_add(inserted.len()),
            "from_insert={from_insert:?}"
        );
    }

    #[test]
    fn capitalization_none_is_identity_and_characters_uppercases(
        text in any_text(),
        before in prop::option::of(any::<char>()),
    ) {
        let unchanged = apply_text_capitalization(&text, TextCapitalization::None, before);
        prop_assert_eq!(unchanged.as_str(), text.as_str());

        let expected: String = text.chars().flat_map(char::to_uppercase).collect();
        let uppercased = apply_text_capitalization(&text, TextCapitalization::Characters, before);
        prop_assert_eq!(uppercased, expected, "text={:?}, before={:?}", text, before);
    }
}
