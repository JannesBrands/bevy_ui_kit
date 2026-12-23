# Font Registry & Design Tokens

`CupertinoFontRegistry` maps Flutter font-family names to Bevy `Handle<Font>` values. Use it when your styles name a font family but Bevy needs a loaded font handle.

## Usage

Insert the registry as a resource during setup, before you spawn styled widgets. The shared text-styling helpers and the button and icon spawns read it at spawn time.

Register one family with `with_font(name, handle)` or `register`. Register both Flutter system families at once with `with_system_fonts(text_font, display_font)`. It maps `CUPERTINO_SYSTEM_TEXT_FONT_FAMILY` (`CupertinoSystemText`) and `CUPERTINO_SYSTEM_DISPLAY_FONT_FAMILY` (`CupertinoSystemDisplay`).

## Options

| Method | Effect |
| --- | --- |
| `with_font(name, handle)` | Register one family name |
| `register(name, handle)` | Register one family name in place |
| `with_system_fonts(text_font, display_font)` | Register `CupertinoSystemText` and `CupertinoSystemDisplay` at once |

## Behaviour

`CupertinoTextStyle::font_source_with_registry` resolves a style in this order:

1. An explicit `font_family` handle on the style wins.
2. The registry entry for `font_family_name` comes next.
3. Bevy's ambient default font is the fallback.

Without a registry, default styles keep rendering in the host's ambient font.

The same foundations module holds the shared design tokens. Reference these constants in custom Cupertino surfaces so they align with the built-in components:

- `CUPERTINO_MIN_INTERACTIVE_DIMENSION_DP` (44 dp).
- Focus-halo opacity, lightness, saturation, and width.
- Tinted-button opacities for light and dark.
- Default button icon size.
- Per-size button padding, corner radii, and minimum sizes.
- Tap-move slop constants. `CUPERTINO_BUTTON_DEFAULT_PRESS_SLOP_DP` is 70 dp on iOS and Android, and 0 elsewhere.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-font-registry-design-tokens" title="Font Registry & Design Tokens interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-font-registry-design-tokens)

## Try it

- Choose **Ambient default**, **Inter**, **Noto Sans**, or **Noto Sans Bold**. The sample text re-renders and the status line reports the registry family count. **Ambient default** bypasses the registry and uses Bevy's ambient font.
- Scan the Apple HIG token table. Compare the shared padding, radius, button, tinted-opacity, focus-halo, and interactive-size constants.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::CupertinoFontRegistry;

fn setup(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.insert_resource(
        CupertinoFontRegistry::new().with_system_fonts(
            asset_server.load("fonts/NotoSans-Regular.ttf"),
            asset_server.load("fonts/NotoSans-Bold.ttf"),
        ),
    );
}
```
