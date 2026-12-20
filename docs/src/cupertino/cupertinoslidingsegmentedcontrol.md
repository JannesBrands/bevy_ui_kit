# CupertinoSlidingSegmentedControl

`CupertinoSlidingSegmentedControl` is the iOS segmented control with a rounded thumb that slides between segments. Construct it with `CupertinoSlidingSegmentedControl::new(items, group_value)` from `(u32, label)` pairs and an optional initial selection. Builders cover `disabled()`, `disabled_child(value)`, `is_momentary(bool)`, `proportional_width(bool)`, `thumb_color`, `background_color(Option<CupertinoDynamicColor>)`, `width(dp)`, and `height(dp)` (default 32 dp), then `spawn(commands, parent, theme)`. The default track has a 9 dp radius and `tertiarySystemFill` background, the thumb a 7 dp radius and white (or dark gray in dark appearance), and labels use 13 dp text with weight 500, rising to 600 on the highlighted segment. Segments share the width equally unless `proportional_width(true)` scales them to label lengths.

The thumb is driven by a critically damped two-axis spring (stiffness 503.551, damping 44.8799) that settles in roughly 412 ms and retargets mid-flight without jumping. Tapping a segment selects it, and dragging starts only when the gesture begins on the highlighted segment; vertical movement beyond the 50 dp threshold aborts the press. Separators fade next to the highlighted segment, pressed unhighlighted content fades to 20 % opacity, and the highlighted content shrinks to 0.95 while dragging. Momentary mode emits selection changes without a persistent thumb and peaks the pressed content at 1.05. Disabled children ignore gestures but remain programmatically selectable. The control emits `CupertinoSegmentedChanged { entity, value }`, integrates with keyboard focus and radio-group navigation, mirrors in RTL, and snaps its animations under reduced motion.

The demo shows a `Home` / `Map` / `Plan` control, 360 dp wide by 32 dp tall, with `Home` selected, plus three variants: proportional-width `Section` with `Shared` disabled, momentary `Day` / `Week` / `Month` with no persistent thumb, and custom-colored `Chats` / `Calls` / `Voicemail` with `Calls` selected. Readouts and the status pill report `CupertinoSegmentedChanged`.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinoslidingsegmentedcontrol" title="CupertinoSlidingSegmentedControl interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinoslidingsegmentedcontrol)

## Try it

Tap between `Home`, `Map`, and `Plan` to move the thumb, then drag horizontally starting on the highlighted segment and release to see the spring settle. Use Tab and the keyboard to navigate the controls, and compare the proportional-width `Section` control with disabled `Shared`, the momentary `Day` / `Week` / `Month` control that reports presses without keeping a thumb, and the custom-colored `Chats` / `Calls` / `Voicemail` control.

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
