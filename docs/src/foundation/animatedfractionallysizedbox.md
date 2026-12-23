# AnimatedFractionallySizedBox

`AnimatedFractionallySizedBox` animates a child as a fraction of its parent. Use it to grow or shrink a child by proportion.

## Usage

Create it with `AnimatedFractionallySizedBox::new(duration)` for a timed transition. Use `new_spring(spring)` for a spring driver.

Use `uniform(factor, duration)` or `uniform_spring(factor, spring)` when both axes share one factor.

Seed the starting fractions with `.width_factor(f32)` and `.height_factor(f32)`. A `None` factor is pass-through. That axis renders at `100%`.

## Options

| Method | Effect |
| --- | --- |
| `.width_factor(f32)` / `.height_factor(f32)` | Seed the starting fraction for one axis. |
| `.alignment(Alignment)` | Set static placement. The default is centred. |
| `.curve(...)` | Set the timed curve. The default is `EasingCurve::Linear`. |
| `.on_end(false)` | Suppress `AnimatedPrimitiveCompleted`. |

Retarget `AnimatedFractionallySizedBoxState` with `set_target_factors(width, height)`, `set_target_width_factor`, or `set_target_height_factor`. For explicit timing, use `set_timed_factors`, `set_timed_width_factor`, or `set_timed_height_factor`.

`width_factor_value()` and `height_factor_value()` give the rendered values. `inner` is the controlled child node.

## Behaviour

### Layout

The builder always creates an inner `FractionallySizedLayer` node. This lets factors retarget later. The outer node keeps `Val::Auto` extents on fractional axes. It shrink-wraps the inner node through the sizing pass.

Factors clamp to `>= 0.0`. Non-finite inputs are ignored. `None` clears an axis at once to pass-through.

### Motion and events

Timed transitions emit `AnimatedPrimitiveCompleted` once when the timed factor group settles, unless `.on_end(false)` is set.

Retarget one changed axis and the other timed axis re-seeds onto the same clock.

Under `UiMotionConfig`, reduced motion follows `ReducedMotionStyle::Scale` or `Snap`. Springs snap at once.

## Limitations

- Alignment does not animate. A continuous `Alignment::Custom` snaps to the nearest discrete alignment.
- Factors above `1.0` overflow the outer box. Overflow defaults to visible.

The demo status line reports the target factors and completion.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animatedfractionallysizedbox" title="AnimatedFractionallySizedBox interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animatedfractionallysizedbox)

## Try it

- Press **Expand / shrink factors**. Both factors toggle between `0.40` and `0.85` in a fixed `360×190` outer box over `0.5 s` with `EaseInOutCubic`.
- Watch the inner layer resize. Press again mid-transition to retarget from the rendered factors.
- Read the status line for the target factors and completion.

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
