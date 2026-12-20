# TweenAnimationBuilder

`TweenAnimationBuilder` is the scalar counterpart of Flutter's `TweenAnimationBuilder<T>`: it owns a tween range and a timed transition, and exposes the current interpolated value on the spawned entity. Construct it with `TweenAnimationBuilder::new(begin, end, duration_secs, curve)`. The builder spawns a plain node carrying `TweenAnimationState` (plus any styled children), and Bevy has no builder callback, so host systems read the animated value from `TweenAnimationState::value()` each frame and write it wherever it is needed.

Retarget with `set_end(end)` to animate from the currently rendered value over the full duration; a retarget to the same end is ignored. `set_end_proportional(end)` instead scales the remaining duration by the remaining distance relative to the old tween range, matching controller-style proportional retargeting. `begin == end` starts completed and never animates or emits a completion event. The plugin advances the state, and `AnimatedPrimitiveCompleted` fires once when the transition completes. The state exposes `tween`, `timed`, `duration_secs`, and `curve` for inspection.

The demo retargets a `0.0 ↔ 1.0` scalar tween over `0.8 s` with `EaseOutCubic` while a paired `AnimatedBox` proxy animates its width between `120 px` and `320 px` over the same timing, since the builder node itself only shows a static label. The status line reports the current target and completion. Under `UiMotionConfig`, the timed curve follows `ReducedMotionStyle::Scale` or `Snap`. This builder handles scalar `f32` values only; use `TweenColorAnimationBuilder` for colours or `TweenSequence` for multi-segment curves.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-tweenanimationbuilder" title="TweenAnimationBuilder interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-tweenanimationbuilder)

## Try it

Press **Toggle tween target** to retarget the scalar tween and the paired proxy between `0.0` and `1.0`, pressing again mid-flight to restart from the current value. Watch the proxy box animate its width between `120 px` and `320 px`, and read the status line for the target and completion.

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
