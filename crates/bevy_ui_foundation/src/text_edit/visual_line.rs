//! Layout-aware visual-line operations of [`TextEditCore`]
//! (found-text-input WP-7/T13, extended by WP-24-1/TXT-03+05).
//!
//! The core itself stays layout-free: the layout-aware methods here take a
//! [`TextLayoutMetrics`] snapshot and apply the grapheme target it
//! computes. When the snapshot carries no lines, they return `false`
//! without touching the caret or value, so layout-free wrappers keep
//! their paragraph/document fallbacks.
//!
//! Home/End ride the `continuesAtWrap` boundaries
//! ([`TextEditCore::move_to_visual_line_start`] /
//! [`TextEditCore::move_to_visual_line_end`]). The Flutter
//! `LineBoundary` operations
//! ([`TextEditCore::move_to_visual_line_break`] /
//! [`TextEditCore::delete_to_visual_line_break`]) instead use the
//! inclusive leading/trailing boundaries of
//! [`TextLayoutMetrics::line_break_start`] /
//! [`TextLayoutMetrics::line_break_end`]
//! (`services/text_boundary.dart:131-139`,
//! `widgets/editable_text.dart:5539-5565,5574-5575`).
//!
//! For obscured fields Flutter's `_linebreak()` is the document
//! boundary instead (`editable_text.dart:5574-5575`). Wrappers route
//! those to [`TextEditCore::delete_to_document_boundary`]
//! (WP-25-6/TXT-03+05 rests) and to the document caret moves.

use super::TextEditCore;
use crate::display::TextLayoutMetrics;
use crate::text_edit_selection::TextAffinity;

impl TextEditCore {
    /// Applies a layout-computed caret target with the shared
    /// extend/collapse contract of the word moves.
    ///
    /// With `extend` the anchor stays fixed (preset to the caret when
    /// unset); without it the anchor is cleared first, so the move
    /// starts from the caret itself. The target's affinity becomes the
    /// caret's.
    fn apply_visual_target(&mut self, target: (usize, TextAffinity), extend: bool) {
        self.close_undo_group();
        if extend {
            if self.anchor.is_none() {
                self.anchor = Some(self.cursor);
            }
        } else {
            self.anchor = None;
        }
        self.cursor = target.0.min(self.grapheme_len());
        self.affinity = target.1;
    }

    /// Moves the caret to the adjacent visual line, preserving the x
    /// column.
    ///
    /// Matches Flutter's `ExtendSelectionVerticallyToAdjacentLineIntent`
    /// (`default_text_editing_shortcuts.dart:199-226`). At a soft wrap
    /// the caret lands with the affinity the target line owns. Returns
    /// `false` without touching the caret when `metrics` carries no
    /// lines, so layout-free wrappers keep their paragraph/document
    /// fallback. The `extend` contract matches
    /// [`TextEditCore::move_word_left`].
    pub fn move_vertically_visual(
        &mut self,
        metrics: &TextLayoutMetrics,
        forward: bool,
        extend: bool,
    ) -> bool {
        if !self.valid || metrics.is_empty() {
            return false;
        }
        let target = if forward {
            metrics.grapheme_below(self.cursor, self.affinity)
        } else {
            metrics.grapheme_above(self.cursor, self.affinity)
        };
        self.apply_visual_target(target, extend);
        true
    }

    /// Moves the caret by a page of visual lines.
    ///
    /// Matches Flutter's `ExtendSelectionVerticallyToAdjacentPageIntent`
    /// (`default_text_editing_shortcuts.dart:267-291`); `page_rows`
    /// comes from [`TextLayoutMetrics::page_rows`]. Returns `false`
    /// without touching the caret when `metrics` carries no lines.
    pub fn move_page_visual(
        &mut self,
        metrics: &TextLayoutMetrics,
        forward: bool,
        page_rows: usize,
        extend: bool,
    ) -> bool {
        if !self.valid || metrics.is_empty() {
            return false;
        }
        let target = if forward {
            metrics.grapheme_page_below(self.cursor, self.affinity, page_rows)
        } else {
            metrics.grapheme_page_above(self.cursor, self.affinity, page_rows)
        };
        self.apply_visual_target(target, extend);
        true
    }

    /// Moves the caret to the start of its visual line (Flutter
    /// Home with `continuesAtWrap: true`: at a soft-wrap start Home
    /// continues to the previous line's start). Returns `false`
    /// without touching the caret when `metrics` carries no lines.
    pub fn move_to_visual_line_start(&mut self, metrics: &TextLayoutMetrics, extend: bool) -> bool {
        if !self.valid || metrics.is_empty() {
            return false;
        }
        let target = metrics.visual_line_start(self.cursor, self.affinity);
        self.apply_visual_target(target, extend);
        true
    }

    /// Moves the caret to the end of its visual line; see
    /// [`TextEditCore::move_to_visual_line_start`].
    pub fn move_to_visual_line_end(&mut self, metrics: &TextLayoutMetrics, extend: bool) -> bool {
        if !self.valid || metrics.is_empty() {
            return false;
        }
        let target = metrics.visual_line_end(self.cursor, self.affinity);
        self.apply_visual_target(target, extend);
        true
    }

    /// Moves the caret to the leading/trailing boundary of its visual
    /// line.
    ///
    /// Matches Flutter's `ExtendSelectionToLineBreakIntent` behind
    /// Alt+Left/Right (`default_text_editing_shortcuts.dart:228-240`).
    /// This is the inclusive `LineBoundary` of the caret's line,
    /// *without* Home/End's `continuesAtWrap` continuation: a caret at
    /// a soft-wrap start stays on its own line. Returns `false` without
    /// touching the caret when `metrics` carries no lines. The `extend`
    /// contract matches [`TextEditCore::move_word_left`].
    pub fn move_to_visual_line_break(
        &mut self,
        metrics: &TextLayoutMetrics,
        forward: bool,
        extend: bool,
    ) -> bool {
        if !self.valid || metrics.is_empty() {
            return false;
        }
        let target = if forward {
            metrics.line_break_end(self.cursor, self.affinity)
        } else {
            metrics.line_break_start(self.cursor, self.affinity)
        };
        self.apply_visual_target(target, extend);
        true
    }

    /// Expands the selection to the leading/trailing boundary of the
    /// visual line holding the nearer endpoint.
    ///
    /// Matches Flutter's `ExpandSelectionToLineBreakIntent` over the
    /// layout-based `LineBoundary` (macOS Shift+Cmd+Left/Right,
    /// `default_text_editing_shortcuts.dart:669-672`). The boundary is
    /// resolved from [`TextEditCore::expand_selection_endpoint`] and
    /// applied with [`TextEditCore::expand_selection_to_grapheme`], so
    /// the selection only ever grows. Returns `false` without touching
    /// the caret when `metrics` carries no lines, so layout-free
    /// wrappers keep their paragraph expand fallback. A collapsed
    /// selection takes the target's affinity, like the other visual
    /// moves.
    pub fn expand_selection_to_visual_line_break(
        &mut self,
        metrics: &TextLayoutMetrics,
        forward: bool,
    ) -> bool {
        if !self.valid || metrics.is_empty() {
            return false;
        }
        let collapsed = self.anchor().is_none();
        let endpoint = self.expand_selection_endpoint(forward);
        let (target, affinity) = if forward {
            metrics.line_break_end(endpoint, self.affinity)
        } else {
            metrics.line_break_start(endpoint, self.affinity)
        };
        self.expand_selection_to_grapheme(target, false);
        if collapsed {
            self.affinity = affinity;
        }
        true
    }

    /// Deletes from the caret to the leading/trailing boundary of its
    /// visual line.
    ///
    /// Matches Flutter's `DeleteToLineBreakIntent` over `_linebreak()`
    /// = `LineBoundary(renderEditable)`,
    /// `editable_text.dart:5574-5575,5787`. In a soft-wrapped paragraph
    /// only the caret's own visual line is deleted, and a forward
    /// delete stops *before* a hard-break terminator instead of
    /// consuming it (unlike the paragraph-based
    /// [`TextEditCore::delete_to_line_break`]). An active selection
    /// takes precedence and is deleted instead, exactly as in
    /// [`TextEditCore::delete_to_line_break`]; one history step.
    ///
    /// Returns `false` (recording no history) when the caret already
    /// sits on the target boundary, and also when `metrics` is empty or
    /// describes a different grapheme length than this core's value (a
    /// stale snapshot) — layout-free wrappers then keep the paragraph
    /// fallback.
    pub fn delete_to_visual_line_break(
        &mut self,
        metrics: &TextLayoutMetrics,
        forward: bool,
    ) -> bool {
        if !self.valid || metrics.is_empty() || metrics.grapheme_len() != self.grapheme_len() {
            return false;
        }
        let (target, _affinity) = if forward {
            metrics.line_break_end(self.cursor, self.affinity)
        } else {
            metrics.line_break_start(self.cursor, self.affinity)
        };
        let target_byte = self.byte_index_of_grapheme(target);
        self.delete_to_byte_target(target_byte)
    }

    /// Deletes from the caret to the document boundary.
    ///
    /// Matches Flutter's obscured `_linebreak()` = `DocumentBoundary`,
    /// `widgets/editable_text.dart:5574-5575,5787`: backward deletes
    /// everything before the caret, forward everything after it, so a
    /// secure field's line-break delete never stops at the mask's visual
    /// line. An active selection takes precedence and is deleted
    /// instead, exactly as in [`TextEditCore::delete_to_line_break`];
    /// one history step. Returns `false` (recording no history) when the
    /// caret already sits on the target boundary.
    pub fn delete_to_document_boundary(&mut self, forward: bool) -> bool {
        if !self.valid {
            return false;
        }
        let target_byte = if forward { self.value.len() } else { 0 };
        self.delete_to_byte_target(target_byte)
    }
}
