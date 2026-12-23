# AnimatedBox

`AnimatedBox` animates a box's size, radius, colour, padding, and margin. It mirrors Flutter's `AnimatedContainer`. Use it when a container must change smoothly between two looks.

## Usage

Author the starting look with `Styled` builders such as `.size_px(...)`, `.rounded(...)`, `.bg(...)`, `.padding(...)`, and `.margin(...)`. These values seed the internal springs.

Retarget the spawned `AnimatedBoxState` to change width, height, uniform corner radius, background colour, and pixel padding or margin edges.

Use `set_timed_size`, `set_timed_bg`, `set_timed_radius`, `set_timed_padding`, and `set_timed_margin` for an explicit duration and `EasingCurve`. Use the `set_target_*` setters to follow the installed driver.

## Options

| Method | Effect |
| --- | --- |
| `AnimatedBox::new(duration)` | Install a timed driver. The default curve is `EasingCurve::Linear`. |
| `AnimatedBox::new_spring(spring)` | Install a spring driver from a `SpringDescription`. |
| `.curve(...)` | Set the timed curve. |
| `.duration(...)` | Set the timed duration. |
| `.on_end(false)` | Suppress `AnimatedPrimitiveCompleted`. The driver does not change. |

## Behaviour

### Motion

Timed transitions end at a set time. Springs settle asymptotically and can be interrupted.

All active timed properties share one clock. Retarget one property and the others re-base from their rendered values.

Under `UiMotionConfig`, timed curves follow `ReducedMotionStyle::Scale` (`20×` speed) by default, or `Snap`. Springs always snap.

### Events

A timed transition emits `AnimatedPrimitiveCompleted` once when the timed property group settles. Springs never emit it.

Switching to a spring first pins the springs to the rendered pose. The demo status line reports the active driver and target pose. Timed legs append a completion note.

## Limitations

- Transform is not part of this state. Co-locate `AnimatedTransformState` on the same entity for scale, rotation, or slide.
- `transform`, alignment, and clip behaviour do not tween.
- Only pixel padding and margin edges animate.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animatedbox" title="AnimatedBox interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animatedbox)

## Try it

- Use **Toggle target**. The box switches between a collapsed `140×76`, `16 px`-radius blue target and an expanded `250×124`, `40 px`-radius orange target.
- Use **Switch timed / spring**. Compare the timed `0.45 s` `EaseOutBack` driver with the spring driver (`m = 1`, `k = 320`, `c = 20`).
- Toggle again mid-transition. The box retargets from the current pose. Watch the status line for the driver and completion.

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
