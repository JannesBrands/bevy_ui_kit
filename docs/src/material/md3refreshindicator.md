# Md3RefreshIndicator

`Md3RefreshIndicator` implements the Material pull-to-refresh state machine and its 40 dp floating surface. Create one with `Md3RefreshIndicator::new()`, which enables the spinner, uses `ElevationLevel::Level2`, a 40 dp resting displacement, and the `OnEdge` trigger mode, or use `Md3RefreshIndicator::no_spinner()` for a ring-less variant. Configure it with `.with_displacement(dp)`, `.with_edge_offset(dp)`, `.with_trigger_mode(Md3RefreshTriggerMode::OnEdge | Anywhere)`, `.with_elevation(ElevationLevel)`, `.with_container_extent(dp)`, `.with_semantics_label`, and `.with_semantics_value`. `spawn(commands, parent, theme)` returns the entity carrying `Md3RefreshIndicatorState`; the surface starts hidden until a pull reveals it.

The state moves through `Md3RefreshPhase::{Idle, Drag, Snap, Refreshing, Done, Cancelled}`. Drive it with `set_pull_distance`, `cancel_pull`, `begin_refresh` (returns `true` once an armed pull passes the threshold), and `finish_refresh`. When the state enters refreshing, the indicator triggers `Md3RefreshRequested` on its entity so a host can run the reload and later call `finish_refresh`. The painted surface is a `Surface` circle with a 2.5 dp `Primary` tick ring and triangle arrowhead; it lifts, scales, and spins during refresh, with a 1333 ms sweep and 2222 ms rotation. Reduced Motion snaps transitions and freezes the spin angle. The surface carries a loading-spinner accessibility role and label/value overrides.

The demo provides Pull 50%, Arm pull, Cancel pull, Release, and Finish controls plus a status readout that reports `Md3RefreshRequested` and each state change.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3refreshindicator" title="Md3RefreshIndicator interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3refreshindicator)

## Try it

Press Pull 50% to reveal the surface, then Arm pull and Release to start the refresh and trigger the request message. Press Finish to see the scale-out, or use Cancel pull to watch an unarmed pull retract.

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
