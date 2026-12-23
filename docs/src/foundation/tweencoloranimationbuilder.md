# TweenColorAnimationBuilder

`TweenColorAnimationBuilder` is the colour analogue of `TweenAnimationBuilder`, mirroring Flutter's `TweenAnimationBuilder<Color>`. Use it to animate one `Color` value over time.

## Usage

Construct it with `TweenColorAnimationBuilder::new(begin, end, duration_secs, curve)`. The builder spawns a plain node carrying `TweenColorAnimationState`.

Bevy has no builder callback. So host systems read the animated `Color` from `TweenColorAnimationState::value()`. Apply it to whatever component or effect needs it, such as a `BackgroundColor` or `BorderColor`.

The state also exposes its `ColorTween`, `TimedColor`, `duration_secs`, and `curve` fields for inspection.

## Options

| Method | Effect |
| --- | --- |
| `set_end(color)` | Animate from the currently rendered colour over the full duration. |

Retargeting to the same colour is ignored. Unlike the scalar state, there is no proportional retarget method on the colour state.

## Behaviour

Colours are interpolated in sRGB, matching Flutter's `Color.lerp`. `begin == end` starts completed without animating or emitting a completion event.

The plugin advances the state. It emits `AnimatedPrimitiveCompleted` once when the transition completes. Under `UiMotionConfig`, the timed colour curve follows `ReducedMotionStyle::Scale` or `Snap`.

The demo toggles a colour tween between blue and orange over `0.7 s` with `EaseInOut`. A paired `AnimatedBox` swatch animates its fill over the same timing. The builder node itself only shows a static label. The status line reports the target colour and completion.

## Limitations

The builder only interpolates a colour value. It does not automatically paint a node. Your system decides which entity or style property receives the result.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-tweencoloranimationbuilder" title="TweenColorAnimationBuilder interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-tweencoloranimationbuilder)

## Try it

1. Press **Toggle tween colour**. The colour tween retargets between blue and orange.
2. Press it again mid-transition to animate from the currently rendered colour.
3. Watch the paired swatch change fill.
4. Read the status line for the target colour and completion.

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
