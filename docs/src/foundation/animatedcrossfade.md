# AnimatedCrossFade

`AnimatedCrossFade` cross-fades between two children, mirroring Flutter's widget. Create it with `AnimatedCrossFade::new(show_first, duration)` and supply the layers with `.first(child)` and `.second(child)`. Configure `.curve(...)` for both layers, or separately with `.first_curve(...)` and `.second_curve(...)`; set a hide duration with `.reverse_duration(...)`. Layout options include `.alignment(Alignment)` (`TopCenter` by default), `.clip_behavior(UiClipBehavior)` (`HardEdge` by default), and `.size_curve(...)` (linear by default) or `.size_curve_none()`. `CrossFadeLayoutBuilder::Stack` is the only layout builder and is recorded for API parity.

Both children are wrapped in opacity layers that share one grid cell, so the container sizes itself to the larger child by default. With a `size_curve`, the container measures both layers and tweens its width and height toward the currently shown child. Retarget the spawned `AnimatedCrossFadeState` with `toggle()` or `set_show_first(bool)`. A single progress controller runs from `0.0` (first child) to `1.0` (second child) and retargets proportionally, so interrupting a fade at progress `p` reaches the opposite end in the remaining fraction of the full duration. `first_value()` and `second_value()` report the shaped opacities, and `AnimatedPrimitiveCompleted` fires once when the transition settles.

The demo cross-fades between a blue `230×110` first child and an orange `320×170` second child over `0.45 s` with `EaseInOut`, using a `0.30 s` reverse duration and `EaseInOutCubic` size interpolation, and reports the pending child and completion in the status line. Under `UiMotionConfig`, timed fades follow `ReducedMotionStyle::Scale` or `Snap`. Custom `layoutBuilder` callbacks and Flutter's `excludeBottomFocus` option are not modelled; both layers remain present and participate in layout.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animatedcrossfade" title="AnimatedCrossFade interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animatedcrossfade)

## Try it

Press **Switch first / second** to cross-fade between the two cards and watch the container size interpolate between `230×110` and `320×170`. Press it again mid-fade to see proportional retargeting of the fade and size tween, and watch the status line report the incoming child and completion.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::motion::AnimatedCrossFadeState;

#[derive(Component)]
struct FadeCard;

fn spawn_cross_fade(mut commands: Commands) {
    let entity = AnimatedCrossFade::new(true, 0.3)
        .curve(EasingCurve::EaseInOut)
        .first(UiText::new("Front"))
        .second(UiText::new("Back"))
        .size_curve(EasingCurve::EaseOut)
        .spawn_into(&mut commands, None);
    commands.entity(entity).insert(FadeCard);
}

fn toggle(mut cards: Query<&mut AnimatedCrossFadeState, With<FadeCard>>) {
    for mut state in &mut cards {
        state.toggle();
    }
}
```
