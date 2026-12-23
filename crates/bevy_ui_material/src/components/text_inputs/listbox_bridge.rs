//! Upstream `ListBox` adoption for the bounded autocomplete popup
//! (WP-18/F-04).
//!
//! The options pane carries bevy's `ListBox` (which requires
//! `ActiveDescendant`) and each row carries `ListItem` (requiring
//! `Selectable`); the highlighted row additionally carries
//! `bevy::ui::Selected`.
//!
//! `sync_autocomplete_system` is the single writer of that mirror: it
//! derives `Selected` and `ActiveDescendant` from
//! [`Md3AutocompleteState::highlighted`] every frame.
//!
//! The upstream component is `#[component(immutable)]`, so the mirror
//! writes by inserting a fresh value, exactly like upstream's own
//! observers in `bevy_ui_widgets-0.20.1/src/list.rs`.
//!
//! Keyboard ownership deliberately stays with the Md3 state machine
//! while the text field is focused: the combobox pattern Flutter's
//! `RawAutocomplete` uses. Options are navigated by arrow keys and
//! selected via Enter/tap while focus never leaves the field, and the
//! options overlay is excluded from Tab traversal (`autocomplete.dart`
//! `_buildOptionsView`/`ExcludeFocus` in the Flutter checkout).
//!
//! Upstream's listbox keyboard instead requires the listbox itself to
//! be focused and *wraps* at both ends (`list.rs:129-148`), while
//! Flutter clamps the highlight (`_updateHighlight` clamps to
//! `0..len-1`, `autocomplete.dart:551`) and steps by page (4,
//! `autocomplete.dart:346`).
//!
//! Adopting upstream keyboard wholesale would therefore break Flutter
//! parity and steal the field's focus (typing would stop reaching the
//! editor).
//!
//! What *is* adopted from upstream here is the structural model plus
//! the pointer commit path. `ListBoxPlugin`'s click observer turns a
//! row click into `ValueChange<Entity>` (or `ReselectListRow` when the
//! clicked row is already the selected one, `list.rs:268-282`).
//!
//! The two observers below translate both into the crate's one
//! selection path ([`apply_autocomplete_selection`]), so a re-click of
//! the highlighted row still commits instead of being dropped.
//!
//! `listbox_update_selection` is intentionally *not* registered:
//! selection is externally owned (the upstream widget docs' MVC
//! pattern), and the frame sync above already derives `Selected` from
//! the Md3 state, so an upstream self-update observer would be a second
//! writer racing it.
//!
//! A11y writer decision (pinned by the WP-18 tests): the pane carries
//! foundation `SemanticsProperties(Role::ListBox)` and no
//! `Md3A11yMeta`, so the foundation sync (WP-5 single writer)
//! publishes the node, with the same role upstream's
//! `#[require(AccessibilityNode(Role::ListBox))]` would install.
//!
//! Rows keep their `Md3A11yMeta` projection, with the role changed
//! from `Button` to `ListItem` (mutually exclusive, so `selected` is
//! always explicit and agrees with the `Selected` component the same
//! frame sync writes).
//!
//! Boundary: `ListBox` iterates only materialised descendants, so
//! adoption is for bounded, fully materialised popups. Long or
//! virtualised lists keep using the foundation `VirtualListView`
//! (`lists_virtual.rs`).
//!
//! The dropdown menu is *not* migrated here because its surface is
//! already upstream `MenuPopup`/`MenuItem` and its items are actions
//! (they may carry submenus, leading icons and disabled states), not
//! selectable listbox rows; see the note in
//! `selection/sliders_menus/dropdown.rs`.

use super::autocomplete::{Md3AutocompleteOption, apply_autocomplete_selection};
use super::autocomplete_state::Md3AutocompleteState;
use super::text_state::Md3TextFieldState;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query};
use bevy::ui_widgets::{ReselectListRow, ValueChange};

/// Commits a row chosen through upstream's pointer path.
///
/// `ListBoxPlugin` emitted `ValueChange<Entity>` for the clicked row
/// (`list.rs:277-282` upstream). Resolving the row through its
/// [`Md3AutocompleteOption`] marker keeps the index/text/event mapping
/// `Md3AutocompleteSelected` single-sourced.
pub(super) fn on_autocomplete_listbox_value_change(
    event: On<ValueChange<Entity>>,
    rows: Query<&Md3AutocompleteOption>,
    mut states: Query<&mut Md3AutocompleteState>,
    mut fields: Query<&mut Md3TextFieldState>,
    mut commands: Commands,
) {
    let Ok(row) = rows.get(event.value) else {
        return;
    };
    apply_autocomplete_selection(
        row.root,
        row.option_index,
        &mut states,
        &mut fields,
        &mut commands,
    );
}

/// Commits a re-click of the already-selected row.
///
/// Upstream emits `ReselectListRow` instead of `ValueChange` in that
/// case (`list.rs:268-275` upstream), e.g. clicking the highlighted
/// suggestion again.
///
/// Routing it through the same apply path closes the pane and fires
/// `Md3AutocompleteSelected` exactly once, matching the pre-ListBox
/// row-activation behaviour.
pub(super) fn on_autocomplete_listbox_reselect(
    event: On<ReselectListRow>,
    rows: Query<&Md3AutocompleteOption>,
    mut states: Query<&mut Md3AutocompleteState>,
    mut fields: Query<&mut Md3TextFieldState>,
    mut commands: Commands,
) {
    let Ok(row) = rows.get(event.row) else {
        return;
    };
    apply_autocomplete_selection(
        row.root,
        row.option_index,
        &mut states,
        &mut fields,
        &mut commands,
    );
}
