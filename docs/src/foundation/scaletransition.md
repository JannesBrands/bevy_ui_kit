# ScaleTransition

`ScaleTransition` binds an `AnimationValue<f32>` handle to a node's uniform `UiTransform` scale, mirroring Flutter's explicit scale transition. Add it with `ScaleTransition::new(animation_entity)` to a node carrying a `UiTransform`. Each frame the plugin's transition step writes the handle value as a uniform scale factor: a value of `v` paints the node `v` times its normal size around its centre. Scaling is paint-only, so it does not affect layout, and it is applied through `UiTransform`.

The handle can be controller-bound, manually driven, or curved. For a curved scalar binding, create `AnimationValue::curved(begin, end, controller, curve, reverse_curve)` (the `CurvedAnimation` alias) or call `set_curve_transform` on a handle. Register the scalar stepper with `register_animation_value_system::<f32>(&mut app)` when building the app. `UiTransform`'s scale field is shared with `AnimatedScale`, so do not co-locate both on one node. Removing the component or handle stops writes and leaves the last scale in place. Under `TickerModeNode` gating, writes are held and catch up on resume.

The demo drives `ScaleTransition` from a manual `AnimationValue<f32>` handle and pairs it with an `AnimatedScale` proxy that eases to the same scale over `0.5 s` with `EaseOutBack`. **Scale up / down** toggles the handle between `1.0` and `1.25` and reports the handle scale in the status line; the proxy's completion updates the label. Because the manual handle attaches no controller, `ScaleTransition` applies each written scale directly while the proxy supplies eased overshoot; reduced motion is governed by a driving controller's `AnimationBehavior` and `UiMotionConfig` when one is present. Because the transition only writes scale, surrounding layout does not shift and overlapping neighbours are possible at large scale factors.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-scaletransition" title="ScaleTransition interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-scaletransition)

## Try it

Press **Scale up / down** to toggle the manual handle between `1.0` and `1.25` and watch the bound node's scale change immediately while the paired `AnimatedScale` proxy eases with overshoot. Press again mid-transition to retarget the proxy from its current scale, and watch the status line report the handle scale and proxy completion.

## Minimal example

```rust
use bevy::prelude::*;
use bevy::ui::{Node, UiTransform};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::motion::register_animation_value_system;

fn spawn_scale(mut commands: Commands) {
    let controller = commands.spawn(AnimationControllerState::new(0.8)).id();
    let scale = commands
        .spawn(AnimationValue::curved(
            0.8,
            1.25,
            controller,
            EasingCurve::EaseOutBack,
            None,
        ))
        .id();
    commands.spawn((
        ScaleTransition::new(scale),
        UiTransform::default(),
        Node::default(),
    ));
}

fn register(app: &mut App) {
    register_animation_value_system::<f32>(app);
}
```
