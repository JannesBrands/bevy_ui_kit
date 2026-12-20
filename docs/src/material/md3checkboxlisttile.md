# Md3CheckboxListTile

`Md3CheckboxListTile` pairs a Material 3 list row with an embedded checkbox so the entire row, not just the indicator, is the tap and keyboard target. Build it with `Md3CheckboxListTile::new(title)` and chain `.subtitle(...)`, `.value(Md3CheckboxValue)`, `.tristate(true)`, `.error()`, `.disabled()`, `.selected(bool)`, `.dense(bool)`, and `.control_affinity(Md3ListTileControlAffinity)`. `.spawn(commands, parent, theme)` returns the row entity, and activating the row re-emits `Activate` on the embedded checkbox so the same `Md3CheckboxChanged` flow fires as for a standalone `Md3Checkbox`.

`Md3ListTileControlAffinity::Platform` is the default and places a checkbox at the trailing edge; `Leading` and `Trailing` place it explicitly. Rows are 56 dp tall with one line and 72 dp with a subtitle, or 48/64 dp when `.dense(true)` is set. The `.secondary(...)`, `.secondary_icon(...)`, and `.secondary_entity(...)` slots fill the side opposite the checkbox, with an entity subtree taking precedence over an icon and text. The embedded checkbox is excluded from focus traversal, giving the whole row a single tab stop while enabled.

Title and subtitle colours come from on-surface roles, switching to the secondary role when `.selected(true)` is set independently of the checkbox value; disabled rows drop the tab stop and focus ring and use the disabled content tint. The tile builds on the checkbox accessibility role with toggled state and exposes the row as the interactive element. The demo shows a leading tile with a secondary star icon, a trailing tile, a tristate tile, and a disabled tile; a status pill reports `Checkbox tile value: <state>`, and note that `value` is only an initial state, so host code must observe changes to persist the row's new value.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3checkboxlisttile" title="Md3CheckboxListTile interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3checkboxlisttile)

## Try it

Click the title, subtitle, or checkbox of the leading and trailing rows to toggle them and watch the status pill report the new `Md3CheckboxValue`. On the tristate row, click repeatedly to cycle through indeterminate, unchecked, and checked values. Focus a row with Tab and activate it from the keyboard, then try the disabled row to verify that it ignores both pointer and keyboard input.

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
