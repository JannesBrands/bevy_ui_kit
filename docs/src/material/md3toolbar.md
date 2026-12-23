# Md3Toolbar

`Md3Toolbar` is the expressive Material Design 3 toolbar. It supersedes the bottom app bar. Use it for a docked or floating bar of actions.

## Usage

Create a docked, standard, horizontal bar with `Md3Toolbar::new()`. Chain builder methods, then call `.spawn(parent, theme)`.

Items are pre-spawned action entities. Add each one with `.item(entity)`. Typical items are `Md3IconButton`s.

The toolbar reparents each item. It applies its foreground colour role to the item descendants.

## Options

| Method | Effect |
|---|---|
| `Md3Toolbar::new()` | Docked, standard, horizontal bar |
| `.variant(Md3ToolbarVariant::{Docked, Floating})` | Docked or floating toolbar |
| `.style(Md3ToolbarStyle::{Standard, Vibrant})` | Standard or vibrant style |
| `.orientation(Md3ToolbarOrientation::{Horizontal, Vertical})` | Horizontal or vertical layout |
| `.item(entity)` | Add a pre-spawned action entity |
| `.fab(entity)` | Attach a FAB; see Behaviour |
| `.elevation(level)` | Set the elevation level |
| `.fab_margin_dp(dp)` | Set the FAB margin in `dp` |
| `.theme_data(Md3BottomAppBarThemeData)` | Set bottom app bar theme data |
| `.spawn(parent, theme)` | Spawn into `parent` with `theme` |

## Behaviour

### Docked

- Docked toolbars are `80 dp` high.
- They use `surfaceContainer` or `primaryContainer`.
- They rest at level-`0` tonal elevation.

### Floating

- Floating toolbars are a `56 dp` thick strip.
- They have `16 dp` corners and `8 dp` padding.
- They use a level-`2` shadow.
- They can be horizontal or vertical.

### FAB placement

- Attach a FAB with `.fab(fab)`.
- On a horizontal docked toolbar, the FAB straddles the trailing top edge.
- The standard FAB is `56 dp`, with a `16 dp` trailing margin.
- On floating or vertical toolbars, the FAB is simply appended as an item.

## Accessibility

Toolbars expose a generic semantic role with an accessible label. They also expose safe-area inset policies for docked bottom and start-edge placement. Items remain focusable buttons with their own labels.

## Limitations

- The docked FAB slot positions the FAB over the bar edge without cutting a notch.
- Floating vertical toolbars expect caller-sized items. The gallery stretches items to `56 dp` for a `64 dp` pitch.
- Placement and orientation are spawn-time configuration. They are not animated runtime transitions.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3toolbar" title="Md3Toolbar interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3toolbar)

## Try it

- Compare the docked standard, docked vibrant, and docked vibrant with FAB toolbars.
- Compare the floating horizontal standard and floating vertical vibrant toolbars.
- Activate the `Menu`, `Search`, `Edit`, and `Share` icon buttons where present.
- Activate the `Compose` FAB where present.
- Read `<label> activated` and `Compose FAB activated` in the status pill.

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
