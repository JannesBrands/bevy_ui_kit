# CupertinoExpansionTile

`CupertinoExpansionTile` is a collapsible row with a tappable header and animated body, mirroring Flutter's Cupertino expansion tile. `CupertinoExpansionTile::new(title)` starts collapsed; add body rows with `child`/`children`, a pre-spawned entity with `body_entity`, or arbitrary `body_content(CupertinoWidgetContent)`. Configure `initially_expanded`, `duration_ms` (default 250 ms), `content_height` for headless measurement, and `transition_mode`. `CupertinoExpansionTileTransitionMode::Fade` is the default and fades a fully extended body; `Clip` clips height so content scrolls under the header as it expands.

If no explicit `content_height` is provided, the step system measures the laid-out body before animating; the override is useful for headless or fixed-height layouts. The header is built as a tappable `CupertinoListTile` with a rotating quarter-turn chevron. Runtime state lives in `CupertinoExpansionTileState` (`expanded`, eased `factor`, duration, measured height, mode) with `toggle`, `expand`, `collapse`, and `set_expanded` helpers; `CupertinoExpansionTileParts` exposes header, body, content, and chevron entities. Each toggle emits `CupertinoExpansionChanged { entity, expanded }`, and the step system snaps transitions when Reduced Motion is active. Semantics hints come from `CupertinoLocalizations` (`expansion_tile_semantics_hint`), and the body respects the theme's text scaling.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinoexpansiontile" title="CupertinoExpansionTile interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinoexpansiontile)

## Try it

Tap the Fade transition, Initially expanded, and Clip transition · 400 ms headers to expand and collapse them independently and watch the chevrons rotate; then use Expand all and Collapse all to drive every tile. Toggle Reduced motion to see transitions snap, and check the Expansion events readout, which logs the count and last expanded or collapsed title from `CupertinoExpansionChanged`.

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
