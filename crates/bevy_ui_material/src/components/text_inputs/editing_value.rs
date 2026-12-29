//! Selection-aware editing values, formatters, and keyboard hints (md-inputs WP-5/T8/T9).

use super::text_state::{digits_only, lowercase, uppercase};
use bevy_ui_foundation::numeric::positive_or;
use bevy_ui_foundation::text::{grapheme_count, truncate_graphemes};

/// Editing value snapshot passed through the selection-aware
/// formatter pipeline (WP-5/T9, Flutter's `TextEditingValue`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Md3EditingValue {
    /// Current text.
    pub text: String,
    /// Caret byte offset, snapped to a grapheme boundary by the state.
    pub cursor: usize,
    /// Selected byte range `(start, end)`, if any.
    pub selection: Option<(usize, usize)>,
}

/// Selection-aware text formatter (WP-5/T9).
///
/// Receives the old and new editing values and returns the value to
/// commit, mirroring Flutter's `formatEditUpdate(oldValue, newValue)`
/// (`text_formatter.dart:101-116`). Runs after the legacy
/// `Md3TextFormatter` pipeline on user edits.
pub type Md3TextInputFormatter = fn(&Md3EditingValue, &Md3EditingValue) -> Md3EditingValue;

/// Maps one byte endpoint of `new_text` through `formatter` by
/// formatting the prefix up to that endpoint (WP-8/T27).
///
/// Flutter's `FilteringTextInputFormatter` shifts selection endpoints
/// so they keep covering the same text after filtered or replaced
/// characters (`text_formatter.dart:410-423`). Prefix formatting is the
/// Md3 adapter's equivalent for the text-only helpers:
///
/// - a filtered character before the endpoint pulls it back;
/// - a length-changing case mapping (İ → i̇, ß → SS) pushes it forward
///   by exactly the formatted prefix length.
///
/// Endpoints past the text clamp to its end, and a mid-character byte
/// floors to the preceding char boundary first.
fn map_endpoint(formatter: fn(&str) -> String, new_text: &str, byte: usize) -> usize {
    let floored = new_text.floor_char_boundary(byte.min(new_text.len()));
    formatter(&new_text[..floored]).len()
}

/// Formats `new` with `formatter`, mapping the caret and both
/// selection endpoints through the formatted prefixes (WP-8/T27).
fn format_with_endpoint_mapping(
    formatter: fn(&str) -> String,
    new: &Md3EditingValue,
) -> Md3EditingValue {
    let text = formatter(&new.text);
    let text_len = text.len();
    let cursor = map_endpoint(formatter, &new.text, new.cursor).min(text_len);
    let selection = new.selection.map(|(start, end)| {
        (
            map_endpoint(formatter, &new.text, start),
            map_endpoint(formatter, &new.text, end),
        )
    });
    Md3EditingValue {
        text,
        cursor,
        selection,
    }
}

/// Keeps only ASCII digits, selection-aware variant of [`digits_only`].
#[must_use]
pub fn digits_only_editing(old: &Md3EditingValue, new: &Md3EditingValue) -> Md3EditingValue {
    let _ = old;
    format_with_endpoint_mapping(digits_only, new)
}

/// Lowercases text, selection-aware variant of [`lowercase`].
#[must_use]
pub fn lowercase_editing(old: &Md3EditingValue, new: &Md3EditingValue) -> Md3EditingValue {
    let _ = old;
    format_with_endpoint_mapping(lowercase, new)
}

/// Uppercases text, selection-aware variant of [`uppercase`].
#[must_use]
pub fn uppercase_editing(old: &Md3EditingValue, new: &Md3EditingValue) -> Md3EditingValue {
    let _ = old;
    format_with_endpoint_mapping(uppercase, new)
}

/// Stored keyboard-type hint (WP-5/T8, Flutter `keyboardType`).
///
/// Bevy's `TextInput` exposes no keyboard-type hook, so this is a
/// stored hint the host/native sync may forward when a backend gains
/// one; it currently only documents intent (and the multiline Enter
/// behaviour below).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3KeyboardType {
    /// General text keyboard.
    #[default]
    Text,
    /// Multiline keyboard: Enter inserts a newline in multiline fields.
    Multiline,
    /// Number keyboard hint.
    Number,
    /// Decimal number keyboard hint.
    Decimal,
    /// Email keyboard hint.
    Email,
    /// URL keyboard hint.
    Url,
}

/// Stored text-input action (WP-5/T8, Flutter `textInputAction`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3TextInputAction {
    /// Submit on Enter (crate default, unchanged behaviour).
    #[default]
    Submit,
    /// Insert a newline on Enter (multiline fields).
    Newline,
    /// Move focus to the next tab stop on Enter.
    Next,
    /// Move focus to the previous tab stop on Enter.
    Previous,
    /// Done on Enter (submits like [`Self::Submit`] in this crate).
    Done,
    /// Go on Enter (submits like [`Self::Submit`]).
    Go,
    /// Search on Enter (submits like [`Self::Submit`]).
    Search,
}
/// Whether a field effectively accepts line breaks (md-inputs WP-1/T03).
///
/// Flutter infers the multiline keyboard type from `maxLines`
/// (`editable_text.dart:989`, `_inferKeyboardType` at `:2285-2290`:
/// `maxLines == 1` → text, otherwise multiline) when no keyboard type is
/// supplied. This crate stores an explicit hint instead of an unset
/// state, so the simplified inference is `max_lines > 1` *or* an explicit
/// [`Md3KeyboardType::Multiline`] hint.
///
/// The result drives the native `allow_newlines` flag, the pull
/// sanitisation, headless inserts, and the Enter dispatch consistently.
#[must_use]
pub(super) const fn effective_multiline(max_lines: usize, keyboard_type: Md3KeyboardType) -> bool {
    max_lines > 1 || matches!(keyboard_type, Md3KeyboardType::Multiline)
}

/// Whether `Enter` inserts a line break instead of submitting
/// (md-inputs WP-1/T03).
///
/// An effective multiline field (see [`effective_multiline`]) inserts a
/// break, except for an explicit `Next`/`Previous` action, which keeps
/// its focus-traversal meaning in both the native and headless paths.
///
/// An expanding field (`expands`, md-inputs WP-23-13/MAT-04) is
/// multiline by construction (`editable_text.dart:956-957` requires
/// null line bounds there, i.e. unbounded).
#[must_use]
pub(super) const fn enter_inserts_newline(
    max_lines: usize,
    keyboard_type: Md3KeyboardType,
    action: Md3TextInputAction,
    expands: bool,
) -> bool {
    (expands || effective_multiline(max_lines, keyboard_type))
        && !matches!(
            action,
            Md3TextInputAction::Next | Md3TextInputAction::Previous
        )
}

/// Whether a submitting `Enter` unfocuses the field (md-inputs
/// WP-28-1/MAT-25; Flutter `_finalizeEditing`,
/// `editable_text.dart:3994-4010`).
///
/// Returns the host flag, unless the `Enter` inserts a break instead of
/// submitting. A read-only field never inserts, so it submits (and
/// unfocuses) in every mode. `Next`/`Previous` stepping is decided by
/// the caller.
#[must_use]
pub(super) const fn submit_unfocuses_field(
    unfocus_on_submit: bool,
    read_only: bool,
    enters_newline: bool,
) -> bool {
    unfocus_on_submit && (read_only || !enters_newline)
}

/// Effective visible-line bounds `(minimum, maximum)` of a field
/// (md-inputs WP-23-13/MAT-04; Flutter `minLines`/`maxLines`/`expands`,
/// `text_field.dart:513-521`, `editable_text.dart:950-957`).
///
/// This crate stores line counts as plain `usize` (default `1`), so
/// Flutter's nullable bounds resolve as: `expands` ⇒ `(1, ∞)` (the
/// field fills its parent and scrolls internally past it); otherwise
/// each bound is at least `1` and the maximum is raised to the minimum
/// when `min_lines > max_lines`.
///
/// Flutter asserts on `min_lines > max_lines`; the builder debug-asserts
/// the same, and direct state writes are normalised here instead of
/// panicking.
#[must_use]
pub(super) const fn effective_line_bounds(
    min_lines: usize,
    max_lines: usize,
    expands: bool,
) -> (usize, usize) {
    if expands {
        return (1, usize::MAX);
    }
    let minimum = if min_lines == 0 { 1 } else { min_lines };
    let maximum = if max_lines == 0 { 1 } else { max_lines };
    (minimum, if maximum < minimum { minimum } else { maximum })
}

/// Lines visible for `content_lines` hard lines under the effective
/// bounds: content clamped between minimum and maximum (Flutter
/// grows the field between `minLines` and `maxLines`, then scrolls,
/// `editable_text.dart:1274-1296`).
#[must_use]
pub(super) const fn clamp_visible_lines(
    content_lines: usize,
    min_lines: usize,
    max_lines: usize,
    expands: bool,
) -> usize {
    let (minimum, maximum) = effective_line_bounds(min_lines, max_lines, expands);
    if content_lines < minimum {
        minimum
    } else if content_lines > maximum {
        maximum
    } else {
        content_lines
    }
}

/// Number of hard lines in `text` (LF-separated; soft wraps need a
/// layout pass and stay a render-layer concern, see the bounds docs).
#[must_use]
pub(super) fn content_line_count(text: &str) -> usize {
    text.matches('\n').count() + 1
}

/// Minimum height of the value row in logical pixels: one
/// [`super::motion::VALUE_ROW_HEIGHT_DP`] line per minimum visible
/// line, scaled by the theme text scale (MAT-04 spawn contract).
#[must_use]
pub(super) fn value_row_min_height_dp(
    min_lines: usize,
    max_lines: usize,
    expands: bool,
    text_scale: f32,
) -> f32 {
    let (minimum, _) = effective_line_bounds(min_lines, max_lines, expands);
    let scale = positive_or(text_scale, 1.0);
    crate::usize_to_f32(minimum) * super::motion::VALUE_ROW_HEIGHT_DP * scale
}

/// Cursor ticks the most recently entered character stays revealed in
/// an obscured field (Flutter `_kObscureShowLatestCharCursorTicks`,
/// `editable_text.dart:115`).
pub(super) const OBSCURE_REVEAL_TICKS: u8 = 3;

/// Duration of one cursor tick (Flutter `_kCursorBlinkHalfPeriod` =
/// 500 ms, `editable_text.dart:111`).
pub(super) const OBSCURE_CURSOR_TICK_SECS: f32 = 0.5;

/// Total reveal budget: ticks × tick duration (1.5 s).
pub(super) const OBSCURE_REVEAL_BUDGET_SECS: f32 = 3.0 * OBSCURE_CURSOR_TICK_SECS;

/// Returns the representation of `value` that may leave the Material
/// state: masked per grapheme when the field is obscured, raw otherwise
/// (md-inputs WP-1/T01).
///
/// Used for the native `EditableText` buffer and for
/// `Md3A11yMeta::value_text`; the raw value itself must never be written
/// to either sink for an obscured field (Flutter
/// `text_field.dart:274,330-345`: `obscureText`/`obscuringCharacter`).
#[must_use]
pub(super) fn masked_if_obscured(value: &str, obscure_text: bool, mask: char) -> String {
    if obscure_text {
        mask_graphemes(value, mask)
    } else {
        value.to_owned()
    }
}

/// Masks every grapheme cluster of `value` with `mask` (WP-5/T8).
///
/// Local equivalent of the foundation `FormFieldState` masked display
/// (one bullet per grapheme cluster); extracting it into the
/// foundation is left to the foundation owner (parallel F2 text work).
#[must_use]
pub(super) fn mask_graphemes(value: &str, mask: char) -> String {
    let mut masked = String::with_capacity(value.len());
    for _ in 0..grapheme_count(value) {
        masked.push(mask);
    }
    masked
}

/// Masks `value` per grapheme, except the grapheme at `reveal`, which
/// renders verbatim (md-inputs WP-23-13/MAT-05).
///
/// `reveal` is an index in grapheme clusters, matching Flutter's
/// briefly-revealed latest character (`editable_text.dart:6109-6116`):
/// the index is the pre-edit caret, so a mid-field insert reveals that
/// grapheme, not necessarily the last. Out-of-range indices mask
/// everything.
///
/// Display projection only: the native buffer and a11y sinks always use
/// the fully masked [`masked_if_obscured`] form.
#[must_use]
pub(super) fn masked_with_reveal(value: &str, mask: char, reveal: Option<usize>) -> String {
    let masked = mask_graphemes(value, mask);
    let Some(index) = reveal else {
        return masked;
    };
    if index >= grapheme_count(value) {
        return masked;
    }
    let start = truncate_graphemes(value, index).len();
    let end = truncate_graphemes(value, index + 1).len();
    let masked_start = index * mask.len_utf8();
    let mut rendered = String::with_capacity(masked.len());
    rendered.push_str(&masked[..masked_start]);
    rendered.push_str(&value[start..end]);
    rendered.push_str(&masked[masked_start + mask.len_utf8()..]);
    rendered
}

#[cfg(test)]
mod tests {
    use super::{
        Md3EditingValue, Md3KeyboardType, Md3TextInputAction, clamp_visible_lines,
        content_line_count, digits_only_editing, effective_line_bounds, effective_multiline,
        enter_inserts_newline, lowercase_editing, masked_if_obscured, masked_with_reveal,
        uppercase_editing, value_row_min_height_dp,
    };

    /// md-inputs WP-1/T03: Flutter infers multiline from `maxLines > 1`
    /// (`editable_text.dart:848-852,2285-2290`); an explicit multiline
    /// hint also qualifies, and `Next`/`Previous` always win over the
    /// break insertion.
    #[test]
    fn effective_multiline_and_enter_follow_max_lines_and_action() {
        assert!(!effective_multiline(1, Md3KeyboardType::Text));
        assert!(!effective_multiline(0, Md3KeyboardType::Text));
        assert!(effective_multiline(3, Md3KeyboardType::Text));
        assert!(effective_multiline(1, Md3KeyboardType::Multiline));

        assert!(enter_inserts_newline(
            3,
            Md3KeyboardType::Text,
            Md3TextInputAction::Submit,
            false
        ));
        assert!(enter_inserts_newline(
            3,
            Md3KeyboardType::Text,
            Md3TextInputAction::Done,
            false
        ));
        assert!(!enter_inserts_newline(
            1,
            Md3KeyboardType::Text,
            Md3TextInputAction::Submit,
            false
        ));
        // MAT-04: an expanding field accepts breaks even at the
        // stored single-line bounds (Flutter: expands ⇒ null bounds).
        assert!(enter_inserts_newline(
            1,
            Md3KeyboardType::Text,
            Md3TextInputAction::Submit,
            true
        ));
        // An explicit focus-traversal action suppresses the break even
        // in a multiline field.
        assert!(!enter_inserts_newline(
            3,
            Md3KeyboardType::Multiline,
            Md3TextInputAction::Next,
            false
        ));
        assert!(!enter_inserts_newline(
            3,
            Md3KeyboardType::Multiline,
            Md3TextInputAction::Previous,
            false
        ));
        assert!(!enter_inserts_newline(
            1,
            Md3KeyboardType::Text,
            Md3TextInputAction::Next,
            true
        ));
    }

    /// MAT-04 line-bound table (Flutter `editable_text.dart:1274-1296`
    /// examples): single-line default, `minLines: 2` reserve,
    /// `minLines: 2, maxLines: 4` growth clamp, unbounded `expands`,
    /// and min>max normalisation.
    #[test]
    fn line_bounds_and_visible_clamp_follow_the_flutter_examples() {
        assert_eq!(effective_line_bounds(1, 1, false), (1, 1));
        assert_eq!(effective_line_bounds(0, 0, false), (1, 1));
        assert_eq!(effective_line_bounds(2, 4, false), (2, 4));
        assert_eq!(effective_line_bounds(4, 2, false), (4, 4));
        assert_eq!(effective_line_bounds(3, 2, true), (1, usize::MAX));

        // TextField(minLines: 2) — two lines reserved while empty.
        assert_eq!(clamp_visible_lines(1, 2, 2, false), 2);
        // TextField(minLines: 2, maxLines: 4) — grows, then clamps.
        assert_eq!(clamp_visible_lines(1, 2, 4, false), 2);
        assert_eq!(clamp_visible_lines(3, 2, 4, false), 3);
        assert_eq!(clamp_visible_lines(9, 2, 4, false), 4);
        // Expanded(child: TextField(maxLines: null, expands: true)).
        assert_eq!(clamp_visible_lines(1, 1, 1, true), 1);
        assert_eq!(clamp_visible_lines(9, 1, 1, true), 9);

        assert_eq!(content_line_count(""), 1);
        assert_eq!(content_line_count("a\nb"), 2);
        assert_eq!(content_line_count("a\r\nb\n"), 3);

        // Spawn row height: the 24 dp `bodyLarge` pitch per reserved line.
        assert_eq!(value_row_min_height_dp(1, 1, false, 1.0), 24.0);
        assert_eq!(value_row_min_height_dp(3, 5, false, 1.0), 72.0);
        assert_eq!(value_row_min_height_dp(3, 5, true, 1.0), 24.0);
        assert_eq!(value_row_min_height_dp(2, 2, false, 1.5), 72.0);
        assert_eq!(value_row_min_height_dp(2, 2, false, f32::NAN), 48.0);
    }

    /// MAT-05 reveal projection (Flutter `editable_text.dart:6113-6116`):
    /// exactly the grapheme at the reveal index renders verbatim —
    /// a mid-field index, a combining cluster, and out-of-range
    /// indices masking everything.
    #[test]
    fn masked_with_reveal_echoes_only_the_indexed_grapheme() {
        assert_eq!(masked_with_reveal("secret", '•', Some(5)), "•••••t");
        assert_eq!(masked_with_reveal("secret", '•', Some(2)), "••c•••");
        assert_eq!(masked_with_reveal("secret", '•', None), "••••••");
        assert_eq!(masked_with_reveal("secret", '•', Some(6)), "••••••");
        assert_eq!(masked_with_reveal("", '•', Some(0)), "");
        // A combining sequence echoes whole (one cluster).
        assert_eq!(masked_with_reveal("e\u{301}x", '*', Some(0)), "e\u{301}*");
        assert_eq!(masked_with_reveal("e\u{301}x", '*', Some(1)), "*x");
    }

    /// md-inputs WP-1/T01: obscured values leave the state only masked,
    /// one mask character per grapheme cluster (Flutter default
    /// `obscuringCharacter = '•'`, `text_field.dart:273`).
    #[test]
    fn masked_if_obscured_masks_graphemes_and_keeps_raw_otherwise() {
        assert_eq!(masked_if_obscured("secret", true, '•'), "••••••");
        assert_eq!(masked_if_obscured("secret", false, '•'), "secret");
        // A combining sequence is one cluster, hence one mask character.
        assert_eq!(masked_if_obscured("e\u{301}x", true, '*'), "**");
        assert_eq!(masked_if_obscured("", true, '•'), "");
    }

    /// WP-8/T27: `digitsOnly` maps caret and selection endpoints by
    /// formatting the prefix up to each byte offset (Flutter
    /// `FilteringTextInputFormatter`, `text_formatter.dart:410-423`):
    /// the filtered `b` inside the selection drops out and both
    /// endpoints keep covering the same remaining digits.
    #[test]
    fn digits_only_editing_maps_endpoints_past_filtered_characters() {
        let old = Md3EditingValue::default();
        // Bytes: a=0, 1=1, b=2, 2=3, c=4, 3=5. The selection (1, 4)
        // covers "1b2"; the caret rests at its end.
        let new = Md3EditingValue {
            text: "a1b2c3".to_owned(),
            cursor: 4,
            selection: Some((1, 4)),
        };
        let formatted = digits_only_editing(&old, &new);
        assert_eq!(formatted.text, "123");
        assert_eq!(formatted.selection, Some((0, 2)));
        assert_eq!(
            &formatted.text[0..2],
            "12",
            "selection covers the same digits"
        );
        assert_eq!(formatted.cursor, 2);
    }

    /// WP-8/T27: lowercasing `İ` (U+0130, two bytes) grows it to
    /// `i` + combining dot above (three bytes); the selection end
    /// must move with the formatted prefix so it still covers the
    /// same grapheme (`text_formatter.dart:410-423`).
    #[test]
    fn lowercase_editing_maps_endpoints_over_length_changing_case() {
        let old = Md3EditingValue::default();
        let new = Md3EditingValue {
            text: "\u{130}a".to_owned(),
            cursor: 2,
            selection: Some((0, 2)),
        };
        let formatted = lowercase_editing(&old, &new);
        assert_eq!(formatted.text, "i\u{307}a");
        assert_eq!(formatted.selection, Some((0, 3)));
        assert_eq!(&formatted.text[0..3], "i\u{307}");
        assert_eq!(formatted.cursor, 3);
    }

    /// WP-8/T27: uppercasing `ß` expands it to `SS`; a selection
    /// covering the `ß` must expand to cover both produced letters.
    #[test]
    fn uppercase_editing_maps_endpoints_over_expanding_case() {
        let old = Md3EditingValue::default();
        let new = Md3EditingValue {
            text: "a\u{df}b".to_owned(),
            cursor: 3,
            selection: Some((1, 3)),
        };
        let formatted = uppercase_editing(&old, &new);
        assert_eq!(formatted.text, "ASSB");
        assert_eq!(formatted.selection, Some((1, 3)));
        assert_eq!(&formatted.text[1..3], "SS");
        assert_eq!(formatted.cursor, 3);
    }
}
