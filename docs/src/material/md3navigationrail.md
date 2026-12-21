# Md3NavigationRail

`Md3NavigationRail` is the side navigation surface for medium and wider Material Design 3 layouts. Build destinations with `Md3NavigationDestination::new(id, label, icon)` (3 to 7 are supported) and chain `.selected_icon(...)`, `.with_badge(...)`, `.tooltip(...)`, `.disabled(true)`, or `.custom(entity)`. Construct the rail with `Md3NavigationRail::new(vec![...])`, then configure `.selected_index(...)`, `.expanded(true)` (256 dp with labels) versus the collapsed 80 dp default, `.mode(Md3NavigationRailMode::{NonModal, Modal})`, `.label_type(Md3NavigationRailLabelType::{None, Selected, All})`, `.use_indicator(bool)`, `.indicator(token)`, `.background(token)`, `.elevation(level)`, `.fab(entity)` / `.leading(entity)`, `.trailing(entity)`, `.group_alignment(-1.0..=1.0)`, `.scrollable(bool)`, width overrides, safe-area options, and `.theme_data(...)`.

The default rail is collapsed, non-modal, indicator-enabled, `surface` coloured, and shows no labels; an expanded rail always shows labels. `Md3NavigationState` stores both `selected_index` and `rail_expanded`; selecting an enabled destination updates selection and emits `Md3SelectionChanged`, while a modal expansion adds a dismissible scrim that closes the rail and emits `Md3Dismissed`. The leading FAB slot sits above the destinations by default; the builder does not force a FAB elevation, and the sample uses the FAB's default resting elevation rather than lowering it to level 0.

The rail carries a labelled `Navigation` semantic role, and destination labels remain available to assistive technology even when visually hidden. Known limitations: counts outside 3–7 assert in debug builds; `group_alignment` is ignored when the rail is scrollable; the builder does not force a FAB elevation or animate expansion; and modal expansion requires host state updates to open or close after the initial spawn.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3navigationrail" title="Md3NavigationRail interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3navigationrail)

## Try it

Compare the collapsed labels-hidden and all-labels rails, the expanded rail with its Create FAB, and the initially closed modal expansion rail (hidden until toggled); select destinations to see the rail label and selected index in the status pill, activate the Create FAB to see `Rail FAB activated`, use Toggle modal rail to expand or collapse the modal rail, and dismiss its scrim to see `Modal rail dismissed via ...`.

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
