# Md3Search

`Md3Search` provides the Material 3 search bar and its expandable search view. Use it when the user must search and pick a suggestion.

## Usage

Construct it with `Md3Search::new()`. Call `.spawn(parent, theme)`. It expects a `ChildSpawnerCommands`.

Supply suggestions with `.suggestions([Md3SearchItem::new("Card").with_group("Components").with_value("card")])`. You can also supply `.results(...)`.

## Options

| Method | Effect |
| --- | --- |
| `.style(Md3SearchStyle::Contained)` | Use the default pill on a tonal surface. |
| `.style(Md3SearchStyle::Divided)` | Use a flat bar with a divider. |
| `.placeholder(...)` | Set the placeholder text. |
| `.query(...)` | Set the query text. |
| `.disabled(bool)` | Disable the bar. |
| `.read_only(bool)` | Make the bar read-only. |
| `.suggestions(...)` | Supply suggestion items. |
| `.results(...)` | Supply result items. |
| `.max_results(...)` | Set the maximum number of results. |
| `.suggestions_callback(fn(&str, &[Md3SearchItem]) -> Vec<usize>)` | Supply a synchronous callback to filter suggestions. |
| `.max_chars(usize)` | Set the maximum number of characters. |
| `.clear_button(true)` | Show the opt-in clear button. It appears while focused, enabled, writable, and non-empty. |
| `.expanded(true)` | Pin the view open for static or gallery-style previews. |
| `.full_screen(bool)` | Set full-screen layout. |
| `.view_constraints(min_dp, max_dp)` | Set the view constraints in dp. |
| `.view_max_width_dp(...)` | Set the maximum view width in dp. |
| `.panel_max_height_dp(...)` | Set the maximum panel height in dp. |
| `.leading(Option<Entity>)` | Set the leading slot. |
| `.trailing(Vec<Entity>)` | Set the trailing slots. |
| `.width_range(...)` | Set the width range. |
| `.theme_data(Md3SearchBarThemeData)` | Supply search bar theme overrides. |
| `.view_theme_data(Md3SearchViewThemeData)` | Supply search view theme overrides. |

## Behaviour

- Focusing or clicking the bar expands the search view.
- Moving focus away closes it. This does not apply if you pinned it with `.expanded(true)`.

- Typing updates `Md3SearchState::query`.
- Typing filters suggestions through the built-in matching or the host callback.
- Suggestions are grouped by `Md3SearchItem::group`.
- Suggestion rows are real buttons. Clicking or activating one commits its value into the query.

- Arrow keys and selection helpers move the highlight.
- Contained and divided styles bind to surface, container, outline-variant, elevation, tint, and overlay tokens.
- The 600 ms view expansion fades in.
- Both visuals and transitions snap under `Md3Theme::reduced_motion`.

- Full-screen defaults resolve from the compile target. Desktop is floating. Mobile is full-screen. You can override this.
- `.suggestions_callback` is synchronous. Async data fetching stays a host responsibility.

The demo compares contained, prefilled divided, disabled, and pinned grouped and filtered search views. It adds buttons that open, close, and rewrite the contained bar query. It also adds a status pill for edits, submissions, and view open and close events.

## Accessibility

The bar exposes the search-box accessibility role and a localized clear label. Suggestion rows are buttons.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3search" title="Md3Search interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3search)

## Try it

- Click the contained search bar and type a query such as `car`. Its grouped suggestions filter.
- Click a suggestion row. Its value is committed into the query.

- Use `Open view` and `Close view` to expand or collapse that bar view.
- Press `Query "button"` to rewrite its live query.
- Watch the status pill. It reports edits, submissions, and view open and close events.

- In the divided bar, inspect the prefilled `card` query.
- Use the clear button while focused. It empties the field without losing focus.

- Inspect the pinned `Grouped suggestions` and filtered `car` views. Both show expanded.
- Navigate suggestions with the arrow keys.
- Verify that the disabled bar ignores input.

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
