# Md3SwitchListTile

`Md3SwitchListTile` combines a Material 3 list row with an embedded switch so the title, subtitle, and control all toggle the same setting. Create it with `Md3SwitchListTile::new(title)` and configure it using `.subtitle(...)`, `.checked(bool)`, `.show_icons()`, `.error()`, `.disabled()`, `.selected(bool)`, `.dense(bool)`, `.control_affinity(Md3ListTileControlAffinity)`, and the secondary slot helpers `.secondary(...)`, `.secondary_icon(...)`, or `.secondary_entity(...)`. Calling `.spawn(commands, parent, theme)` returns the row entity, which forwards row activation to the embedded switch and emits `Md3Toggled` just like a standalone `Md3Switch`.

The default `Md3ListTileControlAffinity::Platform` places the switch at the trailing edge; `Leading` and `Trailing` override that placement. Rows use the 56 dp single-line or 72 dp two-line height, shrinking to 48/64 dp with `.dense(true)`. The switch reserves its 60 dp control slot and is excluded from focus traversal, leaving the row as the only tab stop. The gallery includes leading, trailing, disabled on, and disabled off rows; a status pill reports `Switch tile: on` or `Switch tile: off` so placement, disabled treatments, and toggles can be compared.

Title and subtitle use on-surface roles, shifting to secondary when `.selected(true)` is set independently of `.checked(...)`; disabled rows dim content, drop their focus ring, and ignore input. `.show_icons()` mirrors the standalone switch's check/close thumb glyphs, and colours follow the active theme's semantic roles. As with other selection widgets, the builder's `checked` value is an initial state; observe `Md3Toggled` from the embedded switch or row to keep host state authoritative.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3switchlisttile" title="Md3SwitchListTile interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3switchlisttile)

## Try it

Click the title or switch of the leading and trailing rows to toggle each row; verify that the switch thumb animates and the row's active state follows, and watch the status pill report `Switch tile: on` or `Switch tile: off`. Focus a row with Tab and activate it from the keyboard. Try the disabled on and off rows to confirm their switches ignore pointer and keyboard input while keeping their initial values.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::selection::{
    Md3ListTileControlAffinity, Md3SwitchListTile,
};
use bevy_ui_material::Md3Theme;

fn spawn_switch_tiles(mut commands: Commands, theme: Res<Md3Theme>, parent: Entity) {
    Md3SwitchListTile::new("Leading switch")
        .subtitle("ControlAffinity.leading")
        .checked(true)
        .show_icons()
        .control_affinity(Md3ListTileControlAffinity::Leading)
        .spawn(&mut commands, parent, &theme);

    Md3SwitchListTile::new("Trailing switch")
        .subtitle("ControlAffinity.trailing")
        .checked(false)
        .control_affinity(Md3ListTileControlAffinity::Trailing)
        .spawn(&mut commands, parent, &theme);
}
```
