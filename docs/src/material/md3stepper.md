# Md3Stepper

`Md3Stepper` is a multi-step container for wizards. Use it for vertical or horizontal Material Design 3 flows.

## Usage

Create it with `Md3Stepper::new()` for a vertical stepper. Add steps with `.step(...)` or `.steps([...])`. Then call `.spawn(parent, theme)`.

Build one step like this: `Md3Step::new("Address").subtitle("...").content("...").state(Md3StepState::Editing).active(true)`.

## Options

| Method | Effect |
| --- | --- |
| `.step(Md3Step)` / `.steps([...])` | Add one step, or several steps at once. |
| `.axis(Md3StepperAxis::Horizontal)` | Lay the steps out horizontally. Vertical is the default. |
| `.current_step(index)` | Set the current step by index. |
| `.show_connector(bool)` | Show or hide the connector line. |
| `.connector_thickness(dp)` | Set the connector thickness in dp. |
| `.physics(ScrollPhysics)` | Set the scroll physics. |
| `.show_controls(bool)` | Show or hide the default controls. |
| `.custom_controls(entity)` | Use your own controls entity instead. |
| `.label("...")` | Set the stepper label. |

Step options on `Md3Step`:

| Method | Effect |
| --- | --- |
| `.state(Md3StepState::…)` | Set the step state. See below. |
| `.active(true)` | Mark this step active. It takes precedence over `current_step`. |
| `.marker_text("!")` | Override the marker text derived from the state. |

## Behaviour

### Step states

Step states are `Indexed`, `Editing`, `Complete`, `Disabled`, and `Error`. The marker text comes from the state unless you set `.marker_text("!")`.

### Controls and events

Default **Continue** and **Cancel** controls appear below the active body. They sit in a `48 dp` row with `16 dp` top padding.

**Continue** advances and emits `Md3StepContinue`. **Cancel** goes back and emits `Md3StepCancelled`. Continue disables at the last step. Cancel disables at the first step.

Tapping an enabled header emits `Md3StepTapped` and moves `Md3StepperState`. You can also drive that state directly with `next()`, `back()`, and `go_to(index)`.

### Motion

All step bodies are mounted at spawn. They cross-fade over `200 ms` with `fastOutSlowIn`. The container height lerps at the same time. With Reduced Motion, bodies swap in one step.

## Accessibility

The stepper exposes a labelled region. Step headers carry button roles. They also carry selected and disabled states.

## Limitations

- Step text and content are copied at spawn. To change them after changing step data, respawn the stepper.
- Caller-supplied custom controls do not fire the built-in continue and cancel events.
- The horizontal header grows from `72` to `104 dp` whenever any step sets `.label(...)`.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3stepper" title="Md3Stepper interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3stepper)

## Try it

1. Use **Continue** and **Cancel** in the Vertical checkout stepper or the Horizontal setup stepper.
2. Tap an enabled step header.
3. Read the status pill. It reports `Vertical`/`Horizontal` plus "continued from step N", "cancelled back from step N", or "tapped step N".
4. Compare the pre-rendered **Verify** `Error` step with its `!` marker and the **Archived** `Disabled` step.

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
