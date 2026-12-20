//! Cursor/selection movement methods for [`Md3TextFieldState`], split
//! from `text_state` for the file-size limit.

use super::text_state::{Md3TextFieldState, apply_core_movement_in};
use bevy_ui_foundation::{TextAffinity, TextEditCore, TextSelectionPolicy};

impl Md3TextFieldState {
    /// Returns the caret's stored affinity (found-text WP-7/T13):
    /// the backing core's visual-side state, set by layout-aware
    /// moves and preserved by logical edits.
    #[must_use]
    pub const fn caret_affinity(&self) -> TextAffinity {
        self.core.affinity()
    }

    /// Places the caret at grapheme `grapheme` with `affinity` and
    /// clears the selection (found-text WP-6/T14+TXT-12): the
    /// headless pointer-press placement routes here, so a hit at a
    /// soft-wrap boundary lands upstream on the preceding line.
    pub fn set_cursor_grapheme_with_affinity(&mut self, grapheme: usize, affinity: TextAffinity) {
        self.sync_core_from_fields();
        self.core.set_cursor_with_affinity(grapheme, affinity);
        self.sync_fields_from_core();
    }

    /// Extends the selection from its anchor (or the caret when no
    /// anchor is set) to grapheme `grapheme`, stamping `affinity` on
    /// the caret in the same step (found-text WP-6/T14): the headless
    /// pointer-drag placement routes here.
    pub fn extend_selection_to_grapheme(&mut self, grapheme: usize, affinity: TextAffinity) {
        self.sync_core_from_fields();
        let anchor = self.core.anchor().unwrap_or_else(|| self.core.cursor());
        self.core
            .set_selection_with_affinity(anchor, grapheme, affinity);
        self.sync_fields_from_core();
    }

    /// Selects the word around grapheme `grapheme_idx` (double-press
    /// placement, found-text WP-6/T14; Flutter
    /// `widgets/text_selection.dart:2958-2970`). Obscured fields
    /// select the whole value (the core's secure semantics).
    pub fn select_word_at(&mut self, grapheme_idx: usize) {
        self.sync_core_from_fields();
        self.core.select_word_at(grapheme_idx, self.obscure_text);
        self.sync_fields_from_core();
    }

    /// Selects the paragraph around grapheme `grapheme_idx`
    /// (triple-press placement, found-text WP-6/T14; Flutter
    /// `widgets/text_selection.dart:3083`). Obscured fields select
    /// the whole value (the core's secure semantics).
    pub fn select_paragraph_at(&mut self, grapheme_idx: usize) {
        self.sync_core_from_fields();
        self.core
            .select_paragraph_at(grapheme_idx, self.obscure_text);
        self.sync_fields_from_core();
    }

    /// Moves the cursor one grapheme cluster to the left, or collapses a
    /// selection to its start.
    pub fn move_cursor_left(&mut self) {
        self.move_with(TextEditCore::move_left);
    }

    /// Moves the cursor one grapheme cluster to the right, or collapses a
    /// selection to its end.
    pub fn move_cursor_right(&mut self) {
        self.move_with(TextEditCore::move_right);
    }

    /// Moves the cursor to the start of the value.
    pub fn move_cursor_home(&mut self) {
        self.move_with(TextEditCore::move_home);
    }

    /// Moves the cursor to the end of the value.
    pub fn move_cursor_end(&mut self) {
        self.move_with(TextEditCore::move_end);
    }

    /// Moves the cursor to the previous word boundary.
    ///
    /// This is Flutter's `Control+ArrowLeft` / `Meta+ArrowLeft`
    /// (`ExtendSelectionToNextWordBoundaryIntent(collapseSelection: true)`,
    /// `default_text_editing_shortcuts.dart:250-256`). A selection collapses to
    /// the boundary before its extent, exactly like Flutter's
    /// `_UpdateTextSelectionAction`.
    pub fn move_cursor_word_left(&mut self) {
        // WP-26-3/TXT-26: obscured word moves ride the document
        // boundary (`editable_text.dart:5572-5573`), never the
        // mask's cleartext word structure.
        if self.obscure_text {
            self.move_with(|core| core.move_word_left_secure(false));
        } else {
            self.move_with(|core| core.move_word_left(false));
        }
    }

    /// Moves the cursor to the next word boundary (`Control+ArrowRight`).
    pub fn move_cursor_word_right(&mut self) {
        if self.obscure_text {
            self.move_with(|core| core.move_word_right_secure(false));
        } else {
            self.move_with(|core| core.move_word_right(false));
        }
    }

    /// Extends the selection one grapheme cluster to the left
    /// (`Shift+ArrowLeft`).
    ///
    /// The anchor stays fixed while the extent (the cursor) moves, matching
    /// Flutter's `ExtendSelectionByCharacterIntent(collapseSelection: false)`
    /// (`default_text_editing_shortcuts.dart:209-212`).
    pub fn extend_selection_left(&mut self) {
        self.move_with(TextEditCore::extend_left);
    }

    /// Extends the selection one grapheme cluster to the right
    /// (`Shift+ArrowRight`).
    pub fn extend_selection_right(&mut self) {
        self.move_with(TextEditCore::extend_right);
    }

    /// Extends the selection to the start of the value (`Shift+Home`).
    pub fn extend_selection_to_start(&mut self) {
        self.move_with(TextEditCore::extend_home);
    }

    /// Extends the selection to the end of the value (`Shift+End`).
    pub fn extend_selection_to_end(&mut self) {
        self.move_with(TextEditCore::extend_end);
    }

    /// Extends the selection to the previous word boundary
    /// (`Shift+Control+ArrowLeft`).
    pub fn extend_selection_word_left(&mut self) {
        if self.obscure_text {
            self.move_with(|core| core.move_word_left_secure(true));
        } else {
            self.move_with(|core| core.move_word_left(true));
        }
    }

    /// Extends the selection to the next word boundary
    /// (`Shift+Control+ArrowRight`).
    pub fn extend_selection_word_right(&mut self) {
        if self.obscure_text {
            self.move_with(|core| core.move_word_right_secure(true));
        } else {
            self.move_with(|core| core.move_word_right(true));
        }
    }

    /// Returns the central flag-level selection/clipboard policy for
    /// this field (found-text-input WP-3/T24): the foundation
    /// [`TextSelectionPolicy`] over (`obscure_text`, `read_only`,
    /// `!enabled`). The keyboard dispatch and the selection toolbar
    /// ask this policy instead of re-deriving Flutter's
    /// `ToolbarOptions` matrix (`editable_text.dart:960-981`).
    #[must_use]
    pub const fn selection_policy(&self) -> TextSelectionPolicy {
        TextSelectionPolicy::new(self.obscure_text, self.read_only, !self.enabled)
    }

    /// Returns `true` when copying the selection is allowed (WP-5/T10,
    /// WP-3/T24): never for obscured fields, only with a non-empty
    /// selection; read-only fields may copy.
    #[must_use]
    pub fn can_copy(&self) -> bool {
        self.selection_policy().can_copy
            && self.selected_text().is_some_and(|text| !text.is_empty())
    }

    /// Returns `true` when cutting the selection is allowed (WP-5/T10,
    /// WP-3/T24): the policy requires an editable, enabled,
    /// unobscured field with a non-empty selection.
    #[must_use]
    pub fn can_cut(&self) -> bool {
        self.selection_policy().can_cut && self.selected_text().is_some_and(|text| !text.is_empty())
    }

    /// Returns `true` when pasting is allowed (WP-5/T10, WP-3/T24):
    /// editable and enabled fields only (obscured fields may paste).
    #[must_use]
    pub const fn can_paste(&self) -> bool {
        self.selection_policy().can_paste
    }

    /// Returns `true` when select-all is allowed: false only for a
    /// read-only obscured field (WP-3/T24).
    #[must_use]
    pub const fn can_select_all(&self) -> bool {
        self.selection_policy().can_select_all
    }

    /// Returns `true` when interactive selection is allowed at all:
    /// false only for `read_only && obscure_text` (WP-3/T24).
    #[must_use]
    pub const fn can_select(&self) -> bool {
        self.selection_policy().can_select
    }

    /// Returns whether the anchored selection toolbar owns an open
    /// portal (md-inputs WP-29-1/MAT-25, WP-30-1/MAT-32): the field must
    /// be enabled, selectable, and focused — blur hides the toolbar like
    /// Flutter disposes the selection overlay (`editable_text.dart:5002-5006`)
    /// — and an explicit secondary-tap override wins over the
    /// selection-derived default.
    #[must_use]
    pub const fn selection_toolbar_open(&self) -> bool {
        if !self.enabled || !self.can_select() || !self.focused {
            return false;
        }
        match self.selection_toolbar_override {
            Some(visible) => visible,
            None => self.selection.is_some(),
        }
    }

    /// Applies one pure core movement and retires a secondary-tap
    /// toolbar override (md-inputs WP-30-1/MAT-32: keyboard/selection
    /// motion makes a stale `showToolbar()` override fall back to the
    /// selection-derived visibility).
    fn move_with(&mut self, op: impl FnOnce(&mut TextEditCore)) {
        apply_core_movement_in(
            &mut self.core,
            &mut self.value,
            &mut self.cursor,
            &mut self.selection,
            op,
        );
        self.selection_toolbar_override = None;
    }
}
