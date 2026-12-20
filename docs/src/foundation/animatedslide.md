# AnimatedSlide

`AnimatedSlide` translates a node by a fraction of its own size, mirroring Flutter's widget. Create it with `AnimatedSlide::new(offset, duration)` for timed transitions or `AnimatedSlide::new_spring(offset, spring)` for a spring driver, and optionally set the starting offset with `.offset(Vec2)`. The offset is fractional: `(0.5, 0.0)` shifts the node by half its width and `(0.0, 1.0)` by its full height. The builder spawns an `AnimatedTransformState` with an initial `UiTransform`, and supports `.duration(...)`, `.curve(...)`, `.on_end(bool)`, styling, and children.

Retarget the spawned entity's `AnimatedTransformState` with `set_target_offset(offset)` to use the installed driver, or call `set_timed_offset(offset, duration, curve)` for an explicit timed transition. The offset is stored as a percentage `Val2` translation on `UiTransform`, keeping it resolution independent, and `offset_value()` returns the rendered `Option<Vec2>`. Timed transitions default to `EasingCurve::Linear`, emit `AnimatedPrimitiveCompleted` once when the timed group settles, and can be silenced with `.on_end(false)`. Retargeting any transform property re-bases existing timed properties from their rendered values.

The demo toggles a node between fractional offsets `(-0.55, 0.0)` and `(0.60, 0.0)` over `0.5 s` with `EaseInOutCubic`, reporting the target offset and completion in the status line. Under `UiMotionConfig`, timed slides follow `ReducedMotionStyle::Scale` or `Snap`, while spring slides snap immediately under reduced motion. Translation is paint-only and does not affect layout, and Flutter's alignment property is not modelled. The offset is relative to the node's own bounds rather than its parent, so large offsets can move content outside its container.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animatedslide" title="AnimatedSlide interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animatedslide)

## Try it

Press **Slide left / right** to toggle the node between the left and right fractional offsets, and press it again mid-flight to retarget from the current translation. Watch the status line report the target offset, note that surrounding layout does not reflow, and confirm completion when the slide settles.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::motion::AnimatedTransformState;

#[derive(Component)]
struct SlideDemo;

fn spawn_slide(mut commands: Commands) {
    let entity = AnimatedSlide::new(Vec2::ZERO, 0.35)
        .curve(EasingCurve::EaseInOut)
        .child(Container::new().size_px(72.0, 44.0).rounded(10.0).bg(Color::srgb(0.55, 0.4, 0.9)))
        .spawn_into(&mut commands, None);
    commands.entity(entity).insert(SlideDemo);
}

fn slide_away(mut slides: Query<&mut AnimatedTransformState, With<SlideDemo>>) {
    for mut state in &mut slides {
        state.set_target_offset(Vec2::new(0.5, 0.0));
    }
}
```
