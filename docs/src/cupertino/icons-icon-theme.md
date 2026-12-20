# Icons & Icon Theme

`CupertinoIcon` is a typed catalog of Apple's `CupertinoIcons` glyphs, with variants such as `ChevronBack`, `Search`, `Settings`, `Person`, and `Bell`. Each exposes `glyph()`, `name()`, and `flutter_name()`, while `from_name` and `glyph_for_name` reach the generated 1,322-name Flutter catalog. The catalog is also registered in the foundation `UiIconRegistry` by `CupertinoFoundationsPlugin`. Spawn icon glyphs with a `CupertinoIconGlyph(icon)` marker plus `Text::new(icon.glyph())`, and bind colour with `CupertinoIconColor`. Optional `CupertinoIconSemanticLabel` supplies an accessibility name; decorative icons should omit it. `CupertinoIconRegistry` stores per-icon glyph overrides, and `CupertinoIconFontOverride(handle)` points every non-overridden icon at a loaded `CupertinoIcons.ttf`; without either, `CupertinoIconFontWarningState` warns once about missing font coverage.

`CupertinoIconThemeData` lives on `CupertinoThemeData::icon_theme` and carries optional `size`, `color`, `opacity`, variable-font axes (`fill`, `weight`, `grade`, `optical_size`), and `apply_text_scaling`. Precedence at spawn is explicit icon colour, then theme colour, then the theme's primary colour; `size` overrides caller sizes, and opacity is baked quadrant-wise into the dynamic binding. Icon-theme application is spawn-time, so editing it affects new spawns rather than existing icons unless a host rewrites the glyph components directly, as this demo does. Four direction-sensitive glyphs mirror under RTL unless overridden.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-icons-icon-theme" title="Icons & Icon Theme interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-icons-icon-theme)

## Try it

Type in the search field to filter the curated icon grid by icon name or Flutter name. Press **Cycle Size** (20, 28, or 36 dp), **Cycle Color** (systemBlue, systemRed, systemGreen, systemPurple, or systemOrange), and drag **Icon opacity** (0.3–1.0) to update the glyphs live; the status line reports the active `CupertinoIconThemeData` values. The demo has no glyph-selection, text-scaling, or RTL controls.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::foundations::colors::CupertinoColors;
use bevy_ui_cupertino::foundations::icons::{
    CupertinoIcon, CupertinoIconGlyph, CupertinoIconSemanticLabel,
};
use bevy_ui_cupertino::foundations::theme::CupertinoIconColor;

fn spawn_icon(commands: &mut Commands) {
    commands.spawn((
        CupertinoIconGlyph(CupertinoIcon::Search),
        Text::new(CupertinoIcon::Search.glyph()),
        CupertinoIconColor(CupertinoColors::LABEL),
        CupertinoIconSemanticLabel("Search"),
        Node {
            width: Val::Px(28.0),
            height: Val::Px(28.0),
            ..default()
        },
    ));
}
```
