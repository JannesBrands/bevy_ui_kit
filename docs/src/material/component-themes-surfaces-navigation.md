# Component Themes: Surfaces & Navigation

Surfaces and navigation widgets accept per-component theme data that mirrors Flutter's `*ThemeData` classes. Surface types include `Md3AppBarThemeData`, `Md3CardThemeData`, `Md3DialogThemeData`, `Md3BottomSheetThemeData`, `Md3MenuThemeData`, `Md3DividerThemeData`, and the docked `Md3BottomAppBarThemeData`; navigation adds `Md3NavigationBarThemeData`, `Md3NavigationRailThemeData`, `Md3NavigationDrawerThemeData`, `Md3DrawerThemeData`, `Md3TabBarThemeData`, `Md3BottomNavigationBarThemeData` (whose portable slots feed the M3 bar), and the menu family (`Md3MenuBarThemeData`, `Md3MenuAnchorThemeData`, `Md3MenuButtonThemeData`). Fields cover fills, foreground tokens, elevations, shapes, margins, paddings, heights, badge/label styles, scrims, shadow colours, and surface tints; several also offer a continuous `elevation_dp` that wins over the discrete level.

Each builder resolves `widget parameters > builder theme_data clone > Md3Theme field > M3 defaults`. Token-backed colour slots use `Md3StateProperty<SemanticToken>` where per-state behaviour matters, so they repaint with the active scheme; concrete `Color` slots stay concrete. Elevation-bound shadows and tints flow through `ThemeElevation`, `ThemeShadowColor`, and surface-tint compositing. `ThemeContext::Card`, `Dialog`, `Sheet`, `Menu`, and `Hud` raise base surface roles to their container tier unless a binding opts out with `ThemeBackgroundColor::exact()`, keeping child widgets readable on raised surfaces.

The demo renders themed app bar, elevated card, opened menu, navigation bar, expanded navigation rail, and dialog previews; the dialog starts closed and opens from its `Open themed dialog` button, and selecting destinations in the bar or rail updates the status pill. `Toggle global surface/navigation themes` sets or clears the surface and navigation fields on `Md3Theme`, while `Toggle builder override` applies per-widget `theme_data` that wins over those fields. Only Bevy-portable Flutter fields are modelled; M2-only layout enums and fields without a paint slot are omitted, and standalone theme-data resources remain inert value carriers for spawn-time resolution.

## Interactive demo

<iframe src="../../demo/material/?sample=material-component-themes-surfaces-navigation" title="Component Themes: Surfaces & Navigation interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-component-themes-surfaces-navigation)

## Try it

Use `Toggle global surface/navigation themes` and `Toggle builder override` to compare global theme fields with per-builder `theme_data` overrides across the app bar, card, menu, navigation bar, rail, and dialog. Select destinations to see the selection readout, open the themed dialog from its button, and invoke its actions to check the status pill.

## Minimal example

```rust
use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy_ui_material::{
    ElevationLevel, Md3Card, Md3CardThemeData, Md3Theme, ShapeSpec,
};

fn spawn_card(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) {
    let _ = Md3Card::new()
        .theme_data(Md3CardThemeData {
            elevation: Some(ElevationLevel::Level2),
            shape: Some(ShapeSpec::symmetrical(16.0)),
            ..Md3CardThemeData::default()
        })
        .title("Weekly report")
        .spawn(parent, theme);
}
```
