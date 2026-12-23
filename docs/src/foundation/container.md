# Container

`Container` is the general decorated box, equivalent to Flutter's `Container`. It is the most direct way to combine sizing, spacing, alignment, and visual styling in one node.

## Usage

Start with `Container::new()`. Chain the full `Styled` surface and flex properties. Add content with `ParentElement::child` or `.children(...)`.

## Options

`Styled` methods include `.padding(px)` or `.padding_xy(x, y)`, `.margin(px)`, `.gap(px)`, `.bg(color)`, `.border(width, color)`, `.rounded(radius)`, and `.opacity(value)`. Sizing methods include `.w_px`, `.h_px`, `.size_px`, `.w_full`, and `.h_full`.

| Method | Effect |
| --- | --- |
| `.alignment(Alignment)` | Places the child. |
| `.constraints(BoxConstraints)` | Adds extra bounds. |
| `.color(Color)` | Shorthand for `.bg`. |
| `.clip(bool)` | Sets clipping. |

## Behaviour

Sizing follows Flutter's branch order.

- A childless container expands on auto axes to `100%` of a bounded parent. This applies when its effective constraints are not tight. Use `SizedBox::shrink()` for a zero-sized spacer.
- Once a child is attached, `release_container_fill_system` releases the spawn-time fill back to `auto`. This applies if the fill was recorded in `ContainerFill`.
- A container with both an alignment and a child expands its auto axes. Alignment then has room to position the child.
- A decorated container with a child and no alignment shrink-wraps the child.
- Explicit sizes always win. `.constraints(...)` folds pixel extents into tight bounds.

## Limitations

- Box shadows are not a base `Container` builder. Use a design-system surface or a dedicated effect when elevation is needed.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-container" title="Container interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-container)

## Try it

- Click **Cycle container alignment**. The `Child` tile moves through top-left, center, and bottom-right positions inside the `260×102` rounded container.
- Padding, size, rounded radius, background, border, clipping, and opacity stay fixed in the demo.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

fn spawn_container(mut commands: Commands) {
    Container::new()
        .constraints(BoxConstraints::loose(240.0, 160.0))
        .padding(16.0)
        .rounded(12.0)
        .border(1.0, Color::srgb(0.36, 0.42, 0.52))
        .bg(Color::srgb(0.18, 0.22, 0.30))
        .alignment(Alignment::Center)
        .clip(true)
        .child(UiText::new("Decorated container"))
        .spawn_into(&mut commands, None);
}
```

## Related samples

- [Padding](padding.md)
- [SizedBox](sizedbox.md)
