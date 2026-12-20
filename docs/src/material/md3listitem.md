# Md3ListItem

`Md3ListItem` is the standalone row builder for Material Design 3 lists. Create it with `Md3ListItem::<()>::new()`, then compose `.headline(...)`, `.supporting_text(...)`, `.leading(...)` / `.trailing(...)` text or `.leading_icon(...)` / `.trailing_icon(...)`, or pass pre-spawned widgets through `.leading_entity(...)` / `.trailing_entity(...)`. Configure the row with `.lines(Md3ListItemLines::{OneLine, TwoLine, ThreeLine})`, `.style(Md3ListItemStyle::{Baseline, Expressive})`, `.kind(Md3ListItemKind::{Standard, Segmented})`, `.dense(true)`, `.visual_density(...)`, `.title_alignment(...)`, and `.min_tile_height(dp)` before calling `.spawn(parent, theme)`.

Baseline rows start at 56, 72, or 88 dp for one, two, or three lines (dense: 48, 64, 76 dp). The default is an interactive baseline one-line item with `16 dp` start padding, `24 dp` end padding, and a `16 dp` slot gap. Use `.selected(true)`, `.disabled(true)`, `.interactive(false)`, `.index(n)`, `.tile_color(...)`, `.selected_tile_color(...)`, or `.theme_data(...)` for state and colour overrides. Selection recolours headline and supporting text to `primary` while slots stay `onSurfaceVariant`.

Items expose a `ListItem` semantic role and a labelled button-like target; activation emits the stock `Activate`. When the item belongs to a parent owning `Md3ListState`, the shared observer moves selection and emits `Md3SelectionChanged`. A standalone item without a list parent is not an error: selection is a no-op and host observers still receive `Activate`. Known limitations: a slot holds one source (entity beats icon beats text), tile colours are spawn-time snapshots, and slots only support one leading and one trailing element.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3listitem" title="Md3ListItem interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3listitem)

## Try it

Inspect the one-, two-, and three-line rows plus the expressive segmented, dense, and disabled items, with icon, text, and custom-entity leading slots; click an enabled row to move selection and read `Selected item index N` in the status pill, while the disabled item stays inert.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::containment::Md3ListItem;
use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::Md3Theme;

fn spawn_item(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) {
    Md3ListItem::<()>::new()
        .headline("Documents")
        .supporting_text("24 files")
        .leading_icon(Md3IconId::Home)
        .trailing_icon(Md3IconId::ChevronRight)
        .spawn(parent, theme);
}
```
