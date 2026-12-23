# AnimatedVisibility

`AnimatedVisibility` is a Bevy extension that fades a container in and out. It collapses the container from layout when fully hidden. Use it to show and hide content with a fade.

## Usage

Create a timed fade with `AnimatedVisibility::new(visible, duration)`.

Create a spring-driven fade with `AnimatedVisibility::new_spring(visible, spring)`.

Call `AnimatedVisibilityState::set_visible(bool)` on the spawned entity.

Timed builders automatically insert `AnimatedVisibilityTimed`.

## Options

| Method | Effect |
|---|---|
| `.reverse_duration(...)` | Hide-leg duration |
| `.switch_out_curve(...)` | Hide-leg curve |
| `.visible_display(Display)` | Display restored while visible; flex by default |
| `.duration(...)` | Duration |
| `.curve(...)` | Curve |
| `.on_end(bool)` | On-end flag |
| `.opacity(...)` | Static base opacity via `AnimatedVisibilityStyle` |

## Behaviour

- Hiding animates progress toward `0.0`.
- Hiding applies `Display::None` only after the fade.
- Showing restores the visible display mode immediately while fading in.
- An authored `.opacity(...)` is preserved as a static base opacity multiplied into the animated progress.
- `AnimatedVisibilityTimed` watches logical visibility flips.
- It starts a fade using the configured reverse duration and switch-out curve.
- You can also insert `AnimatedVisibilityTimed` manually.
- Call `set_visible(visible, current, duration, curve)` on it.
- Configure `.reverse_duration(...)` or `.switch_out_curve(...)` on it.
- Clear the override with `.clear()`.
- Read `.value()`.
- Completion emits `AnimatedPrimitiveCompleted` once per timed fade.
- The demo toggles a single `280×110` purple panel.
- The show transition is `0.45 s` with `EaseInOutCubic`.
- The hide transition is `0.30 s` with `EaseIn`.
- The hide transition collapses the node to `Display::None` only after the fade.
- The status line reports whether it is showing or hiding and completion.
- Under `UiMotionConfig`, timed fades follow `ReducedMotionStyle::Scale` or `Snap`.
- Under `UiMotionConfig`, spring progress snaps immediately.

## Limitations

- `AnimatedVisibility` is exclusive with `AnimatedBoxState` because both write `Node`.
- It must not share an entity with `AnimatedOpacityState` because both own `UiOpacity`.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animatedvisibility" title="AnimatedVisibility interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animatedvisibility)

## Try it

- Press **Toggle visibility** to hide the panel.
- Watch it fade out before collapsing out of layout.
- Press it again to restore its display mode and fade back in.
- Press mid-transition to reverse from the current fade.
- Read the status line for the active timing and completion.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::motion::AnimatedVisibilityState;

#[derive(Component)]
struct TogglePanel;

fn spawn_panel(mut commands: Commands) {
    let entity = AnimatedVisibility::new(true, 0.25)
        .curve(EasingCurve::EaseInOut)
        .reverse_duration(0.15)
        .switch_out_curve(EasingCurve::EaseOut)
        .child(UiText::new("Visible panel"))
        .spawn_into(&mut commands, None);
    commands.entity(entity).insert(TogglePanel);
}

fn hide(mut panels: Query<&mut AnimatedVisibilityState, With<TogglePanel>>) {
    for mut state in &mut panels {
        state.set_visible(false);
    }
}
```
