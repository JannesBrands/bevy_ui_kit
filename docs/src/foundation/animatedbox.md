# AnimatedBox

`AnimatedBox` mirrors Flutter's `AnimatedContainer` as a declarative Bevy UI node. Author the starting look with `Styled` builders such as `.size_px(...)`, `.rounded(...)`, `.bg(...)`, `.padding(...)`, and `.margin(...)`; those authored values seed the internal springs. Retarget the spawned entity's `AnimatedBoxState` to animate width, height, uniform corner radius, background colour, and pixel padding or margin edges. The explicit `set_timed_size`, `set_timed_bg`, `set_timed_radius`, `set_timed_padding`, and `set_timed_margin` methods take a duration and an `EasingCurve`, while the `set_target_*` setters follow the driver installed by `AnimatedBox::new(duration)` or `AnimatedBox::new_spring(spring)`.

`AnimatedBox::new` selects a timed driver with `EasingCurve::Linear` by default, and `.curve(...)` or `.duration(...)` adjusts that choice. `new_spring` takes a `SpringDescription` for interruptible physics. Timed transitions complete deterministically and emit `AnimatedPrimitiveCompleted` once when the timed property group settles; `.on_end(false)` suppresses that event without changing the driver. Springs settle asymptotically and never emit that completion event. All active timed properties share one clock, so retargeting one property re-bases the others from their rendered values. Transform animation is not part of this state; co-locate `AnimatedTransformState` on the same entity for scale, rotation, or slide.

The demo toggles a box between a collapsed `140×76`, 16 px-radius blue target and an expanded `250×124`, 40 px-radius orange target. A second button switches the same `AnimatedBoxState` between a timed `0.45 s` `EaseOutBack` driver and a spring driver (`m = 1, k = 320, c = 20`); switching to the spring first pins the springs to the rendered pose, and the status line reports the active driver and target pose (noting that springs settle asymptotically and emit no completion event, while timed legs append a completion note). Under `UiMotionConfig`, timed curves follow `ReducedMotionStyle::Scale` (20× speed) by default or `Snap`, whereas springs always snap. `AnimatedBox` does not tween `transform`, alignment, or clip behaviour, and only pixel padding and margin edges are animated.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animatedbox" title="AnimatedBox interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animatedbox)

## Try it

Use **Toggle target** to switch the box between its collapsed and expanded sizes, colours, and corner radii, then use **Switch timed / spring** to compare the timed `0.45 s` `EaseOutBack` transition with the spring driver. Toggle again mid-transition to retarget from the current pose, and watch the status line for driver and completion updates.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::AnimatedBoxState;

#[derive(Component)]
struct BoxDemo;

fn spawn_box(mut commands: Commands) {
    let entity = AnimatedBox::new(0.35)
        .size_px(56.0, 56.0)
        .rounded(14.0)
        .bg(Color::srgb(0.26, 0.52, 0.96))
        .curve(EasingCurve::EaseOutBack)
        .spawn_into(&mut commands, None);
    commands.entity(entity).insert(BoxDemo);
}

fn expand(mut boxes: Query<&mut AnimatedBoxState, With<BoxDemo>>) {
    for mut state in &mut boxes {
        state.set_target_size(96.0, 96.0);
        state.set_target_radius(28.0);
        state.set_target_bg(Color::srgb(0.96, 0.52, 0.26));
    }
}
```
