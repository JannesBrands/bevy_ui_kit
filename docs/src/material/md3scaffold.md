# Md3Scaffold

`Md3Scaffold` composes a Material Design 3 page layout from a flex column plus an absolute overlay host. Configure it with `Md3Scaffold::new()` and chained flags such as `.extend_body(true)`, `.extend_body_behind_app_bar(true)`, `.extend_body_behind_material_banner(true)`, `.resize_to_avoid_bottom_inset(bool)`, `.fab_location(Md3FabLocation)`, `.fab_animator(Md3FabAnimator)`, `.background_color(color)`, `.drawer_edge_drag_width_dp(option)`, `.persistent_footer_alignment(...)`, and `.persistent_footer_decoration(...)`. Call `.spawn(parent, theme, app_bar, body, bottom_bar, fab)` with slot closures, or `.spawn_with_slots(...)` to additionally fill end-drawer, bottom-sheet, and material-banner slots.

The spawned root carries `Md3ScaffoldState`, exposing stable slot entities for the app bar, body, footer, bottom bar, FAB, snackbar host, drawer hosts, bottom sheet, banner, and overlay, plus measured heights. `Md3ScaffoldGeometry` resolves content-top and content-bottom offsets from those heights, safe areas, view insets, and the `extend_body*` flags; the scaffold publishes matching `MediaQueryDataComponent` padding on the body. A FAB changes location at runtime through state updates and animates with the configured animator; stamping `Md3AppBarLeadingContext` on the root lets an empty-leading app bar imply a drawer, back, or close button.

Themed colours follow `surface` unless an explicit spawn-time colour is set; body and slots keep host semantics. Known limitations: FAB movement uses the simplified scale-out/jump/scale-in animator without entrance rotation, persistent footer decoration defaults to none rather than a border (opt in explicitly), explicit background colours do not track later theme changes, and only the first discovered scaffold hosts messenger snackbars.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3scaffold" title="Md3Scaffold interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3scaffold)

## Try it

Select a bottom navigation destination to see `Scaffold navigation: selected index N`, activate the Create FAB to see `Scaffold FAB activated`, and use Move FAB to cycle the FAB through its ten locations with the `FAB location: ...` status readout.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::navigation::{
    Md3AppBar, Md3FabLocation, Md3Scaffold, Md3ScaffoldNoFabSlot,
};
use bevy_ui_material::Md3Theme;

fn spawn_scaffold(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) {
    Md3Scaffold::new()
        .fab_location(Md3FabLocation::EndFloat)
        .spawn(
            parent,
            theme,
            |slot| {
                Md3AppBar::new("Workspace").spawn(slot, theme);
            },
            |slot| {
                slot.spawn(Text::new("Body"));
            },
            |_slot| {},
            None::<Md3ScaffoldNoFabSlot>,
        );
}
```
