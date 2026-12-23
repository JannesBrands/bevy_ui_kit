# Md3NavigationRail

`Md3NavigationRail` is the side navigation surface for medium and wider Material Design 3 layouts. Use it to switch between a small set of main destinations.

## Usage

Build each destination with `Md3NavigationDestination::new(id, label, icon)`. Use 3 to 7 destinations.

Create the rail with `Md3NavigationRail::new(vec![...])`. Then call `.spawn(...)` as in the minimal example below.

## Options

| Method | Effect |
| --- | --- |
| `.selected_icon(...)` | Set the icon shown when the destination is selected. |
| `.with_badge(...)` | Add a badge to the destination. |
| `.tooltip(...)` | Set the destination tooltip. |
| `.disabled(true)` | Disable the destination. |
| `.custom(entity)` | Use a custom entity for the destination. |
| `.selected_index(...)` | Set the selected destination index. |
| `.expanded(true)` | Expand the rail to 256 dp and always show labels. The collapsed default is 80 dp. |
| `.mode(Md3NavigationRailMode::{NonModal, Modal})` | Set the rail mode. The default is non-modal. |
| `.label_type(Md3NavigationRailLabelType::{None, Selected, All})` | Choose which labels show. The default shows no labels. |
| `.use_indicator(bool)` | Turn the selection indicator on or off. It is on by default. |
| `.indicator(token)` | Set the indicator token. |
| `.background(token)` | Set the background token. The default is `surface`. |
| `.elevation(level)` | Set the rail elevation level. |
| `.fab(entity)` / `.leading(entity)` | Set the leading FAB slot. |
| `.trailing(entity)` | Set the trailing slot. |
| `.group_alignment(-1.0..=1.0)` | Align the destination group. |
| `.scrollable(bool)` | Make the rail scrollable. |
| width overrides | Override the rail width. |
| safe-area options | Configure safe-area handling. |
| `.theme_data(...)` | Supply theme data. |

## Behaviour

- The default rail is collapsed, non-modal, and indicator-enabled.
- The default rail is `surface` coloured and shows no labels.
- An expanded rail always shows labels.

- `Md3NavigationState` stores `selected_index` and `rail_expanded`.
- Selecting an enabled destination updates the selection.
- Selecting an enabled destination emits `Md3SelectionChanged`.

- A modal expansion adds a dismissible scrim.
- The scrim closes the rail and emits `Md3Dismissed`.

- The leading FAB slot sits above the destinations by default.
- The builder does not force a FAB elevation.
- The sample uses the FAB default resting elevation. It does not lower it to level 0.

## Accessibility

The rail has a labelled `Navigation` semantic role. Destination labels stay available to assistive technology even when they are visually hidden.

## Limitations

- A count outside 3–7 asserts in debug builds for a fixed rail. A scrollable rail only asserts at least 3 destinations, so it can hold more than 7.
- `group_alignment` is ignored when the rail is scrollable.
- The builder does not force a FAB elevation.
- The builder does not animate expansion.
- Modal expansion needs host state updates to open or close after the initial spawn.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3navigationrail" title="Md3NavigationRail interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3navigationrail)

## Try it

- Compare the collapsed labels-hidden rail with the all-labels rail.
- Compare the expanded rail with its `Create` FAB.
- Find the initially closed modal expansion rail. It stays hidden until you toggle it.

- Select a destination. The status pill shows the rail label and selected index.
- Activate the `Create` FAB. You see `Rail FAB activated`.

- Use `Toggle modal rail` to expand or collapse the modal rail.
- Dismiss the scrim. You see `Modal rail dismissed via ...`.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::navigation::{
    Md3NavigationDestination, Md3NavigationRail, Md3NavigationRailLabelType,
};
use bevy_ui_material::{Md3IconId, Md3Theme};

fn spawn_rail(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) {
    Md3NavigationRail::new(vec![
        Md3NavigationDestination::new(0, "Documents", Md3IconId::Home),
        Md3NavigationDestination::new(1, "Planning", Md3IconId::CalendarToday),
        Md3NavigationDestination::new(2, "Settings", Md3IconId::Settings),
    ])
    .selected_index(1)
    .label_type(Md3NavigationRailLabelType::Selected)
    .spawn(parent, theme);
}
```
