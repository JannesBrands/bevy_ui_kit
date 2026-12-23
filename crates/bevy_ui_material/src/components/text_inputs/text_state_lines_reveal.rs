//! Line-contract and obscured-reveal methods of
//! [`Md3TextFieldState`] (md-inputs WP-23-13/MAT-04+MAT-05), split
//! out of `text_state.rs` for the file-size limit (the
//! `text_state_insert`/`text_state_ime` precedents).

use bevy_ui_foundation::text::grapheme_count;

use super::text_state::Md3TextFieldState;

impl Md3TextFieldState {
    /// Whether the field effectively accepts line breaks
    /// (md-inputs WP-23-13/MAT-04): an expanding field, `max_lines > 1`,
    /// or an explicit multiline keyboard hint (Flutter
    /// `editable_text.dart:989,2285-2290` inference plus the
    /// `expands` ⇒ null-bounds rule at `:956-957`).
    #[must_use]
    pub const fn effective_multiline(&self) -> bool {
        self.expands
            || super::editing_value::effective_multiline(self.max_lines, self.keyboard_type)
    }

    /// Whether `Enter` inserts a break instead of submitting on this
    /// field (see [`Self::effective_multiline`]; explicit
    /// `Next`/`Previous` actions keep focus traversal).
    #[must_use]
    pub const fn enter_inserts_newline(&self) -> bool {
        super::editing_value::enter_inserts_newline(
            self.max_lines,
            self.keyboard_type,
            self.text_input_action,
            self.expands,
        )
    }

    /// Effective visible-line bounds `(minimum, maximum)` for the
    /// current `min_lines`/`max_lines`/`expands` contract (MAT-04).
    #[must_use]
    pub const fn visible_line_bounds(&self) -> (usize, usize) {
        super::editing_value::effective_line_bounds(self.min_lines, self.max_lines, self.expands)
    }

    /// Lines the shell shows for the current value: its hard-line
    /// count clamped into [`Self::visible_line_bounds`] (MAT-04;
    /// soft wraps are a layout concern, see `content_line_count`).
    #[must_use]
    pub fn visible_line_count(&self) -> usize {
        super::editing_value::clamp_visible_lines(
            super::editing_value::content_line_count(&self.value),
            self.min_lines,
            self.max_lines,
            self.expands,
        )
    }

    /// Arms or clears the obscured latest-character reveal after a user edit.
    ///
    /// Flutter reveals only when the edit grew the value by exactly one
    /// grapheme (`value.text.length == oldValue.text.length + 1`,
    /// `editable_text.dart:3768`), at the pre-edit caret index
    /// (`_obscureLatestCharIndex`, `:3773`), for
    /// [`OBSCURE_REVEAL_TICKS`](super::editing_value::OBSCURE_REVEAL_TICKS)
    /// cursor ticks (WP-23-13/MAT-05).
    ///
    /// Every other user edit clears a pending reveal.
    ///
    /// Deviations from Flutter, forced by Bevy: there is no
    /// `platformDispatcher.brieflyShowPassword` mobile gate, so the reveal
    /// arms on every platform while focused. The countdown is wall-clock
    /// cursor ticks (see [`Self::advance_obscure_reveal`]) instead of the
    /// blink timer, and Flutter's blinking-cursor requirement maps to this
    /// field holding focus.
    pub(super) fn refresh_obscure_reveal(
        &mut self,
        before_graphemes: usize,
        before_caret_grapheme: usize,
    ) {
        if self.obscure_text && self.focused && grapheme_count(&self.value) == before_graphemes + 1
        {
            self.obscure_reveal_grapheme = Some(before_caret_grapheme);
            self.obscure_reveal_elapsed_secs = 0.0;
        } else {
            self.clear_obscure_reveal();
        }
    }

    /// Disarms the obscured latest-character reveal (programmatic
    /// writes, blur, deletion, and any non-qualifying edit; Flutter
    /// resets the pending ticks on those paths,
    /// `editable_text.dart:3573,3772,4969`).
    pub(super) const fn clear_obscure_reveal(&mut self) {
        self.obscure_reveal_grapheme = None;
        self.obscure_reveal_elapsed_secs = 0.0;
    }

    /// Advances the reveal clock by `delta_secs` and reports whether the
    /// reveal expired.
    ///
    /// One cursor tick is 500 ms
    /// ([`OBSCURE_CURSOR_TICK_SECS`](super::editing_value::OBSCURE_CURSOR_TICK_SECS)).
    /// Returns `true` when the reveal expired on this advance and the display
    /// must repaint fully masked. Non-finite or negative deltas never advance
    /// it (Flutter decrements only on cursor ticks, `editable_text.dart:4932-4940`).
    pub(super) fn advance_obscure_reveal(&mut self, delta_secs: f32) -> bool {
        if self.obscure_reveal_grapheme.is_none() || !delta_secs.is_finite() || delta_secs <= 0.0 {
            return false;
        }
        self.obscure_reveal_elapsed_secs += delta_secs;
        let budget = f32::from(super::editing_value::OBSCURE_REVEAL_TICKS)
            * super::editing_value::OBSCURE_CURSOR_TICK_SECS;
        if self.obscure_reveal_elapsed_secs >= budget {
            self.clear_obscure_reveal();
            true
        } else {
            false
        }
    }

    /// Whether a reveal clock is armed (elapsed budget may already be
    /// spent; [`Self::advance_obscure_reveal`] is the expiry owner).
    /// Lets the visual sync check through a shared reference before
    /// borrowing the state mutably, so idle fields stay change-free.
    #[must_use]
    pub(super) const fn obscure_reveal_active(&self) -> bool {
        self.obscure_reveal_grapheme.is_some()
    }

    /// The grapheme index currently revealed in
    /// [`Self::display_text`], if a reveal is armed and unexpired.
    #[must_use]
    pub(super) const fn obscure_reveal(&self) -> Option<usize> {
        let budget = super::editing_value::OBSCURE_REVEAL_BUDGET_SECS;
        match self.obscure_reveal_grapheme {
            Some(index) if self.obscure_reveal_elapsed_secs < budget => Some(index),
            _ => None,
        }
    }

    /// Whether a focus gain should select the whole value.
    ///
    /// Applies Flutter's `_adjustedSelectionWhenFocused` conditions
    /// (`editable_text.dart:5028-5048`) to this crate's stored flags
    /// (md-inputs WP-28-1/MAT-25):
    ///
    /// - [`Self::select_all_on_focus`] is set;
    /// - the field is enabled and its selection policy allows selecting
    ///   ([`Self::can_select`], the `selectionEnabled` equivalent);
    /// - the field is single-line (Flutter never selects all in a multiline
    ///   field).
    #[must_use]
    pub const fn should_select_all_on_focus(&self) -> bool {
        self.select_all_on_focus && self.enabled && self.can_select() && !self.effective_multiline()
    }
}
