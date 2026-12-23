//! Selection-expanding and collapse-at-reversal moves of
//! [`TextEditCore`] (found-text-input WP-27-1/TXT-04 rest).

//! Flutter macOS `ExpandSelection…Intent`s (Shift+Cmd+arrows: the
//! nearer endpoint moves, the selection only ever grows) and
//! `…OrCaretLocationIntent`s (Shift+Alt+arrows: `collapseAtReversal`
//! collapses to the anchor instead of reversing), implemented on
//! the layout-free core.
//!
//! The visual-line expand lives in [`super::visual_line`] next to the
//! other layout moves.

use super::TextEditCore;
use crate::text::{
    next_paragraph_boundary, next_word_boundary, prev_paragraph_boundary, prev_word_boundary,
};

impl TextEditCore {
    /// Returns the selection endpoint an expand move applies its
    /// boundary to (Flutter `shouldTargetBase`,
    /// `editable_text.dart:6746-6755`): the endpoint closer to the
    /// boundary in the `forward` direction — the anchor (base) when
    /// it lies ahead of the caret for a forward move (or behind it
    /// for a backward move), otherwise the caret (extent). A
    /// collapsed selection always returns the caret.
    #[must_use]
    pub const fn expand_selection_endpoint(&self, forward: bool) -> usize {
        match self.anchor {
            Some(base) if forward && base > self.cursor => base,
            Some(base) if !forward && base < self.cursor => base,
            _ => self.cursor,
        }
    }

    /// Expands the selection strictly outward to `target`.
    ///
    /// Mirrors Flutter `TextSelection.expandTo`
    /// (`services/text_editing.dart:202-235`, behind the macOS Shift+Cmd
    /// expand intents, `default_text_editing_shortcuts.dart:669-679`): a
    /// target inside the current selection changes nothing (the selection
    /// never shrinks); otherwise the endpoint nearer the target moves to
    /// it.
    ///
    /// With `extent_at_index` the far endpoint stays fixed as the new
    /// anchor and the target becomes the caret; without it the nearer
    /// endpoint moves and the selection direction is preserved. A
    /// collapsed selection always takes the `extent_at_index` shape
    /// (Flutter forces it via `extentAtIndex || selection.isCollapsed`).
    pub fn expand_selection_to_grapheme(&mut self, target: usize, extent_at_index: bool) {
        if !self.valid {
            return;
        }
        self.close_undo_group();
        let len = self.grapheme_len();
        let target = target.min(len);
        let base = self.anchor.unwrap_or(self.cursor).min(len);
        let extent = self.cursor.min(len);
        let (start, end) = (base.min(extent), base.max(extent));
        if (start..=end).contains(&target) {
            return;
        }
        let extent_at_index = extent_at_index || self.anchor.is_none();
        let normalized = base <= extent;
        if target < start {
            if extent_at_index {
                self.anchor = Some(end);
                self.cursor = target;
            } else if normalized {
                self.anchor = Some(target);
            } else {
                self.cursor = target;
            }
        } else if extent_at_index {
            self.anchor = Some(start);
            self.cursor = target;
        } else if normalized {
            self.cursor = target;
        } else {
            self.anchor = Some(target);
        }
    }

    /// Expands the selection to the document boundary in the given
    /// direction.
    ///
    /// Mirrors Flutter `ExpandSelectionToDocumentBoundaryIntent` (macOS
    /// Shift+Cmd+Up/Down and Shift+Home/End,
    /// `default_text_editing_shortcuts.dart:673-679,690-693`): the nearer
    /// endpoint travels to `0` / the end and the selection only ever
    /// grows.
    pub fn expand_selection_to_document_boundary(&mut self, forward: bool) {
        if !self.valid {
            return;
        }
        let target = if forward { self.grapheme_len() } else { 0 };
        self.expand_selection_to_grapheme(target, true);
    }

    /// Expands the selection to the next paragraph (line) break in the
    /// given direction.
    ///
    /// Mirrors Flutter `ExpandSelectionToLineBreakIntent` (macOS
    /// Shift+Cmd+Left/Right, `default_text_editing_shortcuts.dart:669-672`):
    /// the boundary is applied to the nearer endpoint (see
    /// [`TextEditCore::expand_selection_endpoint`]) and the selection only
    /// ever grows.
    ///
    /// Layout-aware wrappers ride
    /// [`TextEditCore::expand_selection_to_visual_line_break`] instead and
    /// keep this paragraph form as their no-layout fallback.
    pub fn expand_selection_to_line_break(&mut self, forward: bool) {
        if !self.valid {
            return;
        }
        let endpoint = self.expand_selection_endpoint(forward);
        let byte = self.byte_index_of_grapheme(endpoint);
        let target_byte = if forward {
            next_paragraph_boundary(&self.value, byte)
        } else {
            prev_paragraph_boundary(&self.value, byte)
        };
        let target = self.grapheme_index_of_byte(target_byte);
        self.expand_selection_to_grapheme(target, false);
    }

    /// Applies an extend target with Flutter's `collapseAtReversal`
    /// rule.
    ///
    /// Mirrors `editable_text.dart:6763-6770`, behind the macOS
    /// `…OrCaretLocationIntent`s: the caret (extent) moves to `target`
    /// keeping the anchor fixed, unless that move would reverse the
    /// selection order across the anchor. In that case the selection
    /// collapses to the anchor (caret on the base, no anchor). Without an
    /// anchor this is a plain extend.
    fn apply_extend_collapse_at_reversal(&mut self, target: usize) {
        if !self.valid {
            return;
        }
        self.close_undo_group();
        let len = self.grapheme_len();
        let target = target.min(len);
        match self.anchor {
            None => {
                self.anchor = Some(self.cursor.min(len));
                self.cursor = target;
            }
            Some(base) => {
                let base = base.min(len);
                let extent = self.cursor.min(len);
                let crosses = (base > extent && target > base) || (base < extent && target < base);
                if crosses {
                    self.cursor = base;
                    self.anchor = None;
                } else {
                    self.cursor = target;
                }
            }
        }
    }

    /// Extends the selection to the next word boundary, collapsing
    /// at the anchor on reversal (Flutter
    /// `ExtendSelectionToNextWordBoundaryOrCaretLocationIntent`,
    /// macOS Shift+Alt+Left/Right,
    /// `default_text_editing_shortcuts.dart:657-660`).
    pub fn extend_to_word_boundary_collapse_at_reversal(&mut self, forward: bool) {
        if !self.valid {
            return;
        }
        let target_byte = if forward {
            next_word_boundary(&self.value, self.byte_index())
        } else {
            prev_word_boundary(&self.value, self.byte_index())
        };
        let target = self.grapheme_index_of_byte(target_byte);
        self.apply_extend_collapse_at_reversal(target);
    }

    /// Extends the selection to the next paragraph boundary,
    /// collapsing at the anchor on reversal (Flutter
    /// `ExtendSelectionToNextParagraphBoundaryOrCaretLocationIntent`,
    /// macOS Shift+Alt+Up/Down,
    /// `default_text_editing_shortcuts.dart:661-664`).
    pub fn extend_to_paragraph_boundary_collapse_at_reversal(&mut self, forward: bool) {
        if !self.valid {
            return;
        }
        let target_byte = if forward {
            next_paragraph_boundary(&self.value, self.byte_index())
        } else {
            prev_paragraph_boundary(&self.value, self.byte_index())
        };
        let target = self.grapheme_index_of_byte(target_byte);
        self.apply_extend_collapse_at_reversal(target);
    }

    /// Extends the selection to the document boundary, collapsing at the
    /// anchor on reversal.
    ///
    /// The secure (obscured) form of
    /// [`TextEditCore::extend_to_word_boundary_collapse_at_reversal`]: a
    /// masked field's word boundary is the document edge
    /// (`editable_text.dart:5572-5573`), so secure wrappers route their
    /// word-collapse extend here.
    pub fn extend_to_document_boundary_collapse_at_reversal(&mut self, forward: bool) {
        if !self.valid {
            return;
        }
        let target = if forward { self.grapheme_len() } else { 0 };
        self.apply_extend_collapse_at_reversal(target);
    }
}
