# Elevation & Shadows

Material Design 3 elevation is a six-step scale. Attach `ThemeElevation` to get runtime shadows. Use exact heights for continuous elevations.

## Usage

Runtime shadows are attached through `ThemeElevation`. `ThemeElevation::new(level)` binds a discrete rung. `ThemeElevation::at_dp(dp)` carries an exact height for Flutter-style continuous elevations. `hovered()` raises the binding by one level.

A sibling `ThemeShadowColor` overrides the shadow colour.

## Options

| Level | Height |
| --- | --- |
| `ElevationLevel::Level0` | `0 dp` |
| `Level1` | `1 dp` |
| `Level2` | `3 dp` |
| `Level3` | `6 dp` |
| `Level4` | `8 dp` |
| `Level5` | `12 dp` |

| Method | Effect |
| --- | --- |
| `nearest(dp)` | Maps continuous heights |
| `elevate_one()` | Hover and focus feedback, clamped at level five |
| `surface_tint_opacity()` | Opacity table from `0.0` to `0.14` |
| `box_shadow(shadow_color)` | Builds a Bevy shadow |
| `box_shadow_at_dp` | Builds a Bevy shadow |
| `apply_surface_tint` | Composites a tint over a surface |

The enum also offers `lerp`. `surface_tint_opacity()` mirrors Flutter's opacity table. It runs from `0.0` at level zero to `0.14` at level five. `apply_surface_tint` uses the elevation-adjusted opacity.

## Behaviour

`sync_theme_elevation_shadows_system` is registered by the core plugin. It keeps `BoxShadow` in step with the theme's shadow role. It also follows the resolved `ThemeContext`.

A fully transparent shadow colour suppresses the shadow layer entirely.

### Demo

The demo shows six cards at every `ElevationLevel`. It adds a slider from `0` to `12 dp` for an exact `ThemeElevation::at_dp` preview. It shows a tint swatch. The readout reports the nearest level, tint opacity, and tinted surface colour.

Toggle light and dark appearance. Toggle transparent shadows. Compare the theme shadow role with a suppressed shadow layer.

## Limitations

- The elevation system paints shadows only from the theme binding. Custom nodes that never carry `ThemeElevation` are left untouched.
- There is no standalone `SurfaceTint` semantic role. Tinting is computed from elevation and primary.

## Interactive demo

<iframe src="../../demo/material/?sample=material-elevation-shadows" title="Elevation & Shadows interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-elevation-shadows)

## Try it

1. Compare the six discrete `ElevationLevel` cards.
2. Drag the continuous elevation slider. Watch the exact-height preview, tint swatch, and readout update.
3. Toggle light and dark appearance.
4. Toggle transparent shadows to suppress the shadow layer.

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
