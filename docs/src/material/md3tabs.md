# Md3Tabs

`Md3Tabs` is the Material Design 3 tab strip. Use it at the top of a section to switch between sibling views.

## Usage

Start with `Md3Tabs::new(["Overview", "Tokens", "Widgets"])` for fixed primary text tabs. For richer tabs, use `Md3Tabs::from_specs([...])`. Specs include `Md3TabSpec::label(...)`, `Md3TabSpec::icon(Md3IconId::Home)`, `Md3TabSpec::icon_label(...)`, and `Md3TabSpec::custom(entity)`.

Chain options, then call `.spawn(parent, theme)`.

## Options

| Method | Effect |
| --- | --- |
| `.variant(Md3TabsVariant::Primary)` / `::Secondary` | Pick the primary or secondary strip style. |
| `.scrollable(true)` | Let the tabs scroll instead of sharing the width. |
| `.selected_index(index)` | Set the starting tab. Default is `0`. |
| `.tab_alignment(Md3TabAlignment::Fill \| Center \| Start \| StartOffset)` | Align the tabs in the strip. |
| `.tab_height_dp(dp)` | Override the tab height in dp. |
| `.indicator_size(Md3TabIndicatorSize::Tab \| Label)` | Size the indicator to the tab or the label. |
| `.indicator_animation(Md3TabIndicatorAnimation::Linear \| Elastic)` | Pick the indicator animation. |
| `.indicator_weight_dp(dp)` | Set the indicator weight in dp. |
| `.indicator_bottom_dp(dp)` | Set the indicator distance from the bottom in dp. |
| `.label_color(token)` | Set the selected label colour. |
| `.unselected_label_color(token)` | Set the unselected label colour. |
| `.divider_color(token)` | Set the divider colour. |
| `.divider_height_dp(dp)` | Set the divider height in dp. |
| `.padding_horizontal_dp(dp)` | Set the horizontal padding in dp. |
| `.min_width_dp(dp)` | Set the minimum tab width in dp. |
| `.scroll_physics(physics)` | Set the scroll physics. |
| `.theme_data(...)` | Apply tab bar theme data. |

## Behaviour

The default strip is fixed, primary, and starts at `selected_index(0)`.

Its height follows Flutter's preferred size. Tab content is `46 dp` for text and `72 dp` for icon-and-label. Add the raw indicator layout weight, which is `2 dp` by default. Text strips therefore default to `48 dp`. The sample leaves these default heights in place.

Primary selected labels use `primary`. Secondary selected labels stay `onSurface` and rely on the indicator.

Without an explicit animation, `Label` indicator size defaults to `Elastic` and `Tab` size to `Linear`. Primary strips default to `Label` indicator size. Secondary strips default to `Tab`.

`fractional_value` is for host pagers such as `Md3TabBarView`.

Activating a tab updates `Md3TabsState`. It mirrors `Md3Selected`. It emits `Md3SelectionChanged` on the strip. `select(index)` clamps to the known count and clears `fractional_value`.

## Accessibility

The strip exposes a labelled `TabList` role. Each tab has a `Tab` role with a localized position description. Tabs are keyboard focusable with focus rings.

## Limitations

- Long labels clip. They do not wrap.
- Fixed tabs share the width evenly.
- Scrollable strips default to `StartOffset` alignment unless you set an explicit alignment.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3tabs" title="Md3Tabs interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3tabs)

## Try it

1. Compare the **Primary – fixed**, **Primary – scrollable**, **Primary – icons**, **Primary – icon and label**, and **Secondary – fixed** strips.
2. Select tabs. See the strip caption and selected index in the status pill.
3. Use **Next tab** and **Select last tab** to change the first primary strip's selection.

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
