# Md3Fab

`Md3Fab` is the high-emphasis floating action button. Use it for the main action on a screen.

## Usage

Create one with `Md3Fab::new(Md3IconId::Add)`.

Call `.spawn(commands, parent, theme)` to spawn it. Spawning produces the headless button footprint, a theme-bound elevated surface, ripple, and shape-morph state.

## Options

| Method | Effect |
| --- | --- |
| `.size(Md3FabSize::Small)` | `40 dp` diameter. |
| `.size(Md3FabSize::Standard)` | `56 dp` diameter. This is the default. |
| `.size(Md3FabSize::Medium)` | `80 dp` diameter. |
| `.size(Md3FabSize::Large)` | `96 dp` diameter. |
| `.color(Md3FabColor::Primary)` | Sets the container role. This is the default. |
| `.color(Md3FabColor::Secondary)` | Sets the container role. |
| `.color(Md3FabColor::Tertiary)` | Sets the container role. |
| `.color(Md3FabColor::Surface)` | Sets the neutral container role. |
| `.diameter_dp` | Overrides the painted diameter. The tap footprint stays in sync. |
| `.label("Create")` | Sets the accessible name. |
| `.tooltip("Create")` | Adds a hover and long-press tooltip. |
| `.lowered(true)` | Uses the lowered resting elevation. |
| `.disabled(true)` | Blocks activation. |
| `.elevation` | Overrides elevation for this instance. |
| `.hover_elevation` | Overrides hover elevation. |
| `.pressed_elevation` | Overrides pressed elevation. |
| `.focused_elevation` | Overrides focused elevation. |
| `.disabled_elevation` | Overrides disabled elevation. |
| `.corner_radius_dp` | Overrides the corner radius. |
| `.icon_size_dp` | Overrides the icon size. |
| `.background_color` | Overrides the background colour. |
| `.foreground_color` | Overrides the foreground colour. |
| `.theme_data` | Overrides theming for this instance. |

## Behaviour

- Activation emits the standard `Activate` event.
- A disabled FAB blocks activation. It still paints with the enabled colours (Flutter parity).
- The tooltip shows on hover and on long-press.
- The demo shows the four sizes, the four colour roles with a star icon, and the lowered and disabled states.
- Clicking an enabled FAB updates the status pill with its activation event. The disabled example stays inert.

## Accessibility

- `.label("Create")` sets the accessible name.
- `.tooltip("Create")` adds the hover and long-press tooltip.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3fab" title="Md3Fab interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3fab)

## Try it

- Click a FAB in the sizes, colour roles, or states rows. Watch the status pill report its activation.
- Compare the lowered elevation against the standard FABs.
- Click the disabled FAB. Confirm it does not respond.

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
