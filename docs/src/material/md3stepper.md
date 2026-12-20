# Md3Stepper

`Md3Stepper` is a multi-step container for vertical or horizontal Material Design 3 wizards. Create it with `Md3Stepper::new()` (vertical), add steps with `.step(Md3Step::new("Address").subtitle("...").content("...").state(Md3StepState::Editing).active(true))` or `.steps([...])`, and optionally set `.axis(Md3StepperAxis::Horizontal)`, `.current_step(index)`, `.show_connector(bool)`, `.connector_thickness(dp)`, `.physics(ScrollPhysics)`, `.show_controls(bool)`, `.custom_controls(entity)`, or `.label("...")` before calling `.spawn(parent, theme)`.

Step states cover `Indexed`, `Editing`, `Complete`, `Disabled`, and `Error`; `.marker_text("!")` overrides the state-derived marker. `Md3Step::active(true)` takes precedence over `current_step`. Default Continue and Cancel controls appear below the active body (48 dp row with 16 dp top padding): Continue advances and emits `Md3StepContinue`, Cancel goes back and emits `Md3StepCancelled`, and Continue/Cancel disable at the last/first step. Tapping an enabled header emits `Md3StepTapped` and moves `Md3StepperState`, whose `next()`, `back()`, and `go_to(index)` helpers can be driven directly.

Step bodies are all mounted at spawn and cross-fade over 200 ms `fastOutSlowIn` while the container height lerps; Reduced Motion swaps bodies in one step. The stepper exposes a labelled region, and step headers carry button roles with selected and disabled states. Known limitations: step text and content are snapshotted at spawn, so respawn to change them after changing step data; caller-supplied custom controls do not fire the built-in continue/cancel events; and the horizontal header grows from 72 to 104 dp whenever any step sets `.label(...)`.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3stepper" title="Md3Stepper interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3stepper)

## Try it

Use the default Continue and Cancel controls in the Vertical checkout stepper and Horizontal setup stepper, or tap enabled step headers; the status pill reports Vertical/Horizontal plus continued from step N, cancelled back from step N, or tapped step N. Compare the pre-rendered Verify Error step with its `!` marker and the Archived Disabled step.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::containment::{Md3Step, Md3StepState, Md3Stepper};
use bevy_ui_material::Md3Theme;

fn spawn_stepper(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) {
    Md3Stepper::new()
        .step(Md3Step::new("Address").content("Street").state(Md3StepState::Complete))
        .step(
            Md3Step::new("Payment")
                .content("Card")
                .state(Md3StepState::Editing)
                .active(true),
        )
        .step(Md3Step::new("Review").content("Confirm"))
        .spawn(parent, theme);
}
```
