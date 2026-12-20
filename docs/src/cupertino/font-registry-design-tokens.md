# Font Registry & Design Tokens

`CupertinoFontRegistry` is the name-to-handle table that bridges Flutter's font-family names and Bevy's `Handle<Font>`. Register individual families with `with_font(name, handle)` or `register`, or wire both Flutter system names at once with `with_system_fonts(text_font, display_font)`, which maps `CUPERTINO_SYSTEM_TEXT_FONT_FAMILY` (`CupertinoSystemText`) and `CUPERTINO_SYSTEM_DISPLAY_FONT_FAMILY` (`CupertinoSystemDisplay`). `CupertinoTextStyle::font_source_with_registry` resolves a style in precedence order: an explicit `font_family` handle wins, then the registry entry for `font_family_name`, then Bevy's ambient default font. Without a registry, default styles keep rendering in the host's ambient font.

The registry is read at spawn by the shared text-styling helpers and button/icon spawns, so insert it during setup before spawning styled widgets. The same foundations module centralises design tokens instead of duplicating literals: `CUPERTINO_MIN_INTERACTIVE_DIMENSION_DP` (44 dp), focus-halo opacity, lightness, saturation, and width, tinted-button opacities for light and dark, default button icon size, per-size button padding, corner radii and minimum sizes, and tap-move slop constants. `CUPERTINO_BUTTON_DEFAULT_PRESS_SLOP_DP` is platform-shaped (70 dp on iOS/Android, 0 elsewhere). Reference these constants when composing custom Cupertino surfaces so custom widgets align with the built-in components.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-font-registry-design-tokens" title="Font Registry & Design Tokens interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-font-registry-design-tokens)

## Try it

Choose **Ambient default**, **Inter**, **Noto Sans**, or **Noto Sans Bold** to watch the sample text re-render and the status line report the registry family count; Ambient default bypasses the registry and uses Bevy's ambient font. Scan the Apple HIG token table to compare the shared padding, radius, button, tinted-opacity, focus-halo, and interactive-size constants.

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
