# Theme & Appearance

`CupertinoThemeData` is the single resource that drives the Cupertino look: brightness, high contrast, interface level, the semantic colour roles, the nine-style text theme, icon theme, Reduced Motion, text scale, writing direction, and locale. `CupertinoFoundationsPlugin` (included in `CupertinoPlugin`) installs `CupertinoThemePlugin`, which initialises the resource and runs the appearance sync. Brightness is an optional override: the default `None` follows the platform value cached from the primary window, while `with_brightness` pins light or dark and `follow_platform_brightness` returns to platform following. High contrast is host-fed because Bevy/winit expose no OS contrast API; it converges with `MediaQueryData::high_contrast` when present. `reduced_motion` stays synchronised with `UiMotionConfig`, and `text_scale` with the foundation text scaler.

Entities opt into live theming through `CupertinoBgColor`, `CupertinoTextColor`, `CupertinoBorderColor`, and `CupertinoIconColor`; `sync_cupertino_theme_colors_system` re-resolves them whenever the theme changes. For a subtree, attach `CupertinoThemeScope` with a theme snapshot; it steers runtime bindings and font, icon, direction, and locale syncs, but does not rewrite values a builder already baked at spawn. Accessibility also rides these axes: high contrast selects the high-contrast colour quadrants, reduced motion snaps animations, and text scale grows labels.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-theme-appearance" title="Theme & Appearance interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-theme-appearance)

## Try it

Use **Toggle Brightness**, the High contrast switch, **Toggle Reduced Motion**, **Toggle Direction**, and **Cycle Locale** (en-US, fr-FR, de-DE, ja-JP) and watch the status line, palette swatches, and Back/Forward icons update. The pinned `CupertinoThemeScope` panel stays dark, high contrast, and purple regardless of the global controls; there is no text-scale control on this page.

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
