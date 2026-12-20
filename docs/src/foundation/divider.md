# Divider

`Divider` is a thin decorative rule that separates groups of content without changing their layout logic. Each divider owns a fixed-extent box centered on a line, so a horizontal divider spans the available width while a vertical divider fills the available height. Construct one with `Divider::new(DividerAxis::Horizontal, thickness_px, color)`, the `horizontal`/`vertical` shorthands, or `Divider::m3(color)`, which uses the Material 3 defaults of a 1 px hairline inside a 16 px box (`DIVIDER_M3_THICKNESS_DP`, `DIVIDER_M3_SPACE_DP`). Builder methods include `space`, `thickness`, `indent`, `end_indent`, `color`, and `radius`; `Divider::new` leaves `space_px` as `None`, collapsing the box onto the hairline unless you call `space`.

In the demo, horizontal and vertical dividers are shown between sample blocks so you can compare hairline, spaced, indented, and rounded variants as you adjust the controls. The line color is resolved from the value you pass, so theme it with the design system's outline-variant color or the app's neutral border color to keep contrast readable in light and dark palettes. Dividers are marked `Pickable::IGNORE` and carry no focus or semantics of their own; they are purely visual. If a separator conveys structural grouping, pair it with proper headings or semantic grouping because assistive technology does not announce a divider. Note that `space` clamps to at least the line thickness, indents apply to the line as margins rather than to the outer box, and vertical dividers need a constrained-height parent to become visible.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-divider" title="Divider interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-divider)

## Try it

Click Axis to toggle horizontal and vertical dividers, Thickness to cycle 1, 2, and 4 px, Space to cycle 8, 16, 24, and 32, and Indent to cycle 0, 12, 24, and 40 (applied to both ends). Toggle Rounded to round the line caps and read the status line; below the interactive preview, compare the static `Divider::m3` and vertical divider examples.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::{Divider, DividerAxis, IntoUiElement};

fn spawn_dividers(commands: &mut Commands, parent: Entity) {
    Divider::horizontal(1.0, Color::srgb(0.72, 0.74, 0.78))
        .space(16.0)
        .indent(12.0)
        .end_indent(12.0)
        .radius(1.0)
        .spawn_into(commands, Some(parent));

    Divider::new(DividerAxis::Vertical, 2.0, Color::srgb(0.55, 0.60, 0.68))
        .space(32.0)
        .spawn_into(commands, Some(parent));
}
```
