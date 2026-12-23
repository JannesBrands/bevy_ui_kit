//! Smart-punctuation transforms shared by the design-system text
//! fields (found-text-input WP-8/T26).
//!
//! Flutter's `EditableText` asks the platform IME to curl straight
//! quotes and to turn `--`/`---` into en/em dashes
//! (`SmartDashesType`/`SmartQuotesType`, `editable_text.dart:861-862`,
//! defaulting to enabled unless the field is obscured at
//! `editable_text.dart:946-949`).
//!
//! Bevy's `Ime` carries no such configuration, so the headless insert
//! paths of the design crates apply the transform themselves before the
//! text reaches the editing core. This module is the single
//! implementation both crates use: state wrappers gate it
//! (secure/obscured fields force it off) and pass the character before
//! the insertion point as opening-quote context.

/// Turns `---` into an em dash and `--` into an en dash
/// (Flutter `SmartDashesType.enabled`).
#[must_use]
pub fn smarten_dashes(text: &str) -> String {
    text.replace("---", "\u{2014}").replace("--", "\u{2013}")
}

/// Curls straight quotes in `text` (Flutter `SmartQuotesType.enabled`).
///
/// A double quote after whitespace/opening punctuation (or at the
/// start, counting `before`) opens (“), otherwise it closes (”). A
/// single quote between alphanumerics is an apostrophe (’), after
/// whitespace/opening punctuation it opens (‘), otherwise it closes
/// (’).
///
/// `before` is the character logically before the inserted text (the
/// caret context), so a quote typed at the start of a word following
/// existing text still curls in the opening direction.
#[must_use]
pub fn smarten_quotes(text: &str, before: Option<char>) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut prev = before;
    for (index, &ch) in chars.iter().enumerate() {
        let mapped = match ch {
            '"' => {
                if prev.is_none_or(|p| p.is_whitespace() || "(<[{".contains(p)) {
                    '\u{201c}'
                } else {
                    '\u{201d}'
                }
            }
            '\'' => {
                let next = chars.get(index + 1).copied();
                let apostrophe = prev.is_some_and(char::is_alphanumeric)
                    && next.is_some_and(char::is_alphanumeric);
                if apostrophe {
                    '\u{2019}'
                } else if prev.is_none_or(|p| p.is_whitespace() || "(<[{".contains(p)) {
                    '\u{2018}'
                } else {
                    '\u{2019}'
                }
            }
            other => other,
        };
        out.push(mapped);
        prev = Some(mapped);
    }
    out
}

/// Applies the enabled smart-punctuation transforms to inserted
/// `text`: dashes first (so a quote after a dash sees the dash
/// character as its context), then quotes against `before`.
#[must_use]
pub fn apply_smart_punctuation(
    text: &str,
    dashes: bool,
    quotes: bool,
    before: Option<char>,
) -> String {
    let transformed = if dashes {
        smarten_dashes(text)
    } else {
        text.to_owned()
    };
    if quotes {
        smarten_quotes(&transformed, before)
    } else {
        transformed
    }
}

#[cfg(test)]
mod tests {
    use super::{apply_smart_punctuation, smarten_dashes, smarten_quotes};

    /// WP-8/T26: dialogue quotes curl by neighbour context — the
    /// opening quote at the start, the closing quote after a letter
    /// (Flutter `SmartQuotesType.enabled`, `editable_text.dart:946-949`).
    #[test]
    fn double_quotes_curl_open_then_close() {
        assert_eq!(smarten_quotes("\"x\"", None), "\u{201c}x\u{201d}");
        assert_eq!(
            smarten_quotes("say \"x\" now", None),
            "say \u{201c}x\u{201d} now"
        );
        // After an opening bracket the quote opens as well.
        assert_eq!(smarten_quotes("(\"x\")", None), "(\u{201c}x\u{201d})");
    }

    /// WP-8/T26: a single quote between alphanumerics is an
    /// apostrophe (contraction), not an opening single quote.
    #[test]
    fn contraction_apostrophe_stays_a_right_single_quote() {
        assert_eq!(smarten_quotes("don't", None), "don\u{2019}t");
        assert_eq!(smarten_quotes("'tis", Some(' ')), "\u{2018}tis");
    }

    /// WP-8/T26: a quote directly after a hyphen closes (the hyphen
    /// is neither whitespace nor opening punctuation), and the dash
    /// transform runs first — `-"` keeps its hyphen, `--"` becomes
    /// en-dash + closing quote.
    #[test]
    fn quote_after_hyphen_closes() {
        assert_eq!(smarten_quotes("-\"x", None), "-\u{201d}x");
        assert_eq!(
            apply_smart_punctuation("--\"x\"", true, true, None),
            "\u{2013}\u{201d}x\u{201d}"
        );
    }

    /// WP-8/T26: `before` context comes from the text already in the
    /// field — a quote typed after a letter closes even at the very
    /// start of the inserted fragment, and after whitespace it opens.
    #[test]
    fn before_char_is_the_opening_context() {
        assert_eq!(smarten_quotes("\"", Some('a')), "\u{201d}");
        assert_eq!(smarten_quotes("\"", Some(' ')), "\u{201c}");
        assert_eq!(smarten_quotes("\"", Some('(')), "\u{201c}");
    }

    /// WP-8/T26: dashes curl longest-first (`---` em, then `--` en);
    /// with both transforms off the text is untouched (the secure /
    /// obscured gating the wrappers apply by disabling them).
    #[test]
    fn dashes_curl_and_disabled_transforms_keep_verbatim() {
        assert_eq!(smarten_dashes("a--b---c"), "a\u{2013}b\u{2014}c");
        assert_eq!(
            apply_smart_punctuation("\"a\"--b", false, false, None),
            "\"a\"--b"
        );
        assert_eq!(
            apply_smart_punctuation("\"a\"--b", true, false, None),
            "\"a\"\u{2013}b"
        );
        assert_eq!(
            apply_smart_punctuation("\"a\"--b", false, true, None),
            "\u{201c}a\u{201d}--b"
        );
    }
}
