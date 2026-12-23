# AnimatedScale

`AnimatedScale` uniformly scales a node. Use it to grow or shrink a child in place.

## Usage

Create it with `AnimatedScale::new(scale, duration)` for a timed transition. Use `AnimatedScale::new_spring(scale, spring)` for a spring driver.

Optionally set the starting multiplier with `.scale(f32)`. `1.0` is the natural size.

The builder spawns an `AnimatedTransformState` with an initial `UiTransform`. It supports `.duration(...)`, `.curve(...)`, `.on_end(bool)`, styling, and children.

Retarget with `set_target_scale(scale)` on `AnimatedTransformState`. Use `set_target_scale_xy(x, y)` on the state for non-uniform scaling. `scale_value()` returns the rendered `Option<Vec2>`.

## Options

| Method | Effect |
| --- | --- |
| `.scale(f32)` | Set the starting multiplier. |
| `.duration(...)` | Set the timed duration. |
| `.curve(...)` | Set the timed curve. The default is `EasingCurve::Linear`. |
| `.on_end(false)` | Suppress `AnimatedPrimitiveCompleted`. |
| `set_timed_scale(scale, duration, curve)` | Run an explicit timed transition. |
| `set_timed_scale_xy(x, y, duration, curve)` | Run an explicit timed transition per axis. |

## Behaviour

### Layout

The transform is paint-only. Scaled content keeps its layout footprint. Scaling is around the node centre.

### Motion and events

Timed transitions emit `AnimatedPrimitiveCompleted` once when the timed transform group settles. `.on_end(false)` suppresses the event.

Retarget any transform property and the timed group re-bases from rendered values.

Under `UiMotionConfig`, timed scale follows `ReducedMotionStyle::Scale` or `Snap`. Spring scale snaps at once when reduced motion is active.

## Limitations

- Flutter's alignment property is not modelled. Scaling is around the node centre.
- Scale affects painted size only. Watch for overlap with neighbouring content above `1.0`.

The demo status line reports the target scale and completion.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animatedscale" title="AnimatedScale interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animatedscale)

## Try it

- Press **Scale up / down**. The tile toggles between `1.00` and `1.35` over `0.5 s` with `EaseOutBack`. The curve briefly overshoots the target.
- Press again mid-transition to retarget from the current scale. Surrounding layout does not move.
- Watch the status line for the target and completion.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::motion::AnimatedTransformState;

#[derive(Component)]
struct ScaleDemo;

fn spawn_scaled(mut commands: Commands) {
    let entity = AnimatedScale::new(1.0, 0.3)
        .curve(EasingCurve::EaseOutBack)
        .child(Container::new().size_px(56.0, 56.0).rounded(12.0).bg(Color::srgb(0.35, 0.65, 0.95)))
        .spawn_into(&mut commands, None);
    commands.entity(entity).insert(ScaleDemo);
}

fn pop(mut scales: Query<&mut AnimatedTransformState, With<ScaleDemo>>) {
    for mut state in &mut scales {
        state.set_target_scale(1.4);
    }
}
```
