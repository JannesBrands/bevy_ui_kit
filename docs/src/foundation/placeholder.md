# Placeholder

`Placeholder` paints a stroked rectangle with both diagonals connecting its corners, mirroring Flutter's `Placeholder` widget. Construct it with `Placeholder::new(fallback_width, fallback_height, color)` using logical pixels for the fallback size and a stroke color, or use `Placeholder::default()` for the standard fallback extent, default stroke color, and default stroke width. The builder methods `.size(width, height)`, `.stroke_width(px)`, `.color(Color)`, and `.expand()` update the public configuration fields and the outer node border. `fallback_width`, `fallback_height`, `color`, `stroke_width`, and `expand` are all public fields, and the default constants `PLACEHOLDER_DEFAULT_FALLBACK`, `PLACEHOLDER_DEFAULT_COLOR`, and `PLACEHOLDER_DEFAULT_STROKE_WIDTH` are exported. The placeholder paints no fill or image; it is a pure layout aid for wireframes and loading stand-ins.

By default the placeholder sizes itself to the explicit fallback width and height. `.expand()` switches the outer node to fill available bounded space at `100%` width and height, matching Flutter's bounded-size behavior, while the fallback dimensions still apply when the surrounding layout is unbounded. One Bevy layout boundary should be kept in mind: the node's final pixel size is resolved only during layout, so the diagonal strokes continue to use the fallback width and height for their angle and length even while expanded. Set the fallback to the expected container extent if the cross needs to meet the corners precisely. Styling through `Styled` can adjust extra layout or decoration properties, while the builder's border matches the stroke. `Overflow::clip` is set on the node, so diagonal geometry stays inside its frame.

Children can be attached through `ParentElement` and paint on top of the placeholder strokes, which is useful for labels or icons centered over the placeholder. Because the widget creates no semantic label, screen readers do not receive a description of what the placeholder stands in for; add adjacent or overlapping labeled text when needed.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-placeholder" title="Placeholder interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-placeholder)

## Try it

Click Size to cycle 180×100, 260×140, and 320×170 fallbacks, Stroke to cycle 1, 2, and 4 px, and Color to cycle blue, orange, and green. Toggle Expand to fill the 700×190 slot and Child label to overlay the "Overlay label" text, and read the status line for the current fallback size, stroke, color, expand, and child state.

## Minimal example

```rust
Placeholder::new(240.0, 140.0, Color::srgb(0.5, 0.6, 0.7))
    .stroke_width(2.0)
    .color(Color::srgb(0.4, 0.5, 0.8))
    .expand()
    .spawn_into(commands, Some(parent));
```
