# Md3Search

`Md3Search` provides the Material 3 search bar and its expandable search view. Construct it with `Md3Search::new()`, choose `.style(Md3SearchStyle::Contained)` (the default pill on a tonal surface) or `Divided` (a flat bar with a divider), and set `.placeholder(...)`, `.query(...)`, and `.disabled(bool)` or `.read_only(bool)`. Supply `.suggestions([Md3SearchItem::new("Card").with_group("Components").with_value("card")])`, an optional `.results(...)`, `.max_results(...)`, `.suggestions_callback(fn(&str, &[Md3SearchItem]) -> Vec<usize>)`, `.max_chars(usize)`, and `.clear_button(true)`. `.expanded(true)` pins the view open for static or gallery-style previews. Layout and slots are configurable via `.full_screen(bool)`, `.view_constraints(min_dp, max_dp)`, `.view_max_width_dp(...)`, `.panel_max_height_dp(...)`, `.leading(Option<Entity>)`, `.trailing(Vec<Entity>)`, and `.width_range(...)`; `.spawn(parent, theme)` expects a `ChildSpawnerCommands`.

Focusing or clicking the bar expands the search view, and moving focus away closes it unless the view was pinned with `.expanded(true)`. Typing updates `Md3SearchState::query` and filters suggestions through the built-in matching or the host callback, grouped by `Md3SearchItem::group`; suggestion rows are real buttons, so clicking or activating one commits its value into the query. Arrow keys and selection helpers move the highlight, and the opt-in clear button appears while the bar is focused, enabled, writable, and non-empty. The demo compares contained, prefilled divided, disabled, and pinned grouped and filtered search views, and adds buttons that open, close, and rewrite the contained bar's query along with a status pill for edits, submissions, and view open/close events.

Contained and divided styles bind to surface, container, outline-variant, elevation, tint, and overlay tokens, with component overrides through `.theme_data(Md3SearchBarThemeData)` and `.view_theme_data(Md3SearchViewThemeData)`. The bar exposes the search-box accessibility role and localized clear label, suggestion rows are buttons, and the 600 ms view expansion fades in; both visuals and transitions snap under `Md3Theme::reduced_motion`. Full-screen defaults resolve from the compile target (desktop floating, mobile full-screen) unless overridden; `.suggestions_callback` is synchronous, so asynchronous data fetching stays a host responsibility.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3search" title="Md3Search interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3search)

## Try it

Click the contained search bar and type a query such as "car" to filter its grouped suggestions, then click a suggestion row to commit its value into the query. Use the Open view and Close view buttons to expand or collapse that bar's view, press Query "button" to rewrite its live query, and watch the status pill report edits, submissions, and view open/close events. In the divided bar, inspect the prefilled "card" query and use the clear button while focused to empty the field without losing focus. Inspect the pinned Grouped suggestions and Filtered "car" views (both shown expanded), navigate suggestions with the arrow keys, and verify that the disabled bar ignores input.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::text_inputs::{
    Md3Search, Md3SearchItem, Md3SearchStyle,
};
use bevy_ui_material::Md3Theme;

fn spawn_search(mut commands: Commands, theme: Res<Md3Theme>, parent: Entity) {
    commands.entity(parent).with_children(|parent| {
        Md3Search::new()
            .style(Md3SearchStyle::Contained)
            .placeholder("Search components")
            .clear_button(true)
            .suggestions([
                Md3SearchItem::new("Card").with_group("Components"),
                Md3SearchItem::new("Button").with_group("Components"),
                Md3SearchItem::new("Primary").with_group("Tokens"),
            ])
            .spawn(parent, &theme);
    });
}
```
