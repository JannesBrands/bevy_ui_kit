# Md3Switch

`Md3Switch` is the Material 3 on/off control for settings that take effect immediately. Create it with `Md3Switch::new(checked)` and configure it through `.with_icons()`, `.error()`, `.disabled()`, `.label(...)`, `.semantic_label(...)`, and `.tap_target_size(...)`. Calling `.spawn(commands, parent, theme)` attaches `Md3SwitchState` and returns the switch entity, with an optional visible label rendered beside the 52 × 32 dp track. The default is a plain switch without icons; `.with_icons()` adds the check and close glyphs inside the thumb.

Clicking the switch or dragging the thumb past its midpoint commits the new value; keyboard activation toggles it as well. Each real change emits `Md3Toggled` with the new `selected` boolean, while `Md3SwitchState` exposes `toggle()`, `set_checked(bool)`, and `toggled_event(entity)` for host-driven updates. The gallery-style demo includes Wi-Fi (on), Bluetooth (off), NFC on and NFC off (icon variants), Error (on, error styling), and disabled on/off switches; a status pill reports each `Md3Toggled` result as `<label>: on` or `<label>: off`, letting you compare thumb travel, error outline, and disabled tint.

Track and thumb colours are bound to semantic roles and can be restyled with `.theme_data(Md3SwitchThemeData)`, `.track_color(...)`, `.thumb_color(...)`, `.thumb_shadow_elevation_dp(...)`, or `.outline_width(...)`. The switch exposes the switch accessibility role with toggled state and drops its tab stop when disabled; the transition snaps under `Md3Theme::reduced_motion`. The component keeps no external data model, so hosts should observe `Md3Toggled` rather than assuming the initial builder flag is the current state.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3switch" title="Md3Switch interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3switch)

## Try it

Click switches to flip them on and off and watch the status pill report `<label>: on` or `<label>: off`, or drag a thumb horizontally to see it follow the pointer and commit past halfway. Compare the NFC icon variants and the Error switch against the plain Wi-Fi and Bluetooth switches. Focus a switch with Tab and activate it from the keyboard, then check that the disabled on and off switches do not respond.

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
