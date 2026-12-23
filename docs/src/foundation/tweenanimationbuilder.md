# TweenAnimationBuilder

`TweenAnimationBuilder` is the scalar counterpart of Flutter's `TweenAnimationBuilder<T>`. Use it to animate one `f32` value over time and read the current value each frame.

## Usage

Construct it with `TweenAnimationBuilder::new(begin, end, duration_secs, curve)`. It owns a tween range and a timed transition. It exposes the current interpolated value on the spawned entity.

The builder spawns a plain node carrying `TweenAnimationState` (plus any styled children). Bevy has no builder callback. So host systems read the animated value from `TweenAnimationState::value()` each frame. Write it wherever it is needed.

The state exposes `tween`, `timed`, `duration_secs`, and `curve` for inspection.

## Options

| Method | Effect |
| --- | --- |
| `set_end(end)` | Animate from the currently rendered value over the full duration. |
| `set_end_proportional(end)` | Scale the remaining duration by the remaining distance. |

A retarget to the same end is ignored. `set_end_proportional` matches controller-style proportional retargeting. It scales the remaining duration by the remaining distance relative to the old tween range.

## Behaviour

The plugin advances the state. `AnimatedPrimitiveCompleted` fires once when the transition completes.

`begin == end` starts completed. It never animates or emits a completion event.

Under `UiMotionConfig`, the timed curve follows `ReducedMotionStyle::Scale` or `Snap`.

The demo retargets a `0.0 ↔ 1.0` scalar tween over `0.8 s` with `EaseOutCubic`. A paired `AnimatedBox` proxy animates its width between `120 px` and `320 px` over the same timing. The builder node itself only shows a static label. The status line reports the current target and completion.

## Limitations

This builder handles scalar `f32` values only. Use `TweenColorAnimationBuilder` for colours. Use `TweenSequence` for multi-segment curves.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-tweenanimationbuilder" title="TweenAnimationBuilder interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-tweenanimationbuilder)

## Try it

1. Press **Toggle tween target**. The scalar tween and the paired proxy retarget between `0.0` and `1.0`.
2. Press it again mid-flight to restart from the current value.
3. Watch the proxy box animate its width between `120 px` and `320 px`.
4. Read the status line for the target and completion.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::motion::TweenAnimationState;

#[derive(Component)]
struct ProgressTween;

fn spawn_tween(mut commands: Commands) {
    let entity = TweenAnimationBuilder::new(0.0, 100.0, 0.6, EasingCurve::EaseOut)
        .spawn_into(&mut commands, None);
    commands.entity(entity).insert(ProgressTween);
}

fn read_value(
    mut tweens: Query<(&TweenAnimationState, &mut Text), With<ProgressTween>>,
) {
    for (state, mut text) in &mut tweens {
        text.0 = format!("{:.1}", state.value());
    }
}
```
