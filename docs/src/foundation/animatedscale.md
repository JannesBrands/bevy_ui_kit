# AnimatedScale

`AnimatedScale` uniformly scales a node, mirroring Flutter's widget. Create it with `AnimatedScale::new(scale, duration)` for timed transitions or `AnimatedScale::new_spring(scale, spring)` for a spring driver, and optionally set the starting multiplier with `.scale(f32)`. A value of `1.0` is the node's natural size. The builder spawns an `AnimatedTransformState` with an initial `UiTransform`, and supports `.duration(...)`, `.curve(...)`, `.on_end(bool)`, styling, and children. The transform is paint-only, so scaled content does not change its layout footprint and scales around the node centre.

Retarget the spawned entity's `AnimatedTransformState` with `set_target_scale(scale)` for uniform scaling, or use `set_target_scale_xy(x, y)` for non-uniform scaling directly on the state. Explicit timed transitions are available through `set_timed_scale(scale, duration, curve)` and `set_timed_scale_xy(x, y, duration, curve)`, and `scale_value()` returns the rendered `Option<Vec2>`. Timed transitions default to `EasingCurve::Linear`, emit `AnimatedPrimitiveCompleted` once when the timed transform group settles, and can suppress that event with `.on_end(false)`. Retargeting any transform property re-bases the existing timed group from rendered values.

The demo toggles a single tile between scale `1.00` and `1.35` over `0.5 s` with `EaseOutBack`, letting you observe the slight overshoot while surrounding layout stays fixed. The status line reports the target scale and completion. Under `UiMotionConfig`, timed scale follows `ReducedMotionStyle::Scale` or `Snap`, while spring scale snaps immediately when reduced motion is active. Flutter's alignment property is not modelled; scaling happens around the node centre. Because scale affects painted size only, watch for overlap with neighbouring content when scaling above `1.0`.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animatedscale" title="AnimatedScale interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animatedscale)

## Try it

Press **Scale up / down** to toggle the tile between `1.00` and `1.35`, watching the `EaseOutBack` curve briefly overshoot the target. Press it again mid-transition to retarget from the current scale, note that surrounding layout does not move, and watch the status line report the target and completion.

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
