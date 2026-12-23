# Md3FabMenu

`Md3FabMenu` is an expandable action menu. It is anchored to a FAB trigger. Use it when one trigger must offer several actions.

## Usage

Build one with `Md3FabMenu::new()`. It starts closed. The trigger shows an `Add` icon, uses the `Standard` FAB size, and uses the `Primary` colour role.

Add entries with `.action(Md3IconId::Edit, "Edit")`. Call `.spawn(commands, parent, theme)` to spawn the menu. It returns the container entity.

## Options

| Method | Effect |
| --- | --- |
| `.trigger_icon(Md3IconId)` | Sets the trigger icon. |
| `.size(Md3FabSize)` | Sets the FAB size for the trigger and the action FABs. |
| `.color(Md3FabColor)` | Sets the colour role for the trigger and the action FABs. |
| `.action(Md3IconId, "Edit")` | Adds a labelled action FAB. |
| `.open(bool)` | Sets the initial open state. |
| `.disabled(bool)` | Makes the whole menu inert. |

## Behaviour

- The builder spawns a column. It holds the trigger, the action FABs, and a dedicated close button while the menu is open.
- Spawning inserts `Md3FabMenuState { open }` on the container. It also inserts the `Md3FabMenuTrigger`, `Md3FabMenuClose`, and `Md3FabMenuAction` markers.
- Activating the trigger toggles the menu. It emits `Md3Toggled`.
- A `Last`-schedule reconciliation system keeps tab stops in sync. Closed actions are not focusable.
- The demo shows closed, initially open, and disabled menus. Each menu has `Edit` and `Share` actions.
- Clicking the trigger opens or closes an enabled menu. The status pill reports the state. Disabled menus ignore activation.

## Accessibility

- Each action FAB carries its visible label as accessible text.
- Closed actions are not focusable.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3fabmenu" title="Md3FabMenu interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3fabmenu)

## Try it

- Click the trigger on the closed menu. Confirm its `Edit` and `Share` action FABs and close button appear.
- Choose an action, or close the menu with the dedicated close button.
- Click the disabled menu. Confirm it never opens.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::Md3IconId;
use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::actions::{Md3FabMenu, Md3FabSize};

fn spawn_fab_menu(commands: &mut Commands, parent: Entity, theme: &Md3Theme) {
    Md3FabMenu::new()
        .trigger_icon(Md3IconId::Add)
        .size(Md3FabSize::Small)
        .action(Md3IconId::Edit, "Edit")
        .action(Md3IconId::Share, "Share")
        .open(false)
        .spawn(commands, parent, theme);
}
```
