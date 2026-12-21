# Md3Fab

`Md3Fab` is the high-emphasis floating action button, created with `Md3Fab::new(Md3IconId::Add)`. Choose one of four diameter tiers with `.size(Md3FabSize::…)`: `Small` (40 dp), `Standard` (the 56 dp default), `Medium` (80 dp), or `Large` (96 dp). `.color(Md3FabColor::…)` selects the container role from `Primary` (default), `Secondary`, `Tertiary`, or the neutral `Surface` role, and `.diameter_dp` overrides the painted diameter while keeping the tap footprint in sync.

`.label("Create")` sets the accessible name and `.tooltip("Create")` adds the hover/long-press tooltip. `.lowered(true)` uses the lowered resting elevation, while `.disabled(true)` blocks activation while painting with the enabled colours (Flutter parity). For finer control, chain `.elevation`, `.hover_elevation`, `.pressed_elevation`, `.focused_elevation`, `.disabled_elevation`, `.corner_radius_dp`, `.icon_size_dp`, `.background_color`, `.foreground_color`, or `.theme_data`. `spawn(commands, parent, theme)` produces the headless button footprint, theme-bound elevated surface, ripple, and shape-morph state; activation emits the standard `Activate` event.

The demo shows the four sizes, the four colour roles using a star icon, and the lowered and disabled states. Clicking an enabled FAB updates the status pill with its activation event, so you can verify that the disabled example stays inert.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3fab" title="Md3Fab interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3fab)

## Try it

Click a FAB in the sizes, colour roles, or states rows to see its activation reported. Compare the lowered elevation against the standard FABs and confirm the disabled FAB does not respond.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::Md3IconId;
use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::actions::{Md3Fab, Md3FabColor, Md3FabSize};

fn spawn_fab(commands: &mut Commands, parent: Entity, theme: &Md3Theme) {
    Md3Fab::new(Md3IconId::Add)
        .size(Md3FabSize::Standard)
        .color(Md3FabColor::Primary)
        .label("Create")
        .tooltip("Create")
        .lowered(false)
        .spawn(commands, parent, theme);
}
```
