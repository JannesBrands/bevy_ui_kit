# SlideTransition

`SlideTransition` binds an `AnimationValue<Vec2>` handle to a node's `UiTransform` translation. It mirrors Flutter's explicit slide transition. The offset is a fraction of the node's own bounds, not absolute pixels, so one handle works across different node sizes.

## Usage

Add the component with `SlideTransition::new(animation_entity)` to a node that carries a `UiTransform`. Spawn a handle entity for it: `AnimationValue::new(begin, end, controller)` for a controller-bound handle, or `AnimationValue::manual(offset)` plus `set_value` for a manual one.

Register the vector stepper with `register_animation_value_system::<Vec2>(&mut app)`. The plugin registers no generic handle system, so this call is yours to make.

## Behaviour

Every frame, the plugin's transition step writes the handle's `Vec2` as a fractional offset. `(dx, dy)` translates the node by `width * dx` and `height * dy`. The result is stored as a percentage `Val2`, so the motion stays resolution independent. Translation is paint-only and does not change layout.

Removing the component or the handle entity stops the writes. The last translation stays in place. Under `TickerModeNode` gating, the binding is not written at all. It does not track live while hidden. A manually moved handle lands in one step when the gate re-opens. Reduced motion is handled by a driving controller's `AnimationBehavior` and `UiMotionConfig` when one is present.

In the demo, a manual `AnimationValue<Vec2>` handle drives the node. A paired `AnimatedSlide` proxy eases to the same offset over `0.5 s` with `EaseInOutCubic`. Because the manual handle attaches no controller, `SlideTransition` applies each written offset directly. The proxy supplies the eased motion.

## Limitations

- Do not co-locate `SlideTransition` with `AnimatedSlide` or any other writer of the same `UiTransform` translation property. The field is shared, and writers overwrite each other.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-slidetransition" title="SlideTransition interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-slidetransition)

## Try it

- Press **Slide left / right** to toggle the manual handle between `(-0.35, 0.0)` and `(0.35, 0.0)`. The bound node translates immediately, while the paired `AnimatedSlide` proxy eases to the same offset.
- Press again mid-transition to reverse the proxy from its current position.
- Watch the status line report the handle offset and the proxy completion. The proxy label updates when its motion completes.

## Minimal example

```rust
use bevy::prelude::*;
use bevy::ui::{Node, UiTransform};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::motion::register_animation_value_system;

fn spawn_slide(mut commands: Commands) {
    let controller = commands.spawn(AnimationControllerState::new(0.7)).id();
    let offset = commands
        .spawn(AnimationValue::new(
            Vec2::new(-0.5, 0.0),
            Vec2::ZERO,
            controller,
        ))
        .id();
    commands.spawn((
        SlideTransition::new(offset),
        UiTransform::default(),
        Node::default(),
    ));
}

fn register(app: &mut App) {
    register_animation_value_system::<Vec2>(app);
}
```
