# Md3ExpansionTile

`Md3ExpansionTile` is a single header row with a rotating chevron that reveals or hides a body of content. Create it with `Md3ExpansionTile::new("Details")`, then chain `.subtitle(...)`, `.leading(...)`, `.child(...)` / `.children(...)`, `.initially_expanded(true)`, `.disabled(true)`, `.dense(true)`, `.tile_padding(...)`, `.children_padding(...)`, `.children_gap(...)`, `.duration_ms(...)`, or `.curve(...)` before calling `.spawn(parent, theme)`. The default starts collapsed with a 56 dp header, 200 ms `easeIn` expand and collapse, a half-turn chevron rotation, and colour cross-fades driven by `Md3ContainmentPlugin`.

Header activation emits `Activate`, toggles `Md3ExpansionTileState`, and triggers `Md3ExpansionChanged`; programmatic hosts can also call `notify_expansion`. `Md3ExpansionTileStyle` and component-theme data control expanded/collapsed icon, text, background, and border roles. Use `.show_trailing_icon(false)`, `.trailing_glyph(...)`, `.icon_leading(true)`, `.can_tap_on_header(false)`, `.min_tile_height(dp)`, `.content_height(dp)`, or `.expanded_alignment(...)` for fine structure, and `.header_builder(...)` / `.content_builder(...)` for arbitrary header or body subtrees.

The header exposes a button role with expanded state and a localized hint; disabled tiles dim to 38 % and never toggle; Reduced Motion snaps transitions. Known limitations: `maintain_state` defaults to `false`, so a settled collapse despawns the body subtree and rebuilds it from the retained string/builder recipe — host-attached children without a recipe are not recreated. The animation requires `Md3ContainmentPlugin`, and headless hosts without layout should pass `content_height` for deterministic body sizing.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3expansiontile" title="Md3ExpansionTile interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3expansiontile)

## Try it

Toggle the Collapsed tile, Initially expanded tile, and Leading icon tile with a header or chevron click, confirm the Disabled tile stays inert, and read the tile label plus expanded or collapsed in the status pill.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::containment::Md3ExpansionTile;
use bevy_ui_material::Md3Theme;

fn spawn_expansion(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) {
    Md3ExpansionTile::new("Shipping")
        .subtitle("Tap to expand")
        .child("Standard delivery")
        .child("Express delivery")
        .initially_expanded(false)
        .spawn(parent, theme);
}
```
