//! Pointer-driven selection placement and undo/redo for
//! [`CupertinoTextFieldState`]: caret placement under a pointer press,
//! drag extension, double-click word selection, and the history walks the
//! keyboard shortcuts and toolbar actions drive. Kept in its own module
//! so `state.rs` stays within the line budget; the persistent
//! `TextEditCore` and its pub-field mirrors live there.

use super::{CupertinoTextChanged, CupertinoTextFieldState};
use bevy::ecs::entity::Entity;
use bevy_ui_foundation::text::{
    grapheme_count, next_word_boundary, prev_word_boundary, truncate_graphemes,
};
use bevy_ui_foundation::text_edit::FormattedTextValue;
use bevy_ui_foundation::text_edit::filter::apply_text_formatters_to_value;
use bevy_ui_foundation::{
    SelectionHandleSide, TextAffinity, TextLayoutMetrics, TextSelectionPolicy,
};

impl CupertinoTextFieldState {
    /// Transposes the two grapheme clusters around the caret
    /// (macOS Ctrl+T, WP-25-6/TXT-04; Flutter
    /// `TransposeCharactersIntent`,
    /// `default_text_editing_shortcuts.dart:681-682`).
    ///
    /// See
    /// [`TextEditCore::transpose_characters`](bevy_ui_foundation::TextEditCore::transpose_characters)
    /// for the no-op contract; refused on read-only/disabled fields
    /// like [`Self::delete_to_line_break`].
    pub fn transpose_characters(&mut self, entity: Entity) -> Option<CupertinoTextChanged> {
        if self.read_only || self.disabled {
            return None;
        }
        if self.formatters.is_empty() {
            let changed = self.reconciled_core().transpose_characters();
            self.sync_fields_from_core();
            return changed.then(|| {
                self.caret_phase_ms = 0;
                self.changed(entity)
            });
        }
        // WP-27-1/TXT-04 rest: with a formatter chain the swap is
        // computed on a probe core (no history), run through the
        // same whole-value formatter helper the native pull uses
        // (`apply_text_formatters_to_value`, mirroring Flutter's
        // transpose going through `userUpdateTextEditingValue` and
        // its formatter fold, `editable_text.dart:5610-5622,
        // 4785-4792`), and applied as one undo step via
        // `set_value` — exactly the formatted insert's shape. A
        // chain that rejects the swap (formatted text back to the
        // old value) leaves value and selection untouched.
        let mut probe = self.reconciled_core().clone();
        if !probe.transpose_characters() {
            return None;
        }
        let old = self.formatted_snapshot();
        let candidate = FormattedTextValue::new(
            probe.value().to_owned(),
            probe.cursor(),
            probe.anchor(),
            old.composing,
        );
        let formatted = apply_text_formatters_to_value(&self.formatters, &old, candidate);
        let mut final_text = formatted.text.clone();
        if let Some(max) = self.max_chars {
            let keep_len = truncate_graphemes(&final_text, max).len();
            final_text.truncate(keep_len);
        }
        if final_text == old.text {
            return None;
        }
        let cursor = formatted.cursor.min(grapheme_count(&final_text));
        let anchor = formatted
            .anchor
            .map(|anchor| anchor.min(grapheme_count(&final_text)));
        let core = self.reconciled_core();
        core.set_value(final_text);
        match anchor {
            Some(anchor) => core.set_selection(anchor, cursor),
            None => core.set_cursor(cursor),
        }
        self.sync_fields_from_core();
        self.caret_phase_ms = 0;
        Some(self.changed(entity))
    }

    /// Returns the central flag-level selection/clipboard policy for
    /// this field (found-text-input WP-3/T24): the foundation
    /// [`TextSelectionPolicy`] over (`secure`, `read_only`, `disabled`).
    ///
    /// The keyboard clipboard helpers and the selection toolbar ask
    /// this policy instead of re-deriving Flutter's `ToolbarOptions`
    /// matrix (`editable_text.dart:960-981`) per branch.
    #[must_use]
    pub const fn selection_policy(&self) -> TextSelectionPolicy {
        TextSelectionPolicy::new(self.secure, self.read_only, self.disabled)
    }

    /// Returns `true` when a non-empty selection may be copied:
    /// never for secure fields; read-only fields may copy.
    #[must_use]
    pub fn can_copy(&self) -> bool {
        self.selection_policy().can_copy && self.has_selection()
    }

    /// Returns `true` when a non-empty selection may be cut.
    #[must_use]
    pub fn can_cut(&self) -> bool {
        self.selection_policy().can_cut && self.has_selection()
    }

    /// Returns `true` when clipboard text may be pasted (secure
    /// fields may paste).
    #[must_use]
    pub const fn can_paste(&self) -> bool {
        self.selection_policy().can_paste
    }

    /// Returns `true` when select-all is allowed: false only for a
    /// read-only secure field (WP-3/T24).
    #[must_use]
    pub const fn can_select_all(&self) -> bool {
        self.selection_policy().can_select_all
    }

    /// Returns `true` when interactive selection is allowed at all:
    /// false only for `read_only && secure` (WP-3/T24).
    #[must_use]
    pub const fn can_select(&self) -> bool {
        self.selection_policy().can_select
    }

    /// Whether this field presents the desktop selection chrome
    /// (WP-23-11/CUP-08): Flutter's platform switch assigns the
    /// desktop controls on Linux/macOS/Windows
    /// (`cupertino/text_field.dart:1453-1471`), whose handles are
    /// zero-size (`getHandleSize` returns `Size.zero`,
    /// `cupertino/desktop_text_selection.dart:22-27`) and whose
    /// magnifier configuration builds nothing
    /// (`_iosMagnifierConfiguration`, `text_field.dart:1455-1470`).
    #[must_use]
    pub const fn selection_is_desktop(&self) -> bool {
        self.selection_form_factor.is_desktop()
    }

    /// Whether the magnifier loupe may show for this field: the
    /// explicit [`Self::magnifier_enabled`] opt-out and the desktop
    /// form-factor gate combined (WP-23-11/CUP-08). Desktop fields
    /// never show the loupe, mirroring Flutter's platform-null
    /// magnifier builder on desktop (`text_field.dart:1453-1471`).
    #[must_use]
    pub const fn magnifier_effectively_enabled(&self) -> bool {
        self.magnifier_enabled && !self.selection_is_desktop()
    }

    /// Whether the Cupertino selection handles show for this field
    /// (WP-19-1/CUP-18).
    ///
    /// Mirrors Flutter's `_shouldShowSelectionHandles`
    /// (`cupertino/text_field.dart:1198-1224`): the field is focused and
    /// enabled, the selection is not collapsed (iOS shows no handles for a
    /// collapsed selection), and the last selection change was not
    /// keyboard-driven ([`Self::selection_from_keyboard`]). The
    /// non-empty-text branch of the Flutter rule is implied by the
    /// non-collapsed check.
    ///
    /// Desktop fields never show handles (WP-23-11/CUP-08): their Flutter
    /// controls are zero-size
    /// (`cupertino/desktop_text_selection.dart:22-27`), so the teardrop
    /// nodes stay hidden however live the selection is.
    #[must_use]
    pub fn should_show_selection_handles(&self) -> bool {
        self.focused
            && !self.disabled
            && !self.selection_is_desktop()
            && self.has_selection()
            && !self.selection_from_keyboard
    }

    /// Moves one selection endpoint to `grapheme`, stamping the caret
    /// affinity from the pointer hit (selection-handle drag, WP-19-1/CUP-18).
    ///
    /// The start handle re-anchors clamped to the current end; the end
    /// handle moves the caret clamped to the current start. Without a live
    /// selection the caret simply lands at the hit.
    ///
    /// Handles never cross in this simplified model. Flutter swaps handle
    /// roles on a cross; the clamp keeps the endpoints ordered instead
    /// (mirroring the foundation
    /// `SelectableTextState::move_selection_endpoint`).
    pub fn move_selection_endpoint_with_affinity(
        &mut self,
        side: SelectionHandleSide,
        grapheme: usize,
        affinity: TextAffinity,
    ) {
        let Some((start, end)) = self.selection_range() else {
            self.set_cursor_with_affinity(grapheme, affinity);
            return;
        };
        let core = self.reconciled_core();
        match side {
            SelectionHandleSide::Start => {
                core.set_selection_with_affinity(grapheme.min(end), end, affinity);
            }
            SelectionHandleSide::End => {
                core.set_selection_with_affinity(start, grapheme.max(start), affinity);
            }
            _ => {}
        }
        if self.core.anchor() == Some(self.core.cursor()) {
            self.core.clear_selection();
        }
        self.sync_fields_from_core();
        self.caret_phase_ms = 0;
    }

    /// Places the caret at `grapheme_idx` (clamped to the value length) and
    /// clears any selection anchor. Pointer-press placement routes here.
    pub fn set_cursor(&mut self, grapheme_idx: usize) {
        self.reconciled_core().set_cursor(grapheme_idx);
        self.sync_fields_from_core();
        self.caret_phase_ms = 0;
    }

    /// Places the caret at `grapheme_idx` and sets its affinity in the
    /// same step (found-text WP-6/TXT-12): a pointer hit at a soft-wrap
    /// boundary lands upstream, on the preceding line, instead of
    /// always painting downstream at the next line's start (Flutter
    /// `TextAffinity`, `services/text_editing.dart:18,30`).
    pub fn set_cursor_with_affinity(&mut self, grapheme_idx: usize, affinity: TextAffinity) {
        self.reconciled_core()
            .set_cursor_with_affinity(grapheme_idx, affinity);
        self.sync_fields_from_core();
        self.caret_phase_ms = 0;
    }

    /// Sets the selection by its endpoints: `anchor` is the fixed end and
    /// `focus` the caret (both grapheme indices, clamped to the value length;
    /// direction preserved exactly, including backward selections).
    ///
    /// A degenerate range (`anchor` on the caret after clamping) normalizes
    /// to no selection, matching [`Self::set_cursor`]. This is the entry
    /// point for assistive-technology `SetTextSelection` requests
    /// (found-text-input WP-9/T28) and mirrors
    /// `Md3TextFieldState::set_selection_grapheme`.
    pub fn set_selection(&mut self, anchor: usize, focus: usize) {
        self.reconciled_core().set_selection(anchor, focus);
        if self.core.anchor() == Some(self.core.cursor()) {
            self.core.clear_selection();
        }
        self.sync_fields_from_core();
        self.caret_phase_ms = 0;
    }

    /// Moves the caret to `grapheme_idx` (clamped), extending the selection:
    /// when no anchor is set the current caret becomes the anchor first, so
    /// a pointer drag that began with [`Self::set_cursor`] grows the
    /// selection from the press point. Pointer-drag selection routes here.
    pub fn extend_selection_to(&mut self, grapheme_idx: usize) {
        self.extend_selection_to_impl(grapheme_idx, None);
    }

    /// Extends the selection to `grapheme_idx`, stamping the caret's
    /// affinity from the pointer hit in the same step (found-text
    /// WP-6/TXT-12); see [`Self::extend_selection_to`].
    pub fn extend_selection_to_with_affinity(
        &mut self,
        grapheme_idx: usize,
        affinity: TextAffinity,
    ) {
        self.extend_selection_to_impl(grapheme_idx, Some(affinity));
    }

    /// Shared body of the extend-to methods: presets an anchor at the caret
    /// when none exists, steps the caret to the clamped target, and stamps
    /// `affinity` when given.
    fn extend_selection_to_impl(&mut self, grapheme_idx: usize, affinity: Option<TextAffinity>) {
        {
            let core = self.reconciled_core();
            let target = grapheme_idx.min(core.grapheme_len());
            if core.anchor().is_none() {
                // Preset the anchor at the caret with a zero-net extend pair
                // (the core has no bare anchor setter).
                if core.cursor() < core.grapheme_len() {
                    core.extend_right();
                    core.extend_left();
                } else {
                    core.extend_right();
                }
            }
            while core.cursor() < target {
                core.extend_right();
            }
            while core.cursor() > target {
                core.extend_left();
            }
            if let Some(affinity) = affinity {
                core.set_affinity(affinity);
            }
        }
        self.sync_fields_from_core();
        self.caret_phase_ms = 0;
    }

    /// Selects the word around `grapheme_idx` (double-click selection): the
    /// anchor becomes the word's start and the caret its end. A position
    /// outside any word segment (whitespace/punctuation) selects the single
    /// grapheme cluster there instead.
    pub fn select_word_at(&mut self, grapheme_idx: usize) {
        // Byte/grapheme conversions run on the persistent core (after
        // the usual reconciled sync) instead of transient clones; the
        // two scoped borrows keep the `&self.value` word-boundary scans
        // between them borrow-clean. In the synced normal path neither
        // borrow clones the value; only a diverged field set clones
        // once into the core on the first reconcile.
        let (idx, byte, len) = {
            let core = self.reconciled_core();
            let idx = grapheme_idx.min(core.grapheme_len());
            (idx, core.byte_index_of_grapheme(idx), core.grapheme_len())
        };
        let end_byte = next_word_boundary(&self.value, byte);
        let start_byte = prev_word_boundary(&self.value, end_byte);
        if end_byte > start_byte && (start_byte..end_byte).contains(&byte) {
            let (start, end) = {
                let core = self.reconciled_core();
                (
                    core.grapheme_index_of_byte(start_byte),
                    core.grapheme_index_of_byte(end_byte),
                )
            };
            // Stage anchor+caret in the pub fields; `extend_selection_to`
            // reconciles them into the persistent core and steps to `end`.
            self.selection_anchor = Some(start);
            self.cursor = start;
            self.extend_selection_to(end);
        } else if idx < len {
            self.selection_anchor = Some(idx);
            self.cursor = idx;
            self.extend_selection_to(idx + 1);
        } else {
            self.set_cursor(idx);
        }
        self.caret_phase_ms = 0;
    }

    /// Selects the paragraph around `grapheme_idx` (triple-click
    /// selection, found-text WP-3/F04): anchor at the paragraph start
    /// (after the previous line break) and caret at the next paragraph
    /// start, so a single-line field selects the whole value.
    ///
    /// Delegates to the foundation core's
    /// [`bevy_ui_foundation::TextEditCore::select_paragraph_at`]
    /// (found-text WP-6/TXT-15), which generalised this method's boundary
    /// logic.
    ///
    /// Secure fields keep the paragraph boundaries (the mask is one
    /// grapheme per cluster, so the structure does not leak), hence
    /// `obscured` is `false` here — the historical Cupertino behaviour.
    pub fn select_paragraph_at(&mut self, grapheme_idx: usize) {
        self.reconciled_core()
            .select_paragraph_at(grapheme_idx, false);
        self.sync_fields_from_core();
        self.caret_phase_ms = 0;
    }

    /// Returns the caret's stored affinity (the core's visual-side
    /// state, found-text WP-7/T13): layout-aware moves set it;
    /// logical edits preserve it.
    #[must_use]
    pub const fn caret_affinity(&self) -> TextAffinity {
        self.core.affinity()
    }

    /// Moves the caret to the adjacent visual line preserving the x
    /// column (found-text WP-7/T13; Flutter
    /// `ExtendSelectionVerticallyToAdjacentLineIntent`,
    /// `default_text_editing_shortcuts.dart:199-226`), or extends the
    /// selection there.
    ///
    /// Returns `false` without moving when `metrics` carries no lines, so
    /// the caller keeps its paragraph/document fallback.
    pub fn move_vertically_visual(
        &mut self,
        metrics: &TextLayoutMetrics,
        forward: bool,
        extend: bool,
    ) -> bool {
        let handled = self
            .reconciled_core()
            .move_vertically_visual(metrics, forward, extend);
        if handled {
            self.sync_fields_from_core();
            self.caret_phase_ms = 0;
        }
        handled
    }

    /// Moves the caret by a page of visual lines (Flutter
    /// `ExtendSelectionVerticallyToAdjacentPageIntent`); see
    /// [`Self::move_vertically_visual`].
    pub fn move_page_visual(
        &mut self,
        metrics: &TextLayoutMetrics,
        forward: bool,
        page_rows: usize,
        extend: bool,
    ) -> bool {
        let handled = self
            .reconciled_core()
            .move_page_visual(metrics, forward, page_rows, extend);
        if handled {
            self.sync_fields_from_core();
            self.caret_phase_ms = 0;
        }
        handled
    }

    /// Moves the caret to the start/end of its visual line (Flutter
    /// Home/End with `continuesAtWrap: true`); see
    /// [`Self::move_vertically_visual`]. A secure field rides the
    /// document boundary instead (WP-25-6/TXT-03 rest: the intent
    /// shares Flutter's `_linebreak()`, a `DocumentBoundary` under
    /// `obscureText`, `editable_text.dart:5574-5575`).
    pub fn move_to_visual_line_boundary(
        &mut self,
        metrics: &TextLayoutMetrics,
        forward: bool,
        extend: bool,
    ) -> bool {
        if self.secure {
            self.move_to_document_boundary(forward, extend);
            return true;
        }
        let core = self.reconciled_core();
        let handled = if forward {
            core.move_to_visual_line_end(metrics, extend)
        } else {
            core.move_to_visual_line_start(metrics, extend)
        };
        if handled {
            self.sync_fields_from_core();
            self.caret_phase_ms = 0;
        }
        handled
    }

    /// Moves the caret to the document start/end, optionally
    /// extending (the obscured `_linebreak()` target, WP-25-6).
    fn move_to_document_boundary(&mut self, forward: bool, extend: bool) {
        let core = self.reconciled_core();
        match (forward, extend) {
            (true, true) => core.extend_end(),
            (true, false) => core.move_end(),
            (false, true) => core.extend_home(),
            (false, false) => core.move_home(),
        }
        self.sync_fields_from_core();
        self.caret_phase_ms = 0;
    }

    /// Moves the caret to the leading/trailing boundary of its visual line
    /// (Flutter `ExtendSelectionToLineBreakIntent` over
    /// `LineBoundary(renderEditable)`, `editable_text.dart:5574-5575`,
    /// WP-24-1/TXT-03+05); see [`Self::move_vertically_visual`].
    ///
    /// Returns `false` without moving when `metrics` carries no lines, so
    /// the caller keeps its paragraph fallback. A secure field rides the
    /// document boundary instead (WP-25-6/TXT-03 rest) and reports handled.
    pub fn move_to_visual_line_break(
        &mut self,
        metrics: &TextLayoutMetrics,
        forward: bool,
        extend: bool,
    ) -> bool {
        if self.secure {
            self.move_to_document_boundary(forward, extend);
            return true;
        }
        let handled = self
            .reconciled_core()
            .move_to_visual_line_break(metrics, forward, extend);
        if handled {
            self.sync_fields_from_core();
            self.caret_phase_ms = 0;
        }
        handled
    }

    /// Moves the caret to the leading/trailing boundary of its
    /// visual line over an optional layout snapshot (the keyboard
    /// dispatch's `_linebreak()` entry, WP-25-6/TXT-03+05 rests):
    /// a secure field moves to the document boundary even without a
    /// snapshot, a usable snapshot drives the visual move, and
    /// anything else returns `false` so the caller keeps its
    /// paragraph fallback.
    pub fn move_to_line_break_boundary(
        &mut self,
        metrics: Option<&TextLayoutMetrics>,
        forward: bool,
        extend: bool,
    ) -> bool {
        if self.secure {
            self.move_to_document_boundary(forward, extend);
            return true;
        }
        metrics.is_some_and(|metrics| self.move_to_visual_line_break(metrics, forward, extend))
    }

    /// Expands the selection to the leading/trailing boundary of the visual
    /// line holding the nearer endpoint (Flutter
    /// `ExpandSelectionToLineBreakIntent`, macOS Shift+Cmd+Left/Right,
    /// WP-27-1/TXT-04): the selection only ever grows.
    ///
    /// Returns `false` without moving when `metrics` carries no lines, so
    /// the caller keeps its paragraph expand fallback. A secure field
    /// expands to the document boundary instead (Flutter's `_linebreak()`
    /// under `obscureText`) and reports handled.
    pub fn expand_selection_to_visual_line_break(
        &mut self,
        metrics: &TextLayoutMetrics,
        forward: bool,
    ) -> bool {
        if self.secure {
            self.reconciled_core()
                .expand_selection_to_document_boundary(forward);
            self.sync_fields_from_core();
            self.caret_phase_ms = 0;
            return true;
        }
        let handled = self
            .reconciled_core()
            .expand_selection_to_visual_line_break(metrics, forward);
        if handled {
            self.sync_fields_from_core();
            self.caret_phase_ms = 0;
        }
        handled
    }

    /// Expands the selection to the next line (paragraph) break in
    /// the given direction (the layout-free fallback of
    /// [`Self::expand_selection_to_visual_line_break`]).
    pub fn expand_selection_to_line_break(&mut self, forward: bool) {
        self.reconciled_core()
            .expand_selection_to_line_break(forward);
        self.sync_fields_from_core();
        self.caret_phase_ms = 0;
    }

    /// Expands the selection to the document boundary in the given
    /// direction (macOS Shift+Cmd+Up/Down, Shift+Home/End,
    /// WP-27-1/TXT-04).
    pub fn expand_selection_to_document_boundary(&mut self, forward: bool) {
        self.reconciled_core()
            .expand_selection_to_document_boundary(forward);
        self.sync_fields_from_core();
        self.caret_phase_ms = 0;
    }

    /// Extends to the word boundary, collapsing at the anchor on
    /// reversal (macOS Shift+Alt+Left/Right `OrCaretLocation`,
    /// WP-27-1/TXT-04). A secure field rides the document boundary
    /// (WP-26-3/TXT-26).
    pub fn extend_word_collapse_at_reversal(&mut self, forward: bool) {
        let secure = self.secure;
        let core = self.reconciled_core();
        if secure {
            core.extend_to_document_boundary_collapse_at_reversal(forward);
        } else {
            core.extend_to_word_boundary_collapse_at_reversal(forward);
        }
        self.sync_fields_from_core();
        self.caret_phase_ms = 0;
    }

    /// Extends to the paragraph boundary, collapsing at the anchor
    /// on reversal (macOS Shift+Alt+Up/Down `OrCaretLocation`,
    /// WP-27-1/TXT-04).
    pub fn extend_paragraph_collapse_at_reversal(&mut self, forward: bool) {
        self.reconciled_core()
            .extend_to_paragraph_boundary_collapse_at_reversal(forward);
        self.sync_fields_from_core();
        self.caret_phase_ms = 0;
    }

    /// Deletes from the caret to the leading/trailing boundary of its visual
    /// line (Flutter `DeleteToLineBreakIntent`, WP-24-1/TXT-05); see
    /// [`Self::delete_to_line_break`] for the paragraph form and the
    /// selection-wins contract.
    ///
    /// Returns `None` when nothing was deleted — including a snapshot that
    /// is empty or stale for this core's value, where the caller owns the
    /// paragraph fallback decision.
    ///
    /// A secure field deletes to the document boundary instead
    /// (WP-25-6/TXT-05 rest; the metrics are ignored, matching
    /// `_linebreak()`).
    pub fn delete_to_visual_line_break(
        &mut self,
        entity: Entity,
        metrics: &TextLayoutMetrics,
        forward: bool,
    ) -> Option<CupertinoTextChanged> {
        if self.read_only || self.disabled {
            return None;
        }
        if self.secure {
            let changed = self.reconciled_core().delete_to_document_boundary(forward);
            self.sync_fields_from_core();
            return changed.then(|| {
                self.caret_phase_ms = 0;
                self.changed(entity)
            });
        }
        let changed = self
            .reconciled_core()
            .delete_to_visual_line_break(metrics, forward);
        self.sync_fields_from_core();
        changed.then(|| {
            self.caret_phase_ms = 0;
            self.changed(entity)
        })
    }

    /// Returns `true` when `metrics` is a usable visual-line snapshot for
    /// this field's value (WP-25-6/TXT-05 rest): non-empty and describing
    /// the reconciled core's grapheme length.
    ///
    /// The keyboard dispatch pre-checks this before choosing the visual
    /// delete, so a stale or empty snapshot falls back to the paragraph
    /// delete, while a usable snapshot whose caret already sits on the
    /// boundary stays a no-op (never the paragraph delete) — the Md3
    /// trait's pre-check, mirrored.
    pub fn visual_line_metrics_usable(&mut self, metrics: &TextLayoutMetrics) -> bool {
        !metrics.is_empty() && metrics.grapheme_len() == self.reconciled_core().grapheme_len()
    }

    /// Deletes from the caret to the leading/trailing boundary of its visual
    /// line over an optional layout snapshot (the keyboard dispatch's
    /// `DeleteToLineBreakIntent` entry over `_linebreak()`, WP-25-6/TXT-05
    /// rests).
    ///
    /// A secure field deletes to the document boundary even without a
    /// snapshot, a usable snapshot (see [`Self::visual_line_metrics_usable`])
    /// drives the visual delete, and anything else applies the paragraph
    /// delete.
    ///
    /// Returns `None` when nothing was deleted; refused on read-only/disabled
    /// fields like [`Self::delete_to_line_break`].
    pub fn delete_to_line_break_boundary(
        &mut self,
        entity: Entity,
        metrics: Option<&TextLayoutMetrics>,
        forward: bool,
    ) -> Option<CupertinoTextChanged> {
        if self.read_only || self.disabled {
            return None;
        }
        let changed = if self.secure {
            self.reconciled_core().delete_to_document_boundary(forward)
        } else {
            match metrics {
                Some(metrics) if self.visual_line_metrics_usable(metrics) => self
                    .reconciled_core()
                    .delete_to_visual_line_break(metrics, forward),
                _ => self.reconciled_core().delete_to_line_break(forward),
            }
        };
        self.sync_fields_from_core();
        changed.then(|| {
            self.caret_phase_ms = 0;
            self.changed(entity)
        })
    }

    /// Returns `true` when [`Self::undo`] would restore a previous state.
    ///
    /// Reads the core directly without a field sync, matching the foundation
    /// `FormFieldState::can_undo`: the next mutator's `reconciled_core` sync
    /// preserves the history stacks verbatim
    /// (`sync_from_parts_preserving_history`).
    ///
    /// So the answer is the same before and after a direct pub-field write;
    /// diverged fields no longer report `false` here.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.core.can_undo()
    }

    /// Returns `true` when [`Self::redo`] would replay an undone state.
    ///
    /// See [`Self::can_undo`] for why no sync (and no diverged-field
    /// `false`) is needed for this read.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.core.can_redo()
    }

    /// Undoes the last content edit, restoring the exact pre-edit value,
    /// caret, and selection anchor; returns the change payload when a
    /// state was restored. Refused (returns `None`) while
    /// [`Self::read_only`] or [`Self::disabled`], and when the history is
    /// empty.
    pub fn undo(&mut self, entity: Entity) -> Option<CupertinoTextChanged> {
        if self.read_only || self.disabled {
            return None;
        }
        let changed = self.reconciled_core().undo();
        self.sync_fields_from_core();
        changed.then(|| {
            self.caret_phase_ms = 0;
            self.changed(entity)
        })
    }

    /// Redoes the last undone edit; see [`Self::undo`].
    pub fn redo(&mut self, entity: Entity) -> Option<CupertinoTextChanged> {
        if self.read_only || self.disabled {
            return None;
        }
        let changed = self.reconciled_core().redo();
        self.sync_fields_from_core();
        changed.then(|| {
            self.caret_phase_ms = 0;
            self.changed(entity)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::state::CupertinoTextFieldState;
    use bevy::ecs::entity::Entity;
    use bevy_ui_foundation::TextAffinity;

    /// Asserts anchor, caret, range, selected text, and `has_selection`.
    fn assert_selection(
        state: &CupertinoTextFieldState,
        anchor: Option<usize>,
        cursor: usize,
        range: Option<(usize, usize)>,
        text: &str,
    ) {
        assert_eq!(state.selection_anchor, anchor);
        assert_eq!(state.cursor, cursor);
        assert_eq!(state.selection_range(), range);
        assert_eq!(state.selected_text(), text);
        assert_eq!(state.has_selection(), range.is_some());
    }

    #[test]
    fn undo_and_redo_span_keystrokes_and_restore_the_selection() {
        let entity = Entity::PLACEHOLDER;
        let mut state = CupertinoTextFieldState::new();
        assert!(!state.can_undo() && !state.can_redo());
        assert!(state.undo(entity).is_none());

        assert!(state.insert_str(entity, "hello").is_some());
        assert!(state.can_undo());
        state.move_cursor_home();
        for _ in 0..5 {
            state.extend_cursor_right();
        }
        assert!(state.insert_str(entity, "goodbye").is_some());
        assert_eq!(state.value, "goodbye");
        assert_eq!(state.cursor, 7);

        // Undo restores the exact pre-edit state, selection included.
        assert!(state.undo(entity).is_some());
        assert_eq!(state.value, "hello");
        assert_selection(&state, Some(0), 5, Some((0, 5)), "hello");
        assert!(state.can_redo());

        assert!(state.undo(entity).is_some());
        assert_eq!(state.value, "");
        assert!(!state.can_undo());
        assert!(state.undo(entity).is_none());

        assert!(state.redo(entity).is_some());
        assert_eq!(state.value, "hello");
        assert!(state.redo(entity).is_some());
        assert_eq!(state.value, "goodbye");
        assert!(!state.can_redo());

        // A fresh edit after undo clears the redo stack.
        assert!(state.undo(entity).is_some());
        assert!(state.insert_str(entity, "x").is_some());
        assert!(!state.can_redo());

        // Read-only fields refuse history walks.
        let mut state = CupertinoTextFieldState::with_value("abc");
        assert!(state.insert_str(entity, "d").is_some());
        state.read_only = true;
        assert!(state.undo(entity).is_none());
        assert_eq!(state.value, "abcd");
    }

    #[test]
    fn external_field_write_preserves_undo_history() {
        let entity = Entity::PLACEHOLDER;
        let mut state = CupertinoTextFieldState::new();
        assert!(state.insert_str(entity, "ab").is_some());
        assert_eq!(state.value, "ab");
        let can_undo_before = state.can_undo();
        assert!(can_undo_before);
        assert!(!state.can_redo());

        // Direct pub-field writes diverge fields from the core: the
        // `&self` history reads stay stable (foundation semantics)
        // instead of reporting `false`.
        state.value = "xy".to_owned();
        state.cursor = 2;
        state.selection_anchor = None;
        assert_eq!(
            state.can_undo(),
            can_undo_before,
            "can_undo is unchanged by an external write"
        );
        assert!(!state.can_redo());

        // The insert re-bases the core preserving history: undo lands
        // on the pre-insert external state, and a second undo still
        // reaches the snapshot recorded before the first insert.
        assert!(state.insert_str(entity, "z").is_some());
        assert_eq!(state.value, "xyz");
        assert!(state.undo(entity).is_some());
        assert_eq!(state.value, "xy", "undo lands on the pre-insert state");
        assert_eq!(state.cursor, 2);
        assert!(state.can_undo(), "earlier history survived the re-base");
        assert!(state.can_redo());
        assert!(state.undo(entity).is_some());
        assert_eq!(state.value, "");
        assert!(!state.can_undo());
    }

    #[test]
    fn selected_text_resolves_diverged_fields_and_stays_masked() {
        let entity = Entity::PLACEHOLDER;
        let mut state = CupertinoTextFieldState::with_value("ab");
        assert!(state.insert_str(entity, "c").is_some());

        // Diverged fields (direct writes): `selected_text` resolves
        // against the written fields, and secure masking reports
        // bullets without ever materialising the secret.
        state.value = "e\u{301}x".to_owned();
        state.cursor = 2;
        state.selection_anchor = Some(0);
        assert_eq!(state.selected_text(), "e\u{301}x");
        assert!(state.can_undo(), "history survives diverged fields");
        state.secure = true;
        assert_eq!(state.selected_text(), "\u{2022}\u{2022}");
        state.secure = false;

        // The next mutator syncs (history preserved): backspace deletes
        // the selection, undo restores the synced external state, and
        // the second undo reaches the pre-`c` snapshot.
        assert!(state.backspace(entity).is_some());
        assert_eq!(state.value, "");
        assert!(state.undo(entity).is_some());
        assert_eq!(state.value, "e\u{301}x");
        assert_eq!(state.selection_anchor, Some(0));
        assert!(state.undo(entity).is_some());
        assert_eq!(state.value, "ab");
        assert_eq!(state.cursor, 2);
    }

    #[test]
    fn pointer_selection_helpers_place_extend_and_select_words() {
        let mut state = CupertinoTextFieldState::with_value("hello,  world!  foo");
        state.set_cursor(8);
        assert_selection(&state, None, 8, None, "");
        state.extend_selection_to(13);
        assert_selection(&state, Some(8), 13, Some((8, 13)), "world");
        // Dragging back across the anchor shrinks from the other side.
        state.extend_selection_to(5);
        assert_selection(&state, Some(8), 5, Some((5, 8)), ",  ");

        // Double-click word selection.
        state.select_word_at(9);
        assert_selection(&state, Some(8), 13, Some((8, 13)), "world");
        state.select_word_at(1);
        assert_selection(&state, Some(0), 5, Some((0, 5)), "hello");
        // Past the end clamps to a plain caret at the end.
        state.select_word_at(999);
        assert_selection(&state, None, 19, None, "");
        // Whitespace selects the single cluster under the position.
        let mut state = CupertinoTextFieldState::with_value("a b");
        state.select_word_at(1);
        assert_selection(&state, Some(1), 2, Some((1, 2)), " ");

        // Affinity-aware pointer placement (WP-6/TXT-12): a press at a
        // soft-wrap boundary lands upstream; a drag stamps the hit's
        // affinity on the selection extent.
        state.set_cursor_with_affinity(1, TextAffinity::Upstream);
        assert_selection(&state, None, 1, None, "");
        assert_eq!(state.caret_affinity(), TextAffinity::Upstream);
        state.extend_selection_to_with_affinity(3, TextAffinity::Downstream);
        assert_selection(&state, Some(1), 3, Some((1, 3)), " b");
        assert_eq!(state.caret_affinity(), TextAffinity::Downstream);
    }

    /// Found-text WP-7/T13: visual moves route through the layout
    /// snapshot (adjacent line with column preservation, Home at a
    /// soft wrap), reporting unhandled for an empty snapshot so the
    /// keyboard keeps its paragraph fallback.
    #[test]
    fn visual_moves_use_layout_metrics_snapshot() {
        use bevy_ui_foundation::{TextLayoutCluster, TextLayoutLine, TextLayoutMetrics};
        let line = |start: usize, text: &str, top: f32| {
            let clusters: Vec<TextLayoutCluster> = text
                .chars()
                .enumerate()
                .map(|(offset, ch)| TextLayoutCluster {
                    grapheme_start: start + offset,
                    grapheme_end: start + offset + 1,
                    x: bevy_ui_foundation::numeric::usize_to_f32(offset) * 10.0,
                    advance: 10.0,
                    rtl: false,
                    is_space: ch == ' ',
                })
                .collect();
            TextLayoutLine {
                grapheme_start: start,
                grapheme_end: start + text.chars().count(),
                top,
                height: 20.0,
                left: 0.0,
                hard_break: false,
                clusters,
            }
        };
        let metrics = TextLayoutMetrics::new(vec![
            line(0, "aaa ", 0.0),
            line(4, "bbb ", 20.0),
            line(8, "ccc", 40.0),
        ]);
        let mut state = CupertinoTextFieldState::with_value("aaa bbb ccc");
        state.set_cursor(2);
        assert!(state.move_vertically_visual(&metrics, true, false));
        assert_eq!((state.cursor, state.selection_anchor), (6, None));
        assert!(state.move_page_visual(&metrics, true, 1, true));
        assert_eq!((state.cursor, state.selection_anchor), (10, Some(6)));
        state.set_cursor(9);
        assert!(state.move_to_visual_line_boundary(&metrics, false, false));
        assert_eq!(state.cursor, 8, "Home stops at the visual line start");
        assert!(state.move_to_visual_line_boundary(&metrics, false, false));
        assert_eq!(
            state.cursor, 4,
            "Home at a soft-wrap start continues to the previous line"
        );
        let empty = TextLayoutMetrics::new(Vec::new());
        assert!(!state.move_vertically_visual(&empty, true, false));
        assert_eq!(state.cursor, 4, "unhandled metrics leave the caret put");
    }

    // WP-19-1/CUP-18 show rule (Flutter `text_field.dart:1198-1224`):
    // focused + enabled + non-collapsed + not keyboard-driven.
    #[test]
    fn selection_handles_show_only_for_live_pointer_selections() {
        let mut state = CupertinoTextFieldState::with_value("hello world");
        state.set_selection(2, 6);
        assert!(!state.should_show_selection_handles(), "unfocused hides");
        state.focused = true;
        assert!(state.should_show_selection_handles());
        state.selection_from_keyboard = true;
        assert!(!state.should_show_selection_handles(), "keyboard hides");
        state.selection_from_keyboard = false;
        state.disabled = true;
        assert!(!state.should_show_selection_handles(), "disabled hides");
        state.disabled = false;
        state.set_cursor(6);
        assert!(!state.should_show_selection_handles(), "collapsed hides");
    }

    // WP-19-1/CUP-18 drag semantics mirror the foundation handle
    // model: endpoints clamp at the opposite end instead of
    // crossing (Flutter swaps roles on a cross).
    #[test]
    fn move_selection_endpoint_clamps_at_the_opposite_end() {
        let mut state = CupertinoTextFieldState::with_value("hello world");
        state.set_selection(2, 6);
        state.move_selection_endpoint_with_affinity(
            bevy_ui_foundation::SelectionHandleSide::Start,
            4,
            TextAffinity::Downstream,
        );
        assert_eq!(state.selection_range(), Some((4, 6)));
        // Past the end clamps to a degenerate (cleared) selection.
        state.move_selection_endpoint_with_affinity(
            bevy_ui_foundation::SelectionHandleSide::Start,
            99,
            TextAffinity::Downstream,
        );
        assert_eq!(state.selection_range(), None);

        state.set_selection(2, 6);
        state.move_selection_endpoint_with_affinity(
            bevy_ui_foundation::SelectionHandleSide::End,
            0,
            TextAffinity::Upstream,
        );
        assert_eq!(state.selection_range(), None, "end clamps at the start");

        state.set_selection(2, 6);
        state.move_selection_endpoint_with_affinity(
            bevy_ui_foundation::SelectionHandleSide::End,
            9,
            TextAffinity::Upstream,
        );
        assert_eq!(state.selection_range(), Some((2, 9)));
        assert_eq!(state.caret_affinity(), TextAffinity::Upstream);

        // Without a live selection the caret simply lands at the hit.
        state.clear_selection();
        state.move_selection_endpoint_with_affinity(
            bevy_ui_foundation::SelectionHandleSide::End,
            3,
            TextAffinity::Downstream,
        );
        assert_eq!(state.cursor, 3);
        assert_eq!(state.selection_range(), None);
    }

    /// WP-25-6/TXT-05 rests: the boundary delete pre-checks snapshot
    /// usability — a stale snapshot falls back to the paragraph
    /// delete, a usable boundary no-op does not — and a secure field
    /// deletes to the document boundary even without a snapshot.
    #[test]
    fn line_break_boundary_delete_prechecks_snapshot_usability() {
        use bevy_ui_foundation::{TextLayoutCluster, TextLayoutLine, TextLayoutMetrics};
        let entity = Entity::PLACEHOLDER;
        let line = |start: usize, text: &str, top: f32| {
            let clusters: Vec<TextLayoutCluster> = text
                .chars()
                .enumerate()
                .map(|(offset, _ch)| TextLayoutCluster {
                    grapheme_start: start + offset,
                    grapheme_end: start + offset + 1,
                    x: bevy_ui_foundation::numeric::usize_to_f32(offset) * 10.0,
                    advance: 10.0,
                    rtl: false,
                    is_space: false,
                })
                .collect();
            TextLayoutLine {
                grapheme_start: start,
                grapheme_end: start + text.chars().count(),
                top,
                height: 20.0,
                left: 0.0,
                hard_break: false,
                clusters,
            }
        };
        // Soft-wrapped single paragraph over 7 graphemes.
        let fresh = TextLayoutMetrics::new(vec![line(0, "aaa ", 0.0), line(4, "bbb", 20.0)]);

        // Usable snapshot, caret on the visual boundary: a no-op that
        // must NOT fall through to the paragraph delete (which would
        // remove "aaa ").
        let mut state = CupertinoTextFieldState::with_value("aaa bbb");
        state.set_cursor(4);
        assert!(state.visual_line_metrics_usable(&fresh));
        assert!(
            state
                .delete_to_line_break_boundary(entity, Some(&fresh), false)
                .is_none(),
            "caret on the boundary deletes nothing"
        );
        assert_eq!(state.value, "aaa bbb", "no paragraph fall-through");

        // Stale snapshot (describes 99 graphemes): the usability
        // pre-check routes to the paragraph delete.
        let outdated = TextLayoutMetrics::new(vec![line(0, &"x".repeat(99), 0.0)]);
        let mut state = CupertinoTextFieldState::with_value("aaa bbb");
        state.set_cursor(4);
        assert!(!state.visual_line_metrics_usable(&outdated));
        assert!(
            state
                .delete_to_line_break_boundary(entity, Some(&outdated), false)
                .is_some(),
            "stale metrics fall back to the paragraph delete"
        );
        assert_eq!(state.value, "bbb");

        // Secure field without any snapshot: document-boundary delete.
        let mut state = CupertinoTextFieldState::with_value("aa\nbb");
        state.secure = true;
        state.set_cursor(4);
        assert!(
            state
                .delete_to_line_break_boundary(entity, None, false)
                .is_some()
        );
        assert_eq!(state.value, "b", "secure delete runs to the document start");
        assert_eq!(state.cursor, 0);
    }

    #[test]
    fn secure_selected_text_masks_and_autocorrect_defaults() {
        let mut state = CupertinoTextFieldState::with_value("secret");
        assert!(state.autocorrect && state.autocorrect_enabled());
        assert!(state.dictation && state.dictation_enabled());
        state.select_all();
        assert_eq!(state.selected_text(), "secret");
        state.secure = true;
        assert_eq!(state.selected_text(), "\u{2022}".repeat(6));
        assert!(!state.autocorrect_enabled());
        assert!(state.autocorrect, "the flag itself is untouched");
        state.autocorrect = false;
        state.secure = false;
        assert!(!state.autocorrect_enabled());
    }
}
