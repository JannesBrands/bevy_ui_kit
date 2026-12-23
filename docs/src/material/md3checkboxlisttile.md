# Md3CheckboxListTile

`Md3CheckboxListTile` pairs a Material 3 list row with an embedded checkbox. The whole row is the tap and keyboard target, not just the indicator.

## Usage

Build it with `Md3CheckboxListTile::new(title)`. Chain options. Finish with `.spawn(commands, parent, theme)`. Spawn returns the row entity.

## Options

| Method | Effect |
|---|---|
| `.subtitle(...)` | Set the subtitle text. |
| `.value(Md3CheckboxValue)` | Set the starting checkbox value. |
| `.tristate(true)` | Cycle through all three values. |
| `.error()` | Use validation (error) styling. |
| `.disabled()` | Disable the row. |
| `.selected(bool)` | Mark the row as selected for styling. |
| `.dense(bool)` | Use dense row heights. |
| `.control_affinity(...)` | Place the checkbox: `Platform`, `Leading`, or `Trailing`. |
| `.secondary(...)`, `.secondary_icon(...)`, `.secondary_entity(...)` | Fill the side opposite the checkbox. |

## Behaviour

Activating the row re-emits `Activate` on the embedded checkbox. The same `Md3CheckboxChanged` flow fires as for a standalone `Md3Checkbox`.

`Md3ListTileControlAffinity::Platform` is the default. It places the checkbox at the trailing edge. `Leading` and `Trailing` place it explicitly.

Rows are `56 dp` tall with one line and `72 dp` with a subtitle. With `.dense(true)`, heights are `48 dp` and `64 dp`.

In the secondary slots, an entity subtree takes precedence over an icon and text.

Title and subtitle colours come from on-surface roles. With `.selected(true)`, they switch to the secondary role. This is independent of the checkbox value. Disabled rows use the disabled content tint.

`value` is only an initial state. Host code must observe changes to persist the new value.

### In the demo

- Leading tile with a secondary star icon, a trailing tile, a tristate tile, and a disabled tile.
- A status pill reports `Checkbox tile value: <state>`.

## Accessibility

The embedded checkbox is excluded from traversal. The whole row has a single tab stop while enabled. The tile builds on the checkbox accessibility role with toggled state. The row is the interactive element. Disabled rows drop the tab stop and focus ring.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3checkboxlisttile" title="Md3CheckboxListTile interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3checkboxlisttile)

## Try it

- Click the title, subtitle, or checkbox of the leading and trailing rows. They toggle. The status pill reports the new `Md3CheckboxValue`.
- On the tristate row, click repeatedly. Cycle through indeterminate, unchecked, and checked values.
- Focus a row with `Tab`. Activate it from the keyboard.
- Try the disabled row. It ignores pointer and keyboard input.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::selection::{
    Md3CheckboxListTile, Md3CheckboxValue, Md3ListTileControlAffinity,
};
use bevy_ui_material::Md3Theme;

fn spawn_checkbox_tiles(mut commands: Commands, theme: Res<Md3Theme>, parent: Entity) {
    Md3CheckboxListTile::new("Leading checkbox")
        .subtitle("ControlAffinity.leading")
        .value(Md3CheckboxValue::Checked)
        .control_affinity(Md3ListTileControlAffinity::Leading)
        .spawn(&mut commands, parent, &theme);

    Md3CheckboxListTile::new("Tristate")
        .subtitle("Cycles indeterminate, unchecked, checked")
        .value(Md3CheckboxValue::Indeterminate)
        .tristate(true)
        .spawn(&mut commands, parent, &theme);
}
```
