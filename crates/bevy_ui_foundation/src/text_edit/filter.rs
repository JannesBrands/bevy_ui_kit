//! Selection-aware text input formatter chain (cupertino-components WP-14/C52).
//!
//! Flutter runs `inputFormatters` in order over the whole
//! `TextEditingValue` (`services/text_formatter.dart:101-116`
//! `formatEditUpdate`, applied by `EditableText` to every user edit);
//! `CupertinoTextField` appends its `LengthLimitingTextInputFormatter`
//! after the host list (`cupertino/text_field.dart:1478-1485`).
//!
//! This module is the foundation form of that pipeline, in the
//! grapheme-cluster coordinates [`super::TextEditCore`] uses:
//!
//! * [`FormattedTextValue`] is the formatter-facing snapshot (text,
//!   caret grapheme, optional selection anchor, composing flag).
//! * [`TextInputFormatter`] carries the built-in Flutter formatters
//!   ([`TextInputFormatter::DigitsOnly`], the `singleLineFormatter`
//!   deny-newline rule as [`TextInputFormatter::SingleLine`],
//!   [`TextInputFormatter::LengthLimiting`]) plus a
//!   [`TextInputFormatter::Custom`] `fn` pointer for host rules.
//! * Host rules are plain `fn` pointers: ECS components store `fn`
//!   pointers the way MD3 stores its formatters — never closures.
//! * [`apply_text_formatters_to_value`] runs the chain over a whole
//!   candidate value, for the native-pull path;
//!   [`apply_text_formatters_to_insert`] runs it over one inserted
//!   fragment against the surrounding value, for the headless insert
//!   path. Both end at [`TextInputFormatter::format`], so the two
//!   paths cannot drift.
//! * [`TextCapitalization`] is Flutter's `textCapitalization`
//!   (`services/text_input.dart:489-510`) as an insert-time transform
//!   ([`apply_text_capitalization`]).
//! * The platform keyboard flag has no Bevy equivalent effect, so the
//!   transform is applied to the inserted fragment (with its
//!   preceding-character context), which is the observable behaviour of
//!   the iOS/Android keyboards. It is locale-independent here (Flutter
//!   delegates to the OS IME).
//!
//! Existing length policy stays where it was: a field's `max_chars`
//! still truncates through `TextEditCore`, and a
//! [`TextInputFormatter::LengthLimiting`] entry is the explicit
//! host-list form of the same Flutter rule (`text_formatter.dart:447-603`).

use crate::text::{grapheme_count, truncate_graphemes};
use crate::text_edit_selection::MaxLengthEnforcement;
use unicode_segmentation::UnicodeSegmentation;

/// Formatter-facing editing-value snapshot, in grapheme clusters
/// (Flutter's `TextEditingValue`, `services/text_input.dart`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FormattedTextValue {
    /// The full text.
    pub text: String,
    /// Caret grapheme index clamped by the producers to the text.
    pub cursor: usize,
    /// Selection anchor grapheme index, if a selection is extended.
    pub anchor: Option<usize>,
    /// Whether an IME composing range is active (the length
    /// formatter's `TruncateAfterCompositionEnds` exemption,
    /// `text_formatter.dart:587-601`).
    pub composing: bool,
}

impl FormattedTextValue {
    /// Creates a snapshot from parts, clamping caret/anchor to the
    /// grapheme length of `text`.
    #[must_use]
    pub fn new(text: String, cursor: usize, anchor: Option<usize>, composing: bool) -> Self {
        let len = grapheme_count(&text);
        Self {
            text,
            cursor: cursor.min(len),
            anchor: anchor.map(|anchor| anchor.min(len)),
            composing,
        }
    }
}

/// Host formatter function (Flutter's
/// `TextInputFormatter.formatEditUpdate(oldValue, newValue)`,
/// `text_formatter.dart:101-116`).
pub type TextInputFormatterFn = fn(&FormattedTextValue, &FormattedTextValue) -> FormattedTextValue;

/// One entry of a field's `inputFormatters` chain.
///
/// Equality is manual: the `Custom` variant compares function
/// pointers by address (`ptr::fn_addr_eq`) instead of the
/// lint-warned derived `fn` pointer comparison.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub enum TextInputFormatter {
    /// Keep ASCII digits only (Flutter's
    /// `FilteringTextInputFormatter.digitsOnly`, `[0-9]` allow-list,
    /// `text_formatter.dart:429-430`).
    DigitsOnly,
    /// Drop line breaks (`\n`, and a lone `\r`) — Flutter's
    /// `FilteringTextInputFormatter.singleLineFormatter`
    /// (`text_formatter.dart:426-427`), which the single-line
    /// wrappers already apply as sanitisation; kept as an explicit
    /// chain entry for parity with host-built lists.
    SingleLine,
    /// Truncate to `max_length` grapheme clusters under
    /// `enforcement` (`LengthLimitingTextInputFormatter`,
    /// `text_formatter.dart:447-603`).
    LengthLimiting {
        /// Maximum grapheme clusters retained.
        max_length: usize,
        /// How composing/limit pressure is handled.
        enforcement: MaxLengthEnforcement,
    },
    /// Host rule as a plain `fn` pointer.
    Custom(TextInputFormatterFn),
}

impl PartialEq for TextInputFormatter {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::DigitsOnly, Self::DigitsOnly) | (Self::SingleLine, Self::SingleLine) => true,
            (
                Self::LengthLimiting {
                    max_length: left_max,
                    enforcement: left_enforcement,
                },
                Self::LengthLimiting {
                    max_length: right_max,
                    enforcement: right_enforcement,
                },
            ) => left_max == right_max && left_enforcement == right_enforcement,
            (Self::Custom(left), Self::Custom(right)) => std::ptr::fn_addr_eq(*left, *right),
            _ => false,
        }
    }
}

impl Eq for TextInputFormatter {}

impl TextInputFormatter {
    /// Formats `new` after `old`, mirroring
    /// `formatEditUpdate(oldValue, newValue)`.
    #[must_use]
    pub fn format(&self, old: &FormattedTextValue, new: &FormattedTextValue) -> FormattedTextValue {
        match *self {
            Self::DigitsOnly => filter_graphemes(new, |cluster| {
                cluster.chars().count() == 1
                    && cluster.chars().next().is_some_and(|ch| ch.is_ascii_digit())
            }),
            // One grapheme path (FND-03): `\n`/`\r` are hard grapheme
            // breaks (UAX #29), and `"\r\n"` is a single cluster, so
            // dropping clusters containing either scalar removes
            // `\n`, `\r`, and `\r\n` alike while caret/anchor remap
            // by kept clusters — never by scalar count.
            Self::SingleLine => filter_graphemes(new, |cluster| {
                !cluster.chars().any(|ch| ch == '\n' || ch == '\r')
            }),
            Self::LengthLimiting {
                max_length,
                enforcement,
            } => {
                if enforcement == MaxLengthEnforcement::None
                    || grapheme_count(&new.text) <= max_length
                {
                    return new.clone();
                }
                let old_len = grapheme_count(&old.text);
                let old_collapsed = old.anchor.is_none_or(|anchor| anchor == old.cursor);
                match enforcement {
                    MaxLengthEnforcement::Enforced => {
                        if old_len == max_length && old_collapsed {
                            return old.clone();
                        }
                    }
                    MaxLengthEnforcement::TruncateAfterCompositionEnds => {
                        if old_len == max_length && !old.composing {
                            return old.clone();
                        }
                        if new.composing {
                            return new.clone();
                        }
                    }
                    MaxLengthEnforcement::None => {}
                }
                let text = truncate_graphemes(&new.text, max_length).to_owned();
                FormattedTextValue::new(text, new.cursor, new.anchor, new.composing)
            }
            Self::Custom(format) => format(old, new),
        }
    }
}

/// Runs `formatters` in order over a whole candidate value (the
/// native-pull path): each entry formats the previous output against
/// the unchanged `old` snapshot, like Flutter's `EditableText`
/// formatter loop.
#[must_use]
pub fn apply_text_formatters_to_value(
    formatters: &[TextInputFormatter],
    old: &FormattedTextValue,
    new: FormattedTextValue,
) -> FormattedTextValue {
    let mut current = new;
    for formatter in formatters {
        current = formatter.format(old, &current);
    }
    current
}

/// Runs the chain for one headless insert.
///
/// Splices `inserted` into `old` at its selection/caret, formats the
/// candidate whole value, and returns the formatted value. A chain
/// that rejects the edit (e.g. digits-only over a letters-only
/// insert) returns a value equal to `old`, which the caller treats
/// as "no change" and leaves the live selection untouched.
#[must_use]
pub fn apply_text_formatters_to_insert(
    formatters: &[TextInputFormatter],
    old: &FormattedTextValue,
    inserted: &str,
) -> FormattedTextValue {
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
    let mut text = String::with_capacity(old.text.len() + inserted.len());
    text.push_str(&old.text[..start_byte]);
    text.push_str(inserted);
    text.push_str(&old.text[end_byte..]);
    // Count the clusters in `prefix + inserted`, not `start + grapheme_count(inserted)`:
    // a combining mark in `inserted` can merge with the preceding cluster.
    let cursor = grapheme_count(&text[..start_byte + inserted.len()]);
    let candidate = FormattedTextValue::new(text, cursor, None, old.composing);
    apply_text_formatters_to_value(formatters, old, candidate)
}

/// Keeps only grapheme clusters satisfying `keep`, remapping caret
/// and anchor to the kept clusters before them.
fn filter_graphemes(new: &FormattedTextValue, keep: impl Fn(&str) -> bool) -> FormattedTextValue {
    let mut text = String::with_capacity(new.text.len());
    let mut kept_before_cursor = 0_usize;
    // `usize` from the start: no kept cluster before the anchor
    // remaps to `0` (the filtered text start), never back to the
    // original grapheme index clamped by the kept count.
    let mut kept_before_anchor = 0_usize;
    for (index, cluster) in new.text.graphemes(true).enumerate() {
        if keep(cluster) {
            if index < new.cursor {
                kept_before_cursor += 1;
            }
            if new.anchor.is_some_and(|anchor| index < anchor) {
                kept_before_anchor += 1;
            }
            text.push_str(cluster);
        }
    }
    let anchor = new.anchor.map(|_| kept_before_anchor);
    FormattedTextValue::new(text, kept_before_cursor, anchor, new.composing)
}

/// Flutter's `TextCapitalization` (`services/text_input.dart:489-510`)
/// as an insert-time transform.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TextCapitalization {
    /// No capitalization (Flutter default for `CupertinoTextField`).
    #[default]
    None,
    /// Uppercase the first letter of each word (`capWords`).
    Words,
    /// Uppercase the first letter of each sentence (`capSentences`).
    Sentences,
    /// Uppercase every character (`capCharacters`).
    Characters,
}

/// Applies `mode` to an inserted fragment.
///
/// `before` is the character logically before the insertion point
/// (the opening context for the first character), mirroring how the
/// wrappers curl smart quotes. Only cased characters change; the
/// rest of each word or sentence keeps its case, matching the
/// keyboard-flag behaviour (the OS shift state never lowercases
/// typed letters).
#[must_use]
pub fn apply_text_capitalization(
    text: &str,
    mode: TextCapitalization,
    before: Option<char>,
) -> String {
    match mode {
        TextCapitalization::None => text.to_owned(),
        TextCapitalization::Characters => text.chars().flat_map(char::to_uppercase).collect(),
        TextCapitalization::Words => {
            let mut capitalize_next = before.is_none_or(char::is_whitespace);
            let mut out = String::with_capacity(text.len());
            for ch in text.chars() {
                if capitalize_next && ch.is_alphabetic() {
                    out.extend(ch.to_uppercase());
                    capitalize_next = false;
                } else {
                    out.push(ch);
                    capitalize_next = ch.is_whitespace();
                }
            }
            out
        }
        TextCapitalization::Sentences => {
            let mut capitalize_next = before.is_none_or(|ch| matches!(ch, '.' | '!' | '?' | '\n'));
            let mut out = String::with_capacity(text.len());
            for ch in text.chars() {
                if capitalize_next && ch.is_alphabetic() {
                    out.extend(ch.to_uppercase());
                    capitalize_next = false;
                } else {
                    out.push(ch);
                    capitalize_next = matches!(ch, '.' | '!' | '?' | '\n')
                        || (capitalize_next && ch.is_whitespace());
                }
            }
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text_edit_selection::MaxLengthEnforcement;

    fn value(text: &str, cursor: usize) -> FormattedTextValue {
        FormattedTextValue::new(text.to_owned(), cursor, None, false)
    }

    #[test]
    fn digits_only_keeps_digits_and_remaps_caret() {
        // Flutter `FilteringTextInputFormatter.digitsOnly` allow
        // `[0-9]` (`text_formatter.dart:430`).
        let old = value("", 0);
        let formatted =
            apply_text_formatters_to_insert(&[TextInputFormatter::DigitsOnly], &old, "a1b2");
        assert_eq!(formatted.text, "12");
        assert_eq!(formatted.cursor, 2);
    }

    #[test]
    fn digits_only_preserves_anchor_when_only_prefix_before_anchor_is_dropped() {
        let old = FormattedTextValue::new(String::new(), 0, None, false);
        let new = FormattedTextValue::new("a1b".to_owned(), 3, Some(1), false);
        let out = TextInputFormatter::DigitsOnly.format(&old, &new);
        assert_eq!(out.text, "1");
        assert_eq!(out.cursor, 1);
        assert_eq!(out.anchor, Some(0));
    }

    #[test]
    fn single_line_remap_counts_graphemes_not_scalars() {
        let old = FormattedTextValue::new(String::new(), 0, None, false);
        // Grapheme: ["e\u{0301}", "\n", "1"] — caret before "1" is index 2.
        let new = FormattedTextValue::new("e\u{0301}\n1".to_owned(), 2, Some(2), false);
        let out = TextInputFormatter::SingleLine.format(&old, &new);
        assert_eq!(out.text, "e\u{0301}1");
        assert_eq!(out.cursor, 1);
        assert_eq!(out.anchor, Some(1));
        // `"\r\n"` is one grapheme cluster and drops as a unit.
        let crlf = FormattedTextValue::new("a\r\nb".to_owned(), 3, Some(3), false);
        let out = TextInputFormatter::SingleLine.format(&old, &crlf);
        assert_eq!(out.text, "ab");
        assert_eq!(out.cursor, 2);
        assert_eq!(out.anchor, Some(2));
    }

    #[test]
    fn length_limiting_truncates_rejects_at_limit_and_respects_composing() {
        // Flutter `LengthLimitingTextInputFormatter`
        // (`text_formatter.dart:578-602`): enforced keeps the old
        // value when already at the maximum with a collapsed
        // selection; truncate-after-composition exempts composing.
        let limit = TextInputFormatter::LengthLimiting {
            max_length: 3,
            enforcement: MaxLengthEnforcement::Enforced,
        };
        let old = value("abc", 3);
        assert_eq!(limit.format(&old, &value("abcd", 4)), old);
        let selected_old = FormattedTextValue::new("abc".to_owned(), 3, Some(0), false);
        let truncated = limit.format(&selected_old, &value("abcd", 4));
        assert_eq!(truncated.text, "abc");
        assert_eq!(truncated.cursor, 3);

        let composing_limit = TextInputFormatter::LengthLimiting {
            max_length: 3,
            enforcement: MaxLengthEnforcement::TruncateAfterCompositionEnds,
        };
        let composing_new = FormattedTextValue::new("abcd".to_owned(), 4, None, true);
        // Flutter checks the old value first (`text_formatter.dart:587-595`):
        // at the limit with a non-composing old value the edit is
        // rejected before the composing exemption applies.
        assert_eq!(
            composing_limit.format(&old, &composing_new),
            old,
            "at the limit, non-composing old value rejects even a composing edit"
        );
        assert_eq!(
            composing_limit.format(&old, &value("abcd", 4)),
            old,
            "at the limit without composing keeps the old value"
        );
        // An already-composing old value at the limit falls through
        // to the exemption: the composing new value passes whole.
        let composing_old = FormattedTextValue::new("abc".to_owned(), 3, None, true);
        assert_eq!(
            composing_limit.format(&composing_old, &composing_new).text,
            "abcd",
            "composing text temporarily exceeds the limit"
        );
    }

    #[test]
    fn chain_applies_in_order_and_single_line_strips_breaks() {
        // `singleLineFormatter` denies `\n` (`text_formatter.dart:427`).
        // The chain formats the whole candidate value (Flutter
        // `formatEditUpdate` semantics), so `DigitsOnly` also drops
        // the pre-existing non-digit `x` — hosts seed valid values.
        let old = value("x", 1);
        let formatted = apply_text_formatters_to_insert(
            &[
                TextInputFormatter::SingleLine,
                TextInputFormatter::DigitsOnly,
            ],
            &old,
            "1\n2",
        );
        assert_eq!(formatted.text, "12");
        assert_eq!(formatted.cursor, 2);
    }

    #[test]
    fn capitalization_transforms_inserted_fragments() {
        // Flutter `TextCapitalization` (`text_input.dart:489-510`):
        // words/sentences uppercase only the initial letter, the
        // rest keeps its case; characters uppercases everything.
        assert_eq!(
            apply_text_capitalization("hello world", TextCapitalization::Words, None),
            "Hello World"
        );
        assert_eq!(
            apply_text_capitalization("abc def", TextCapitalization::Words, Some('x')),
            "abc Def",
            "a mid-word insert does not capitalize its first letter"
        );
        assert_eq!(
            apply_text_capitalization("hi. there you", TextCapitalization::Sentences, None),
            "Hi. There you"
        );
        assert_eq!(
            apply_text_capitalization("aBc", TextCapitalization::Characters, None),
            "ABC"
        );
        assert_eq!(
            apply_text_capitalization("aBc", TextCapitalization::None, None),
            "aBc"
        );
    }
}
