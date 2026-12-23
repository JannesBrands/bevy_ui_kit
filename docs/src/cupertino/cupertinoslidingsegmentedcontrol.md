# CupertinoSlidingSegmentedControl

`CupertinoSlidingSegmentedControl` is the iOS segmented control with a rounded thumb. The thumb slides between segments. Use it when the user picks one option and you want a sliding thumb.

## Usage

Create the control with `CupertinoSlidingSegmentedControl::new(items, group_value)`. `items` are `(u32, label)` pairs. `group_value` is the optional initial selection.

Then call `spawn(commands, parent, theme)` to add it to the UI. The control emits `CupertinoSegmentedChanged { entity, value }` when the selection changes.

## Options

| Method | Effect |
|---|---|
| `disabled()` | Disables the whole control. |
| `disabled_child(value)` | Disables the child segment with `value`. |
| `is_momentary(bool)` | Momentary mode. Emits selection changes with no persistent thumb. |
| `proportional_width(bool)` | Scales segment widths to label lengths when `true`. |
| `thumb_color` | Sets the thumb colour. |
| `background_color(Option<CupertinoDynamicColor>)` | Sets the track background colour. |
| `width(dp)` | Sets the width. |
| `height(dp)` | Sets the height. Default `32` dp. |

## Behaviour

### Appearance

- The default track has a `9` dp radius and a `tertiarySystemFill` background.
- The default thumb has a `7` dp radius. It is white, or dark gray in dark appearance.
- Labels use `13` dp text with weight `500`. The highlighted segment uses weight `600`.
- Segments share the width equally. `proportional_width(true)` scales them to label lengths instead.

### Thumb motion

The thumb uses a critically damped two-axis spring. Stiffness is `503.551` and damping is `44.8799`. It settles in roughly `412` ms and retargets mid-flight without jumping. Reduced motion snaps the animations.

### Gestures

- Tapping a segment selects it.
- Dragging starts only when the gesture begins on the highlighted segment.
- Vertical movement beyond the `50` dp threshold aborts the press.
- Separators fade next to the highlighted segment.
- Pressed unhighlighted content fades to `20 %` opacity.
- Highlighted content shrinks to `0.95` while dragging.
- Momentary mode peaks the pressed content at `1.05`.

Disabled children ignore gestures. They remain programmatically selectable. Momentary mode emits selection changes but keeps no persistent thumb.

### Demo

The demo shows a `Home` / `Map` / `Plan` control. It is `360` dp wide by `32` dp tall, with `Home` selected. Three variants follow. A proportional-width `Section` control has `Shared` disabled. A momentary `Day` / `Week` / `Month` control has no persistent thumb. A custom-colored `Chats` / `Calls` / `Voicemail` control has `Calls` selected.

Readouts and the status pill report `CupertinoSegmentedChanged`.

## Accessibility

The control integrates with keyboard focus and radio-group navigation. It mirrors in RTL.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinoslidingsegmentedcontrol" title="CupertinoSlidingSegmentedControl interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinoslidingsegmentedcontrol)

## Try it

- Tap `Home`, `Map`, and `Plan` to move the thumb.
- Drag horizontally starting on the highlighted segment. Release to see the spring settle.
- Use `Tab` and the keyboard to navigate the controls.
- Compare the proportional-width `Section` control with disabled `Shared`.
- Compare the momentary `Day` / `Week` / `Month` control. It reports presses without keeping a thumb.
- Compare the custom-colored `Chats` / `Calls` / `Voicemail` control.

## Minimal example

```rust
use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy_ui_cupertino::components::selection::{
    CupertinoSegmentedChanged, CupertinoSlidingSegmentedControl,
};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

fn spawn_sliding(commands: &mut Commands, parent: Entity, theme: &CupertinoThemeData) {
    let control = CupertinoSlidingSegmentedControl::new(
        [(0_u32, "Home"), (1, "Map"), (2, "Plan")],
        Some(0),
    )
    .height(32.0)
    .spawn(commands, parent, theme);
    commands.entity(control).observe(
        |changed: On<CupertinoSegmentedChanged>| info!("selected {}", changed.value),
    );
}
```
