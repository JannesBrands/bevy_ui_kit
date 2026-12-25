# Md3RefreshIndicator

`Md3RefreshIndicator` implements the Material pull-to-refresh state machine. It has a 41 dp floating surface in a clip box at the leading edge. Use it when a pull must reload content.

## Usage

Create one with `Md3RefreshIndicator::new()`. For a ring-less variant, use `Md3RefreshIndicator::no_spinner()`. Call `spawn(commands, parent, theme)`. It returns the entity that carries `Md3RefreshIndicatorState`. The surface starts hidden until a pull reveals it.

## Options

| Method | Effect |
| --- | --- |
| `Md3RefreshIndicator::new()` | Enable the spinner. Use a 2 dp elevation, a 40 dp resting displacement, and `OnEdge` trigger mode. |
| `Md3RefreshIndicator::no_spinner()` | Use the ring-less variant. |
| `.with_displacement(dp)` | Set the displacement in dp. |
| `.with_edge_offset(dp)` | Set the edge offset in dp. |
| `.with_trigger_mode(Md3RefreshTriggerMode::OnEdge \| Anywhere)` | Set the trigger mode. |
| `.with_elevation(ElevationLevel)` | Set the elevation. |
| `.with_container_extent(dp)` | Set the container extent in dp. |
| `.with_semantics_label` | Set the semantics label. |
| `.with_semantics_value` | Set the semantics value. |

## Behaviour

- The state moves through `Md3RefreshPhase::{Idle, Drag, Snap, Refreshing, Done, Cancelled}`.
- Drive it with `set_pull_distance`.

- Drive it with `cancel_pull`.
- Drive it with `begin_refresh`. It returns `true` once an armed pull passes the threshold.

- Drive it with `finish_refresh`.
- When the state enters refreshing, the indicator triggers `Md3RefreshRequested` on its entity.
- The host runs the reload. It then calls `finish_refresh`.

- The painted surface is a `Surface` circle.
- It has a 2.5 dp `Primary` arc (8.5 dp centreline radius, square caps) and a triangle arrowhead while pulling.
- The circle stays opaque inside the clip box; only the arc fades in. During refresh the arc spins with no arrowhead, and `done` scales the circle out without fading.

- The sweep takes 1333 ms. The rotation takes 2222 ms.
- Reduced Motion snaps transitions and freezes the spin angle.

The demo stage can be dragged down to pull. It also provides `Pull 50%`, `Arm pull`, `Cancel pull`, `Release`, and `Finish` controls. It also provides a status readout. The readout reports `Md3RefreshRequested` and each state change.

## Accessibility

The surface carries a loading-spinner accessibility role. It also carries label and value overrides from `.with_semantics_label` and `.with_semantics_value`.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3refreshindicator" title="Md3RefreshIndicator interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3refreshindicator)

## Try it

- Drag down in the stage, or press `Pull 50%`, to reveal the surface.
- Press `Arm pull`, then `Release`, to start the refresh and trigger the request message.
- Press `Finish` to see the scale-out.
- Use `Cancel pull` to watch an unarmed pull retract.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::communication::{
    Md3RefreshIndicator, Md3RefreshTriggerMode,
};

fn spawn_refresh(commands: &mut Commands, parent: Entity, theme: &Md3Theme) {
    Md3RefreshIndicator::new()
        .with_container_extent(200.0)
        .with_trigger_mode(Md3RefreshTriggerMode::OnEdge)
        .spawn(commands, parent, theme);
}
```
