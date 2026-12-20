# Elevation & Shadows

Material Design 3 elevation is a six-step scale: `ElevationLevel::Level0` (`0 dp`), `Level1` (`1 dp`), `Level2` (`3 dp`), `Level3` (`6 dp`), `Level4` (`8 dp`), and `Level5` (`12 dp`). The enum offers `nearest(dp)` for mapping continuous heights, `elevate_one()` for hover and focus feedback clamped at level five, `lerp`, and `surface_tint_opacity()`, which mirrors Flutter's opacity table from `0.0` at level zero to `0.14` at level five. `box_shadow(shadow_color)` and `box_shadow_at_dp` build Bevy shadows, and `apply_surface_tint` composites a tint over a surface at the elevation-adjusted opacity.

Runtime shadows are attached through `ThemeElevation`. `ThemeElevation::new(level)` binds a discrete rung, while `ThemeElevation::at_dp(dp)` carries an exact height for Flutter-style continuous elevations; `hovered()` raises the binding by one level. A sibling `ThemeShadowColor` overrides the shadow colour, and a fully transparent colour suppresses the shadow layer entirely. `sync_theme_elevation_shadows_system`, registered by the core plugin, keeps `BoxShadow` in step with the theme's shadow role and the resolved `ThemeContext`.

The demo shows six cards at every `ElevationLevel` plus a slider from `0` to `12 dp` for an exact `ThemeElevation::at_dp` preview, with a tint swatch and a readout reporting the nearest level, tint opacity, and tinted surface colour. Toggle light and dark appearance and toggle transparent shadows to compare the theme shadow role with a suppressed shadow layer. The elevation system paints shadows only from the theme binding; custom nodes that never carry `ThemeElevation` are left untouched, and there is no standalone `SurfaceTint` semantic role because tinting is computed from elevation and primary.

## Interactive demo

<iframe src="../../demo/material/?sample=material-elevation-shadows" title="Elevation & Shadows interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-elevation-shadows)

## Try it

Compare the six discrete `ElevationLevel` cards and drag the continuous elevation slider to watch the exact-height preview, tint swatch, and readout update. Toggle light and dark appearance, and toggle transparent shadows to suppress the shadow layer.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::{
    ElevationLevel, Md3Theme, SemanticToken, ThemeElevation, ThemeShadowColor,
};

fn spawn_raised(commands: &mut Commands, theme: &Md3Theme) {
    let scheme = theme.color_scheme();
    commands.spawn((
        Node::default(),
        ThemeElevation::new(ElevationLevel::Level2),
        ThemeShadowColor::new(scheme.color(SemanticToken::Shadow)),
    ));
    let _hovered_continuous = ThemeElevation::at_dp(4.0).hovered();
}
```
