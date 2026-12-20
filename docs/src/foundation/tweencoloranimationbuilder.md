# TweenColorAnimationBuilder

`TweenColorAnimationBuilder` is the colour analogue of `TweenAnimationBuilder`, mirroring Flutter's `TweenAnimationBuilder<Color>`. Construct it with `TweenColorAnimationBuilder::new(begin, end, duration_secs, curve)`; the builder spawns a plain node carrying `TweenColorAnimationState`. Bevy has no builder callback, so host systems read the animated `Color` from `TweenColorAnimationState::value()` and apply it to whatever component or effect needs it, such as a `BackgroundColor` or `BorderColor`.

Retarget with `set_end(color)` to animate from the currently rendered colour over the full duration; retargeting to the same colour is ignored. Colours are interpolated in sRGB, matching Flutter's `Color.lerp`, and `begin == end` starts completed without animating or emitting a completion event. The plugin advances the state and emits `AnimatedPrimitiveCompleted` once when the transition completes. The state also exposes its `ColorTween`, `TimedColor`, `duration_secs`, and `curve` fields for inspection. Unlike the scalar state, there is no proportional retarget method on the colour state.

The demo toggles a colour tween between blue and orange over `0.7 s` with `EaseInOut`, while a paired `AnimatedBox` swatch animates its fill over the same timing because the builder node itself only shows a static label. The status line reports the target colour and completion. Under `UiMotionConfig`, the timed colour curve follows `ReducedMotionStyle::Scale` or `Snap`. The builder only interpolates a colour value; it does not automatically paint a node, so your system decides which entity or style property receives the result.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-tweencoloranimationbuilder" title="TweenColorAnimationBuilder interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-tweencoloranimationbuilder)

## Try it

Press **Toggle tween colour** to retarget the colour tween between blue and orange, pressing again mid-transition to animate from the currently rendered colour. Watch the paired swatch change fill, and read the status line for the target colour and completion.

## Minimal example

```rust
use bevy::prelude::*;
use bevy::ui::BackgroundColor;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::motion::{
    TweenColorAnimationBuilder, TweenColorAnimationState,
};

#[derive(Component)]
struct ColorTweenDemo;

fn spawn_color_tween(mut commands: Commands) {
    let entity = TweenColorAnimationBuilder::new(
        Color::srgb(0.1, 0.3, 0.9),
        Color::srgb(0.95, 0.4, 0.2),
        0.5,
        EasingCurve::EaseInOut,
    )
    .spawn_into(&mut commands, None);
    commands.entity(entity).insert(ColorTweenDemo);
}

fn apply_color(
    mut q: Query<(&TweenColorAnimationState, &mut BackgroundColor), With<ColorTweenDemo>>,
) {
    for (state, mut bg) in &mut q {
        bg.0 = state.value();
    }
}
```
