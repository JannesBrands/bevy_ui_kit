# Container

`Container` is the general decorated box, equivalent to Flutter's `Container`, and the most direct way to combine sizing, spacing, alignment, and visual styling in one node. Start with `Container::new()` and chain the full `Styled` surface: `.padding(px)` or `.padding_xy(x, y)`, `.margin(px)`, `.w_px`/`.h_px`/`.size_px`/`.w_full`/`.h_full`, `.gap(px)`, `.bg(color)`, `.border(width, color)`, `.rounded(radius)`, `.opacity(value)`, and flex properties. Container-specific builders add `.alignment(Alignment)` for child placement, `.constraints(BoxConstraints)` for extra bounds, `.color(Color)` as a shorthand for `.bg`, `.clip(bool)`, and `ParentElement::child`/`.children(...)` for content.

Sizing follows Flutter's branch order. A childless container whose effective constraints are not tight expands on auto axes to `100%` of a bounded parent, so use `SizedBox::shrink()` when you need a zero-sized spacer. Once a child is attached, that spawn-time fill is released back to `auto` by `release_container_fill_system` if it was recorded in `ContainerFill`. A container with both an alignment and a child expands its auto axes so alignment has room to position the child; a decorated container with a child and no alignment shrink-wraps it. Explicit sizes always win, and `.constraints(...)` folds pixel extents into tight bounds.

Box shadows are not a base `Container` builder; use a design-system surface or a dedicated effect when elevation is needed. In the demo, click **Cycle container alignment** to move the Child tile through top-left, center, and bottom-right positions inside the 260×102 rounded container.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-container" title="Container interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-container)

## Try it

Click **Cycle container alignment** to cycle the Child tile through top-left, center, and bottom-right positions inside the 260×102 container. Padding, size, rounded radius, background, border, clipping, and opacity stay fixed in the demo.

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
