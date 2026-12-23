//! `IME` composition surface of [`Md3TextFieldState`] (found-text-input
//! WP-5/T17), split out of `text_state.rs` for the line limit.
//!
//! The pub `ime_preedit` field is the mirror of the backing core's
//! composing state: every entry point here keeps the mirror and the
//! core's composing range in agreement, so the headless `Ime` drain,
//! the deprecated `Md3ImeState` bridge, and direct host calls all
//! write identical state.

use super::text_state::Md3TextFieldState;
use bevy_ui_foundation::text::{grapheme_count, truncate_graphemes};
use bevy_ui_foundation::{
    ComposingRange, clear_ime_preedit_mirror, ime_mirror_composing_range, set_ime_preedit_mirror,
};

impl Md3TextFieldState {
    /// Sets or clears the `IME` preedit string without touching the value.
    ///
    /// An empty string clears the composition.
    ///
    /// The pub field is the mirror of the backing core's composing
    /// state (found-text-input WP-5/T17): setting a preedit also
    /// records a collapsed composing range at the caret on the core,
    /// so `core.composing_range()` consumers and the `IME` drains agree
    /// on whether a composition is in progress.
    ///
    /// The preedit text itself stays outside the committed value until
    /// [`Self::commit_ime`], matching Bevy's native `EditableText`
    /// (whose preedit is likewise excluded from its value); the
    /// foundation core materialises it only for `FormFieldState`.
    ///
    /// An enforced field caps the preedit at the remaining budget;
    /// `EnforcementNone` / `TruncateAfterCompositionEnds` fields let it
    /// exceed the limit while composing (md-inputs WP-5/T10).
    pub fn set_ime_preedit(&mut self, text: impl Into<String>) {
        let text = text.into();
        // md-inputs WP-5/T10: only an enforced field caps a live
        // preedit at the remaining budget (the selection it replaces
        // is credited); `EnforcementNone` and
        // `TruncateAfterCompositionEnds` let the composition exceed
        // the limit while composing — the latter truncates on commit
        // (`LengthLimitingTextInputFormatter.formatEditUpdate`,
        // `services/text_formatter.dart:575-602`).
        let text = match self.effective_max_chars(true) {
            Some(max) => {
                let selected = self.selected_text().map_or(0, grapheme_count);
                let base = self.char_count().saturating_sub(selected);
                truncate_graphemes(&text, max.saturating_sub(base)).to_owned()
            }
            None => text,
        };
        self.selection_toolbar_override = None;
        if text.is_empty() {
            self.clear_ime_composition();
            return;
        }
        self.sync_core_from_fields();
        self.ime_preedit = Some(text);
        let caret = self.core.cursor();
        set_ime_preedit_mirror(&mut self.core, caret);
    }

    /// Applies one `Ime::Preedit` update (found-text-input WP-5/T17):
    /// `text` becomes the composing string at the caret.
    ///
    /// `_cursor` is Bevy's preedit cursor `(anchor, focus)` byte offsets
    /// inside `text`; the wrapper caret stays at the insertion point
    /// while composing (the preedit is outside the value, so a caret
    /// inside it has no pub-field coordinate — visual placement inside
    /// the composition belongs to the glyph caret paint), and the
    /// commit rests the caret after the committed text.
    pub fn apply_ime_preedit(&mut self, text: &str, _cursor: Option<(usize, usize)>) {
        self.set_ime_preedit(text);
    }

    /// Discards the active composition (`Ime::Disabled`/cancel): the
    /// preedit mirror and the core's composing range clear, the value
    /// and selection are untouched.
    pub fn cancel_ime_composing(&mut self) {
        self.sync_core_from_fields();
        self.clear_ime_composition();
        self.selection_toolbar_override = None;
    }

    /// Returns the composing range in grapheme clusters: the core's
    /// collapsed composing range at the caret while a preedit mirror
    /// is present (synthesised at the pub caret for mirrors written
    /// directly), else `None`.
    #[must_use]
    pub fn composing_range(&self) -> Option<ComposingRange> {
        ime_mirror_composing_range(
            &self.core,
            self.cursor_grapheme(),
            self.ime_preedit.is_some(),
        )
    }

    /// Clears the `IME` preedit string and the core composing range.
    pub fn clear_ime_preedit(&mut self) {
        self.clear_ime_composition();
        self.selection_toolbar_override = None;
    }

    /// Clears the preedit mirror and the core composing range
    /// together, so the two can never disagree about whether a
    /// composition is in progress.
    pub(super) fn clear_ime_composition(&mut self) {
        self.ime_preedit = None;
        clear_ime_preedit_mirror(&mut self.core);
    }
}
