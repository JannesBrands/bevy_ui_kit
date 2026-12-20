# Md3Toolbar

`Md3Toolbar` is the expressive Material Design 3 toolbar that supersedes the bottom app bar. Create it with `Md3Toolbar::new()` for a docked, standard, horizontal bar, then chain `.variant(Md3ToolbarVariant::{Docked, Floating})`, `.style(Md3ToolbarStyle::{Standard, Vibrant})`, `.orientation(Md3ToolbarOrientation::{Horizontal, Vertical})`, `.item(entity)`, `.fab(entity)`, `.elevation(level)`, `.fab_margin_dp(dp)`, or `.theme_data(Md3BottomAppBarThemeData)` before calling `.spawn(parent, theme)`. Items are pre-spawned action entities, typically `Md3IconButton`s, added with `.item(...)`; the toolbar reparents them and applies its foreground colour role to their descendants.

Docked toolbars are 80 dp high, use `surfaceContainer` or `primaryContainer`, and rest at level-0 tonal elevation. Floating toolbars are a 56 dp thick strip with 16 dp corners, 8 dp padding, and a level-2 shadow; they can be horizontal or vertical. A FAB attached through `.fab(fab)` straddles the trailing top edge of a horizontal docked toolbar (standard 56 dp FAB with a 16 dp trailing margin) and is simply appended as an item for floating or vertical toolbars.

Toolbars expose a generic semantic role with an accessible label and safe-area inset policies for docked bottom and start-edge placement; items remain focusable buttons with their own labels. Known limitations: the docked FAB slot positions the FAB over the bar edge without cutting a notch, floating vertical toolbars expect caller-sized items (the gallery stretches items to 56 dp for a 64 dp pitch), and toolbar placement/orientation are spawn-time configuration rather than animated runtime transitions.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3toolbar" title="Md3Toolbar interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3toolbar)

## Try it

Compare the docked standard, docked vibrant, docked vibrant with FAB, floating horizontal standard, and floating vertical vibrant toolbars; activate the Menu, Search, Edit, and Share icon buttons where present, or the Compose FAB, to see `<label> activated` and `Compose FAB activated` in the status pill.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::navigation::{
    Md3Toolbar, Md3ToolbarOrientation, Md3ToolbarStyle, Md3ToolbarVariant,
};
use bevy_ui_material::{Md3IconButton, Md3IconId, Md3Theme};

fn spawn_toolbar(commands: &mut Commands, parent: Entity, theme: &Md3Theme) {
    let edit = Md3IconButton::new(Md3IconId::Edit)
        .label("Edit")
        .spawn(commands, parent, theme);
    commands.entity(parent).with_children(|slot| {
        Md3Toolbar::new()
            .variant(Md3ToolbarVariant::Floating)
            .style(Md3ToolbarStyle::Vibrant)
            .orientation(Md3ToolbarOrientation::Horizontal)
            .item(edit)
            .spawn(slot, theme);
    });
}
```
