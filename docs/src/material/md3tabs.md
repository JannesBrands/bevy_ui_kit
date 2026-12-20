# Md3Tabs

`Md3Tabs` is the Material Design 3 tab strip. Start with `Md3Tabs::new(["Overview", "Tokens", "Widgets"])` for fixed primary text tabs, or `Md3Tabs::from_specs([Md3TabSpec::label(...), Md3TabSpec::icon(Md3IconId::Home), Md3TabSpec::icon_label(...), Md3TabSpec::custom(entity)])` for richer tabs. Chain `.variant(Md3TabsVariant::{Primary, Secondary})`, `.scrollable(true)`, `.selected_index(index)`, `.tab_alignment(Md3TabAlignment::{Fill, Center, Start, StartOffset})`, `.tab_height_dp(dp)`, `.indicator_size(Md3TabIndicatorSize::{Tab, Label})`, `.indicator_animation(Md3TabIndicatorAnimation::{Linear, Elastic})`, `.indicator_weight_dp(dp)`, `.indicator_bottom_dp(dp)`, `.label_color(token)`, `.unselected_label_color(token)`, `.divider_color(token)`, `.divider_height_dp(dp)`, `.padding_horizontal_dp(dp)`, `.min_width_dp(dp)`, `.scroll_physics(physics)`, or `.theme_data(...)` before `.spawn(parent, theme)`.

The default strip is fixed, primary, and `selected_index(0)`. Its height follows Flutter's preferred size: tab content (46 dp for text, 72 dp for icon-and-label) plus the raw indicator layout weight (2 dp by default), so text strips default to 48 dp; the sample leaves these default heights in place. Primary selected labels use `primary`; secondary selected labels stay `onSurface` and rely on the indicator. Without an explicit animation, `Label` indicator size defaults to `Elastic` and `Tab` size to `Linear`; primary strips default to `Label` and secondary strips to `Tab`. Activating a tab updates `Md3TabsState`, mirrors `Md3Selected`, and emits `Md3SelectionChanged` on the strip; `select(index)` clamps to the known count and clears `fractional_value`.

The strip exposes a labelled `TabList` role, each tab has a `Tab` role with a localized position description, and tabs are keyboard focusable with focus rings. Known limitations: long labels clip rather than wrap, fixed tabs share width evenly, and scrollable strips default to `StartOffset` alignment unless an explicit alignment is set. `fractional_value` exists for host pagers such as `Md3TabBarView`.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3tabs" title="Md3Tabs interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3tabs)

## Try it

Compare the Primary – fixed, Primary – scrollable, Primary – icons, Primary – icon and label, and Secondary – fixed strips; select tabs to see the strip caption and selected index in the status pill, and use Next tab and Select last tab to change the first primary strip's selection.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::navigation::{Md3Tabs, Md3TabsVariant};
use bevy_ui_material::Md3Theme;

fn spawn_tabs(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) {
    Md3Tabs::new(["Overview", "Tokens", "Widgets"])
        .variant(Md3TabsVariant::Primary)
        .selected_index(1)
        .spawn(parent, theme);
}
```
