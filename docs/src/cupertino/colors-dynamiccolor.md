# Colors & DynamicColor

`CupertinoDynamicColor` stores the full cross product of three appearance axes — light or dark brightness, normal or high contrast, and base or elevated interface level — in eight fields such as `color`, `dark_color`, `high_contrast_color`, and `dark_elevated_color`. `CupertinoColors` exposes Flutter's palette as constants: system accents (`SYSTEM_BLUE`, `SYSTEM_GREEN`, `SYSTEM_RED`), the `LABEL` hierarchy, fills, backgrounds and grouped backgrounds, `SEPARATOR`, system materials, `LINK`, and `DESTRUCTIVE_RED`. Build custom colours with `CupertinoDynamicColor::new`, `with_dark`, or `with_brightness_and_contrast`, and inspect one quadrant with `resolve(brightness, high_contrast, level)` or `resolve_with_theme`.

Runtime components such as `CupertinoBgColor` and `CupertinoTextColor` keep the dynamic value alive so `sync_cupertino_theme_colors_system` can rewrite the concrete Bevy colour when the theme or a scope changes; plain `BackgroundColor` or `TextColor` values stay frozen. Transforms like `with_alpha`, `scaled_alpha`, `lerped`, and `blend_over` deliberately transform every quadrant so bindings stay dynamic, unlike Flutter's collapse-on-transform behaviour; use `resolved_with_alpha` or `resolved_lerped` when a static resolved colour is wanted. The scope components `CupertinoThemeScope` and `CupertinoInterfaceLevelScope` choose which axes apply, and `CupertinoColors::resolve` forwards to the same quadrant switch.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-colors-dynamiccolor" title="Colors & DynamicColor interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-colors-dynamiccolor)

## Try it

Use **Toggle Brightness**, **Toggle High Contrast**, and **Toggle Interface Level** and watch the palette swatches, semantic labels, and status line update live. Compare the system palette with the static custom-probe panels across Light/Dark × Normal/High-contrast and the Base/Elevated interface-level scopes.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::foundations::colors::CupertinoColors;
use bevy_ui_cupertino::foundations::theme::{CupertinoBgColor, CupertinoTextColor};

fn spawn_swatch(commands: &mut Commands) {
    commands.spawn((
        Node {
            width: Val::Px(160.0),
            height: Val::Px(48.0),
            ..default()
        },
        CupertinoBgColor(CupertinoColors::SYSTEM_BLUE),
        CupertinoTextColor(CupertinoColors::LABEL),
        Text::new("System Blue"),
    ));
}
```
