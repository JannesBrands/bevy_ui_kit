//! Unicode text segmentation helpers based on UAX #29.
//!
//! Grapheme helpers operate on extended grapheme clusters (the default
//! recommended by UAX #29 for general processing), so a combining sequence
//! such as `e` plus U+0301, a flag emoji, and a ZWJ emoji sequence each
//! count as a single cluster. All indices accepted and returned by this
//! module are byte indices into the string; indices past the end are
//! clamped to `len`, and indices that fall inside a cluster are handled by
//! position comparison against cluster and word segment boundaries.
//!
//! Word helpers use UAX #29 word segments that contain at least one
//! alphanumeric character (the same definition as
//! [`UnicodeSegmentation::unicode_words`]). Whitespace, punctuation,
//! symbol, and emoji segments are skipped, which matches the usual
//! Ctrl+Left / Ctrl+Right editor word navigation behaviour.
//!
//! Paragraph helpers are layout-free: a paragraph ends at a line
//! terminator (LF, VT, FF, CR, NEL U+0085, U+2028, or U+2029, with
//! `\r\n` counted as one terminator — the full set of Flutter's
//! `TextLayoutMetrics.isLineTerminator`,
//! `services/text_layout_metrics.dart:61-69`), so they never depend on
//! soft wrapping (Flutter's layout-based `LineBoundary` stays a
//! render-layer concern).

use unicode_segmentation::UnicodeSegmentation;

/// The ellipsis appended by shaped text-limit truncation (`U+2026`).
pub const TEXT_ELLIPSIS: char = '\u{2026}';

/// Returns the number of extended grapheme clusters in `s`.
///
/// An empty string has zero clusters. Combining sequences, CRLF pairs,
/// flag emoji (regional indicator pairs), and ZWJ sequences such as the
/// family emoji each count as one cluster.
#[must_use]
pub fn grapheme_count(s: &str) -> usize {
    s.graphemes(true).count()
}

/// Returns the UTF-8 byte length of each extended grapheme cluster in `s`.
///
/// WP-16/SEM-07: the entries sum to `s.len()`, which is exactly
/// AccessKit's `character_lengths` contract for the published value.
/// An empty string yields an empty vec.
#[must_use]
pub fn grapheme_byte_lengths(s: &str) -> Vec<usize> {
    s.graphemes(true).map(str::len).collect()
}

/// Returns `true` when `byte_idx` lies on an extended grapheme cluster
/// boundary of `s`.
///
/// Both `0` and `s.len()` are boundaries (including for the empty string,
/// where they coincide). Indices greater than `s.len()` are never
/// boundaries, and neither are indices inside a cluster — including
/// indices that are not character boundaries at all.
#[must_use]
pub fn is_grapheme_boundary(s: &str, byte_idx: usize) -> bool {
    if byte_idx == 0 || byte_idx == s.len() {
        return true;
    }
    if byte_idx > s.len() {
        return false;
    }
    // Grapheme boundaries are char boundaries, so an index strictly
    // inside a char can be rejected without scanning the clusters.
    if s.floor_char_boundary(byte_idx) != byte_idx {
        return false;
    }
    s.grapheme_indices(true)
        .any(|(index, _cluster)| index == byte_idx)
}

/// Returns the largest extended grapheme cluster boundary strictly less
/// than `byte_idx`, or `0` when there is none.
///
/// `byte_idx` is clamped to `s.len()` first. When `byte_idx` falls inside
/// a cluster, the result is the start of the cluster containing it (the
/// largest boundary below `byte_idx`); when `byte_idx` is itself a
/// boundary, the result is the start of the preceding cluster. Returns
/// `0` for `byte_idx == 0` and for the empty string.
#[must_use]
pub fn prev_grapheme_boundary(s: &str, byte_idx: usize) -> usize {
    let index = byte_idx.min(s.len());
    // Cluster starts are char boundaries: for an interior index,
    // `start <= floored` is exactly `start < index`; for a boundary
    // index the search stays strictly below it.
    let floored = s.floor_char_boundary(index);
    let bound = if floored < index {
        floored + 1
    } else {
        floored
    };
    let mut previous = 0;
    for (start, _cluster) in s.grapheme_indices(true) {
        if start < bound {
            previous = start;
        } else {
            break;
        }
    }
    previous
}

/// Returns the smallest extended grapheme cluster boundary strictly
/// greater than `byte_idx`, or `s.len()` when there is none.
///
/// `byte_idx` at or past `s.len()` returns `s.len()`. When `byte_idx`
/// falls inside a cluster, the result is the end of the cluster
/// containing it; when `byte_idx` is itself a boundary, the result is
/// the end of the following cluster. The empty string returns `0`.
#[must_use]
pub fn next_grapheme_boundary(s: &str, byte_idx: usize) -> usize {
    let index = byte_idx.min(s.len());
    // Cluster starts are char boundaries: for an interior index,
    // `start >= ceiled` is exactly `start > index`; for a boundary
    // index the search stays strictly above it.
    let ceiled = s.ceil_char_boundary(index);
    let bound = if ceiled > index { ceiled } else { ceiled + 1 };
    for (start, _cluster) in s.grapheme_indices(true) {
        if start >= bound {
            return start;
        }
    }
    s.len()
}

/// Returns the longest prefix of `s` containing at most `max_graphemes`
/// extended grapheme clusters.
///
/// No ellipsis is added and a cluster is never split: a combining
/// sequence counts as one cluster, so truncating `"e\u{301}x"` to one
/// cluster yields `"e\u{301}"`. A `max_graphemes` of `0` yields `""`, and
/// a limit at or above [`grapheme_count`] yields `s` unchanged.
#[must_use]
pub fn truncate_graphemes(s: &str, max_graphemes: usize) -> &str {
    s.grapheme_indices(true)
        .nth(max_graphemes)
        .map_or(s, |(index, _cluster)| s.get(..index).unwrap_or_default())
}

/// Returns the start of the previous UAX #29 word segment in `s`.
///
/// Word segments are those containing at least one alphanumeric character
/// (see the module docs); whitespace, punctuation, symbol, and emoji
/// segments are skipped. `byte_idx` is clamped to `s.len()`. When
/// `byte_idx` is inside a word, the result is that word's start; when it
/// is at a word's start, the result is the preceding word's start; when
/// it is at a word's end (including trailing whitespace or punctuation),
/// the result is that word's start. Returns `0` when no word segment
/// starts strictly before `byte_idx`, for the empty string, and for
/// strings without any word segment.
#[must_use]
pub fn prev_word_boundary(s: &str, byte_idx: usize) -> usize {
    let index = byte_idx.min(s.len());
    // Word starts are char boundaries: for an interior index,
    // `start <= floored` is exactly `start < index`; for a boundary
    // index the search stays strictly below it.
    let floored = s.floor_char_boundary(index);
    let bound = if floored < index {
        floored + 1
    } else {
        floored
    };
    let mut previous = 0;
    for (start, _word) in s.unicode_word_indices() {
        if start < bound {
            previous = start;
        } else {
            break;
        }
    }
    previous
}

/// Returns the end of the next UAX #29 word segment in `s`.
///
/// Word segments are those containing at least one alphanumeric character
/// (see the module docs); whitespace, punctuation, symbol, and emoji
/// segments are skipped. `byte_idx` is clamped to `s.len()`. When
/// `byte_idx` is inside or at the start of a word, the result is that
/// word's end; when it is at a word's end, the result is the following
/// word's end. Returns `s.len()` when no word segment ends strictly
/// after `byte_idx`, for the empty string, and for strings without any
/// word segment.
#[must_use]
pub fn next_word_boundary(s: &str, byte_idx: usize) -> usize {
    let index = byte_idx.min(s.len());
    // Word ends are char boundaries: for an interior index,
    // `end >= ceiled` is exactly `end > index`; for a boundary
    // index the search stays strictly above it.
    let ceiled = s.ceil_char_boundary(index);
    let bound = if ceiled > index { ceiled } else { ceiled + 1 };
    for (start, word) in s.unicode_word_indices() {
        let end = start + word.len();
        if end >= bound {
            return end;
        }
    }
    s.len()
}

/// If a paragraph terminator starts at `index` in `bytes`, returns
/// the byte just past it.
///
/// The terminator set mirrors Flutter's
/// `TextLayoutMetrics.isLineTerminator`
/// (`services/text_layout_metrics.dart:61-69`): LF (`0x0A`), VT
/// (`0x0B`), FF (`0x0C`), CR (`0x0D`, with `\r\n` as one terminator),
/// NEL U+0085 (`0xC2 0x85` in UTF-8), and U+2028/U+2029
/// (`0xE2 0x80 0xA8` / `0xA9`). Matching on byte sequences is
/// UTF-8-safe here: in a valid `&str` those multi-byte sequences only
/// ever encode the terminator itself, and their lead bytes cannot
/// appear inside another scalar's encoding.
fn paragraph_terminator_end(bytes: &[u8], index: usize) -> Option<usize> {
    match bytes.get(index) {
        Some(b'\r') => {
            if matches!(bytes.get(index + 1), Some(b'\n')) {
                Some(index + 2)
            } else {
                Some(index + 1)
            }
        }
        Some(b'\n' | b'\x0B' | b'\x0C') => Some(index + 1),
        Some(0xC2) if matches!(bytes.get(index + 1), Some(0x85)) => Some(index + 2),
        Some(0xE2)
            if matches!(bytes.get(index + 1), Some(0x80))
                && matches!(bytes.get(index + 2), Some(0xA8 | 0xA9)) =>
        {
            Some(index + 3)
        }
        _ => None,
    }
}

/// Returns the start of the paragraph containing `byte_idx`.
///
/// Paragraphs are separated by line terminators (LF, VT, FF, a lone
/// `\r`, `\r\n` as a single terminator, NEL, U+2028, or U+2029; see
/// the module docs). Paragraph starts are therefore `0` and the byte
/// just past each terminator. `byte_idx` is clamped to `s.len()`; the
/// result is the largest paragraph start at or before the clamped
/// index, so an index at a paragraph start returns itself (the fixed
/// point Home-style moves rely on) and an index inside a terminator
/// (between `\r` and `\n`, or inside a multi-byte terminator) returns
/// the start of the paragraph that terminator ends. The empty string
/// and strings without a terminator return `0`.
#[must_use]
pub fn prev_paragraph_boundary(s: &str, byte_idx: usize) -> usize {
    let index = byte_idx.min(s.len());
    let bytes = s.as_bytes();
    let mut start = 0;
    let mut i = 0;
    while i < index {
        if let Some(end) = paragraph_terminator_end(bytes, i) {
            if end <= index {
                start = end;
            }
            i = end;
        } else {
            i += 1;
        }
    }
    start
}

/// Returns the start of the paragraph following the one containing
/// `byte_idx`.
///
/// The result is the byte just past the terminator that ends the
/// current paragraph, so the terminator itself (`\n`, a lone `\r`,
/// `\r\n` as one grapheme cluster, or a VT/FF/NEL/U+2028/U+2029) is
/// included before the result. `byte_idx` is clamped to `s.len()`; an
/// index inside a terminator (between `\r` and `\n`, or inside a
/// multi-byte terminator) returns the following paragraph's start, as
/// does an index on the terminator. Returns `s.len()` when no
/// terminator follows (including the empty string).
#[must_use]
pub fn next_paragraph_boundary(s: &str, byte_idx: usize) -> usize {
    let index = byte_idx.min(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if let Some(end) = paragraph_terminator_end(bytes, i) {
            if end > index {
                return end;
            }
            i = end;
        } else {
            i += 1;
        }
    }
    s.len()
}

#[cfg(test)]
mod tests {
    use super::{
        grapheme_count, is_grapheme_boundary, next_grapheme_boundary, next_paragraph_boundary,
        next_word_boundary, prev_grapheme_boundary, prev_paragraph_boundary, prev_word_boundary,
        truncate_graphemes,
    };

    /// `a` followed by `a` + combining acute (U+0301) followed by `b`:
    /// extended grapheme boundaries at bytes 0, 1, 4, and 5.
    const COMBINING: &str = "xa\u{301}b";

    /// Family emoji: four emoji joined by ZWJ (U+200D). One extended
    /// grapheme cluster spanning 25 bytes and 7 scalar values.
    const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";

    #[test]
    fn grapheme_count_covers_combining_flag_zwj_and_crlf() {
        assert_eq!(grapheme_count(""), 0);
        assert_eq!(grapheme_count("hello"), 5);
        assert_eq!(grapheme_count("e\u{301}"), 1);
        assert_eq!(grapheme_count("e\u{301}o\u{308}\u{332}"), 2);
        assert_eq!(grapheme_count(FAMILY), 1);
        // Regional indicator pair forms a single flag cluster.
        assert_eq!(grapheme_count("\u{1F1FA}\u{1F1F8}"), 1);
        assert_eq!(grapheme_count("\u{1F1FA}\u{1F1F8}\u{1F1E8}\u{1F1E6}"), 2);
        // CRLF is a single cluster.
        assert_eq!(grapheme_count("a\r\nb"), 3);
        // Emoji modifier sequence is a single cluster.
        assert_eq!(grapheme_count("\u{1F44B}\u{1F3FD}"), 1);
        assert_eq!(grapheme_count(COMBINING), 3);
    }

    #[test]
    fn boundary_predicate_handles_edges_and_interiors() {
        assert!(is_grapheme_boundary("", 0));
        assert!(!is_grapheme_boundary("", 1));
        assert!(is_grapheme_boundary(COMBINING, 0));
        assert!(is_grapheme_boundary(COMBINING, 1));
        assert!(is_grapheme_boundary(COMBINING, 4));
        assert!(is_grapheme_boundary(COMBINING, 5));
        // Inside the combining cluster: between `a` and the combining
        // mark, and inside the combining mark's own UTF-8 bytes.
        assert!(!is_grapheme_boundary(COMBINING, 2));
        assert!(!is_grapheme_boundary(COMBINING, 3));
        assert!(!is_grapheme_boundary(COMBINING, 6));
        assert!(is_grapheme_boundary(FAMILY, 0));
        assert!(is_grapheme_boundary(FAMILY, FAMILY.len()));
        assert!(!is_grapheme_boundary(FAMILY, 4));
    }

    #[test]
    fn prev_and_next_grapheme_boundaries_snap_by_position() {
        assert_eq!(prev_grapheme_boundary(COMBINING, 0), 0);
        assert_eq!(prev_grapheme_boundary(COMBINING, 1), 0);
        // Interior index: start of the containing cluster.
        assert_eq!(prev_grapheme_boundary(COMBINING, 2), 1);
        assert_eq!(prev_grapheme_boundary(COMBINING, 3), 1);
        assert_eq!(prev_grapheme_boundary(COMBINING, 4), 1);
        assert_eq!(prev_grapheme_boundary(COMBINING, 5), 4);
        // Past the end clamps to len first.
        assert_eq!(prev_grapheme_boundary(COMBINING, 99), 4);

        assert_eq!(next_grapheme_boundary(COMBINING, 0), 1);
        assert_eq!(next_grapheme_boundary(COMBINING, 1), 4);
        assert_eq!(next_grapheme_boundary(COMBINING, 2), 4);
        assert_eq!(next_grapheme_boundary(COMBINING, 3), 4);
        assert_eq!(next_grapheme_boundary(COMBINING, 4), 5);
        assert_eq!(next_grapheme_boundary(COMBINING, 5), 5);
        assert_eq!(next_grapheme_boundary(COMBINING, 99), 5);

        // ZWJ sequence: only the endpoints are boundaries.
        assert_eq!(prev_grapheme_boundary(FAMILY, 10), 0);
        assert_eq!(next_grapheme_boundary(FAMILY, 10), FAMILY.len());
        assert_eq!(prev_grapheme_boundary(FAMILY, FAMILY.len()), 0);
        assert_eq!(next_grapheme_boundary(FAMILY, 0), FAMILY.len());

        assert_eq!(prev_grapheme_boundary("", 0), 0);
        assert_eq!(next_grapheme_boundary("", 0), 0);
        assert_eq!(prev_grapheme_boundary("", 9), 0);
        assert_eq!(next_grapheme_boundary("", 9), 0);
    }

    #[test]
    fn truncate_graphemes_never_splits_a_cluster() {
        assert_eq!(truncate_graphemes(COMBINING, 0), "");
        assert_eq!(truncate_graphemes(COMBINING, 1), "x");
        assert_eq!(truncate_graphemes(COMBINING, 2), "xa\u{301}");
        assert_eq!(truncate_graphemes(COMBINING, 3), COMBINING);
        assert_eq!(truncate_graphemes(COMBINING, 99), COMBINING);
        assert_eq!(truncate_graphemes(FAMILY, 1), FAMILY);
        assert_eq!(truncate_graphemes("", 0), "");
        assert_eq!(truncate_graphemes("", 3), "");
        let family_and_x = format!("{FAMILY}x");
        assert_eq!(truncate_graphemes(&family_and_x, 1), FAMILY);
        assert_eq!(truncate_graphemes(&family_and_x, 2), family_and_x.as_str());
    }

    #[test]
    fn word_boundaries_skip_spaces_and_punctuation() {
        // hello(0..5) ,(5) two spaces(6..8) world(8..13) !(13)
        // two spaces(14..16) foo(16..19)
        let text = "hello,  world!  foo";
        assert_eq!(text.len(), 19);

        assert_eq!(prev_word_boundary(text, 0), 0);
        assert_eq!(prev_word_boundary(text, 5), 0);
        assert_eq!(prev_word_boundary(text, 6), 0);
        assert_eq!(prev_word_boundary(text, 8), 0);
        assert_eq!(prev_word_boundary(text, 10), 8);
        assert_eq!(prev_word_boundary(text, 13), 8);
        assert_eq!(prev_word_boundary(text, 16), 8);
        assert_eq!(prev_word_boundary(text, 18), 16);
        assert_eq!(prev_word_boundary(text, 19), 16);
        assert_eq!(prev_word_boundary(text, 99), 16);

        assert_eq!(next_word_boundary(text, 0), 5);
        assert_eq!(next_word_boundary(text, 2), 5);
        assert_eq!(next_word_boundary(text, 5), 13);
        assert_eq!(next_word_boundary(text, 6), 13);
        assert_eq!(next_word_boundary(text, 8), 13);
        assert_eq!(next_word_boundary(text, 13), 19);
        assert_eq!(next_word_boundary(text, 16), 19);
        assert_eq!(next_word_boundary(text, 19), 19);
        assert_eq!(next_word_boundary(text, 99), 19);
    }

    #[test]
    fn word_boundaries_keep_apostrophes_and_numbers_together() {
        // can't(0..5) space(5) 32.3(6..10)
        let text = "can't 32.3";
        assert_eq!(next_word_boundary(text, 0), 5);
        assert_eq!(next_word_boundary(text, 3), 5);
        assert_eq!(next_word_boundary(text, 5), 10);
        assert_eq!(prev_word_boundary(text, 10), 6);
        assert_eq!(prev_word_boundary(text, 6), 0);
        assert_eq!(prev_word_boundary(text, 5), 0);
    }

    #[test]
    fn word_boundaries_handle_empty_and_wordless_strings() {
        assert_eq!(prev_word_boundary("", 0), 0);
        assert_eq!(next_word_boundary("", 0), 0);
        let punctuation = "  ,.!  ";
        assert_eq!(prev_word_boundary(punctuation, punctuation.len()), 0);
        assert_eq!(prev_word_boundary(punctuation, 3), 0);
        assert_eq!(next_word_boundary(punctuation, 0), punctuation.len());
        assert_eq!(next_word_boundary(punctuation, 3), punctuation.len());
    }

    #[test]
    fn boundary_helpers_match_brute_force_oracle_for_every_index() {
        // Oracle: the pre-snap definitions expressed directly over the
        // segment starts/ends, for every index including interiors of
        // chars and indices past the end.
        use unicode_segmentation::UnicodeSegmentation as _;

        for s in ["", COMBINING, FAMILY, "éé x", "a\r\nb", "hello,  world!"] {
            let starts: Vec<usize> = s.grapheme_indices(true).map(|(i, _)| i).collect();
            let word_starts: Vec<usize> = s.unicode_word_indices().map(|(i, _)| i).collect();
            let word_ends: Vec<usize> = s
                .unicode_word_indices()
                .map(|(i, word)| i + word.len())
                .collect();
            for idx in 0..=s.len() + 2 {
                let clamped = idx.min(s.len());
                let want_prev = starts.iter().copied().rfind(|&i| i < clamped);
                let want_next = starts.iter().copied().find(|&i| i > clamped);
                assert_eq!(
                    prev_grapheme_boundary(s, idx),
                    want_prev.unwrap_or(0),
                    "prev_grapheme {s:?} {idx}"
                );
                assert_eq!(
                    next_grapheme_boundary(s, idx),
                    want_next.unwrap_or(s.len()),
                    "next_grapheme {s:?} {idx}"
                );
                assert_eq!(
                    is_grapheme_boundary(s, idx),
                    idx == 0 || idx == s.len() || starts.contains(&idx),
                    "is_boundary {s:?} {idx}"
                );
                let want_prev_word = word_starts.iter().copied().rfind(|&i| i < clamped);
                let want_next_word = word_ends.iter().copied().find(|&i| i > clamped);
                assert_eq!(
                    prev_word_boundary(s, idx),
                    want_prev_word.unwrap_or(0),
                    "prev_word {s:?} {idx}"
                );
                assert_eq!(
                    next_word_boundary(s, idx),
                    want_next_word.unwrap_or(s.len()),
                    "next_word {s:?} {idx}"
                );
            }
        }
    }

    #[test]
    fn paragraph_boundaries_span_lf_crlf_and_trailing_terminator() {
        // ab \n cd \r\n ef \n -> paragraph starts at 0, 3, 7, 10.
        let text = "ab\ncd\r\nef\n";
        assert_eq!(text.len(), 10);
        for (index, want) in [
            (0, 0),
            (1, 0),
            (2, 0),
            (3, 3),
            (4, 3),
            (5, 3),
            // Between \r and \n: still inside the previous paragraph.
            (6, 3),
            (7, 7),
            (9, 7),
            (10, 10),
            (99, 10),
        ] {
            assert_eq!(prev_paragraph_boundary(text, index), want, "prev {index}");
        }
        for (index, want) in [
            (0, 3),
            (1, 3),
            // On the terminator: the following paragraph's start.
            (2, 3),
            (3, 7),
            (5, 7),
            // Between \r and \n: past the whole CRLF terminator.
            (6, 7),
            (7, 10),
            (9, 10),
            (10, 10),
            (99, 10),
        ] {
            assert_eq!(next_paragraph_boundary(text, index), want, "next {index}");
        }
    }

    #[test]
    fn paragraph_boundaries_handle_empty_no_newline_and_lone_cr() {
        assert_eq!(prev_paragraph_boundary("", 0), 0);
        assert_eq!(next_paragraph_boundary("", 0), 0);
        assert_eq!(prev_paragraph_boundary("", 9), 0);
        assert_eq!(next_paragraph_boundary("", 9), 0);

        let plain = "abc";
        assert_eq!(prev_paragraph_boundary(plain, 2), 0);
        assert_eq!(prev_paragraph_boundary(plain, 99), 0);
        assert_eq!(next_paragraph_boundary(plain, 0), 3);
        assert_eq!(next_paragraph_boundary(plain, 2), 3);
        assert_eq!(next_paragraph_boundary(plain, 99), 3);

        // A lone \r is a terminator of its own (Flutter CR), and an
        // interior index of a multi-byte char snaps by position.
        let cr = "a\rb";
        assert_eq!(prev_paragraph_boundary(cr, 2), 2);
        assert_eq!(prev_paragraph_boundary(cr, 1), 0);
        assert_eq!(next_paragraph_boundary(cr, 0), 2);
        assert_eq!(next_paragraph_boundary(cr, 1), 2);
        let accented = "é\nx";
        assert_eq!(prev_paragraph_boundary(accented, 1), 0);
        assert_eq!(next_paragraph_boundary(accented, 1), 3);
        assert_eq!(prev_paragraph_boundary(accented, 3), 3);
    }

    #[test]
    fn paragraph_boundaries_cover_every_flutter_line_terminator() {
        // Flutter `TextLayoutMetrics.isLineTerminator`
        // (`services/text_layout_metrics.dart:61-69`): LF 0x0A, VT
        // 0x0B, FF 0x0C, CR 0x0D, NEL 0x85, U+2028, U+2029.
        for (name, terminator) in [
            ("LF", "\n"),
            ("VT", "\u{B}"),
            ("FF", "\u{C}"),
            ("CR", "\r"),
            ("NEL", "\u{85}"),
            ("LS", "\u{2028}"),
            ("PS", "\u{2029}"),
        ] {
            let text = format!("ab{terminator}cd");
            let after = 2 + terminator.len();
            assert_eq!(prev_paragraph_boundary(&text, 0), 0, "{name} prev start");
            assert_eq!(
                prev_paragraph_boundary(&text, 1),
                0,
                "{name} prev before terminator"
            );
            assert_eq!(
                prev_paragraph_boundary(&text, 2),
                0,
                "{name} prev on terminator still in first paragraph"
            );
            assert_eq!(
                prev_paragraph_boundary(&text, after),
                after,
                "{name} prev just past terminator"
            );
            assert_eq!(
                prev_paragraph_boundary(&text, after + 1),
                after,
                "{name} prev in second paragraph"
            );
            assert_eq!(
                prev_paragraph_boundary(&text, 99),
                after,
                "{name} prev past end clamps"
            );
            assert_eq!(
                next_paragraph_boundary(&text, 0),
                after,
                "{name} next from first paragraph"
            );
            assert_eq!(
                next_paragraph_boundary(&text, 2),
                after,
                "{name} next on terminator lands past it"
            );
            assert_eq!(
                next_paragraph_boundary(&text, after),
                text.len(),
                "{name} next from second paragraph reaches the end"
            );
            // An index inside a multi-byte terminator (or between
            // `\r` and `\n` for CRLF, covered by the LF/CR rows'
            // neighbours) belongs to the paragraph it ends for
            // `prev` and to the following paragraph for `next`.
            for inside in 3..after {
                assert_eq!(
                    prev_paragraph_boundary(&text, inside),
                    0,
                    "{name} prev inside terminator at {inside}"
                );
                assert_eq!(
                    next_paragraph_boundary(&text, inside),
                    after,
                    "{name} next inside terminator at {inside}"
                );
            }
        }

        // Consecutive exotic terminators each end their own
        // paragraph: starts are just past every terminator in turn.
        let text = "a\u{B}b\u{85}c\u{2028}d\u{2029}e\u{C}f";
        let starts = [0_usize, 2, 5, 9, 13, 15];
        for (window, start) in starts.windows(2).map(|pair| (pair, pair[0])) {
            assert_eq!(prev_paragraph_boundary(text, window[1]), window[1]);
            assert_eq!(next_paragraph_boundary(text, start), window[1]);
        }
        assert_eq!(prev_paragraph_boundary(text, text.len()), 15);
    }

    #[test]
    fn word_boundaries_snap_interior_char_indices() {
        // `éé` is one word spanning bytes 0..4; byte 1 is inside the
        // first `é`, byte 3 is inside the second.
        let text = "éé x";
        assert_eq!(prev_word_boundary(text, 1), 0);
        assert_eq!(prev_word_boundary(text, 3), 0);
        assert_eq!(next_word_boundary(text, 1), 4);
        assert_eq!(next_word_boundary(text, 3), 4);
        // Interior of the final word `x`'s preceding space region and
        // past-end indices behave as before.
        assert_eq!(prev_word_boundary(text, 4), 0);
        assert_eq!(next_word_boundary(text, 4), text.len());
        assert_eq!(prev_word_boundary(text, 99), 5);
        assert_eq!(next_word_boundary(text, 99), text.len());
    }
}
