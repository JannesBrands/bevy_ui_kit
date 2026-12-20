# Md3ExpansionPanelList

`Md3ExpansionPanelList` stacks `Md3ExpansionPanel`s into a Material Design 3 expansion panel list. Start with `Md3ExpansionPanelList::new()` (surface elevation level 2, 16 dp panel gap, independent expansion) and add panels through `.panel(Md3ExpansionPanel::new("Shipping").row("..."))` or `.panels([...])`. Each panel offers `.row(...)`, `.rows(...)`, `.expanded(true)`, `.value("shipping")`, `.can_tap_on_header(true)`, `.background_color(token)`, `.expand_icon_color(token)`, `.divider_color(token)`, `.header_builder(...)`, and `.body_builder(...)`.

Panels are built from `Md3ExpansionTile`s inside `Md3ExpansionPanelWrapper` nodes, adding panel metrics: a 48 dp minimum header height and animated 8 dp top/bottom header padding while expanded. The list builder also supports `.radio(true)` for single-open behaviour, `.initial_open(index)`, `.initial_open_value("value")`, `.gap(dp)`, `.elevation(level)`, `.label("...")`, `.animation_duration_ms(...)`, `.expand_icon_color(token)`, and `.divider_color(token)`. Unlike a standalone tile, `Md3ExpansionPanel` defaults `can_tap_on_header` to `false`, so only the expand icon toggles unless the panel opts in.

The list exposes a labelled region semantic role and each panel header keeps the tile's button role and expanded state. Reduced Motion snaps motion; animating with `Md3ContainmentPlugin` is still required. Known limitations: radio mode closes sibling panels programmatically without emitting their own `Md3ExpansionChanged`, material gaps update immediately from neighbouring expanded state rather than tweening, and panel string/builder content follows the expansion tile's `maintain_state` rebuild rules.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3expansionpanellist" title="Md3ExpansionPanelList interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3expansionpanellist)

## Try it

Expand and collapse panels in the Standard (multi-open) list, noting that Shipping and Payment open from the header while Review relies on its expand icon; then switch between panels in the Radio (single-open) list, where Account starts open and only one panel stays open at a time, and watch the status pill report expanded or collapsed.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::containment::{Md3ExpansionPanel, Md3ExpansionPanelList};
use bevy_ui_material::Md3Theme;

fn spawn_panels(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) {
    Md3ExpansionPanelList::new()
        .panel(
            Md3ExpansionPanel::new("Shipping")
                .row("Main Street 1")
                .can_tap_on_header(true),
        )
        .panel(Md3ExpansionPanel::new("Payment").row("Card"))
        .spawn(parent, theme);
}
```
