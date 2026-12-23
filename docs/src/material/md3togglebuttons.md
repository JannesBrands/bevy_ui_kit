# Md3ToggleButtons

`Md3ToggleButtons` is a row or column of independent toggle cells. It is the Material equivalent of Flutter's `ToggleButtons`. Use it for a small set of on/off choices.

## Usage

Start with `Md3ToggleButtons::new()`. It allows independent multiple selection by default. Add cells, then call `.spawn(commands, parent, theme)`.

Build selection on the root `ToggleButtons` component. Each spawned cell carries an `Md3ToggleButtonCell`.

## Options

### Cells

| Method | Effect |
| --- | --- |
| `.item("Day")` | Add a text cell. |
| `.item_icon(Md3IconId::Star, "Star")` | Add a cell with an icon and a label. |
| `.item_icon_only(Md3IconId::Star)` | Add an icon-only cell. |
| `.entry(…)` | Add a full `Md3ToggleButtonItem`. |
| `.item_selected(bool)` | Set the last added cell as selected or not. |
| `.item_disabled(bool)` | Disable the last added cell. |
| `.item_tooltip("…")` | Set the tooltip of the last added cell. |
| `.selected(index, bool)` | Override an initial selected state by index. |

### Group

| Method | Effect |
| --- | --- |
| `.allow_multiple_selection(bool)` | Allow several selected cells. Set `false` for single-select. |
| `.vertical(bool)` | Stack the cells in a column. |
| `.vertical_direction_reversed(bool)` | Reverse the vertical order. |
| `.constraints_min(width, height)` | Set the minimum cell size. |
| `.tap_target_size(…)` | Set the tap target size mode. |
| `.disabled(bool)` | Disable the whole group. |
| `.theme_data(…)` | Apply toggle buttons theme data. |

## Behaviour

With single-select (`false`), tapping the chosen cell clears it. Cells use a `12%` primary selected fill. Selected cells use primary content. Cells have a subtle outline and a minimum `48 dp` target.

Activation rewrites the selection list. It emits `Md3Toggled` and `Md3MultiSelectionChanged`. Programmatic component edits repaint without emitting those events.

The demo shows a multi-select **Star**/**Favourite**/**Share** group and a single-select **Day**/**Week**/**Month** group. It shows a reversed vertical group and a disabled group. Activating a cell updates the status pill with the group's selected indices.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3togglebuttons" title="Md3ToggleButtons interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3togglebuttons)

## Try it

1. Toggle several cells in the multiple-selection row. Watch the reported indices grow.
2. Click through the single-select row.
3. Toggle a cell in the vertical group.
4. Confirm that the disabled group does not respond.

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
