# GestureDetector

`GestureDetector` is the pointer and keyboard gesture surface modeled on Flutter's `GestureDetector`. It spawns an interactive node with the fluent `Styled` and `ParentElement` builders and registers pointer observers for taps, double taps, long presses, secondary and tertiary taps, hover, drag and pan families (generic, horizontal, vertical), and multi-pointer scale. Register callbacks with builders such as `on_tap`, `on_activate`, `on_double_tap`, `on_long_press`, `on_hover`, `on_drag_update`, `on_pan_end`, and `on_scale_update`, or observe the entity events (`GestureActivated`, `GestureDoubleTapped`, `GestureLongPressed`, and the drag/pan/scale events). `min_size(px)` and `min_touch_target()` enforce a minimum extent clamped to `MIN_TOUCH_TARGET_DP` (48 dp). Default hit-testing is `HitTestBehavior::DeferToChild` when the detector has children and `Translucent` when childless; `opaque()`, `translucent()`, or `hit_test_behavior(...)` override it, and a painted root style is hit-testable over its bounds.

`GestureConfig` controls timing and slops (500 ms long press, 18 dp touch slop with precise mouse slops), while `arena_mode(ArenaMode::...)` chooses exclusive, eager-winner, or team resolution so nested surfaces compete in the gesture arena. A primary click or Enter/Space on the focused surface emits `GestureActivated`; the detector spawns no native `Button` and stops no propagation itself. In the demo, tap, double-tap, long-press, or drag horizontally across the pad to see the gesture counters update. The surface adds no semantics: attach `Semantics` with a button role when the gesture behaves as a control, and theme the painted background or child content yourself. Only register drag/pan/scale callbacks you need, since those recognizers exist only when matching callbacks are registered. Callbacks are closures stored in `Arc` and run without ECS system parameters; use events for richer reactions.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-gesturedetector" title="GestureDetector interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-gesturedetector)

## Try it

Tap the pad to increment the tap count, double-tap for double-tap, press and hold for long-press, and drag horizontally to accumulate the reported drag distance in pixels. The status line shows tap, double-tap, and long-press counts plus the accumulated horizontal drag total.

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
