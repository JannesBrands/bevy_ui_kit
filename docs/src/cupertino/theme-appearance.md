# Theme & Appearance

`CupertinoThemeData` is the single resource behind the Cupertino look. Widgets read their colours, text styles, and motion settings from it. Change the resource and the UI follows.

## Usage

`CupertinoFoundationsPlugin` is included in `CupertinoPlugin`. It installs `CupertinoThemePlugin`. That plugin initialises `CupertinoThemeData` and runs the appearance sync.

The resource holds all of these axes: brightness, high contrast, interface level, the semantic colour roles, the nine-style text theme, the icon theme, Reduced Motion, text scale, writing direction, and locale.

## Options

| Method | Effect |
| --- | --- |
| `with_brightness` | Pin light or dark brightness |
| `follow_platform_brightness` | Return to platform following (the default is `None`) |
| `with_high_contrast(bool)` | Set high contrast |
| `with_reduced_motion(bool)` | Set reduced motion |
| `with_text_scale(factor)` | Set the text scale factor |
| `with_text_scaler(scaler)` | Apply a `CupertinoTextScaler` to the theme |

## Behaviour

- Brightness is an optional override. The default `None` follows the platform value cached from the primary window.
- High contrast is host-fed. Bevy and winit expose no OS contrast API. It converges with `MediaQueryData::high_contrast` when that resource is present.
- `reduced_motion` stays synchronised with `UiMotionConfig`. `text_scale` stays synchronised with the foundation text scaler.
- Entities opt into live theming with `CupertinoBgColor`, `CupertinoTextColor`, `CupertinoBorderColor`, and `CupertinoIconColor`. `sync_cupertino_theme_colors_system` re-resolves them when the theme changes.
- For a subtree, attach `CupertinoThemeScope` with a theme snapshot. It steers runtime bindings and the font, icon, direction, and locale syncs. It does not rewrite values a builder already baked at spawn.

## Accessibility

- High contrast selects the high-contrast colour quadrants.
- Reduced motion snaps animations.
- Text scale grows labels.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-theme-appearance" title="Theme & Appearance interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-theme-appearance)

## Try it

- Use **Toggle Brightness**, the High contrast switch, **Toggle Reduced Motion**, **Toggle Direction**, and **Cycle Locale** (`en-US`, `fr-FR`, `de-DE`, `ja-JP`).
- Watch the status line, palette swatches, and Back/Forward icons update.
- Compare the pinned `CupertinoThemeScope` panel. It stays dark, high contrast, and purple, whatever the global controls do.
- Note: this page has no text-scale control.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::foundations::colors::CupertinoBrightness;
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

fn setup(mut commands: Commands) {
    commands.insert_resource(
        CupertinoThemeData::default()
            .with_brightness(CupertinoBrightness::Dark)
            .with_high_contrast(true)
            .with_reduced_motion(true)
            .with_text_scale(1.25),
    );
}
```
