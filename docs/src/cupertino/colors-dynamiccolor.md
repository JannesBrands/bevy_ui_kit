# Colors & DynamicColor

`CupertinoDynamicColor` stores a colour for each combination of brightness, contrast, and interface level. Use `CupertinoColors` constants for the standard palette, or build dynamic colours that follow theme changes.

## Usage

`CupertinoColors` exposes Flutter's palette as constants. It includes system accents `SYSTEM_BLUE`, `SYSTEM_GREEN`, and `SYSTEM_RED`, the `LABEL` hierarchy, fills, backgrounds and grouped backgrounds, `SEPARATOR`, system materials, `LINK`, and `DESTRUCTIVE_RED`.

Build a custom colour with `CupertinoDynamicColor::new`, `with_dark`, or `with_brightness_and_contrast`. Inspect one quadrant with `resolve(brightness, high_contrast, level)` or `resolve_with_theme`.

## Options

| Method | Effect |
| --- | --- |
| `CupertinoDynamicColor::new` | Build a custom colour |
| `with_dark` | Build a custom colour |
| `with_brightness_and_contrast` | Build a custom colour |
| `resolve(brightness, high_contrast, level)` | Inspect one quadrant |
| `resolve_with_theme` | Inspect one quadrant |
| `with_alpha` | Transform every quadrant, so the binding stays dynamic |
| `scaled_alpha` | Transform every quadrant, so the binding stays dynamic |
| `lerped` | Transform every quadrant, so the binding stays dynamic |
| `blend_over` | Transform every quadrant, so the binding stays dynamic |
| `resolved_with_alpha` | Get a static resolved colour |
| `resolved_lerped` | Get a static resolved colour |
| `CupertinoColors::resolve` | Forward to the same quadrant switch |

## Behaviour

- A dynamic colour stores the full cross product of three appearance axes in eight fields. The axes are light or dark brightness, normal or high contrast, and base or elevated interface level. Fields include `color`, `dark_color`, `high_contrast_color`, and `dark_elevated_color`.
- Runtime components `CupertinoBgColor` and `CupertinoTextColor` keep the dynamic value alive. The system `sync_cupertino_theme_colors_system` can then rewrite the concrete Bevy colour when the theme or a scope changes. Plain `BackgroundColor` or `TextColor` values stay frozen.
- Transforms `with_alpha`, `scaled_alpha`, `lerped`, and `blend_over` change every quadrant. Bindings therefore stay dynamic. This differs from Flutter, where a transform collapses the variants. Use `resolved_with_alpha` or `resolved_lerped` when you want a static resolved colour.
- The scope components `CupertinoThemeScope` and `CupertinoInterfaceLevelScope` choose which axes apply.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-colors-dynamiccolor" title="Colors & DynamicColor interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-colors-dynamiccolor)

## Try it

- Use **Toggle Brightness**, **Toggle High Contrast**, and **Toggle Interface Level**.
- Watch the palette swatches, semantic labels, and status line update live.
- Compare the system palette with the static custom-probe panels across Light/Dark × Normal/High-contrast and the Base/Elevated interface-level scopes.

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
