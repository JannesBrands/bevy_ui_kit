# Md3ExtendedFab

`Md3ExtendedFab` is the wider floating action button that pairs a leading icon with a visible label. Start with `Md3ExtendedFab::new(Md3IconId::Edit, "Compose")`, or use `Md3ExtendedFab::text_only("Compose")` for a label-only pill with no icon. Three height tiers are available via `.size(Md3ExtendedFabSize::…)`: `Small` (56 dp, the default), `Medium` (80 dp), and `Large` (96 dp). `.color(Md3FabColor::…)` applies the same `Primary`, `Secondary`, `Tertiary`, and `Surface` container roles as the standard FAB.

Set `.collapsible(true)` to let activation collapse the FAB to its icon and expand it again; `.expanded(bool)` chooses the initial state. Collapsible FABs emit `Md3Toggled` when their expanded state flips. `.disabled(true)` blocks interaction, while `.elevation`, `.hover_elevation`, `.pressed_elevation`, `.focused_elevation`, `.disabled_elevation`, `.corner_radius_dp`, `.icon_size_dp`, and `.theme_data` provide the same per-instance overrides as `Md3Fab`. `spawn(commands, parent, theme)` wires the button footprint, theme bindings, ripple, and shape-morph systems. Non-collapsible extended FABs emit the stock `Activate` event.

The demo arranges the three sizes, four colour roles, a text-only FAB, collapsible examples starting expanded and collapsed, and a disabled FAB. Clicking updates the status pill; collapsible examples report their new expanded or collapsed state.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3extendedfab" title="Md3ExtendedFab interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3extendedfab)

## Try it

Click the size and colour examples to see their activation message. Click the collapsible FABs to collapse and re-expand them and watch the status pill report the state, then verify the disabled FAB ignores clicks.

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
