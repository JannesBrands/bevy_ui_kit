# AnimatedPositioned

`AnimatedPositioned` animates the absolute insets of a node. Use it inside a `Stack` to move a child to a new edge position.

## Usage

Construct it with `AnimatedPositioned::new(duration)` or `AnimatedPositioned::new_spring(spring)`. Both set `position_type` to `PositionType::Absolute`.

Author initial insets with `.left(Val)`, `.top(Val)`, `.right(Val)`, and `.bottom(Val)`. Use pixel values to seed the animation.

The spawned `AnimatedPositionedState` stores per-edge springs and timed overrides. Retarget with `set_target_left(Option<f32>)`, `set_target_top`, `set_target_right`, or `set_target_bottom`. Use `set_timed_left(left, duration, curve)` and its siblings for explicit timing.

## Options

| Method | Effect |
| --- | --- |
| `.curve(...)` | Set the timed curve. The default is `EasingCurve::Linear`. |
| `.on_end(false)` | Suppress `AnimatedPrimitiveCompleted`. |

Passing `None` to a target setter restores that edge to `Val::Auto`. Finite pixel targets retarget through the installed driver.

## Behaviour

### Layout

The node is absolutely positioned. It leaves normal flex flow and lays out relative to its containing block. Place it under a sized `Stack`.

### Motion and events

Timed transitions emit `AnimatedPrimitiveCompleted` once when the edge group settles, unless `.on_end(false)` is set.

Retarget one edge and every existing timed edge re-seeds from its rendered value.

Under `UiMotionConfig`, timed insets follow `ReducedMotionStyle::Scale` or `Snap`. Spring-driven insets snap at once when reduced motion is active.

## Limitations

- Percentage and `Auto` inset interpolation is not modelled. Only finite pixel insets animate.
- Transform offsets do not combine with inset layout.

The demo status line reports the destination inset and completion.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animatedpositioned" title="AnimatedPositioned interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animatedpositioned)

## Try it

- Press **Move corner / return**. The tile moves between `left 24 px`, `top 28 px` and `left 252 px`, `top 140 px` over `0.55 s` with `EaseInOutCubic`.
- Press again mid-flight. The tile retargets from the current position.
- Watch the status line for the target `left` and `top` values and completion.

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
