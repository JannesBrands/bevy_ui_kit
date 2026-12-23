# Divider

`Divider` is a thin decorative rule. It separates groups of content without changing their layout logic.

## Usage

Construct one with `Divider::new(DividerAxis::Horizontal, thickness_px, color)`. Or use the `horizontal`/`vertical` shorthands. Or use `Divider::m3(color)`.

`Divider::m3(color)` uses the Material 3 defaults. They are a `1 px` hairline inside a `16 px` box (`DIVIDER_M3_THICKNESS_DP`, `DIVIDER_M3_SPACE_DP`).

## Options

Builder methods include `space`, `thickness`, `indent`, `end_indent`, `color`, and `radius`.

| Method | Effect |
| --- | --- |
| `.space(...)` | Sets the space. |
| `.thickness(...)` | Sets the thickness. |
| `.indent(...)` | Sets the indent. |
| `.end_indent(...)` | Sets the end indent. |
| `.color(...)` | Sets the color. |
| `.radius(...)` | Sets the radius. |

## Behaviour

- Each divider owns a fixed-extent box centered on a line.
- A horizontal divider spans the available width. A vertical divider fills the available height.
- `Divider::new` leaves `space_px` as `None`. The box collapses onto the hairline unless you call `space`.
- The line color is resolved from the value you pass. Theme it with the design system's outline-variant color or the app's neutral border color. This keeps contrast readable in light and dark palettes.
- Indents apply to the line as margins. They do not apply to the outer box.

## Accessibility

- Dividers are marked `Pickable::IGNORE`. They carry no focus or semantics of their own. They are purely visual.
- If a separator conveys structural grouping, pair it with proper headings or semantic grouping. Assistive technology does not announce a divider.

## Limitations

- `space` clamps to at least the line thickness.
- Vertical dividers need a constrained-height parent to become visible.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-divider" title="Divider interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-divider)

## Try it

The demo shows horizontal and vertical dividers between sample blocks. Compare hairline, spaced, indented, and rounded variants as you adjust the controls.

1. Click **Axis** to toggle horizontal and vertical dividers.
2. Click **Thickness** to cycle `1`, `2`, and `4` px.
3. Click **Space** to cycle `8`, `16`, `24`, and `32`.
4. Click **Indent** to cycle `0`, `12`, `24`, and `40`. The indent is applied to both ends.
5. Toggle **Rounded** to round the line caps. Read the status line.

Below the interactive preview, compare the static `Divider::m3` and vertical divider examples.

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
