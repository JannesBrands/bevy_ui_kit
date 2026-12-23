# Md3SwitchListTile

`Md3SwitchListTile` is a list row with an embedded switch. The title, subtitle, and control all toggle the same setting. Use it for a setting shown as a list row.

## Usage

Create it with `Md3SwitchListTile::new(title)`. Call `.spawn(commands, parent, theme)`. It returns the row entity.

Row activation forwards to the embedded switch. It emits `Md3Toggled`, just like a standalone `Md3Switch`.

## Options

| Method | Effect |
| --- | --- |
| `.subtitle(...)` | Add a subtitle line. |
| `.checked(bool)` | Set the initial switch value. |
| `.show_icons()` | Show the check and close thumb glyphs. |
| `.error()` | Use validation error styling. |
| `.disabled()` | Disable the row and the switch. |
| `.selected(bool)` | Mark the row as selected, apart from `checked`. |
| `.dense(bool)` | Use the dense height tier. |
| `.control_affinity(Md3ListTileControlAffinity)` | Place the switch. See below. |
| `.secondary(...)` | Set the secondary slot text, opposite the control. |
| `.secondary_icon(...)` | Set the secondary slot to an icon glyph. |
| `.secondary_entity(...)` | Place a pre-spawned entity in the secondary slot. |

The default `Md3ListTileControlAffinity::Platform` puts the switch at the trailing edge. `Leading` and `Trailing` override that placement.

## Behaviour

Rows use `56 dp` for one line or `72 dp` for two lines. With `.dense(true)` they shrink to `48`/`64 dp`.

The switch reserves its `60 dp` control slot. It is excluded from focus traversal. The row is the only tab stop.

Title and subtitle use on-surface roles. They shift to secondary when `.selected(true)` is set, apart from `.checked(...)`. Disabled rows dim content, drop their focus ring, and ignore input.

`.show_icons()` mirrors the standalone switch's check and close thumb glyphs. Colours follow the active theme's semantic roles.

The builder's `checked` value is only an initial state. Observe `Md3Toggled` from the embedded switch or the row to keep host state correct.

The gallery includes leading, trailing, disabled on, and disabled off rows. A status pill reports `Switch tile: on` or `Switch tile: off`.

## Accessibility

The switch is excluded from focus traversal. The row is the only tab stop. Disabled rows drop their focus ring.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3switchlisttile" title="Md3SwitchListTile interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3switchlisttile)

## Try it

1. Click the title or switch of the leading and trailing rows to toggle each row.
2. Verify that the switch thumb animates and the row's active state follows. Watch the status pill report `Switch tile: on` or `Switch tile: off`.
3. Focus a row with `Tab` and activate it from the keyboard.
4. Try the disabled on and off rows. Confirm their switches ignore pointer and keyboard input and keep their initial values.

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
