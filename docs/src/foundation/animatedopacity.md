# AnimatedOpacity

`AnimatedOpacity` creates a container whose children share a local `UiOpacity` value in `0.0..=1.0`. Construct it with `AnimatedOpacity::new(initial, duration)` for a timed transition, or `AnimatedOpacity::new_spring(initial, spring)` for a physics-driven fade. An authored `.opacity(...)` style is multiplied into the initial value so both contributions seed the start state. Retarget the spawned entity's `AnimatedOpacityState` with `set_target(opacity)` to use the installed driver, or call `set_timed(opacity, duration, curve)` for an explicit transition. Values are clamped into `0.0..=1.0`, and `set_duration_curve` can switch the state to a timed driver later.

Timed fades default to `EasingCurve::Linear`, emit `AnimatedPrimitiveCompleted` once when settled, and can silence that event with `.on_end(false)`. The state may share an entity with `AnimatedBoxState` because opacity writes `UiOpacity` while the box state writes `Node` and `BackgroundColor`. It must not be co-located with `AnimatedVisibilityState` or a cross-fade layer, which own the same opacity component. Unlike a visibility toggle, `AnimatedOpacity` keeps the node in layout and only changes painted opacity, so hidden content still occupies space.

The demo toggles a single green `Fade me` box between opacity `1.00` and `0.25` over `0.5 s` with `EaseInOut`; the faded content keeps its layout slot. Its status line reports the requested target opacity and timing, then updates to completion when the fade settles. Under `UiMotionConfig`, timed opacity follows `ReducedMotionStyle::Scale` or `Snap`, while a spring-based opacity snaps immediately whenever reduced motion is active. `AnimatedOpacity` does not collapse layout, so pair it with `AnimatedVisibility` or `Visibility` when hidden content must stop occupying space.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animatedopacity" title="AnimatedOpacity interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animatedopacity)

## Try it

Press **Fade / restore** to toggle the content between fully visible (`1.00`) and dimmed (`0.25`) over `0.5 s` with `EaseInOut`, then press it again mid-fade to reverse from the current opacity. Watch the status line report the target and confirm completion; note that the dimmed box still occupies its layout slot.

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
