# CupertinoSwitch

`CupertinoSwitch` is the iOS on/off toggle. Create it with `CupertinoSwitch::new(bool)`, `CupertinoSwitch::checked()`, or `.value(bool)`, then customize it with `disabled()`, `active_track_color`, `inactive_track_color`, `thumb_color`, `inactive_thumb_color`, `focus_color`, and `apply_theme(Option<bool>)` before calling `spawn(commands, parent, theme)`. The control occupies 59×39 dp with a 51×31 dp rounded track and a 28 dp white thumb. While pressed or dragged the thumb stretches by 7 dp toward its target edge. Toggling animates the thumb position over 200 ms and the thumb reaction over 300 ms. When on, the track uses the theme primary color if `apply_theme(Some(true))` is set or the theme's `apply_theme_to_all` preference is enabled, otherwise it stays `systemGreen`; an explicit `active_track_color` always wins. The off track defaults to `secondarySystemFill`.

Click the switch to toggle it, or drag horizontally: a drag commits past 70 % of the track in the chosen direction and reverses when it returns below 20 %. Keyboard focus is a single tab stop and `Space`/`Enter` flips it, with the focus halo shown for keyboard focus. Each committed flip emits `CupertinoSwitchChanged { entity, value }` on the switch entity. Disabled switches reject input and leave the tab order. Motion respects reduced-motion settings and RTL layouts mirror both the thumb travel and drag direction.

The demo shows a states card with on, off, disabled-on, and disabled-off switches, plus a color and theme card with theme-primary, system-green, purple-track, and orange-off-track variants. A status pill reports each flip and a live counter records Light haptic requests from the switches.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinoswitch" title="CupertinoSwitch interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinoswitch)

## Try it

Click the on and off switches to flip them, or drag a thumb horizontally past its commit or reversal threshold. Watch the status pill report `CupertinoSwitchChanged` and the haptic counter increase on each flip. Press Tab to focus an enabled switch and toggle it with `Space` or `Enter`; explore the theme-primary, system-green, purple-track, and orange-off-track variants, and confirm the disabled switches reject input and leave the tab order.

## Minimal example

```rust
use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy_ui_cupertino::components::selection::{CupertinoSwitch, CupertinoSwitchChanged};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

fn spawn_switch(commands: &mut Commands, parent: Entity, theme: &CupertinoThemeData) {
    let switch = CupertinoSwitch::checked()
        .spawn(commands, parent, theme);
    commands.entity(switch).observe(
        |changed: On<CupertinoSwitchChanged>| info!("switch is now {}", changed.value),
    );
}
```
