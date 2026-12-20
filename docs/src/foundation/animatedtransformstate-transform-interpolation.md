# AnimatedTransformState & Transform Interpolation

`AnimatedTransformState` is the public shared state behind `AnimatedScale`, `AnimatedRotation`, and `AnimatedSlide`. It holds optional springs (`scale_x`, `scale_y`, `turns`, `offset_x`, `offset_y`) plus matching timed curves, a `MotionDriver`, an `emit_on_end` flag, and a pending completion flag. The three builders seed their own property and insert an initial `UiTransform`; you can also build the state directly, seed several properties, and co-locate it with `UiTransform` on any node. Each property has a spring and an optional timed override; a timed curve takes precedence while present, and spring setters clear the timed curve unless a timed driver is installed.

Retarget with `set_target_scale`, `set_target_scale_xy`, `set_target_turns`, and `set_target_offset`, or with explicit `set_timed_scale`, `set_timed_scale_xy`, `set_timed_turns`, and `set_timed_offset`. `set_duration_curve`, `set_driver`, and `clear_duration_curve` manage the driver; `scale_value()`, `turns_value()`, and `offset_value()` report rendered values. Only seeded or retargeted properties are written, so missing properties leave the authored `UiTransform` untouched. Missing springs are created settled at the requested value on the first retarget, so seed all desired starting values before animating; subsequent retargets animate from the current rendered values. Rotation is measured in turns (`1.0` is 360°) around the node centre, offsets are fractional percentages of the node's own size, and scale can be uniform or non-uniform. Any changed timed property re-bases the existing timed group, which completes with one `AnimatedPrimitiveCompleted` event.

`AnimatedTransformState` and `UiTransform` share an `AnimatedBox`; **Cycle pose** cycles three poses: identity (`scale 1.0`, `0` turns, `(0, 0)` offset), `scale 1.25` with `0.25` turns and offset `(+0.15, 0)`, and `scale 0.85` with `0.50` turns and offset `(-0.18, +0.08)`, over `0.6 s` with `EaseInOutCubic`. The status line names the pose and settlement. `AnimatedTransformState` is disjoint from `Node` and `UiOpacity`, so it can share an entity with `AnimatedBox` or `AnimatedOpacity`. Under `UiMotionConfig`, timed transforms follow `ReducedMotionStyle::Scale` or `Snap`, while spring transforms snap immediately.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animatedtransformstate-transform-interpolation" title="AnimatedTransformState & Transform Interpolation interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animatedtransformstate-transform-interpolation)

## Try it

Press **Cycle pose** to move the tile through its identity pose, a scale-and-rotate pose with a small positive offset, and a smaller rotated pose with a two-axis offset. Press again mid-transition to retarget scale, rotation, and offset together from their current values, and read the status line for the target pose and settle confirmation.

## Minimal example

```rust
use bevy::prelude::*;
use bevy::ui::{BackgroundColor, Node, UiTransform, Val};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::motion::AnimatedTransformState;

#[derive(Component)]
struct TransformDemo;

fn spawn_transform(mut commands: Commands) {
    let mut state = AnimatedTransformState::default();
    state.set_target_scale(1.0);
    state.set_target_turns(0.0);
    state.set_target_offset(Vec2::ZERO);
    state.set_duration_curve(0.4, EasingCurve::EaseOutBack);

    commands.spawn((
        state,
        UiTransform::default(),
        Node {
            width: Val::Px(64.0),
            height: Val::Px(64.0),
            ..default()
        },
        BackgroundColor(Color::srgb(0.35, 0.55, 0.95)),
        TransformDemo,
    ));
}

fn animate(mut q: Query<&mut AnimatedTransformState, With<TransformDemo>>) {
    for mut state in &mut q {
        state.set_target_scale(1.25);
        state.set_target_turns(0.25);
        state.set_target_offset(Vec2::new(0.25, -0.1));
    }
}
```
