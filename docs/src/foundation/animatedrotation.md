# AnimatedRotation

`AnimatedRotation` rotates a node around its centre, mirroring Flutter's widget. Create it with `AnimatedRotation::new(turns, duration)` for a timed transition or `AnimatedRotation::new_spring(turns, spring)` for a spring driver, and optionally call `.turns(f32)` to set the starting rotation. Rotation is measured in turns: `1.0` is one full 360° revolution. The builder spawns an `AnimatedTransformState` together with an initial `UiTransform`, and it accepts the usual `.duration(...)`, `.curve(...)`, `.on_end(bool)`, styling, and child APIs.

Retarget the spawned entity's `AnimatedTransformState` with `set_target_turns(turns)` to follow the installed driver, or call `set_timed_turns(turns, duration, curve)` for an explicit timed transition. Timed transitions default to linear easing and emit `AnimatedPrimitiveCompleted` once at settle unless `.on_end(false)` suppresses it. Any changed timed property re-bases the existing timed transform group from its rendered values. The state also carries scale and offset fields, but the rotation builder only seeds and writes rotation.

The demo's **Rotate +90°** button advances the tile through `0.00`, `0.25`, `0.50`, `0.75`, `1.00`, ... turns - turns keep accumulating past one full turn, so every click continues clockwise by a quarter turn (whole turns are upright again) - retargeting a `0.6 s` `EaseInOutCubic` transition each time while the status line reports cumulative turns and the upright-relative degrees. Under `UiMotionConfig`, timed rotation follows `ReducedMotionStyle::Scale` or `Snap`, while spring rotation always snaps when reduced motion is active. Rotation is applied through `UiTransform` and does not change layout bounds. Flutter's rotation alignment property is not modelled: Bevy rotates around the node centre, which is Flutter's default `Alignment.center`. Because spinning content can be distracting, prefer reduced motion and keep any text or icon readable while it turns.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animatedrotation" title="AnimatedRotation interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animatedrotation)

## Try it

Press **Rotate +90°** repeatedly to step the tile through quarter turns and back to its upright pose; pressing again mid-rotation retargets from the current angle. Watch the status line report the target turns and degrees, then confirm completion when the rotation settles.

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
