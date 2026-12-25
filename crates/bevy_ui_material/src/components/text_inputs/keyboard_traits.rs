//! Shared edit-operation traits of the Md3 text field and search
//! states.
//!
//! Extracted from `keyboard.rs` for the line limit (found-text WP-7).
//!
//! Both states expose the same Flutter editing vocabulary over one
//! persistent [`TextEditCore`](bevy_ui_foundation::TextEditCore). The
//! blanket [`TextEditState`] implementation drives the generic
//! operations (including the WP-7 visual-line moves) directly on the
//! core, bracketed by each state's pub-field syncs.
//!
//! State-specific operations (formatter pipeline, limit rejection,
//! newline rules) forward to [`TextEditCoreAccess`].

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Query;
use bevy::input::keyboard::KeyCode;
use bevy_ui_foundation::{
    FocusKeyFrameState, TextEditCore, TextLayoutMetrics, TextSelectionPolicy, self_and_ancestors,
};

use crate::core::events::{Md3TextChanged, Md3TextSubmitted};
use crate::core::states::Md3Disabled;

use super::markers::Md3NativeTextInput;
use super::search_state::Md3SearchState;
use super::text_state::Md3TextFieldState;

/// The edit operations shared by a text field and a search query.
///
/// Both states expose the same Flutter editing vocabulary (navigation,
/// selection, insertion, deletion, undo/redo, submit); the trait lets one
/// keyboard handler drive either state, with search-specific keys layered
/// on top by [`handle_search_key`].
pub(super) trait TextEditState {
    /// Whether user edits are blocked (navigation/selection still allowed).
    fn edit_read_only(&self) -> bool;
    /// Whether the field is disabled at the state level (navigation
    /// and selection still follow [`Self::edit_selection_policy`];
    /// the `Md3Disabled` component gates dispatch separately).
    fn edit_disabled(&self) -> bool {
        false
    }
    /// The central flag-level selection/clipboard policy
    /// (found-text-input WP-3/T24): copy/cut/paste/select-all gates in
    /// the keyboard dispatch all ask this instead of re-deriving
    /// Flutter's `ToolbarOptions` matrix per branch.
    fn edit_selection_policy(&self) -> TextSelectionPolicy {
        TextSelectionPolicy::new(
            self.edit_obscured(),
            self.edit_read_only(),
            self.edit_disabled(),
        )
    }
    /// Deletes the selection or the cluster before the cursor,
    /// timed for the 500 ms undo window (WP-27-1/TXT-07).
    fn edit_backspace_at(&mut self, entity: Entity, now_ms: u64) -> Option<Md3TextChanged>;
    /// Deletes the selection or the cluster after the cursor, timed.
    fn edit_delete_forward_at(&mut self, entity: Entity, now_ms: u64) -> Option<Md3TextChanged>;
    /// Inserts text at the cursor (replacing any selection), timed.
    fn edit_insert_str_at(
        &mut self,
        entity: Entity,
        text: &str,
        now_ms: u64,
    ) -> Option<Md3TextChanged>;
    /// Whether the host opted into visual Left/Right swap under
    /// RTL (WP-27-1/TXT-06); default logical arrows.
    fn edit_visual_arrow_swap(&self) -> bool {
        false
    }
    /// Blink/value signature for the explicit scroll hold (see
    /// [`TextEditCoreAccess::op_scroll_signature`]).
    fn edit_scroll_signature(&self) -> u64 {
        0
    }
    /// Restores the previous value; see the state docs.
    fn edit_undo(&mut self, entity: Entity) -> Option<Md3TextChanged>;
    /// Replays the most recently undone edit.
    fn edit_redo(&mut self, entity: Entity) -> Option<Md3TextChanged>;
    /// Selects the whole value.
    fn edit_select_all(&mut self);
    /// The currently selected text, if any.
    fn edit_selected_text(&self) -> Option<&str>;
    /// Moves the cursor one grapheme cluster left (collapsing selection).
    fn edit_move_cursor_left(&mut self);
    /// Moves the cursor one grapheme cluster right (collapsing selection).
    fn edit_move_cursor_right(&mut self);
    /// Moves the cursor to the start of the value.
    fn edit_move_cursor_home(&mut self);
    /// Moves the cursor to the end of the value.
    fn edit_move_cursor_end(&mut self);
    /// Moves the cursor to the previous word boundary.
    fn edit_move_cursor_word_left(&mut self);
    /// Moves the cursor to the next word boundary.
    fn edit_move_cursor_word_right(&mut self);
    /// Extends the selection one grapheme cluster left.
    fn edit_extend_selection_left(&mut self);
    /// Extends the selection one grapheme cluster right.
    fn edit_extend_selection_right(&mut self);
    /// Extends the selection to the start of the value.
    fn edit_extend_selection_to_start(&mut self);
    /// Extends the selection to the end of the value.
    fn edit_extend_selection_to_end(&mut self);
    /// Extends the selection to the previous word boundary.
    fn edit_extend_selection_word_left(&mut self);
    /// Extends the selection to the next word boundary.
    fn edit_extend_selection_word_right(&mut self);
    /// Builds the submit payload for the current value.
    fn edit_submit(&mut self, entity: Entity) -> Md3TextSubmitted;
    /// Whether the value is obscured (WP-5/T8): copy/cut are refused.
    fn edit_obscured(&self) -> bool {
        false
    }
    /// Whether line breaks may be inserted (WP-5/T8, multiline only).
    fn edit_allows_newline(&self) -> bool {
        false
    }
    /// Whether Enter inserts a newline instead of submitting (WP-5/T8).
    fn edit_enter_inserts_newline(&self) -> bool {
        false
    }
    /// Deletes to the previous/next word boundary (found-text WP-2);
    /// obscured fields delete to the document boundary instead
    /// (WP-26-3/TXT-26).
    fn edit_delete_to_word_boundary(
        &mut self,
        entity: Entity,
        forward: bool,
    ) -> Option<Md3TextChanged>;
    /// Deletes to the previous/next line break (found-text WP-2).
    fn edit_delete_to_line_break(
        &mut self,
        entity: Entity,
        forward: bool,
    ) -> Option<Md3TextChanged>;
    /// Deletes to the previous/next visual-line boundary
    /// (`LineBoundary`, WP-24-1/TXT-05); without a usable layout
    /// snapshot the paragraph-break delete above applies. Obscured
    /// fields delete to the document boundary (WP-25-6/TXT-05 rest).
    fn edit_delete_to_visual_line_break(
        &mut self,
        entity: Entity,
        metrics: Option<&TextLayoutMetrics>,
        forward: bool,
    ) -> Option<Md3TextChanged>;
    /// Moves to the previous/next line break, optionally extending (WP-2).
    fn edit_move_to_line_break(&mut self, forward: bool, extend: bool);
    /// Transposes the two clusters around the caret (macOS Ctrl+T,
    /// WP-25-6/TXT-04) through the state's edit pipeline
    /// (WP-27-1/TXT-04 rest: the field routes through `finish_edit`
    /// so formatters judge the swap); see
    /// [`TextEditCore::transpose_characters`](bevy_ui_foundation::TextEditCore::transpose_characters).
    fn edit_transpose_characters(&mut self, entity: Entity) -> Option<Md3TextChanged>;
    /// Expands the selection to the visual line break in the given
    /// direction (macOS Shift+Cmd+Left/Right, WP-27-1/TXT-04);
    /// without a usable snapshot the paragraph expand applies.
    /// Obscured fields expand to the document boundary (Flutter's
    /// `_linebreak()` under `obscureText`).
    fn edit_expand_selection_to_visual_line_break(
        &mut self,
        metrics: Option<&TextLayoutMetrics>,
        forward: bool,
    );
    /// Expands the selection to the document boundary (macOS
    /// Shift+Cmd+Up/Down, Shift+Home/End, WP-27-1/TXT-04).
    fn edit_expand_selection_to_document_boundary(&mut self, forward: bool);
    /// Extends to the word boundary, collapsing at the anchor on
    /// reversal (macOS Shift+Alt+Left/Right, WP-27-1/TXT-04);
    /// obscured fields ride the document boundary.
    fn edit_extend_word_collapse_at_reversal(&mut self, forward: bool);
    /// Extends to the paragraph boundary, collapsing at the anchor
    /// on reversal (macOS Shift+Alt+Up/Down, WP-27-1/TXT-04).
    fn edit_extend_paragraph_collapse_at_reversal(&mut self, forward: bool);
    /// Moves to the previous/next visual-line boundary.
    ///
    /// This is `LineBoundary` (WP-24-1/TXT-03 Alt+arrows), optionally
    /// extending; without a layout snapshot the paragraph-break move above
    /// applies.
    ///
    /// Obscured fields move to the document boundary instead
    /// (WP-25-6/TXT-03 rest: Flutter's `_linebreak()` is
    /// `DocumentBoundary` under `obscureText`,
    /// `editable_text.dart:5574-5575`).
    fn edit_move_to_visual_line_break(
        &mut self,
        metrics: Option<&TextLayoutMetrics>,
        forward: bool,
        extend: bool,
    );
    /// Display text whose grapheme indices align with the value for
    /// layout-metric snapshots (found-text WP-7/T13); `None` while
    /// composing or when the state has no display form.
    fn edit_metrics_text(&self) -> Option<String>;
    /// Moves to the adjacent visual line (`page_rows: None`) or by a
    /// page of visual lines (`Some(rows)`) preserving the column,
    /// optionally extending (WP-7/T13). Without metrics the former
    /// document-boundary fallback applies.
    fn edit_move_vertically(
        &mut self,
        metrics: Option<&TextLayoutMetrics>,
        forward: bool,
        page_rows: Option<usize>,
        extend: bool,
    );
    /// Moves to the start/end of the visual line (WP-7/T13, Home/End
    /// with `continuesAtWrap`); without metrics the paragraph-break
    /// move applies.
    fn edit_move_to_visual_line_boundary(
        &mut self,
        metrics: Option<&TextLayoutMetrics>,
        forward: bool,
        extend: bool,
    );
}

/// Primitive editing-core access shared by both text states.
///
/// Each state owns one persistent [`TextEditCore`] and re-syncs it from
/// its pub byte-offset fields around every operation (`sync_before` /
/// `sync_after`).
///
/// The `op_*` methods forward the operations whose semantics are
/// state-specific (formatter pipeline and limit rejection on the text
/// field, newline stripping and suggestion-highlight resets on the search
/// state); the remaining cursor/selection movements are pure core
/// operations and are implemented once, generically, by the blanket
/// [`TextEditState`] impl below.
///
/// [`Self::on_cursor_moved`] is the search state's suggestion-highlight
/// reset hook (a no-op for the text field).
pub(super) trait TextEditCoreAccess {
    /// The state's persistent editing core.
    fn core_mut(&mut self) -> &mut TextEditCore;
    /// Re-syncs the core from the pub fields before an operation.
    fn sync_before(&mut self);
    /// Writes the core back into the pub fields after an operation.
    fn sync_after(&mut self);
    /// Runs after a cursor/selection movement (search resets its
    /// highlighted suggestion here).
    fn on_cursor_moved(&mut self) {}
    /// Whether user edits are blocked (navigation still allowed).
    fn op_read_only(&self) -> bool;
    /// Whether the field is disabled at the state level.
    fn op_disabled(&self) -> bool {
        false
    }
    /// Deletes the selection or the cluster before the cursor.
    fn op_backspace(&mut self, entity: Entity) -> Option<Md3TextChanged>;
    /// Timed backspace; defaults to the timeless plain form.
    fn op_backspace_at(&mut self, entity: Entity, now_ms: u64) -> Option<Md3TextChanged> {
        let _ = now_ms;
        self.op_backspace(entity)
    }
    /// Deletes the selection or the cluster after the cursor.
    fn op_delete_forward(&mut self, entity: Entity) -> Option<Md3TextChanged>;
    /// Timed forward-delete; defaults to the timeless plain form.
    fn op_delete_forward_at(&mut self, entity: Entity, now_ms: u64) -> Option<Md3TextChanged> {
        let _ = now_ms;
        self.op_delete_forward(entity)
    }
    /// Inserts text at the cursor, replacing any selection.
    fn op_insert_str(&mut self, entity: Entity, text: &str) -> Option<Md3TextChanged>;
    /// Timed insert; defaults to the timeless plain form.
    fn op_insert_str_at(
        &mut self,
        entity: Entity,
        text: &str,
        now_ms: u64,
    ) -> Option<Md3TextChanged> {
        let _ = now_ms;
        self.op_insert_str(entity, text)
    }
    /// Whether Left/Right swap under RTL (explicit host flag,
    /// WP-27-1/TXT-06); default logical.
    fn op_visual_arrow_swap(&self) -> bool {
        false
    }
    /// Blink/value signature of the current state, latched by an
    /// explicit macOS scroll hold (WP-27-1/TXT-04); `0` when the
    /// state cannot produce one (the hold then never matches and
    /// the caret reveal simply resumes).
    fn op_scroll_signature(&self) -> u64 {
        0
    }
    /// Transposes through this state's edit pipeline; the default
    /// is the bare core op (search, which has no formatter
    /// pipeline), while the text field overrides it to route
    /// through `finish_edit` (WP-27-1/TXT-04 rest).
    fn op_transpose_characters(&mut self, entity: Entity) -> Option<Md3TextChanged> {
        self.sync_before();
        let changed = self.core_mut().transpose_characters();
        self.sync_after();
        self.on_cursor_moved();
        changed.then(|| self.op_changed_event(entity))
    }
    /// Restores the previous value; see the state docs.
    fn op_undo(&mut self, entity: Entity) -> Option<Md3TextChanged>;
    /// Replays the most recently undone edit.
    fn op_redo(&mut self, entity: Entity) -> Option<Md3TextChanged>;
    /// The currently selected text, if any.
    fn op_selected_text(&self) -> Option<&str>;
    /// Builds the submit payload for the current value.
    fn op_submit(&mut self, entity: Entity) -> Md3TextSubmitted;
    /// Whether the value is obscured (WP-5/T8).
    fn op_obscured(&self) -> bool {
        false
    }
    /// Whether line breaks may be inserted (WP-5/T8).
    fn op_allows_newline(&self) -> bool {
        false
    }
    /// Whether Enter inserts a newline instead of submitting (WP-5/T8).
    fn op_enter_inserts_newline(&self) -> bool {
        false
    }
    /// Builds the change payload for a core-level deletion (WP-2).
    fn op_changed_event(&self, entity: Entity) -> Md3TextChanged;
    /// Display text aligned with the value for layout snapshots
    /// (WP-7/T13); `None` while composing.
    fn op_metrics_text(&self) -> Option<String> {
        None
    }
}

impl TextEditCoreAccess for Md3TextFieldState {
    fn core_mut(&mut self) -> &mut TextEditCore {
        &mut self.core
    }
    fn sync_before(&mut self) {
        self.sync_core_from_fields();
    }
    fn sync_after(&mut self) {
        self.sync_fields_from_core();
    }
    fn op_read_only(&self) -> bool {
        self.read_only
    }
    fn op_disabled(&self) -> bool {
        !self.enabled
    }
    fn op_backspace(&mut self, entity: Entity) -> Option<Md3TextChanged> {
        Self::backspace(self, entity)
    }
    fn op_backspace_at(&mut self, entity: Entity, now_ms: u64) -> Option<Md3TextChanged> {
        Self::backspace_at(self, entity, now_ms)
    }
    fn op_delete_forward(&mut self, entity: Entity) -> Option<Md3TextChanged> {
        Self::delete_forward(self, entity)
    }
    fn op_delete_forward_at(&mut self, entity: Entity, now_ms: u64) -> Option<Md3TextChanged> {
        Self::delete_forward_at(self, entity, now_ms)
    }
    fn op_insert_str(&mut self, entity: Entity, text: &str) -> Option<Md3TextChanged> {
        Self::insert_str(self, entity, text)
    }
    fn op_insert_str_at(
        &mut self,
        entity: Entity,
        text: &str,
        now_ms: u64,
    ) -> Option<Md3TextChanged> {
        Self::insert_str_at(self, entity, text, now_ms)
    }
    fn op_visual_arrow_swap(&self) -> bool {
        self.visual_arrow_swap
    }
    fn op_scroll_signature(&self) -> u64 {
        super::caret_paint::blink_signature(
            &self.value,
            self.cursor,
            self.selection,
            self.ime_preedit.as_deref(),
        )
    }
    fn op_transpose_characters(&mut self, entity: Entity) -> Option<Md3TextChanged> {
        // WP-27-1/TXT-04 rest: the field's inherent transpose runs
        // the swap through `finish_edit` (formatter pipeline).
        Self::transpose_characters(self, entity)
    }
    fn op_undo(&mut self, entity: Entity) -> Option<Md3TextChanged> {
        Self::undo(self, entity)
    }
    fn op_redo(&mut self, entity: Entity) -> Option<Md3TextChanged> {
        Self::redo(self, entity)
    }
    fn op_selected_text(&self) -> Option<&str> {
        Self::selected_text(self)
    }
    fn op_submit(&mut self, entity: Entity) -> Md3TextSubmitted {
        Self::submit(self, entity)
    }
    fn op_changed_event(&self, entity: Entity) -> Md3TextChanged {
        self.changed_event(entity)
    }
    fn op_metrics_text(&self) -> Option<String> {
        self.ime_preedit.is_none().then(|| self.display_text())
    }
    fn op_obscured(&self) -> bool {
        self.obscure_text
    }
    fn op_allows_newline(&self) -> bool {
        // md-inputs WP-1/T03 + WP-23-13/MAT-04: effective multiline is
        // `max_lines > 1`, an explicit multiline hint, or `expands`
        // (Flutter infers the type from `maxLines`,
        // `editable_text.dart:2285-2290`).
        self.effective_multiline()
    }
    fn op_enter_inserts_newline(&self) -> bool {
        self.enter_inserts_newline()
    }
}

impl TextEditCoreAccess for Md3SearchState {
    fn core_mut(&mut self) -> &mut TextEditCore {
        &mut self.core
    }
    fn sync_before(&mut self) {
        self.sync_core_from_fields();
    }
    fn sync_after(&mut self) {
        self.sync_fields_from_core();
    }
    fn on_cursor_moved(&mut self) {
        self.selected_index = None;
    }
    fn op_read_only(&self) -> bool {
        self.read_only
    }
    fn op_backspace(&mut self, entity: Entity) -> Option<Md3TextChanged> {
        Self::backspace(self, entity)
    }
    fn op_backspace_at(&mut self, entity: Entity, now_ms: u64) -> Option<Md3TextChanged> {
        Self::backspace_at(self, entity, now_ms)
    }
    fn op_delete_forward(&mut self, entity: Entity) -> Option<Md3TextChanged> {
        Self::delete_forward(self, entity)
    }
    fn op_delete_forward_at(&mut self, entity: Entity, now_ms: u64) -> Option<Md3TextChanged> {
        Self::delete_forward_at(self, entity, now_ms)
    }
    fn op_insert_str(&mut self, entity: Entity, text: &str) -> Option<Md3TextChanged> {
        Self::insert_str(self, entity, text)
    }
    fn op_insert_str_at(
        &mut self,
        entity: Entity,
        text: &str,
        now_ms: u64,
    ) -> Option<Md3TextChanged> {
        Self::insert_str_at(self, entity, text, now_ms)
    }
    fn op_visual_arrow_swap(&self) -> bool {
        self.visual_arrow_swap
    }
    fn op_scroll_signature(&self) -> u64 {
        super::caret_paint::blink_signature(
            &self.query,
            self.cursor,
            self.selection,
            self.ime_preedit.as_deref(),
        )
    }
    fn op_undo(&mut self, entity: Entity) -> Option<Md3TextChanged> {
        Self::undo(self, entity)
    }
    fn op_redo(&mut self, entity: Entity) -> Option<Md3TextChanged> {
        Self::redo(self, entity)
    }
    fn op_selected_text(&self) -> Option<&str> {
        Self::selected_text(self)
    }
    fn op_submit(&mut self, entity: Entity) -> Md3TextSubmitted {
        Self::submit(self, entity)
    }
    fn op_changed_event(&self, entity: Entity) -> Md3TextChanged {
        self.changed_event(entity)
    }
    fn op_metrics_text(&self) -> Option<String> {
        self.ime_preedit.is_none().then(|| self.display_text())
    }
}

/// The one generic [`TextEditState`] implementation.
///
/// State-specific operations forward to [`TextEditCoreAccess::op_*`],
/// while select-all and every cursor/selection movement run directly on
/// the persistent core, bracketed by the state's field syncs.
///
/// Search movements reset the highlighted suggestion through
/// [`TextEditCoreAccess::on_cursor_moved`]; select-all deliberately does
/// not, matching the search state's inherent methods.
impl<T: TextEditCoreAccess> TextEditState for T {
    fn edit_read_only(&self) -> bool {
        self.op_read_only()
    }
    fn edit_disabled(&self) -> bool {
        self.op_disabled()
    }
    fn edit_backspace_at(&mut self, entity: Entity, now_ms: u64) -> Option<Md3TextChanged> {
        self.op_backspace_at(entity, now_ms)
    }
    fn edit_delete_forward_at(&mut self, entity: Entity, now_ms: u64) -> Option<Md3TextChanged> {
        self.op_delete_forward_at(entity, now_ms)
    }
    fn edit_insert_str_at(
        &mut self,
        entity: Entity,
        text: &str,
        now_ms: u64,
    ) -> Option<Md3TextChanged> {
        self.op_insert_str_at(entity, text, now_ms)
    }
    fn edit_visual_arrow_swap(&self) -> bool {
        self.op_visual_arrow_swap()
    }
    fn edit_scroll_signature(&self) -> u64 {
        self.op_scroll_signature()
    }
    fn edit_undo(&mut self, entity: Entity) -> Option<Md3TextChanged> {
        self.op_undo(entity)
    }
    fn edit_redo(&mut self, entity: Entity) -> Option<Md3TextChanged> {
        self.op_redo(entity)
    }
    fn edit_select_all(&mut self) {
        self.sync_before();
        self.core_mut().select_all();
        self.sync_after();
    }
    fn edit_selected_text(&self) -> Option<&str> {
        self.op_selected_text()
    }
    fn edit_move_cursor_left(&mut self) {
        self.sync_before();
        self.core_mut().move_left();
        self.sync_after();
        self.on_cursor_moved();
    }
    fn edit_move_cursor_right(&mut self) {
        self.sync_before();
        self.core_mut().move_right();
        self.sync_after();
        self.on_cursor_moved();
    }
    fn edit_move_cursor_home(&mut self) {
        self.sync_before();
        self.core_mut().move_home();
        self.sync_after();
        self.on_cursor_moved();
    }
    fn edit_move_cursor_end(&mut self) {
        self.sync_before();
        self.core_mut().move_end();
        self.sync_after();
        self.on_cursor_moved();
    }
    fn edit_move_cursor_word_left(&mut self) {
        self.sync_before();
        // WP-26-3/TXT-26: an obscured field's `_nextWordBoundary()`
        // is the document boundary (`editable_text.dart:5572-5573`);
        // the caret must never reveal the secret's word edges.
        if self.edit_obscured() {
            self.core_mut().move_word_left_secure(false);
        } else {
            self.core_mut().move_word_left(false);
        }
        self.sync_after();
        self.on_cursor_moved();
    }
    fn edit_move_cursor_word_right(&mut self) {
        self.sync_before();
        if self.edit_obscured() {
            self.core_mut().move_word_right_secure(false);
        } else {
            self.core_mut().move_word_right(false);
        }
        self.sync_after();
        self.on_cursor_moved();
    }
    fn edit_extend_selection_left(&mut self) {
        self.sync_before();
        self.core_mut().extend_left();
        self.sync_after();
        self.on_cursor_moved();
    }
    fn edit_extend_selection_right(&mut self) {
        self.sync_before();
        self.core_mut().extend_right();
        self.sync_after();
        self.on_cursor_moved();
    }
    fn edit_extend_selection_to_start(&mut self) {
        self.sync_before();
        self.core_mut().extend_home();
        self.sync_after();
        self.on_cursor_moved();
    }
    fn edit_extend_selection_to_end(&mut self) {
        self.sync_before();
        self.core_mut().extend_end();
        self.sync_after();
        self.on_cursor_moved();
    }
    fn edit_extend_selection_word_left(&mut self) {
        self.sync_before();
        if self.edit_obscured() {
            self.core_mut().move_word_left_secure(true);
        } else {
            self.core_mut().move_word_left(true);
        }
        self.sync_after();
        self.on_cursor_moved();
    }
    fn edit_extend_selection_word_right(&mut self) {
        self.sync_before();
        if self.edit_obscured() {
            self.core_mut().move_word_right_secure(true);
        } else {
            self.core_mut().move_word_right(true);
        }
        self.sync_after();
        self.on_cursor_moved();
    }
    fn edit_submit(&mut self, entity: Entity) -> Md3TextSubmitted {
        self.op_submit(entity)
    }
    fn edit_obscured(&self) -> bool {
        self.op_obscured()
    }
    fn edit_allows_newline(&self) -> bool {
        self.op_allows_newline()
    }
    fn edit_enter_inserts_newline(&self) -> bool {
        self.op_enter_inserts_newline()
    }
    fn edit_delete_to_word_boundary(
        &mut self,
        entity: Entity,
        forward: bool,
    ) -> Option<Md3TextChanged> {
        self.sync_before();
        // WP-26-3/TXT-26: obscured deletes ride
        // `delete_to_word_boundary_secure` (the document boundary,
        // `editable_text.dart:5572-5573,5779-5785`), never the
        // cleartext word structure.
        let changed = if self.edit_obscured() {
            self.core_mut().delete_to_word_boundary_secure(forward)
        } else {
            self.core_mut().delete_to_word_boundary(forward)
        };
        self.sync_after();
        self.on_cursor_moved();
        changed.then(|| self.op_changed_event(entity))
    }
    fn edit_delete_to_line_break(
        &mut self,
        entity: Entity,
        forward: bool,
    ) -> Option<Md3TextChanged> {
        self.sync_before();
        let changed = self.core_mut().delete_to_line_break(forward);
        self.sync_after();
        self.on_cursor_moved();
        changed.then(|| self.op_changed_event(entity))
    }
    fn edit_delete_to_visual_line_break(
        &mut self,
        entity: Entity,
        metrics: Option<&TextLayoutMetrics>,
        forward: bool,
    ) -> Option<Md3TextChanged> {
        self.sync_before();
        // WP-25-6/TXT-05 rest: an obscured field's `_linebreak()` is
        // the document boundary, so the delete runs to the document
        // edge over the mask metrics never consulted.
        if self.edit_obscured() {
            let changed = self.core_mut().delete_to_document_boundary(forward);
            self.sync_after();
            self.on_cursor_moved();
            return changed.then(|| self.op_changed_event(entity));
        }
        // The usability check runs before the delete: a handled
        // visual delete that legitimately removes nothing (caret
        // on the boundary) must not fall through to the paragraph
        // delete below.
        let core_len = self.core_mut().grapheme_len();
        match metrics {
            Some(metrics) if !metrics.is_empty() && metrics.grapheme_len() == core_len => {
                let changed = self
                    .core_mut()
                    .delete_to_visual_line_break(metrics, forward);
                self.sync_after();
                self.on_cursor_moved();
                changed.then(|| self.op_changed_event(entity))
            }
            // No usable snapshot: the paragraph op applies (its
            // re-sync is a no-op after the one above).
            _ => self.edit_delete_to_line_break(entity, forward),
        }
    }
    fn edit_transpose_characters(&mut self, entity: Entity) -> Option<Md3TextChanged> {
        self.op_transpose_characters(entity)
    }
    fn edit_expand_selection_to_visual_line_break(
        &mut self,
        metrics: Option<&TextLayoutMetrics>,
        forward: bool,
    ) {
        self.sync_before();
        let obscured = self.edit_obscured();
        let core = self.core_mut();
        // WP-27-1/TXT-04: obscured fields expand to the document
        // boundary (`_linebreak()` under `obscureText`), every
        // other field rides the visual line break with the
        // paragraph expand as the no-layout fallback.
        if obscured {
            core.expand_selection_to_document_boundary(forward);
        } else {
            let handled = metrics.is_some_and(|metrics| {
                core.expand_selection_to_visual_line_break(metrics, forward)
            });
            if !handled {
                core.expand_selection_to_line_break(forward);
            }
        }
        self.sync_after();
        self.on_cursor_moved();
    }
    fn edit_expand_selection_to_document_boundary(&mut self, forward: bool) {
        self.sync_before();
        self.core_mut()
            .expand_selection_to_document_boundary(forward);
        self.sync_after();
        self.on_cursor_moved();
    }
    fn edit_extend_word_collapse_at_reversal(&mut self, forward: bool) {
        self.sync_before();
        let obscured = self.edit_obscured();
        let core = self.core_mut();
        if obscured {
            core.extend_to_document_boundary_collapse_at_reversal(forward);
        } else {
            core.extend_to_word_boundary_collapse_at_reversal(forward);
        }
        self.sync_after();
        self.on_cursor_moved();
    }
    fn edit_extend_paragraph_collapse_at_reversal(&mut self, forward: bool) {
        self.sync_before();
        self.core_mut()
            .extend_to_paragraph_boundary_collapse_at_reversal(forward);
        self.sync_after();
        self.on_cursor_moved();
    }
    fn edit_move_to_line_break(&mut self, forward: bool, extend: bool) {
        self.sync_before();
        self.core_mut().move_to_line_break(forward, extend);
        self.sync_after();
        self.on_cursor_moved();
    }
    fn edit_move_to_visual_line_break(
        &mut self,
        metrics: Option<&TextLayoutMetrics>,
        forward: bool,
        extend: bool,
    ) {
        self.sync_before();
        let obscured = self.edit_obscured();
        let core = self.core_mut();
        // WP-25-6/TXT-03 rest: obscured fields ride the document
        // boundary (`_linebreak()` under `obscureText`), never the
        // mask's visual line.
        if obscured {
            match (forward, extend) {
                (true, true) => core.extend_end(),
                (true, false) => core.move_end(),
                (false, true) => core.extend_home(),
                (false, false) => core.move_home(),
            }
        } else {
            let handled = metrics
                .is_some_and(|metrics| core.move_to_visual_line_break(metrics, forward, extend));
            if !handled {
                core.move_to_line_break(forward, extend);
            }
        }
        self.sync_after();
        self.on_cursor_moved();
    }
    fn edit_metrics_text(&self) -> Option<String> {
        self.op_metrics_text()
    }
    fn edit_move_vertically(
        &mut self,
        metrics: Option<&TextLayoutMetrics>,
        forward: bool,
        page_rows: Option<usize>,
        extend: bool,
    ) {
        self.sync_before();
        let core = self.core_mut();
        let handled = metrics.is_some_and(|metrics| match page_rows {
            Some(rows) => core.move_page_visual(metrics, forward, rows, extend),
            None => core.move_vertically_visual(metrics, forward, extend),
        });
        if !handled {
            // Pre-WP-7 document fallback (single-line fields and
            // hosts without a shaping pass).
            if extend {
                if forward {
                    core.extend_end();
                } else {
                    core.extend_home();
                }
            } else if forward {
                core.move_end();
            } else {
                core.move_home();
            }
        }
        self.sync_after();
        self.on_cursor_moved();
    }
    fn edit_move_to_visual_line_boundary(
        &mut self,
        metrics: Option<&TextLayoutMetrics>,
        forward: bool,
        extend: bool,
    ) {
        self.sync_before();
        let obscured = self.edit_obscured();
        let core = self.core_mut();
        // WP-25-6/TXT-03 rest: obscured Home/End ride the document
        // boundary too (the intent shares `_linebreak()`).
        if obscured {
            match (forward, extend) {
                (true, true) => core.extend_end(),
                (true, false) => core.move_end(),
                (false, true) => core.extend_home(),
                (false, false) => core.move_home(),
            }
        } else {
            let handled = metrics.is_some_and(|metrics| {
                if forward {
                    core.move_to_visual_line_end(metrics, extend)
                } else {
                    core.move_to_visual_line_start(metrics, extend)
                }
            });
            if !handled {
                core.move_to_line_break(forward, extend);
            }
        }
        self.sync_after();
        self.on_cursor_moved();
    }
}

/// Resolves the text-edit owner of `focused` by walking its ancestors.
///
/// A direct field/search state, a native mirror, and the clear buttons all
/// resolve to their owning widget; the walk stops at the first owner found
/// so a nested state (for example a standalone field inside a picker)
/// wins over any ancestor state.
pub(super) fn resolve_edit_owner(
    focused: Entity,
    parents: &Query<&ChildOf>,
    fields: &Query<(&mut Md3TextFieldState, Option<&Md3Disabled>)>,
    searches: &Query<(&mut Md3SearchState, Option<&Md3Disabled>)>,
    natives: &Query<&Md3NativeTextInput>,
) -> Option<Entity> {
    let fields = fields.as_readonly();
    let searches = searches.as_readonly();
    self_and_ancestors(focused, parents).find_map(|entity| {
        (fields.contains(entity) || searches.contains(entity))
            .then_some(entity)
            .or_else(|| natives.get(entity).ok().map(|native| native.owner))
    })
}

/// Returns the field whose native editor has the focus or is about to get it.
///
/// The focus can still sit on the field itself. The sync moves it to the
/// native editor, which then inserts the same key.
pub(super) fn resolve_native_owner(
    focused: Entity,
    natives: &Query<&Md3NativeTextInput>,
) -> Option<Entity> {
    natives
        .get(focused)
        .ok()
        .or_else(|| natives.iter().find(|native| native.owner == focused))
        .map(|native| native.owner)
}

/// Whether `key` is one of the four arrow keys a focused text field owns.
pub(super) const fn is_arrow_key(key: KeyCode) -> bool {
    matches!(
        key,
        KeyCode::ArrowLeft | KeyCode::ArrowRight | KeyCode::ArrowUp | KeyCode::ArrowDown
    )
}

/// Records handled arrow presses for the later focus traversal/directional
/// passes, deferred until the whole message batch has been processed.
pub(super) fn mark_arrow_stops(frame: Option<&mut FocusKeyFrameState>, keys: &[KeyCode]) {
    if let Some(frame) = frame {
        for key in keys {
            frame.mark_stopped(*key);
        }
    }
}
