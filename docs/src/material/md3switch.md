# Md3Switch

`Md3Switch` is the Material 3 on/off control for settings that take effect at once. Use it when a tap should change a setting immediately.

## Usage

Create it with `Md3Switch::new(checked)`. Call `.spawn(commands, parent, theme)` to attach `Md3SwitchState` and get the switch entity back.

The default is a plain switch without icons. Its track is `52 × 32 dp`. An optional visible label renders beside the track.

## Options

| Method | Effect |
| --- | --- |
| `.with_icons()` | Add the check and close glyphs inside the thumb. |
| `.error()` | Use the error styling. |
| `.disabled()` | Disable the switch. |
| `.label(...)` | Set the visible label. |
| `.semantic_label(...)` | Set the accessibility label. |
| `.tap_target_size(...)` | Set the tap target size. |
| `.theme_data(Md3SwitchThemeData)` | Restyle from theme data. |
| `.track_color(...)` | Override the track colour. |
| `.thumb_color(...)` | Override the thumb colour. |
| `.thumb_shadow_elevation_dp(...)` | Set the thumb shadow elevation in dp. |
| `.outline_width(...)` | Set the outline width. |

Track and thumb colours are bound to semantic roles by default.

## Behaviour

Clicking the switch commits the new value. Dragging the thumb past its midpoint also commits it. Keyboard activation toggles it too.

Each real change emits `Md3Toggled` with the new `selected` boolean. `Md3SwitchState` exposes `toggle()`, `set_checked(bool)`, and `toggled_event(entity)` for host-driven updates.

The switch keeps no external data model. Observe `Md3Toggled` instead of assuming the initial builder flag is the current state.

The transition snaps under `Md3Theme::reduced_motion`.

The demo includes **Wi-Fi** (on) and **Bluetooth** (off). It includes **NFC** on and **NFC** off as icon variants. It includes **Error** (on, error styling) and disabled on/off switches. A status pill reports each result as `<label>: on` or `<label>: off`. Compare thumb travel, the error outline, and the disabled tint.

## Accessibility

The switch exposes the switch accessibility role with toggled state. It drops its tab stop when disabled.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3switch" title="Md3Switch interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3switch)

## Try it

1. Click switches to flip them on and off. Watch the status pill report `<label>: on` or `<label>: off`.
2. Drag a thumb horizontally. It follows the pointer and commits past halfway.
3. Compare the **NFC** icon variants and the **Error** switch against the plain **Wi-Fi** and **Bluetooth** switches.
4. Focus a switch with `Tab` and activate it from the keyboard. Check that the disabled on and off switches do not respond.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::selection::Md3Switch;
use bevy_ui_material::Md3Theme;

fn spawn_switches(mut commands: Commands, theme: Res<Md3Theme>, parent: Entity) {
    Md3Switch::new(true)
        .with_icons()
        .label("Notifications")
        .spawn(&mut commands, parent, &theme);
    Md3Switch::new(false)
        .error()
        .label("Sync failed")
        .spawn(&mut commands, parent, &theme);
    Md3Switch::new(true)
        .disabled()
        .label("Locked on")
        .spawn(&mut commands, parent, &theme);
}
```
