//! Keyboard handling specific to search bars: suggestion
//! highlight navigation, `Escape` collapse, and `Enter` commit.
//! Split from `keyboard.rs` for the per-file line limit; the shared
//! editing path (`apply_edit_key`) stays there.

use bevy::clipboard::Clipboard;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::{Commands, Query};
use bevy::input::keyboard::{KeyCode, KeyboardInput};
use bevy::text::ComputedTextBlock;
use bevy::ui::ComputedNode;
use bevy_ui_foundation::effective_navigation_key_code;
use bevy_ui_foundation::input::Modifiers;

use super::caret_paint::Md3FieldScrolls;
use super::keyboard::apply_edit_key;
use super::markers::Md3NativeTextInput;
use super::search_state::Md3SearchState;

/// Applies one keyboard message to a search state.
///
/// `ArrowDown`/`ArrowUp` move the highlight through the filtered
/// options (`select_next`/`select_previous`), `Escape` closes the
/// search view, and `Enter` commits the highlighted option before
/// submitting (see [`submit_search`]).
///
/// Every other key delegates to the shared [`apply_edit_key`] editing
/// path. A read-only bar only allows the non-mutating paths.
pub(super) fn handle_search_key(
    state: &mut Md3SearchState,
    entity: Entity,
    message: &KeyboardInput,
    modifiers: Modifiers,
    commands: &mut Commands,
    profile: bevy_ui_foundation::TextEditShortcutProfile,
    rtl: bool,
    values: &Query<(
        &Md3NativeTextInput,
        &ComputedTextBlock,
        Option<&ComputedNode>,
    )>,
    clipboard: Option<&mut Clipboard>,
    now_ms: u64,
    scrolls: &mut Md3FieldScrolls<'_, '_>,
) {
    // Found-text WP-7/T22: logical-key navigation (numpad) also
    // drives the search highlight.
    let nav_code = effective_navigation_key_code(message, modifiers.contains(Modifiers::SHIFT));
    match nav_code {
        // Found-text WP-2: arrows highlight only while expanded; a
        // collapsed bar falls through to document caret motion.
        KeyCode::ArrowDown if state.expanded => {
            let count = state.filter_suggestions().len();
            state.select_next(count);
            return;
        }
        KeyCode::ArrowUp if state.expanded => {
            let count = state.filter_suggestions().len();
            state.select_previous(count);
            return;
        }
        KeyCode::Escape => {
            collapse_search_view(state);
            return;
        }
        KeyCode::Enter | KeyCode::NumpadEnter => {
            submit_search(state, entity, commands);
            return;
        }
        _ => {}
    }
    // Typing into the bar opens the view (Flutter `SearchBar.onChanged`
    // → `SearchController.openView`, `search_anchor.dart:1412-1414`).
    let query_before = state.query.clone();
    apply_edit_key(
        state, entity, message, modifiers, commands, profile, rtl, values, clipboard, now_ms,
        scrolls,
    );
    if state.focused && state.query != query_before {
        state.apply_expanded(true);
    }
}

/// Closes the search view and drops the highlighted entry (`Escape`).
pub(super) const fn collapse_search_view(state: &mut Md3SearchState) {
    let _ = state.set_expanded(false);
    state.selected_index = None;
}

/// Commits the highlighted suggestion (if any) and submits the search.
///
/// Flutter's `Autocomplete` commits the highlighted option before
/// submitting; the typed query is submitted when nothing is highlighted or
/// the list became empty. Shared by the headless and native `Enter` paths.
pub(super) fn submit_search(state: &mut Md3SearchState, entity: Entity, commands: &mut Commands) {
    let selected = state.selected_index.and_then(|index| {
        state
            .filter_suggestions()
            .get(index)
            .map(|item| (*item).clone())
    });
    if let Some(item) = selected {
        if let Some(changed) = state.set_query(entity, item.value) {
            commands.trigger(changed);
        }
        let _ = state.set_expanded(false);
    }
    commands.trigger(state.submit(entity));
}
