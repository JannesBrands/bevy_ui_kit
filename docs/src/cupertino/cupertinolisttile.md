# CupertinoListTile

`CupertinoListTile` is the iOS list row.

Use `CupertinoListTile::new(title)` for the edge-to-edge `CupertinoListTileVariant::Base` variant. Use `notched(title)` for the inset `Notched` variant.

## Usage

Build a tile, then call `.spawn(commands, parent, theme)`.

Leading and trailing entity slots accept any host-spawned subtree. Use them for custom content.

Use the simpler builders for common cases:

- `leading` for text.
- `trailing_icon` and `trailing_chevron` for glyphs.

## Options

| Method | Effect |
| --- | --- |
| `.leading(...)` | Add a leading string. |
| `.leading_entity(...)` | Add a leading entity subtree. |
| `.subtitle(...)` | Add a subtitle. |
| `.additional_info(...)` | Add right-aligned additional information. |
| `.trailing_chevron(bool)` | Show or hide a trailing chevron. |
| `.trailing_icon(CupertinoIcon)` | Add a trailing icon. |
| `.trailing_entity(...)` | Add a trailing entity subtree. |
| `.enabled(bool)` | Enable or disable the tile. See `Behaviour`. |
| `.background(...)` | Set the background. |
| `.background_activated(...)` | Set the activated background. |
| `.on_tap(true)` | Make the tile tappable. See `Behaviour`. |

Line limits apply to the title, subtitle, and additional info. Each defaults to one line.

## Behaviour

### Layout

- Base tiles have `44 dp` minimum height. With a subtitle, the minimum is `48 dp`.
- Notched tiles have `54 dp` minimum height. Without leading, the minimum is `50 dp`.
- Leading boxes are `28/30 dp`, by variant.
- Paddings are variant-specific.

### Interaction

Tapping is opt-in. Only a tile with `on_tap(true)` and `enabled(true)` becomes a focusable `Button`.

- It gets `TabIndex(0)` and button semantics.
- Activation emits `CupertinoListTileActivated` on the tile.
- The pressed background stays until the host triggers `CupertinoListTileTapCompleted`, or the gesture cancels.
- Non-tappable tiles are plain, unfocusable rows.

### Disabled state

`enabled(false)` changes semantics and interaction only.

- The tile carries disabled semantics.
- There is no visual dimming.
- The tile keeps its title colour. This matches Flutter.

### Theming

Colours bind dynamically through `CupertinoBgColor` and text bindings. Theme switches update existing tiles.

## Accessibility

- A tappable and enabled tile is focusable. It has `TabIndex(0)` and button semantics.
- A disabled tile carries disabled semantics.
- A non-tappable tile is unfocusable.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinolisttile" title="CupertinoListTile interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinolisttile)

## Try it

- Click the tappable rows (`Wi-Fi`, `Notifications`, `Updates`, `General`, `Privacy & Security`, `Focus`). This logs an activation and holds the pressed background.
- Press `Complete pending taps`. This triggers `CupertinoListTileTapCompleted` for each pending row. The `Activations`, `Completed`, and last readouts update.
- Compare the `Base · edge-to-edge` section and the `Inset grouped · notched tiles` section.
- Look across leading icons, subtitles, additional info, chevrons, a trailing checkmark, and the custom badge trailing entity on `Updates`.
- Also look at non-tappable rows and the disabled `Airplane Mode` and `Restrictions` rows.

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
