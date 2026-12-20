# SlideTransition

`SlideTransition` binds an `AnimationValue<Vec2>` handle to a node's `UiTransform` translation, mirroring Flutter's explicit slide transition. Add the component with `SlideTransition::new(animation_entity)` to a node carrying a `UiTransform`. Every frame the plugin's transition step writes the handle's `Vec2` as a fractional offset: `(dx, dy)` translates the node by `width * dx` and `height * dy`, stored as a percentage `Val2` so the motion stays resolution independent. Translation is paint-only and does not change layout.

The handle can be controller-bound (`AnimationValue::new(begin, end, controller)`) or manually driven (`AnimationValue::manual(offset)` plus `set_value`). Register the vector stepper with `register_animation_value_system::<Vec2>(&mut app)`; the plugin registers no generic handle system. `UiTransform`'s translation field is shared with `AnimatedSlide`, so do not co-locate `SlideTransition` with `AnimatedSlide` or any other writer of the same transform property. Removing the component or handle entity stops writes and leaves the last translation in place. Under `TickerModeNode` gating, writes are held and catch up on resume.

The demo drives `SlideTransition` from a manual `AnimationValue<Vec2>` handle and pairs it with an `AnimatedSlide` proxy that eases to the same offset over `0.5 s` with `EaseInOutCubic`. **Slide left / right** toggles the handle between `(-0.35, 0.0)` and `(0.35, 0.0)` and reports the handle offset in the status line; the proxy's completion updates the label. Because the manual handle attaches no controller, `SlideTransition` applies each written offset directly while the proxy supplies eased motion; reduced motion is handled by a driving controller's `AnimationBehavior` and `UiMotionConfig` when one is present. Offsets are fractions of the node's own bounds rather than absolute pixels, so the same handle works across different node sizes.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-slidetransition" title="SlideTransition interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-slidetransition)

## Try it

Press **Slide left / right** to toggle the manual handle between `-0.35` and `+0.35` horizontally and watch the bound node translate immediately while the paired `AnimatedSlide` proxy eases to the same offset. Press again mid-transition to reverse the proxy from its current position, and watch the status line report the handle offset and proxy completion.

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
