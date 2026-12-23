//! Embedded search field of the search app bar.

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildSpawnerCommands;

use crate::components::text_inputs::Md3Search;
use crate::foundations::theme::Md3Theme;

/// Marker for the embedded search field of
/// [`Md3AppBarVariant::SearchAppBar`](super::app_bar::Md3AppBarVariant::SearchAppBar).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3AppBarSearchField;

/// Options for the search field embedded in a search app bar (WP-9, N-07).
#[derive(Debug, Default, Clone, PartialEq)]
pub(super) struct Md3AppBarSearchOptions {
    /// Hint text shown while the query is empty.
    pub(super) hint: Option<String>,
    /// Initial query text.
    pub(super) query: String,
    /// Leading slot entity (e.g. a search icon button).
    pub(super) leading: Option<Entity>,
    /// Trailing slot entities.
    pub(super) trailing: Vec<Entity>,
    /// Whether the clear trailing action shows while a query is present.
    pub(super) clear_button: bool,
}

/// Spawns a real [`Md3Search`] as the search app bar's field (WP-9, N-07):
/// editable text with hint/leading/trailing slots, replacing the former
/// button-with-hardcoded-\"Search\". Activation/focus behaviour is the
/// `Md3Search` native text-input path (click focuses and expands).
///
/// In the app-bar context the field's standalone 360 dp minimum width
/// must not force the title column wider than the bar (md-nav WP-5,
/// NAV-16; Flutter's 360..800 `viewConstraints` belong to the standalone
/// `SearchBar`, `material/search_anchor.dart:1911-1912`), so the range
/// opens at `0.0` here; the standalone default stays 360..800.
pub(super) fn spawn_search_field(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    options: &Md3AppBarSearchOptions,
) -> Entity {
    let mut search = Md3Search::new().width_range(0.0, 800.0);
    if let Some(hint) = &options.hint {
        search = search.placeholder(hint.clone());
    }
    if !options.query.is_empty() {
        search = search.query(options.query.clone());
    }
    if let Some(leading) = options.leading {
        search = search.leading(Some(leading));
    }
    if !options.trailing.is_empty() {
        search = search.trailing(options.trailing.clone());
    }
    if options.clear_button {
        search = search.clear_button(true);
    }
    let field = search.spawn(parent, theme);
    parent.commands().entity(field).insert(Md3AppBarSearchField);
    field
}
