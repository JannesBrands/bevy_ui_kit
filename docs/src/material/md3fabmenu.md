# Md3FabMenu

`Md3FabMenu` is an expandable action menu anchored to a FAB trigger. Build one with `Md3FabMenu::new()`, which starts closed with an `Add` trigger icon, the `Standard` FAB size, and the `Primary` colour role. Use `.trigger_icon(Md3IconId)`, `.size(Md3FabSize)`, and `.color(Md3FabColor)` to style the trigger and its action FABs consistently. Add entries with `.action(Md3IconId, "Edit")`; each becomes a labelled action FAB carrying its visible label as accessible text. `.open(bool)` sets the initial open state and `.disabled(bool)` makes the whole menu inert.

The builder spawns a column with the trigger, a dedicated close button while open, and the action FABs, then inserts `Md3FabMenuState { open }` on the container along with the `Md3FabMenuTrigger`, `Md3FabMenuClose`, and `Md3FabMenuAction` markers. Activating the trigger toggles the menu and emits `Md3Toggled`; the `Last`-schedule reconciliation system keeps tab stops in sync so closed actions are not focusable. `spawn(commands, parent, theme)` returns the container entity.

The demo shows closed, initially open, and disabled menus, each with Edit and Share actions. Click the trigger to open or close an enabled menu and watch the status pill report the state; disabled menus ignore activation.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3fabmenu" title="Md3FabMenu interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3fabmenu)

## Try it

Click the trigger on the closed menu to reveal its Edit and Share action FABs and close button, then choose an action or close the menu with the dedicated close button. Check that the disabled menu never opens.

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
