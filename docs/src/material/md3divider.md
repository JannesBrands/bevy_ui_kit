# Md3Divider

`Md3Divider` separates content with a thin Material Design 3 rule. Use it between sections that need a visible boundary.

## Usage

Build it with `Md3Divider::new()`. Chain the options below. Then call `.spawn(parent, theme)`.

The default is a horizontal, full-width `1 dp` line in `outlineVariant`. The line is centred inside a `16 dp` layout extent.

## Options

| Method | Effect |
| --- | --- |
| `.orientation(Md3DividerOrientation::…)` | Sets the orientation to `Horizontal` or `Vertical`. |
| `.inset(Md3DividerInset::…)` | Sets the inset to `FullWidth`, `Inset`, or `Middle`. |
| `.thickness(dp)` | Sets the line thickness. |
| `.space(dp)` | Sets the space extent. |
| `.radius(dp)` | Sets the radius. |
| `.indent(dp)` | Sets the indent. |
| `.end_indent(dp)` | Sets the end indent. |
| `.color(SemanticToken)` | Sets the colour from a `SemanticToken`. |
| `.with_color(Color)` | Sets the colour from a `Color`. |
| `.theme_data(...)` | Fills unset colour, thickness, spacing, radius, and inset slots from `Md3DividerThemeData`. It sits under explicit builder values. |

## Behaviour

- `Inset` uses a `16 dp` leading inset. `Middle` uses `16 dp` on both edges.
- Explicit `.indent(dp)` and `.end_indent(dp)` calls replace those defaults.
- Divider insets follow the active theme direction.
- `.thickness(0.0)` produces a one-device-pixel hairline. `Md3DividerHairline` marks the line. The containment plugin resizes it from the computed scale factor.

## Accessibility

- The divider is decorative and non-pickable. It adds no focus stop.
- Pair meaningful separators with list or section semantics.

## Limitations

- The divider box is a hard `space` extent. A line thicker than the space paints outside the box. It does not grow the box.
- A vertical divider needs a parent with a definite height. It stretches through that height.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3divider" title="Md3Divider interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3divider)

## Try it

- Compare the static full-width, inset, middle, thick primary, and vertical divider specimens.
- Use the `Full width`, `Inset`, and `Middle` buttons to switch the divider in the interactive preview.
- Read `Divider variant: ...` in the status pill.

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
