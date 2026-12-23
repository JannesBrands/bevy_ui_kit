# GestureDetector

`GestureDetector` is the pointer and keyboard gesture surface modeled on Flutter's `GestureDetector`. Use it to handle taps, drags, and other gestures without a native `Button`.

## Usage

It spawns an interactive node with the fluent `Styled` and `ParentElement` builders. Register callbacks with builders such as `on_tap` and `on_drag_update`, or observe the entity events instead.

## Options

| Method | Effect |
| --- | --- |
| `.on_tap(...)` | Run a callback on tap. |
| `.on_activate(...)` | Run a callback on activation. |
| `.on_double_tap(...)` | Run a callback on double tap. |
| `.on_long_press(...)` | Run a callback on long press. |
| `.on_hover(...)` | Run a callback on hover. |
| `.on_drag_update(...)` | Run a callback during drag. |
| `.on_pan_end(...)` | Run a callback when a pan ends. |
| `.on_scale_update(...)` | Run a callback during multi-pointer scale. |
| `.min_size(px)` | Enforce a minimum extent. |
| `.min_touch_target()` | Enforce a minimum touch target extent. |
| `.opaque()` | Override hit-testing to opaque. |
| `.translucent()` | Override hit-testing to translucent. |
| `.hit_test_behavior(...)` | Override hit-testing behaviour. |
| `.arena_mode(ArenaMode::...)` | Choose exclusive, eager-winner, or team resolution in the gesture arena. |

`min_size(px)` and `min_touch_target()` clamp the minimum extent to `MIN_TOUCH_TARGET_DP` (48 dp). `GestureConfig` controls timing and slops, with a 500 ms long press and 18 dp touch slop with precise mouse slops.

## Behaviour

It registers pointer observers for taps, double taps, long presses, secondary and tertiary taps, and hover. It also registers drag and pan families (generic, horizontal, vertical) and multi-pointer scale.

Observe entity events such as `GestureActivated`, `GestureDoubleTapped`, and `GestureLongPressed`, plus the drag, pan, and scale events. A primary click or Enter/Space on the focused surface emits `GestureActivated`.

Default hit-testing is `HitTestBehavior::DeferToChild` when the detector has children and `Translucent` when childless. A painted root style is hit-testable over its bounds.

`arena_mode(ArenaMode::...)` lets nested surfaces compete in the gesture arena. Only register drag, pan, and scale callbacks you need, since those recognizers exist only when matching callbacks are registered.

Callbacks are closures stored in `Arc` and run without ECS system parameters. Use events for richer reactions.

In the demo, tap, double-tap, long-press, or drag horizontally across the pad to see the gesture counters update.

## Accessibility

The surface adds no semantics. Attach `Semantics` with a button role when the gesture behaves as a control, and theme the painted background or child content yourself.

## Limitations

The detector spawns no native `Button` and stops no propagation itself.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-gesturedetector" title="GestureDetector interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-gesturedetector)

## Try it

1. Tap the pad to increment the tap count.
2. Double-tap the pad for the double-tap count.
3. Press and hold the pad for long-press.
4. Drag horizontally to accumulate the reported drag distance in pixels.

The status line shows tap, double-tap, and long-press counts plus the accumulated horizontal drag total.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::{
    Container, GestureDetector, IntoUiElement, ParentElement, Styled, UiText,
};

fn spawn_detector(commands: &mut Commands, parent: Entity) {
    GestureDetector::new()
        .min_touch_target()
        .on_tap(|entity| info!("tapped {entity:?}"))
        .on_long_press(|entity| info!("long-pressed {entity:?}"))
        .child(
            Container::new()
                .padding(16.0)
                .bg(Color::srgb(0.25, 0.45, 0.75))
                .child(UiText::new("Tap, double-tap, long-press, or drag")),
        )
        .spawn_into(commands, Some(parent));
}
```
