# CupertinoListTile

`CupertinoListTile` is the iOS list row, available edge-to-edge as `CupertinoListTile::new(title)` (`CupertinoListTileVariant::Base`) or inset as `notched(title)` (`Notched`). Builders add a `leading` string or `leading_entity`, `subtitle`, right-aligned `additional_info`, `trailing_chevron(bool)`, `trailing_icon(CupertinoIcon)`, or `trailing_entity`, plus `enabled(bool)`, `background`, `background_activated`, and line limits for title, subtitle, and additional info (default one line each). Base tiles have 44 dp minimum height (48 dp with subtitle), notched tiles 54 dp (50 dp without leading), with 28/30 dp leading boxes and variant-specific paddings.

Leading and trailing entity slots accept any host-spawned subtree, while `leading`, `trailing_icon`, and `trailing_chevron` cover the common text and glyph cases. Tapping is opt-in: only a tile with `on_tap(true)` and `enabled(true)` becomes a focusable `Button` with `TabIndex(0)` and button semantics. Activation emits `CupertinoListTileActivated` on the tile and keeps the pressed background until the host triggers `CupertinoListTileTapCompleted` or the gesture cancels; non-tappable tiles are plain unfocusable rows, and disabled tiles carry disabled semantics with no visual dimming: `enabled(false)` changes semantics and interaction only, and the tile keeps its title colour (matching Flutter). Colours bind dynamically through `CupertinoBgColor` and text bindings, so theme switches update existing tiles.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinolisttile" title="CupertinoListTile interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinolisttile)

## Try it

Click the tappable rows (Wi-Fi, Notifications, Updates, General, Privacy & Security, Focus) to log an activation and hold the pressed background. Press Complete pending taps to trigger `CupertinoListTileTapCompleted` for each pending row and update the Activations, Completed, and last readouts. Compare the Base · edge-to-edge section and the Inset grouped · notched tiles section across leading icons, subtitles, additional info, chevrons, a trailing checkmark, the custom badge trailing entity on Updates, non-tappable rows, and disabled Airplane Mode and Restrictions rows.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::components::containment::CupertinoListTile;
use bevy_ui_cupertino::foundations::icons::CupertinoIcon;
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

fn spawn_tile(commands: &mut Commands, parent: Entity, theme: &CupertinoThemeData) {
    CupertinoListTile::notched("Notifications")
        .leading(CupertinoIcon::Bell.glyph())
        .subtitle("Banners, sounds and badges")
        .trailing_chevron(true)
        .on_tap(true)
        .spawn(commands, parent, theme);
}
```
