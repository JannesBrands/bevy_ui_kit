# Md3ExtendedFab

`Md3ExtendedFab` is the wider floating action button. It pairs a leading icon with a visible label. Use it for a primary action that needs a text label.

## Usage

Start with `Md3ExtendedFab::new(Md3IconId::Edit, "Compose")`. Use `Md3ExtendedFab::text_only("Compose")` for a label-only pill with no icon.

Call `.spawn(commands, parent, theme)` to spawn the button. Spawning wires the button footprint, theme bindings, ripple, and shape-morph systems.

## Options

| Method | Effect |
| --- | --- |
| `.size(Md3ExtendedFabSize::Small)` | `56 dp` height. This is the default. |
| `.size(Md3ExtendedFabSize::Medium)` | `80 dp` height. |
| `.size(Md3ExtendedFabSize::Large)` | `96 dp` height. |
| `.color(Md3FabColor::Primary)` | Sets the container colour role. |
| `.color(Md3FabColor::Secondary)` | Sets the container colour role. |
| `.color(Md3FabColor::Tertiary)` | Sets the container colour role. |
| `.color(Md3FabColor::Surface)` | Sets the container colour role. |
| `.collapsible(true)` | Activation collapses the FAB to its icon. Activation expands it again. |
| `.expanded(bool)` | Chooses the initial expanded state. |
| `.disabled(true)` | Blocks interaction. |
| `.elevation` | Overrides elevation for this instance. |
| `.hover_elevation` | Overrides hover elevation. |
| `.pressed_elevation` | Overrides pressed elevation. |
| `.focused_elevation` | Overrides focused elevation. |
| `.disabled_elevation` | Overrides disabled elevation. |
| `.corner_radius_dp` | Overrides the corner radius. |
| `.icon_size_dp` | Overrides the icon size. |
| `.theme_data` | Overrides theming for this instance. |

The colour roles and the per-instance overrides are the same as for `Md3Fab`.

## Behaviour

- A non-collapsible extended FAB emits the stock `Activate` event on activation.
- A collapsible extended FAB emits `Md3Toggled` when its expanded state flips.
- The demo shows the three sizes and the four colour roles.
- The demo also shows a text-only FAB, a disabled FAB, and collapsible examples that start expanded and collapsed.
- Clicking updates the status pill. Collapsible examples report their new expanded or collapsed state.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3extendedfab" title="Md3ExtendedFab interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3extendedfab)

## Try it

- Click the size and colour examples. Watch the status pill report the activation message.
- Click the collapsible FABs. Watch them collapse and re-expand, and watch the status pill report the state.
- Click the disabled FAB. Confirm it ignores clicks.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::Md3IconId;
use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::actions::{
    Md3ExtendedFab, Md3ExtendedFabSize, Md3FabColor,
};

fn spawn_compose(commands: &mut Commands, parent: Entity, theme: &Md3Theme) {
    Md3ExtendedFab::new(Md3IconId::Edit, "Compose")
        .size(Md3ExtendedFabSize::Medium)
        .color(Md3FabColor::Tertiary)
        .collapsible(true)
        .expanded(true)
        .spawn(commands, parent, theme);
}
```
