# AnimatedPositioned

`AnimatedPositioned` animates the absolute insets of a node, mirroring Flutter's widget for use inside a `Stack`. Construct it with `AnimatedPositioned::new(duration)` or `AnimatedPositioned::new_spring(spring)`; both set `position_type` to `PositionType::Absolute`. Author initial insets with the builder methods `.left(Val)`, `.top(Val)`, `.right(Val)`, and `.bottom(Val)`, using pixel values to seed the animation. The spawned `AnimatedPositionedState` stores per-edge springs and timed overrides; retarget with `set_target_left(Option<f32>)`, `set_target_top`, `set_target_right`, or `set_target_bottom`, or with explicit `set_timed_left(left, duration, curve)` and its siblings.

Passing `None` to a target setter restores that edge to `Val::Auto`; finite pixel targets retarget through the installed driver. Timed transitions default to `EasingCurve::Linear`, accept `.curve(...)`, and emit `AnimatedPrimitiveCompleted` once when the edge group settles unless `.on_end(false)` is set. Retargeting one edge re-seeds every existing timed edge from its rendered value. Because the node is absolutely positioned, it is removed from normal flex flow and is laid out relative to its containing block, so place it under a sized `Stack`.

The demo moves a tile between `left 24 px · top 28 px` and `left 252 px · top 140 px` over `0.55 s` with `EaseInOutCubic`, reporting the destination inset and completion in the status line. Under `UiMotionConfig`, timed insets follow `ReducedMotionStyle::Scale` or `Snap`, while spring-driven insets snap immediately when reduced motion is active. Percentage or `Auto` inset interpolation is not modelled; only finite pixel insets animate, and the widget does not combine transform offsets with inset layout.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animatedpositioned" title="AnimatedPositioned interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animatedpositioned)

## Try it

Press **Move corner / return** to fly the tile between the upper-left and lower-right insets, and press it again mid-flight to retarget from the current position. Watch the status line report the target `left` and `top` values, then confirm completion when the inset transition settles.

## Minimal example

```rust
use bevy::prelude::*;
use bevy::ui::Val;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::AnimatedPositionedState;

fn spawn_tile(mut commands: Commands) {
    Stack::new()
        .size_px(320.0, 220.0)
        .child(
            AnimatedPositioned::new(0.35)
                .left(Val::Px(16.0))
                .top(Val::Px(16.0))
                .size_px(64.0, 64.0)
                .rounded(12.0)
                .bg(Color::srgb(0.3, 0.55, 0.95))
                .curve(EasingCurve::EaseInOut),
        )
        .spawn_into(&mut commands, None);
}

fn move_tile(mut tiles: Query<&mut AnimatedPositionedState>) {
    for mut state in &mut tiles {
        state.set_target_left(Some(220.0));
        state.set_target_top(Some(120.0));
    }
}
```
