# Icons & Icon Theme

`CupertinoIcon` is a typed catalog of Apple's `CupertinoIcons` glyphs. Use it when a widget needs a Cupertino icon, such as `ChevronBack`, `Search`, `Settings`, `Person`, or `Bell`.

## Usage

Spawn a glyph with the `CupertinoIconGlyph(icon)` marker plus `Text::new(icon.glyph())`. Bind the colour with `CupertinoIconColor`.

`CupertinoFoundationsPlugin` registers the catalog in the foundation `UiIconRegistry`. The methods `from_name` and `glyph_for_name` reach the generated 1,322-name Flutter catalog.

## Options

| Method | Effect |
| --- | --- |
| `glyph()` | Get the glyph, for `Text::new(icon.glyph())` |
| `name()` | Get the icon name |
| `flutter_name()` | Get the Flutter name |
| `from_name` | Look up a typed icon by name |
| `glyph_for_name` | Get a glyph from the full catalog by name |
| `CupertinoIconRegistry` | Store per-icon glyph overrides |
| `CupertinoIconFontOverride(handle)` | Point every non-overridden icon at a loaded `CupertinoIcons.ttf` |

## Behaviour

- `CupertinoIconThemeData` lives on `CupertinoThemeData::icon_theme`. Its fields are all optional: `size`, `color`, `opacity`, the variable-font axes `fill`, `weight`, `grade`, and `optical_size`, and `apply_text_scaling`.
- Colour precedence at spawn is explicit icon colour, then theme colour, then the theme's primary colour. An explicit caller size always wins over `size`. With no explicit size, `size` wins over the fallback size.
- Opacity is baked quadrant-wise into the dynamic binding.
- Icons with `CupertinoIconThemeBinding`, stamped by the shared icon spawns, update live when the icon theme changes. Raw glyph spawns without that binding keep their spawn-time values.
- Four direction-sensitive glyphs mirror under RTL, unless overridden.
- Without `CupertinoIconRegistry` overrides or a `CupertinoIconFontOverride`, `CupertinoIconFontWarningState` warns once about missing font coverage.

## Accessibility

- Add `CupertinoIconSemanticLabel` to supply an accessibility name.
- Omit it for decorative icons.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-icons-icon-theme" title="Icons & Icon Theme interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-icons-icon-theme)

## Try it

- Type in the search field. The curated icon grid filters by icon name or Flutter name.
- Press **Cycle Size** (20, 28, or 36 dp) or **Cycle Color** (`systemBlue`, `systemRed`, `systemGreen`, `systemPurple`, or `systemOrange`).
- Drag **Icon opacity** (0.3–1.0). The glyphs update live and the status line reports the active `CupertinoIconThemeData` values.
- Note the limits: the demo has no glyph-selection, text-scaling, or RTL controls.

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
