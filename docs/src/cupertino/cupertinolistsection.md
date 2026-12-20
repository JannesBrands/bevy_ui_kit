# CupertinoListSection

`CupertinoListSection` groups `CupertinoListTile` rows into a settings-style list. `CupertinoListSection::new()` creates the edge-to-edge `Base` variant with top and bottom borders and separators between rows; `inset_grouped()` creates the rounded `InsetGrouped` variant with a 10 dp radius, 20 dp horizontal margins, and row dividers. Both accept `header` and `footer` labels, `row`/`rows`, `variant`, `margin`, `divider_margin`, `additional_divider_margin`, `top_margin`, `background_color` (default `SYSTEM_GROUPED_BACKGROUND`), `separator_color` (default `SEPARATOR`), and `clip_behavior` (`None` for base, `HardEdge` for inset grouped).

`has_leading(bool)` widens the divider inset so separators start at the title instead of under a leading icon. `spawn_with_content` builds custom content inside the grouped rows surface, which is how expansion tiles are nested. Dividers and borders are `CupertinoHairline` entities using physical-pixel thickness, inset from the start edge and mirrored in RTL. Headers and footers use the shared section-label padding, with inset-grouped headers taller than base headers, and the section root uses a full-width stretch column. Section headers and footers bind to the theme's secondary label colour, and rows keep their own dynamic backgrounds. The demo compares a base settings list (Wi-Fi, Bluetooth, Notifications, Focus) with a differently populated inset-grouped list (General, Privacy & Security, iCloud, Screen Time).

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinolistsection" title="CupertinoListSection interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinolistsection)

## Try it

Use the Leading icons, Header & footer labels, and Wider divider inset (+14 dp) switches to rebuild the edge-to-edge and inset-grouped lists and compare their rows, section labels, and hairline insets. Toggle the Dark appearance switch to watch the section surfaces, text, and `CupertinoHairline` separator bindings re-resolve.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::components::containment::{CupertinoListSection, CupertinoListTile};
use bevy_ui_cupertino::foundations::icons::CupertinoIcon;
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

fn spawn_list(commands: &mut Commands, parent: Entity, theme: &CupertinoThemeData) {
    CupertinoListSection::inset_grouped()
        .header("General")
        .row(
            CupertinoListTile::notched("Wi-Fi")
                .leading(CupertinoIcon::Wifi.glyph())
                .trailing_chevron(true)
                .on_tap(true),
        )
        .row(
            CupertinoListTile::notched("Bluetooth")
                .leading(CupertinoIcon::Bluetooth.glyph()),
        )
        .spawn(commands, parent, theme);
}
```
