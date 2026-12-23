# AnimatedRotation

`AnimatedRotation` rotates a node around its centre. Use it to turn a child by a set number of turns.

## Usage

Create it with `AnimatedRotation::new(turns, duration)` for a timed transition. Use `AnimatedRotation::new_spring(turns, spring)` for a spring driver.

Optionally call `.turns(f32)` to set the starting rotation. Rotation is in turns. `1.0` is one full `360°` revolution.

The builder spawns an `AnimatedTransformState` with an initial `UiTransform`. It accepts `.duration(...)`, `.curve(...)`, `.on_end(bool)`, styling, and child APIs.

Retarget the state with `set_target_turns(turns)`. Call `set_timed_turns(turns, duration, curve)` for an explicit timed transition.

## Options

| Method | Effect |
| --- | --- |
| `.turns(f32)` | Set the starting rotation in turns. |
| `.duration(...)` | Set the timed duration. |
| `.curve(...)` | Set the timed curve. The default is linear. |
| `.on_end(bool)` | Set to `false` to suppress `AnimatedPrimitiveCompleted`. |

## Behaviour

### Motion and events

Timed transitions emit `AnimatedPrimitiveCompleted` once at settle, unless `.on_end(false)` suppresses it.

Any changed timed property re-bases the existing timed transform group from rendered values.

Under `UiMotionConfig`, timed rotation follows `ReducedMotionStyle::Scale` or `Snap`. Spring rotation always snaps when reduced motion is active.

Turning content can distract. Prefer reduced motion. Keep text or icons readable while they turn.

### Layout

Rotation uses `UiTransform`. Layout bounds do not change.

The state also carries scale and offset fields. This builder only seeds and writes rotation.

## Limitations

- Flutter's rotation alignment property is not modelled. Bevy rotates around the node centre. This is Flutter's default `Alignment.center`.

The demo status line reports cumulative turns and upright-relative degrees.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animatedrotation" title="AnimatedRotation interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animatedrotation)

## Try it

- Press **Rotate +90°** repeatedly. Starting from `0.00`, turns step through `0.25`, `0.50`, `0.75`, `1.00`, and keep accumulating past one full turn. Each click turns clockwise by a quarter turn.
- Whole turns are upright again. Each click retargets a `0.6 s` `EaseInOutCubic` transition.
- Press mid-rotation to retarget from the current angle. Watch the status line for target turns and degrees, then completion.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::motion::AnimatedTransformState;

#[derive(Component)]
struct Spinner;

fn spawn_spinner(mut commands: Commands) {
    let entity = AnimatedRotation::new(0.0, 0.4)
        .curve(EasingCurve::EaseInOut)
        .child(Container::new().size_px(48.0, 48.0).bg(Color::srgb(0.9, 0.6, 0.2)))
        .spawn_into(&mut commands, None);
    commands.entity(entity).insert(Spinner);
}

fn quarter_turn(mut spinners: Query<&mut AnimatedTransformState, With<Spinner>>) {
    for mut state in &mut spinners {
        state.set_target_turns(0.25);
    }
}
```
