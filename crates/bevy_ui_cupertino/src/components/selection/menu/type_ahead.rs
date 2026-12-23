//! Menu type-ahead helpers: typed-text resolution from keyboard events
//! and prefix matching over item labels. Extracted from `menu.rs` to keep
//! the anchor/spawn/sync code under the workspace file-size limit.

use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};

/// Returns the typed text of a character key event, if any.
///
/// Mirrors the text-field keyboard path
/// (`components::text_inputs::keyboard`): the layout-aware
/// `Key::Character` logical key wins, then the event's own `text`
/// (identical on most platforms), then the physical `KeyA..=KeyZ` /
/// `Digit0..=Digit9` codes for hosts that inject only `key_code`.
///
/// Control characters are stripped, and an all-whitespace result is not
/// a type-ahead character.
pub(super) fn menu_typed_text(event: &KeyboardInput) -> Option<String> {
    let raw = match &event.logical_key {
        Key::Character(text) => Some(text.as_str().to_owned()),
        Key::Space => Some(" ".to_owned()),
        _ => event.text.as_ref().map(|text| text.as_str().to_owned()),
    };
    let raw = match raw {
        Some(raw) => raw,
        None => menu_key_code_char(event.key_code)?.to_string(),
    };
    let cleaned: String = raw.chars().filter(|ch| !ch.is_control()).collect();
    if cleaned.trim().is_empty() {
        None
    } else {
        Some(cleaned)
    }
}

/// Lower-case character for a letter/digit physical key code.
const fn menu_key_code_char(key_code: KeyCode) -> Option<char> {
    Some(match key_code {
        KeyCode::KeyA => 'a',
        KeyCode::KeyB => 'b',
        KeyCode::KeyC => 'c',
        KeyCode::KeyD => 'd',
        KeyCode::KeyE => 'e',
        KeyCode::KeyF => 'f',
        KeyCode::KeyG => 'g',
        KeyCode::KeyH => 'h',
        KeyCode::KeyI => 'i',
        KeyCode::KeyJ => 'j',
        KeyCode::KeyK => 'k',
        KeyCode::KeyL => 'l',
        KeyCode::KeyM => 'm',
        KeyCode::KeyN => 'n',
        KeyCode::KeyO => 'o',
        KeyCode::KeyP => 'p',
        KeyCode::KeyQ => 'q',
        KeyCode::KeyR => 'r',
        KeyCode::KeyS => 's',
        KeyCode::KeyT => 't',
        KeyCode::KeyU => 'u',
        KeyCode::KeyV => 'v',
        KeyCode::KeyW => 'w',
        KeyCode::KeyX => 'x',
        KeyCode::KeyY => 'y',
        KeyCode::KeyZ => 'z',
        KeyCode::Digit0 => '0',
        KeyCode::Digit1 => '1',
        KeyCode::Digit2 => '2',
        KeyCode::Digit3 => '3',
        KeyCode::Digit4 => '4',
        KeyCode::Digit5 => '5',
        KeyCode::Digit6 => '6',
        KeyCode::Digit7 => '7',
        KeyCode::Digit8 => '8',
        KeyCode::Digit9 => '9',
        _ => return None,
    })
}

/// Whether `label` (leading whitespace ignored) starts with
/// `needle`, case-insensitively.
///
/// `needle` is the already-lowercased typed buffer, except on the
/// pure-ASCII fast path where it still carries the typed case and
/// the ASCII comparison folds case itself. Tiers, cheapest first:
///
/// * ASCII label + ASCII needle: byte-prefix
///   `eq_ignore_ascii_case` — no allocation, exact for ASCII
///   (ASCII lowercasing is a per-byte map).
/// * ASCII needle + non-ASCII label: compare the label's per-char
///   lowercase expansion against the needle char-wise, still
///   allocation-free.
///
///   This keeps full-lowercase prefix semantics for an ASCII needle
///   (a Kelvin sign lowercases to `k`, `İ` expands to `i` + combining
///   dot): the only context-sensitive lowercase mapping (final sigma)
///   yields a non-ASCII char either way, so it can never change an
///   ASCII prefix verdict.
/// * Non-ASCII needle: `str::to_lowercase` on this one label only
///   (the exact former semantics, final sigma included), searched
///   lazily until the first match instead of for every label up
///   front. This is the sole allocating tier, and it only runs
///   for labels actually examined on a non-ASCII typed buffer.
fn label_starts_with(label: &str, needle: &str) -> bool {
    let trimmed = label.trim_start();
    if needle.is_ascii() {
        if trimmed.is_ascii() {
            return trimmed.len() >= needle.len()
                && trimmed.as_bytes()[..needle.len()].eq_ignore_ascii_case(needle.as_bytes());
        }
        let mut needle_chars = needle.chars();
        for lowered in trimmed.chars().flat_map(char::to_lowercase) {
            match needle_chars.next() {
                None => return true,
                Some(wanted) if !lowered.eq_ignore_ascii_case(&wanted) => return false,
                Some(_) => {}
            }
        }
        return needle_chars.next().is_none();
    }
    trimmed.to_lowercase().starts_with(needle)
}

/// Position (into `labels`) of the item whose label starts with
/// `buffer` (case-insensitive), wrapping through the whole list.
///
/// A single-character buffer (and the repeated-character fallback below)
/// searches starting after `current`, so repeated presses cycle to the
/// next match. A multi-character buffer is a prefix refinement: the
/// search starts at `current` (inclusive), so an already-matching
/// current item stays selected while the user keeps typing.
///
/// When no label starts with the full buffer and the buffer is one
/// repeated character (`"dd"`), the search retries with the single
/// character so repeated presses cycle through matches, as native menus
/// do.
///
/// PERF-CUP-01: no per-keypress `Vec<String>` of all lowered labels.
/// An ASCII buffer is searched allocation-free (see
/// [`label_starts_with`]); only a non-ASCII buffer pays one small
/// needle lowercase, and only labels actually examined on that path
/// pay their own lowercase.
pub(super) fn menu_type_ahead_target(
    labels: &[String],
    current: Option<usize>,
    buffer: &str,
) -> Option<usize> {
    if labels.is_empty() || buffer.is_empty() {
        return None;
    }
    // The needle in lowercased space: borrowed (typed case intact,
    // folded by the ASCII tiers) for an ASCII buffer, owned only
    // when the buffer itself needs Unicode lowercasing. Multi-char
    // detection keys off the needle, matching the former semantics
    // on the lowercased buffer (a single typed char whose lowercase
    // expands, e.g. `İ`, still counts as multi-char refinement).
    let lowered;
    let needle: &str = if buffer.is_ascii() {
        buffer
    } else {
        lowered = buffer.to_lowercase();
        &lowered
    };
    let search = |prefix: &str, from: usize| -> Option<usize> {
        // Reduce `from` modulo the list length first so a huge
        // `current` (up to `usize::MAX`) cannot overflow `from + 1`
        // or `from + offset`.
        let start = from % labels.len();
        (0..labels.len())
            .map(|offset| (start + offset) % labels.len())
            .find(|index| label_starts_with(&labels[*index], prefix))
    };
    let after_current = current.map_or(0, |index| (index % labels.len() + 1) % labels.len());
    let multi_char = needle.chars().nth(1).is_some();
    let from = if multi_char {
        current.map_or(0, |index| index % labels.len())
    } else {
        after_current
    };
    if let Some(position) = search(needle, from) {
        return Some(position);
    }
    if multi_char {
        let mut chars = needle.chars();
        let first = chars.next()?;
        // Case-folded equality, like the former check on the
        // lowercased buffer (`"Dd"` repeats `d`); identical
        // non-ASCII chars still compare equal.
        if chars.all(|ch| ch.eq_ignore_ascii_case(&first)) {
            // The first char's slice is the single-char needle (no
            // allocation, and still in the needle's folded space).
            return search(&needle[..first.len_utf8()], after_current);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::menu_type_ahead_target;

    fn labels(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| String::from(*item)).collect()
    }

    #[test]
    fn multi_char_prefix_refinement_stays_on_matching_current_item() {
        let items = labels(&["Apple", "Apricot", "Application"]);
        assert_eq!(menu_type_ahead_target(&items, None, "a"), Some(0));
        // `Apple` still matches `ap`, so refining must not skip it.
        assert_eq!(menu_type_ahead_target(&items, Some(0), "ap"), Some(0));
        // `Apple` no longer matches `apr`; the next match takes over.
        assert_eq!(menu_type_ahead_target(&items, Some(0), "apr"), Some(1));
        assert_eq!(menu_type_ahead_target(&items, Some(1), "apri"), Some(1));
        assert_eq!(menu_type_ahead_target(&items, Some(1), "appl"), Some(2));
    }

    #[test]
    fn repeated_char_prefix_cycles_through_matches() {
        let items = labels(&["Delta", "Dune", "Date"]);
        assert_eq!(menu_type_ahead_target(&items, None, "d"), Some(0));
        // No label starts with `dd`, so the fallback retries with `d`
        // starting after the current item.
        assert_eq!(menu_type_ahead_target(&items, Some(0), "dd"), Some(1));
        assert_eq!(menu_type_ahead_target(&items, Some(1), "dd"), Some(2));
        assert_eq!(menu_type_ahead_target(&items, Some(2), "dd"), Some(0));
    }

    #[test]
    fn uppercase_buffer_matches_case_insensitively() {
        let items = labels(&["Apple", "Apricot", "Application"]);
        assert_eq!(menu_type_ahead_target(&items, None, "A"), Some(0));
        assert_eq!(menu_type_ahead_target(&items, Some(0), "AP"), Some(0));
        assert_eq!(menu_type_ahead_target(&items, Some(0), "APR"), Some(1));

        let d_items = labels(&["Delta", "Dune", "Date"]);
        assert_eq!(menu_type_ahead_target(&d_items, Some(0), "DD"), Some(1));
    }

    #[test]
    fn menu_type_ahead_handles_uppercase_buffer_and_large_current() {
        let items = labels(&["Alpha", "Beta"]);
        assert_eq!(menu_type_ahead_target(&items, None, "B"), Some(1));
        assert_eq!(
            menu_type_ahead_target(&items, Some(usize::MAX), "a"),
            Some(0)
        );
        // Multi-character refinement from a huge `current` must not
        // overflow either: `usize::MAX % 2 == 1` is the inclusive
        // start, wrapping through the whole list.
        assert_eq!(
            menu_type_ahead_target(&items, Some(usize::MAX), "be"),
            Some(1)
        );
        assert_eq!(
            menu_type_ahead_target(&items, Some(usize::MAX), "al"),
            Some(0)
        );
        // The repeated-character fallback also starts after the
        // (wrapped) current item.
        assert_eq!(
            menu_type_ahead_target(&items, Some(usize::MAX), "aa"),
            Some(0)
        );
    }

    #[test]
    fn mixed_case_repeated_buffer_still_cycles() {
        // The former implementation lowercased the buffer before
        // the repeated-char check, so `"Dd"` falls back to `d`.
        let items = labels(&["Delta", "Dune", "Date"]);
        assert_eq!(menu_type_ahead_target(&items, Some(0), "Dd"), Some(1));
        assert_eq!(menu_type_ahead_target(&items, Some(1), "dD"), Some(2));
    }

    #[test]
    fn unicode_buffer_and_labels_match_case_insensitively() {
        let items = labels(&["Łódź", "London"]);
        assert_eq!(menu_type_ahead_target(&items, None, "Ł"), Some(0));
        assert_eq!(menu_type_ahead_target(&items, None, "łÓ"), Some(0));
        // Multi-char refinement stays on the matching current item.
        assert_eq!(menu_type_ahead_target(&items, Some(0), "łó"), Some(0));
        assert_eq!(menu_type_ahead_target(&items, Some(0), "lo"), Some(1));
    }

    #[test]
    fn ascii_buffer_matches_non_ascii_labels_by_lowercase_expansion() {
        // A Kelvin sign lowercases to ASCII `k`; `İ` expands to
        // `i` + combining dot. Both matched under the former
        // whole-label `to_lowercase` semantics and must keep
        // matching on the allocation-free ASCII-needle path.
        let items = labels(&["Other", "\u{212A}elvin"]);
        assert_eq!(menu_type_ahead_target(&items, None, "k"), Some(1));
        let items = labels(&["Other", "İstanbul"]);
        assert_eq!(menu_type_ahead_target(&items, None, "I"), Some(1));
    }

    #[test]
    fn leading_whitespace_and_no_match_semantics_hold() {
        let items = labels(&["  Beta", "Alpha"]);
        assert_eq!(menu_type_ahead_target(&items, None, "b"), Some(0));
        assert_eq!(menu_type_ahead_target(&items, None, "z"), None);
        assert_eq!(menu_type_ahead_target(&items, None, ""), None);
        assert_eq!(menu_type_ahead_target(&[], None, "a"), None);
    }
}
