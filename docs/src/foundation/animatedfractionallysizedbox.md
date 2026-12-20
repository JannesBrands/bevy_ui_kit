# AnimatedFractionallySizedBox

`AnimatedFractionallySizedBox` animates a child's size as a fraction of its parent, mirroring Flutter's widget. Create it with `AnimatedFractionallySizedBox::new(duration)` for timed transitions or `new_spring(spring)` for a spring driver, and use `uniform(factor, duration)` or `uniform_spring(factor, spring)` when both axes share a factor. Seed the starting fractions with `.width_factor(f32)` and `.height_factor(f32)`, and choose a static placement with `.alignment(Alignment)` (centered by default). A `None` factor is pass-through, rendering that axis at `100%`.

The builder always creates an inner `FractionallySizedLayer` node so factors can be retargeted later. The outer node keeps `Val::Auto` extents on fractional axes and shrink-wraps the inner node through the sizing pass. Retarget `AnimatedFractionallySizedBoxState` with `set_target_factors(width, height)`, `set_target_width_factor`, or `set_target_height_factor`, or with explicit `set_timed_factors`, `set_timed_width_factor`, and `set_timed_height_factor`. Factors are clamped to `>= 0.0`, non-finite inputs are ignored, and `None` clears an axis immediately to pass-through. `width_factor_value()` and `height_factor_value()` expose rendered values, and `inner` is the controlled child node.

Timed transitions default to `EasingCurve::Linear`, accept `.curve(...)`, and emit `AnimatedPrimitiveCompleted` once when the timed factor group settles unless `.on_end(false)` is set. Retargeting one changed axis re-seeds the other existing timed axis onto the same clock. Alignment is not animated, and a continuous `Alignment::Custom` snaps to the nearest discrete alignment. Factors above `1.0` overflow the outer box, which defaults to visible overflow. The demo toggles both factors between `0.40` and `0.85` inside a fixed `360×190` outer box over `0.5 s` with `EaseInOutCubic`, with reduced motion following `ReducedMotionStyle::Scale` or `Snap` (springs snap immediately).

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animatedfractionallysizedbox" title="AnimatedFractionallySizedBox interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animatedfractionallysizedbox)

## Try it

Press **Expand / shrink factors** to toggle both factors between `0.40` and `0.85` and watch the inner layer resize within the fixed `360×190` outer box. Press it again mid-transition to retarget from the rendered factors, and watch the status line report the target factors and completion.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::AnimatedFractionallySizedBoxState;

#[derive(Component)]
struct FractionDemo;

fn spawn_fraction(mut commands: Commands) {
    let entity = AnimatedFractionallySizedBox::uniform(0.5, 0.35)
        .alignment(Alignment::Center)
        .child(Container::new().size_px(48.0, 48.0).bg(Color::srgb(0.3, 0.6, 0.9)))
        .spawn_into(&mut commands, None);
    commands.entity(entity).insert(FractionDemo);
}

fn grow(mut boxes: Query<&mut AnimatedFractionallySizedBoxState, With<FractionDemo>>) {
    for mut state in &mut boxes {
        state.set_target_factors(Some(0.9), Some(0.7));
    }
}
```
