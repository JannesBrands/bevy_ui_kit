# Component Themes: Surfaces & Navigation

Surfaces and navigation widgets accept per-component theme data. It mirrors Flutter's `*ThemeData` classes. Pick the type that matches your widget.

## Usage

Surface types include `Md3AppBarThemeData`, `Md3CardThemeData`, `Md3DialogThemeData`, `Md3BottomSheetThemeData`, `Md3MenuThemeData`, and `Md3DividerThemeData`. They also include the docked `Md3BottomAppBarThemeData`.

Navigation adds `Md3NavigationBarThemeData`, `Md3NavigationRailThemeData`, `Md3NavigationDrawerThemeData`, `Md3DrawerThemeData`, and `Md3TabBarThemeData`. It adds `Md3BottomNavigationBarThemeData`. Its portable slots feed the M3 bar. It also adds the menu family: `Md3MenuBarThemeData`, `Md3MenuAnchorThemeData`, and `Md3MenuButtonThemeData`.

Fields cover fills, foreground tokens, elevations, shapes, margins, and paddings. They cover heights, badge/label styles, scrims, shadow colours, and surface tints. Several types also offer a continuous `elevation_dp`. It wins over the discrete level.

## Behaviour

Each builder resolves in this order:

1. Widget parameters.
2. Builder `theme_data` clone.
3. `Md3Theme` field.
4. M3 defaults.

Token-backed colour slots use `Md3StateProperty<SemanticToken>` where per-state behaviour matters. They repaint with the active scheme. Concrete `Color` slots stay concrete.

Elevation-bound shadows and tints flow through `ThemeElevation` and `ThemeShadowColor`. They also flow through surface-tint compositing.

`ThemeContext::Card`, `Dialog`, `Sheet`, `Menu`, and `Hud` raise base surface roles to their container tier. A binding can opt out with `ThemeBackgroundColor::exact()`. This keeps child widgets readable on raised surfaces.

### Demo

The demo renders themed app bar, elevated card, and opened menu previews. It also renders navigation bar, expanded navigation rail, and dialog previews. The dialog starts closed. It opens from its `Open themed dialog` button. Selecting destinations in the bar or rail updates the status pill.

`Toggle global surface/navigation themes` sets or clears the surface and navigation fields on `Md3Theme`. `Toggle builder override` applies per-widget `theme_data`. That wins over those fields.

## Limitations

Only Bevy-portable Flutter fields are modelled. M2-only layout enums are omitted. Fields without a paint slot are omitted. Standalone theme-data resources remain inert value carriers for spawn-time resolution.

## Interactive demo

<iframe src="../../demo/material/?sample=material-component-themes-surfaces-navigation" title="Component Themes: Surfaces & Navigation interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-component-themes-surfaces-navigation)

## Try it

1. Use `Toggle global surface/navigation themes` and `Toggle builder override`. Compare global theme fields with per-builder `theme_data` overrides across the app bar, card, menu, navigation bar, rail, and dialog.
2. Select destinations to see the selection readout.
3. Open the themed dialog from its button.
4. Invoke its actions to check the status pill.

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
