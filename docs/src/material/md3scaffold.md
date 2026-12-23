# Md3Scaffold

`Md3Scaffold` composes a Material Design 3 page layout. It is a flex column plus an absolute overlay host. Use it as the root layout for a page.

## Usage

Configure it with `Md3Scaffold::new()`.

Call `.spawn(parent, theme, app_bar, body, bottom_bar, fab)` with slot closures. Or call `.spawn_with_slots(...)`. That also fills the end-drawer, bottom-sheet, and material-banner slots.

## Options

| Method | Effect |
| --- | --- |
| `.extend_body(true)` | Extend the body. |
| `.extend_body_behind_app_bar(true)` | Extend the body behind the app bar. |
| `.extend_body_behind_material_banner(true)` | Extend the body behind the material banner. |
| `.resize_to_avoid_bottom_inset(bool)` | Resize to avoid the bottom inset. |
| `.fab_location(Md3FabLocation)` | Set the FAB location. |
| `.fab_animator(Md3FabAnimator)` | Set the FAB animator. |
| `.background_color(color)` | Set an explicit background colour at spawn time. |
| `.drawer_edge_drag_width_dp(option)` | Set the drawer edge drag width in dp. |
| `.persistent_footer_alignment(...)` | Set the persistent footer alignment. |
| `.persistent_footer_decoration(...)` | Set the persistent footer decoration. It defaults to none. |

## Behaviour

- The spawned root carries `Md3ScaffoldState`.
- It exposes stable slot entities for the app bar, body, footer, bottom bar, and FAB.
- It also exposes slot entities for the snackbar host, drawer hosts, bottom sheet, banner, and overlay.

- It exposes measured heights.
- `Md3ScaffoldGeometry` resolves content-top and content-bottom offsets.

- It uses those heights, safe areas, view insets, and the `extend_body*` flags.
- The scaffold publishes matching `MediaQueryDataComponent` padding on the body.

- A FAB changes location at runtime through state updates.
- It animates with the configured animator.

- Stamping `Md3AppBarLeadingContext` on the root lets an empty-leading app bar imply a drawer, back, or close button.
- Themed colours follow `surface` unless you set an explicit spawn-time colour.

- Body and slots keep host semantics.

## Limitations

- FAB movement uses the simplified scale-out, jump, and scale-in animator.
- There is no entrance rotation.
- Persistent footer decoration defaults to none, not a border. Opt in explicitly.
- Explicit background colours do not track later theme changes.
- Only the first discovered scaffold hosts messenger snackbars.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3scaffold" title="Md3Scaffold interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3scaffold)

## Try it

- Select a bottom navigation destination. You see `Scaffold navigation: selected index N`.
- Activate the `Create` FAB. You see `Scaffold FAB activated`.
- Use `Move FAB` to cycle the FAB through its ten locations. The status readout shows `FAB location: ...`.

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
