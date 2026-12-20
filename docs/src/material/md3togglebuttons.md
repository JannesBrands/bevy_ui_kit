# Md3ToggleButtons

`Md3ToggleButtons` is a row or column of independent toggle cells, the Material equivalent of Flutter's `ToggleButtons`. Start with `Md3ToggleButtons::new()`, which allows independent multiple selection by default. Add cells with `.item("Day")`, `.item_icon(Md3IconId::Star, "Star")`, `.item_icon_only(Md3IconId::Star)`, or a full `Md3ToggleButtonItem` via `.entry(…)`. The chained `.item_selected(bool)`, `.item_disabled(bool)`, and `.item_tooltip("…")` configure the most recently added cell, and `.selected(index, bool)` overrides initial states by index.

Configure the group with `.allow_multiple_selection(bool)` (set `false` for single-select behaviour where tapping the chosen cell clears it), `.vertical(bool)`, `.vertical_direction_reversed(bool)`, `.constraints_min(width, height)`, `.tap_target_size(…)`, `.disabled(bool)`, and `.theme_data(…)`. The builder stores selection on the root `ToggleButtons` component and attaches `Md3ToggleButtonCell` to each spawned cell. Activation rewrites the selection list and emits `Md3Toggled` and `Md3MultiSelectionChanged`; programmatic component edits repaint without emitting those events. Cells use a 12% primary selected fill, primary content when selected, a subtle outline, and a minimum 48 dp target.

The demo shows multi-select Star/Favourite/Share, single-select Day/Week/Month, a reversed vertical group, and a disabled group. Activating a cell updates the status pill with the group's selected indices.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3togglebuttons" title="Md3ToggleButtons interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3togglebuttons)

## Try it

Toggle several cells in the multiple-selection row and watch the reported indices grow. Click through the single-select row, then toggle a cell in the vertical group and confirm the disabled group does not respond.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::Md3IconId;
use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::actions::Md3ToggleButtons;

fn spawn_toggle_group(commands: &mut Commands, parent: Entity, theme: &Md3Theme) {
    Md3ToggleButtons::new()
        .item_icon(Md3IconId::Star, "Star")
        .item_icon(Md3IconId::Favorite, "Favourite")
        .item_icon(Md3IconId::Share, "Share")
        .selected(0, true)
        .spawn(commands, parent, theme);
}
```
