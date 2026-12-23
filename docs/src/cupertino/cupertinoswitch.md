# CupertinoSwitch

The iOS on/off toggle. Use it for one setting that is either on or off. Flip it by click, drag, or keyboard.

## Usage

Create the switch with one of:

- `CupertinoSwitch::new(bool)` to start on or off.
- `CupertinoSwitch::checked()` to start on.
- `.value(bool)` to set the initial value.

Spawn it with `.spawn(commands, parent, theme)`.

## Options

| Method | Effect |
| --- | --- |
| `disabled()` | Make the switch ignore input. |
| `active_track_color` | Set the track color when on. An explicit color always wins. |
| `inactive_track_color` | Set the track color when off. Default is `secondarySystemFill`. |
| `thumb_color` | Set the thumb color when on. Default is white. |
| `inactive_thumb_color` | Set the thumb color when off. Default is the `thumb_color` value. |
| `focus_color` | Set the focus halo color. |
| `apply_theme(Option<bool>)` | Let the theme set the on-track color. `Some(true)` uses the theme primary color. `None` follows `apply_theme_to_all`. Otherwise the track stays `systemGreen`. |

## Behaviour

### Size and motion

- The switch is 59×39 dp. The track is 51×31 dp and rounded. The thumb is 28 dp.
- While pressed or dragged, the thumb stretches by 7 dp toward its target edge.
- Toggling animates the thumb position over 200 ms and the thumb reaction over 300 ms.
- Motion respects reduced-motion settings.
- In RTL layouts, the thumb travel and drag direction are mirrored.

### Interaction and events

- Click the switch to toggle it.
- Drag horizontally to toggle. A drag commits past 70 % of the track in the chosen direction. It reverses when it returns below 20 %.
- Each committed flip emits `CupertinoSwitchChanged { entity, value }` on the switch entity.

## Accessibility

- Keyboard focus is a single tab stop.
- `Space` and `Enter` flip the switch.
- The focus halo is shown for keyboard focus.
- Disabled switches reject input and leave the tab order.

## Interactive demo

The demo shows a states card with on, off, disabled-on, and disabled-off switches. It also shows a color and theme card with `theme-primary`, `system-green`, `purple-track`, and `orange-off-track` variants.

A status pill reports each flip. A live counter records `Light` haptic requests from the switches.

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinoswitch" title="CupertinoSwitch interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinoswitch)

## Try it

- Click the on and off switches to flip them.
- Drag a thumb horizontally past its commit or reversal threshold.
- Watch the status pill report `CupertinoSwitchChanged`. Watch the haptic counter increase on each flip.
- Press `Tab` to focus an enabled switch. Toggle it with `Space` or `Enter`.
- Try the `theme-primary`, `system-green`, `purple-track`, and `orange-off-track` variants.
- Confirm the disabled switches reject input and leave the tab order.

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
