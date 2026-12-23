# AnimatedOpacity

`AnimatedOpacity` fades a container's children together. Use it when content must dim without leaving layout.

## Usage

Create it with `AnimatedOpacity::new(initial, duration)` for a timed fade. Use `AnimatedOpacity::new_spring(initial, spring)` for a physics-driven fade.

Children share one local `UiOpacity` value in `0.0..=1.0`. An authored `.opacity(...)` style multiplies into the initial value. Both values seed the start state.

Retarget the spawned `AnimatedOpacityState` with `set_target(opacity)` to use the installed driver. Call `set_timed(opacity, duration, curve)` for an explicit transition. Values clamp into `0.0..=1.0`.

## Options

| Method | Effect |
| --- | --- |
| `.curve(...)` | Set the timed curve. The default is `EasingCurve::Linear`. |
| `.on_end(false)` | Suppress `AnimatedPrimitiveCompleted`. |
| `set_duration_curve(...)` | Switch the state to a timed driver later. |

## Behaviour

### Motion and events

Timed fades emit `AnimatedPrimitiveCompleted` once when settled. `.on_end(false)` silences the event.

Under `UiMotionConfig`, timed opacity follows `ReducedMotionStyle::Scale` or `Snap`. A spring opacity snaps at once when reduced motion is active.

### Layout

`AnimatedOpacity` keeps the node in layout. Only painted opacity changes. Hidden content still occupies space.

### Sharing an entity

The state may share an entity with `AnimatedBoxState`. Opacity writes `UiOpacity`. The box state writes `Node` and `BackgroundColor`.

## Limitations

- Layout does not collapse. Pair with `AnimatedVisibility` or `Visibility` when hidden content must stop occupying space.
- Do not co-locate with `AnimatedVisibilityState` or a cross-fade layer. Both own the same opacity component.

The demo status line reports the requested target opacity and timing, then completion when the fade settles.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animatedopacity" title="AnimatedOpacity interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animatedopacity)

## Try it

- Press **Fade / restore**. The green `Fade me` box toggles between opacity `1.00` and `0.25` over `0.5 s` with `EaseInOut`.
- Press it again mid-fade. The fade reverses from the current opacity. The dimmed box still occupies its layout slot.
- Watch the status line for the target and completion.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::AnimatedOpacityState;

#[derive(Component)]
struct FadeDemo;

fn spawn_fade(mut commands: Commands) {
    let entity = AnimatedOpacity::new(1.0, 0.3)
        .curve(EasingCurve::EaseInOut)
        .child(UiText::new("Fade me"))
        .spawn_into(&mut commands, None);
    commands.entity(entity).insert(FadeDemo);
}

fn fade_out(mut fades: Query<&mut AnimatedOpacityState, With<FadeDemo>>) {
    for mut state in &mut fades {
        state.set_target(0.25);
    }
}
```
