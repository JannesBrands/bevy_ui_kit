//! Accessibility-metadata mirrors of the text field and search shells
//! (split out of `visual_sync` for the file-size limit).

use bevy::ecs::change_detection::Mut;
use bevy_ui_foundation::date::Locale;
use bevy_ui_foundation::text::grapheme_byte_lengths;

use crate::core::a11y::Md3A11yMeta;

use super::text_state::Md3TextFieldState;

/// Mirrors a text field's value/lengths/error/counter/label onto its
/// accessibility metadata (WP-1/T01 masked value, WP-4/T12 lengths,
/// WP-5/T32 localized remaining counter + focused live region). Every
/// write is diff-guarded through the shared read, so idle repaints
/// that reach this sync mark nothing.
pub(super) fn sync_text_field_a11y_meta(
    a11y: &mut Mut<'_, Md3A11yMeta>,
    state: &Md3TextFieldState,
    locale: &Locale,
) {
    // md-inputs WP-1/T01: assistive technology only ever receives the
    // masked representation of an obscured field, never the raw value.
    let a11y_value = super::editing_value::masked_if_obscured(
        &state.value,
        state.obscure_text,
        state.obscuring_character,
    );
    sync_a11y_value_text(a11y, &a11y_value);
    // WP-9/T28: per-grapheme lengths + selection over the published
    // (masked) display text — the same units the AT text-action
    // handler sets, so `SetTextSelection` positions round-trip.
    let (anchor, focus) = state.a11y_text_selection_graphemes();
    sync_a11y_text_geometry(a11y, &a11y_value, anchor, focus, state.read_only);
    // WP-4/T12: lengths, error hint, counter, label fallback.
    let current = state.char_count();
    if a11y.current_length != Some(current) {
        a11y.current_length = Some(current);
    }
    if a11y.max_length != state.max_chars {
        a11y.max_length = state.max_chars;
    }
    // md-inputs WP-5/T32: assistive technology hears Flutter's
    // localized remaining text, not the painted `count/max`; the
    // live region announces it only while focused with a limit
    // (single-node boundary: the flag sits on the field node).
    // md-inputs WP-28-1/MAT-24: no decoration, no counter semantics.
    let counter = if state.decoration_enabled {
        super::decoration::semantic_counter_text(state, locale)
    } else {
        None
    };
    if a11y.counter_text != counter {
        a11y.counter_text = counter;
    }
    let live = if state.decoration_enabled {
        super::decoration::counter_live_region(state)
    } else {
        None
    };
    if a11y.live != live {
        a11y.live = live;
    }
    let hint = (!state.error_text.is_empty() && state.is_error()).then(|| state.error_text.clone());
    if a11y.error_hint != hint {
        a11y.error_hint = hint;
    }
    let desired_label = if state.label.is_empty() {
        state.placeholder.as_str()
    } else {
        state.label.as_str()
    };
    if !desired_label.is_empty() && a11y.label.as_deref() != Some(desired_label) {
        a11y.label = Some(desired_label.to_owned());
    }
    let desired_placeholder = (!state.placeholder.is_empty()).then_some(state.placeholder.as_str());
    if a11y.placeholder_text.as_deref() != desired_placeholder {
        a11y.placeholder_text = desired_placeholder.map(str::to_owned);
    }
}

/// Writes the textual value into [`Md3A11yMeta::value_text`] when it changed.
pub(super) fn sync_a11y_value_text(a11y: &mut Mut<'_, Md3A11yMeta>, value: &str) {
    let desired = (!value.is_empty()).then_some(value);
    if a11y.value_text.as_deref() != desired {
        a11y.value_text = desired.map(str::to_owned);
    }
}

/// Writes the per-grapheme `character_lengths`, the
/// `(anchor, focus)` grapheme selection, and the read-only flag for
/// the *published* text (found-text-input WP-9/T28) onto the meta,
/// each only when it differs. Indices clamp to the published grapheme
/// count, mirroring the foundation form bridge (`a11y/form_bridge.rs`).
pub(super) fn sync_a11y_text_geometry(
    a11y: &mut Mut<'_, Md3A11yMeta>,
    published: &str,
    anchor: usize,
    focus: usize,
    read_only: bool,
) {
    let (lengths, selection) = a11y_text_geometry(published, anchor, focus);
    if a11y.character_lengths != lengths {
        a11y.character_lengths = lengths;
    }
    if a11y.text_selection != Some(selection) {
        a11y.text_selection = Some(selection);
    }
    if a11y.read_only != read_only {
        a11y.read_only = read_only;
    }
}

/// Spawn-time form of [`sync_a11y_text_geometry`], so the node
/// geometry is correct from the first frame.
pub(super) fn init_a11y_text_geometry(
    a11y: &mut Md3A11yMeta,
    published: &str,
    anchor: usize,
    focus: usize,
    read_only: bool,
) {
    let (lengths, selection) = a11y_text_geometry(published, anchor, focus);
    a11y.character_lengths = lengths;
    a11y.text_selection = Some(selection);
    a11y.read_only = read_only;
}

/// Grapheme byte lengths of `published` and the selection clamped to them.
fn a11y_text_geometry(
    published: &str,
    anchor: usize,
    focus: usize,
) -> (Vec<usize>, (usize, usize)) {
    let lengths = grapheme_byte_lengths(published);
    let count = lengths.len();
    (lengths, (anchor.min(count), focus.min(count)))
}
