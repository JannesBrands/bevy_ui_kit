# AnimatedSlide

`AnimatedSlide` translates a node by a fraction of its own size. Use it to slide content in or out.

## Usage

Create it with `AnimatedSlide::new(offset, duration)` for a timed slide. Use `AnimatedSlide::new_spring(offset, spring)` for a spring driver.

Optionally set the starting offset with `.offset(Vec2)`. The offset is fractional. `(0.5, 0.0)` shifts by half the width. `(0.0, 1.0)` shifts by the full height.

The builder spawns an `AnimatedTransformState` with an initial `UiTransform`. It supports `.duration(...)`, `.curve(...)`, `.on_end(bool)`, styling, and children.

Retarget the spawned `AnimatedTransformState` with `set_target_offset(offset)`. Call `set_timed_offset(offset, duration, curve)` for an explicit timed transition.

## Options

| Method | Effect |
| --- | --- |
| `.offset(Vec2)` | Set the starting fractional offset. |
| `.duration(...)` | Set the timed duration. |
| `.curve(...)` | Set the timed curve. The default is `EasingCurve::Linear`. |
| `.on_end(false)` | Suppress `AnimatedPrimitiveCompleted`. |

## Behaviour

### Layout

Translation is paint-only. Layout does not change, and other content does not reflow.

The offset is stored as a percentage `Val2` translation on `UiTransform`. It stays resolution independent. `offset_value()` returns the rendered `Option<Vec2>`.

### Motion and events

Timed transitions emit `AnimatedPrimitiveCompleted` once when the timed group settles. `.on_end(false)` silences the event.

Retarget any transform property and existing timed properties re-base from rendered values.

Under `UiMotionConfig`, timed slides follow `ReducedMotionStyle::Scale` or `Snap`. Spring slides snap at once under reduced motion.

## Limitations

- Flutter's alignment property is not modelled.
- The offset is relative to the node's own bounds, not its parent. Large offsets can move content outside its container.

The demo status line reports the target offset and completion.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animatedslide" title="AnimatedSlide interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animatedslide)

## Try it

- Press **Slide left / right**. The node toggles between offsets `(-0.55, 0.0)` and `(0.60, 0.0)` over `0.5 s` with `EaseInOutCubic`.
- Press again mid-flight to retarget from the current translation. Surrounding layout does not reflow.
- Watch the status line for the target offset and completion.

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
