//! Span painting for Cupertino text fields: splits the value display into
//! the main text plus managed [`TextSpan`](bevy::text::TextSpan) children
//! (selection / remainder / IME preedit) that the visual sync reuses
//! positionally. Extracted move-only from `text_field.rs`.

use super::CupertinoTextFieldState;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
#[allow(unused_imports, reason = "resolves the marker doc link")]
use bevy::text::TextSpan;
use bevy_ui_foundation::text::{grapheme_count, truncate_graphemes};

/// Role of one managed value-text span child (see
/// [`CupertinoTextFieldValueSpan`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CupertinoTextFieldSpanKind {
    /// The selected grapheme range.
    Selection,
    /// Committed display text after the selection, or after the caret when composing.
    After,
    /// IME composition text at the caret boundary (found-text WP-3).
    Preedit,
}

/// Marks a [`TextSpan`] child of the value `Text` owned by the visual
/// sync's span splitting (reused positionally, spawned/despawned at the
/// tail as segments come and go; foreign spans are left alone).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct CupertinoTextFieldValueSpan {
    /// Owning text field root.
    pub(super) owner: Entity,
    /// Role currently painted by this span.
    pub(super) kind: CupertinoTextFieldSpanKind,
}

/// Display form of the IME preedit: one bullet per grapheme cluster on
/// secure fields, verbatim otherwise.
fn preedit_display(state: &CupertinoTextFieldState) -> String {
    if state.secure {
        state
            .obscuring_character
            .to_string()
            .repeat(grapheme_count(&state.preedit))
    } else {
        state.preedit.clone()
    }
}

/// Full shaped display string of `state`: the main `Text` plus its
/// managed span children concatenated in hierarchy order, matching the
/// buffer Bevy/Parley lays out for the value entity (including the IME
/// preedit splice and secure bullets).
///
/// Used to map shaped [`bevy::text::ComputedTextBlock`] lines back to
/// grapheme indices (found-text-input WP-29-1/TXT-28).
pub(super) fn shaped_display_text(state: &CupertinoTextFieldState) -> String {
    let (main, spans) = value_text_segments(state);
    let mut full = main;
    for (text, _) in spans {
        full.push_str(&text);
    }
    full
}

/// Splits the value display into the main `Text` string plus span
/// children: the segment before the selection (or the whole display when
/// nothing is selected and nothing is composing, byte-identical to the
/// former single-span form), then selection/remainder spans over
/// `display_text` (secure fields split bullets).
///
/// Found-text WP-3/T05: the preedit span sits at the caret segment
/// boundary — before the remainder (and after an active selection
/// span) — instead of always trailing the whole value.
pub(super) fn value_text_segments(
    state: &CupertinoTextFieldState,
) -> (String, Vec<(String, CupertinoTextFieldSpanKind)>) {
    let display = state.display_text();
    let mut spans: Vec<(String, CupertinoTextFieldSpanKind)> = Vec::new();
    let composing = !state.preedit.is_empty();
    let push_preedit = |spans: &mut Vec<(String, CupertinoTextFieldSpanKind)>| {
        if composing {
            spans.push((preedit_display(state), CupertinoTextFieldSpanKind::Preedit));
        }
    };
    let main = match state.selection_range() {
        Some((start, end)) => {
            let start_byte = truncate_graphemes(&display, start).len();
            let end_byte = truncate_graphemes(&display, end).len();
            let selected = display
                .get(start_byte..end_byte)
                .unwrap_or_default()
                .to_owned();
            if !selected.is_empty() {
                spans.push((selected, CupertinoTextFieldSpanKind::Selection));
            }
            push_preedit(&mut spans);
            let after = display.get(end_byte..).unwrap_or_default().to_owned();
            if !after.is_empty() {
                spans.push((after, CupertinoTextFieldSpanKind::After));
            }
            display.get(..start_byte).unwrap_or_default().to_owned()
        }
        None if composing => {
            // Split the main text at the caret: before | preedit | after.
            let total = grapheme_count(&display);
            let cursor_byte = truncate_graphemes(&display, state.cursor.min(total)).len();
            push_preedit(&mut spans);
            let after = display.get(cursor_byte..).unwrap_or_default().to_owned();
            if !after.is_empty() {
                spans.push((after, CupertinoTextFieldSpanKind::After));
            }
            display.get(..cursor_byte).unwrap_or_default().to_owned()
        }
        None => display,
    };
    (main, spans)
}

#[cfg(test)]
mod tests {
    use super::{CupertinoTextFieldSpanKind, value_text_segments};
    use crate::components::text_inputs::CupertinoTextFieldState;

    /// Found-text WP-3/T05: the preedit span sits at the caret, before
    /// the remainder — not appended after the whole value.
    #[test]
    fn preedit_span_sits_at_caret_before_remainder() {
        let mut state = CupertinoTextFieldState::with_value("abcd");
        state.cursor = 2;
        state.preedit = "X".to_owned();
        let (main, spans) = value_text_segments(&state);
        assert_eq!(main, "ab");
        assert_eq!(
            spans,
            vec![
                ("X".to_owned(), CupertinoTextFieldSpanKind::Preedit),
                ("cd".to_owned(), CupertinoTextFieldSpanKind::After),
            ]
        );
    }

    /// Found-text WP-3/F04: triple-press paragraph selection covers
    /// the whole single-line value.
    #[test]
    fn triple_press_selects_paragraph() {
        let mut state = CupertinoTextFieldState::with_value("abcd");
        state.select_paragraph_at(2);
        assert_eq!(state.selection_range(), Some((0, 4)));
    }
}
