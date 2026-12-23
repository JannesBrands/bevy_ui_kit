# CupertinoExpansionTile

`CupertinoExpansionTile` is a collapsible row with a tappable header and an animated body, mirroring Flutter's Cupertino expansion tile. Use it to show or hide secondary content under a header row.

## Usage

Create a tile with `CupertinoExpansionTile::new(title)`. It starts collapsed. Add body rows with `child` or `children`, a pre-spawned entity with `body_entity`, or arbitrary `body_content(CupertinoWidgetContent)`. Chain options, then spawn the tile into its parent.

## Options

| Method | Effect |
| --- | --- |
| `child` / `children` | Add body rows |
| `body_entity` | Use a pre-spawned entity as the body |
| `body_content(CupertinoWidgetContent)` | Set arbitrary body content |
| `initially_expanded` | Start expanded instead of collapsed |
| `duration_ms` | Set the transition duration; default 250 ms |
| `content_height` | Set the content height for headless measurement |
| `transition_mode` | `Fade` (default) fades a fully extended body; `Clip` clips height so content scrolls under the header as it expands |

## Behaviour

- If no explicit `content_height` is provided, the step system measures the laid-out body before animating. The override is useful for headless or fixed-height layouts.
- The header is built as a tappable `CupertinoListTile` with a rotating quarter-turn chevron.
- Runtime state lives in `CupertinoExpansionTileState` (`expanded`, eased `factor`, duration, measured height, mode). It has `toggle`, `expand`, `collapse`, and `set_expanded` helpers. `CupertinoExpansionTileParts` exposes the header, body, content, and chevron entities.
- Each toggle emits `CupertinoExpansionChanged { entity, expanded }`.
- The step system snaps transitions when Reduced Motion is active.

## Accessibility

- Semantics hints come from `CupertinoLocalizations` (`expansion_tile_semantics_hint`).
- The body respects the theme's text scaling.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinoexpansiontile" title="CupertinoExpansionTile interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinoexpansiontile)

## Try it

- Tap the **Fade transition**, **Initially expanded**, and **Clip transition · 400 ms** headers. The tiles expand and collapse independently. Watch the chevrons rotate.
- Use **Expand all** and **Collapse all** to drive every tile.
- Toggle **Reduced motion** to see transitions snap.
- Check the **Expansion events** readout. It logs the count and last expanded or collapsed title from `CupertinoExpansionChanged`.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::components::containment::{
    CupertinoExpansionTile, CupertinoExpansionTileTransitionMode,
};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

fn spawn_tile(commands: &mut Commands, parent: Entity, theme: &CupertinoThemeData) {
    CupertinoExpansionTile::new("Advanced")
        .child("Expanded content stays inside the section.")
        .initially_expanded(false)
        .transition_mode(CupertinoExpansionTileTransitionMode::Fade)
        .spawn(commands, parent, theme);
}
```
