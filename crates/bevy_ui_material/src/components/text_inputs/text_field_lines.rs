//! Line-contract builders of [`Md3TextField`] (md-inputs WP-23-13/
//! MAT-04), split out of `text_field.rs` for the file-size limit
//! (the `text_field_insert_hints` precedent).
//!
//! Flutter's contract (`material/text_field.dart:513-521`,
//! `widgets/editable_text.dart:950-957`): `minLines` > 0,
//! `minLines <= maxLines`, and `expands` requires null line bounds.
//! A non-null `maxLines` with unset `minLines` locks the field to
//! exactly that many lines of height (`editable_text.dart:1265-1296`).
//!
//! This crate stores bounds as `usize` (default `1` each), so the
//! builders clamp `0` to `1`, `max_lines` raises `min_lines` to match
//! until `min_lines` was set explicitly, and
//! [`Md3TextFieldState::visible_line_bounds`] normalises every other
//! combination (including fluent call order, where an intermediate
//! `min > max` pairing is not a Flutter state).
//!
//! `expands` resolves to `(1, ∞)` regardless of the stored bounds.

use super::text_field::Md3TextField;

impl Md3TextField {
    /// Sets the maximum line count (WP-5/T8, MAT-04); values above 1
    /// let the field accept line breaks and grow up to the bound
    /// before scrolling. `0` clamps to `1`.
    #[must_use]
    pub const fn max_lines(mut self, lines: usize) -> Self {
        self.state.max_lines = if lines == 0 { 1 } else { lines };
        if !self.state.min_lines_explicit {
            self.state.min_lines = self.state.max_lines;
        }
        self
    }

    /// Sets the minimum line count reserved even while the content
    /// is shorter (WP-5/T8, MAT-04). `0` clamps to `1` (Flutter
    /// asserts `minLines > 0`, `editable_text.dart:950`).
    #[must_use]
    pub const fn min_lines(mut self, lines: usize) -> Self {
        self.state.min_lines = if lines == 0 { 1 } else { lines };
        self.state.min_lines_explicit = true;
        self
    }

    /// Sets whether the field fills its parent's height (MAT-04,
    /// Flutter `expands`, `text_field.dart:520-521`; default
    /// `false`).
    ///
    /// An expanding field accepts line breaks, its visible-line bound
    /// is unbounded, and its spawned shell takes the parent height
    /// (`Val::Percent(100.0)`, the Cupertino precedent).
    #[must_use]
    pub const fn expands(mut self, expands: bool) -> Self {
        self.state.expands = expands;
        self
    }
}
