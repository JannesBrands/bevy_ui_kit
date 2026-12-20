//! Visual-line and Emacs editing helpers for [`FormFieldState`]
//! (found-text-input WP-30-1, TXT-10/TXT-17), split from `forms.rs`
//! for the per-file LOC limit.

use super::forms::FormFieldState;
use crate::display::TextLayoutMetrics;

impl FormFieldState {
    /// Moves the caret to the leading/trailing visual line boundary
    /// described by `metrics` (Flutter `LineBoundary` behind
    /// Alt+Left/Right and friends), optionally extending. Masked
    /// fields follow Flutter's document-boundary `_linebreak()`.
    /// Layout-free callers keep [`Self::move_to_line_break`].
    #[must_use]
    pub fn move_to_visual_line_break(
        &mut self,
        metrics: &TextLayoutMetrics,
        forward: bool,
        extend: bool,
    ) -> bool {
        self.sync_core_from_fields();
        let moved = if self.masked {
            match (forward, extend) {
                (true, true) => self.core.extend_end(),
                (true, false) => self.core.move_end(),
                (false, true) => self.core.extend_home(),
                (false, false) => self.core.move_home(),
            }
            true
        } else {
            self.core
                .move_to_visual_line_break(metrics, forward, extend)
        };
        self.sync_fields_from_core();
        moved
    }

    /// Moves the caret to the start or end of its visual line
    /// (Home/End without command modifiers; Flutter's
    /// `continuesAtWrap` boundary). Returns `false` without moving
    /// when `metrics` carries no lines.
    #[must_use]
    pub fn move_to_visual_line_boundary(
        &mut self,
        metrics: &TextLayoutMetrics,
        forward: bool,
        extend: bool,
    ) -> bool {
        self.sync_core_from_fields();
        let moved = if forward {
            self.core.move_to_visual_line_end(metrics, extend)
        } else {
            self.core.move_to_visual_line_start(metrics, extend)
        };
        self.sync_fields_from_core();
        moved
    }

    /// Moves the caret to the adjacent visual line preserving its
    /// column (Up/Down; see [`TextEditCore::move_vertically_visual`](crate::text_edit::TextEditCore::move_vertically_visual)).
    #[must_use]
    pub fn move_vertically_visual(
        &mut self,
        metrics: &TextLayoutMetrics,
        forward: bool,
        extend: bool,
    ) -> bool {
        self.sync_core_from_fields();
        let moved = self.core.move_vertically_visual(metrics, forward, extend);
        self.sync_fields_from_core();
        moved
    }

    /// Moves the caret by `page_rows` visual lines (PageUp/PageDown).
    #[must_use]
    pub fn move_page_visual(
        &mut self,
        metrics: &TextLayoutMetrics,
        forward: bool,
        page_rows: usize,
        extend: bool,
    ) -> bool {
        self.sync_core_from_fields();
        let moved = self
            .core
            .move_page_visual(metrics, forward, page_rows, extend);
        self.sync_fields_from_core();
        moved
    }

    /// Expands the selection to the leading/trailing visual line
    /// boundary holding the nearer endpoint (Shift+Alt/Line chords).
    #[must_use]
    pub fn expand_selection_to_visual_line_break(
        &mut self,
        metrics: &TextLayoutMetrics,
        forward: bool,
    ) -> bool {
        self.sync_core_from_fields();
        let moved = if self.masked {
            self.core.expand_selection_to_document_boundary(forward);
            true
        } else {
            self.core
                .expand_selection_to_visual_line_break(metrics, forward)
        };
        self.sync_fields_from_core();
        moved
    }

    /// Deletes from the caret to the leading/trailing visual line
    /// boundary of `metrics` (`LineBoundary` delete chords). Masked
    /// fields delete to the document boundary. Returns `true` when
    /// the value changed or a selection was deleted.
    #[must_use]
    pub fn delete_to_visual_line_break(
        &mut self,
        metrics: &TextLayoutMetrics,
        forward: bool,
    ) -> bool {
        if self.user_edits_blocked() {
            return false;
        }
        self.sync_core_from_fields();
        let changed = if self.masked {
            self.core.delete_to_document_boundary(forward)
        } else {
            self.core.delete_to_visual_line_break(metrics, forward)
        };
        self.sync_fields_from_core();
        if changed {
            self.mark_edited();
        }
        changed
    }

    /// Transposes the grapheme clusters around the caret (macOS
    /// Ctrl+T / Emacs transpose-chars). Returns `true` when changed.
    #[must_use]
    pub fn transpose_characters(&mut self) -> bool {
        if self.user_edits_blocked() {
            return false;
        }
        self.sync_core_from_fields();
        let changed = self.core.transpose_characters();
        self.sync_fields_from_core();
        if changed {
            self.mark_edited();
        }
        changed
    }
}
