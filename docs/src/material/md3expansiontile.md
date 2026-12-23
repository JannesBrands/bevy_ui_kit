# Md3ExpansionTile

`Md3ExpansionTile` is a single header row with a rotating chevron. It reveals or hides a body of content. Use it for one expandable section.

## Usage

Create it with `Md3ExpansionTile::new("Details")`. Chain the options below. Then call `.spawn(parent, theme)`.

The default tile starts collapsed. Its header is `56 dp`.

Expand and collapse take `200 ms` with `easeIn`. The chevron rotates a half turn. Colour cross-fades are driven by `Md3ContainmentPlugin`.

## Options

| Method | Effect |
| --- | --- |
| `.subtitle(...)` | Sets the subtitle. |
| `.leading(...)` | Sets the leading content. |
| `.child(...)` | Adds a child. |
| `.children(...)` | Adds children. |
| `.initially_expanded(true)` | Starts expanded when true. Default is collapsed. |
| `.disabled(true)` | Disables the tile. |
| `.dense(true)` | Sets the dense layout. |
| `.tile_padding(...)` | Sets the tile padding. |
| `.children_padding(...)` | Sets the children padding. |
| `.children_gap(...)` | Sets the children gap. |
| `.duration_ms(...)` | Sets the duration. Default is `200 ms`. |
| `.curve(...)` | Sets the curve. Default is `easeIn`. |
| `.show_trailing_icon(false)` | Sets trailing icon visibility. |
| `.trailing_glyph(...)` | Sets the trailing glyph. |
| `.icon_leading(true)` | Places the icon in the leading position. |
| `.can_tap_on_header(false)` | Sets whether a header tap toggles the tile. |
| `.min_tile_height(dp)` | Sets the minimum tile height. |
| `.content_height(dp)` | Sets the content height. |
| `.expanded_alignment(...)` | Sets the expanded alignment. |
| `.header_builder(...)` | Builds an arbitrary header subtree. |
| `.content_builder(...)` | Builds an arbitrary body subtree. |

## Behaviour

### Activation

- Header activation emits `Activate`.
- Header activation toggles `Md3ExpansionTileState`.
- Header activation triggers `Md3ExpansionChanged`.
- Programmatic hosts can also call `notify_expansion`.

### Appearance and motion

- `Md3ExpansionTileStyle` and component-theme data control the expanded and collapsed icon, text, background, and border roles.
- Disabled tiles dim to `38 %`. They never toggle.
- `Reduced Motion` snaps transitions.

## Accessibility

- The header exposes a button role with expanded state.
- The header exposes a localized hint.

## Limitations

- `maintain_state` defaults to `false`. A settled collapse despawns the body subtree. It rebuilds from the retained string or builder recipe.
- Host-attached children without a recipe are not recreated.
- The animation requires `Md3ContainmentPlugin`.
- Headless hosts without layout should pass `.content_height(dp)`. It gives deterministic body sizing.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3expansiontile" title="Md3ExpansionTile interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3expansiontile)

## Try it

- Toggle the `Collapsed`, `Initially expanded`, and `Leading icon` tiles with a header or chevron click.
- Confirm the `Disabled` tile stays inert.
- Read the tile label and expanded or collapsed state in the status pill.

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
