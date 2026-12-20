# Md3Divider

`Md3Divider` separates content with a thin Material Design 3 rule. Build it with `Md3Divider::new()` and chain `.orientation(Md3DividerOrientation::Horizontal | Vertical)`, `.inset(Md3DividerInset::FullWidth | Inset | Middle)`, `.thickness(dp)`, `.space(dp)`, `.radius(dp)`, `.indent(dp)`, `.end_indent(dp)`, `.color(SemanticToken)`, or `.with_color(Color)` before calling `.spawn(parent, theme)`. The default is a horizontal, full-width 1 dp line in `outlineVariant`, centred inside a 16 dp layout extent.

Inset variants use a 16 dp leading inset for `Inset` and 16 dp on both edges for `Middle`; explicit `indent`/`end_indent` calls replace those defaults and respect the theme's layout direction. A `thickness(0.0)` request produces a one-device-pixel hairline: `Md3DividerHairline` marks the line and the containment plugin resizes it from the computed scale factor. `Md3DividerThemeData` via `.theme_data(...)` fills unset colour, thickness, spacing, radius, and inset slots and sits under explicit builder values.

The divider is decorative and non-pickable, so it adds no focus stop; hosts should pair meaningful separators with list or section semantics. Two limitations are worth noting. The divider box is a hard `space` extent, so a line thicker than the space paints outside the box rather than growing it, and a vertical divider needs a parent with a definite height to stretch through. Divider insets follow the active theme direction.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3divider" title="Md3Divider interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3divider)

## Try it

Compare the static full-width, inset, middle, thick primary, and vertical divider specimens, then use the Full width, Inset, and Middle buttons to switch the divider in the interactive preview and read `Divider variant: ...` in the status pill.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::containment::{Md3Divider, Md3DividerInset};
use bevy_ui_material::Md3Theme;

fn spawn_divider(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) {
    Md3Divider::new()
        .inset(Md3DividerInset::Inset)
        .thickness(1.0)
        .spawn(parent, theme);
}
```
