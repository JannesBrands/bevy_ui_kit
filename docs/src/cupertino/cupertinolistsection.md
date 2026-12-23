# CupertinoListSection

`CupertinoListSection` groups `CupertinoListTile` rows into a settings-style list.

Use it for grouped settings rows. Add a `header` and `footer` label when the group needs a title or a note.

## Usage

`CupertinoListSection::new()` creates the edge-to-edge `Base` variant.

- Top and bottom borders.
- Separators between rows.

`inset_grouped()` creates the rounded `InsetGrouped` variant.

- Radius is `10 dp`.
- Horizontal margins are `20 dp`.
- Row dividers are shown.

Call `.spawn(commands, parent, theme)` to spawn it.

Use `spawn_with_content` to build custom content inside the grouped rows surface. This is how expansion tiles are nested.

## Options

| Method | Effect |
| --- | --- |
| `.header(...)` | Set the header label. |
| `.footer(...)` | Set the footer label. |
| `.row(...)` / `.rows(...)` | Add rows. |
| `.variant(...)` | Set the variant. |
| `.margin(...)` | Set the margin. |
| `.divider_margin(...)` | Set the divider margin. |
| `.additional_divider_margin(...)` | Set the additional divider margin. |
| `.top_margin(...)` | Set the top margin. |
| `.background_color(...)` | Set the background colour. Default is `SYSTEM_GROUPED_BACKGROUND`. |
| `.separator_color(...)` | Set the separator colour. Default is `SEPARATOR`. |
| `.clip_behavior(...)` | Set clipping. Default is `None` for base and `HardEdge` for inset grouped. |
| `.has_leading(bool)` | Widen the divider inset. Separators then start at the title. They do not start under a leading icon. |

## Behaviour

### Layout

- The section root uses a full-width stretch column.
- Headers and footers use the shared section-label padding.
- Inset-grouped headers are taller than base headers.

### Dividers

- Dividers and borders are `CupertinoHairline` entities.
- They use physical-pixel thickness.
- They are inset from the start edge.
- They are mirrored in RTL.

### Theming

- Headers and footers bind to the theme's secondary label colour.
- Rows keep their own dynamic backgrounds.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinolistsection" title="CupertinoListSection interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinolistsection)

## Try it

- Use the `Leading icons`, `Header & footer labels`, and `Wider divider inset (+14 dp)` switches to rebuild the lists.
- Compare the edge-to-edge and inset-grouped rows, section labels, and hairline insets.
- The demo compares a base settings list (`Wi-Fi`, `Bluetooth`, `Notifications`, `Focus`) with an inset-grouped list (`General`, `Privacy & Security`, `iCloud`, `Screen Time`).
- Toggle the `Dark appearance` switch. Section surfaces, text, and `CupertinoHairline` separator bindings re-resolve.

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
