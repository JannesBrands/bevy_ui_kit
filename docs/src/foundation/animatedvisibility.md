# AnimatedVisibility

`AnimatedVisibility` is a Bevy extension that fades a container in and out and collapses it from layout when fully hidden. Create it with `AnimatedVisibility::new(visible, duration)` for a timed fade or `AnimatedVisibility::new_spring(visible, spring)` for a spring driver. Configure `.reverse_duration(...)` and `.switch_out_curve(...)` for the hide leg, `.visible_display(Display)` to choose the display mode restored while visible (flex by default), and the usual `.duration(...)`, `.curve(...)`, and `.on_end(bool)`. An authored `.opacity(...)` is preserved through `AnimatedVisibilityStyle` as a static base opacity multiplied into the animated progress.

Call `AnimatedVisibilityState::set_visible(bool)` on the spawned entity. Hiding animates progress toward `0.0` and only then applies `Display::None`; showing restores the visible display mode immediately while fading in. Timed builders automatically insert `AnimatedVisibilityTimed`, which watches logical visibility flips and starts a fade using the configured reverse duration and switch-out curve. You can also insert `AnimatedVisibilityTimed` manually and call `set_visible(visible, current, duration, curve)`, configure `.reverse_duration(...)` or `.switch_out_curve(...)`, clear the override with `.clear()`, and read `.value()`. Completion emits `AnimatedPrimitiveCompleted` once per timed fade.

The demo toggles a single `280×110` purple panel with a `0.45 s` `EaseInOutCubic` show transition and a `0.30 s` `EaseIn` hide transition that collapses the node to `Display::None` only after the fade. The status line reports whether it is showing or hiding and completion. `AnimatedVisibility` is exclusive with `AnimatedBoxState` because both write `Node`, and it must not share an entity with `AnimatedOpacityState` because both own `UiOpacity`. Under `UiMotionConfig`, timed fades follow `ReducedMotionStyle::Scale` or `Snap`, while spring progress snaps immediately.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animatedvisibility" title="AnimatedVisibility interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animatedvisibility)

## Try it

Press **Toggle visibility** to hide the panel and watch it fade out before collapsing out of layout, then press it again to restore its display mode and fade back in. Press mid-transition to reverse from the current fade, and read the status line for the active timing and completion.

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
