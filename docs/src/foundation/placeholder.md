# Placeholder

`Placeholder` paints a stroked rectangle with both diagonals, mirroring Flutter's `Placeholder`. Use it as a layout aid for wireframes and loading stand-ins. It paints no fill or image.

## Usage

Construct it with `Placeholder::new(fallback_width, fallback_height, color)`. Sizes are in logical pixels. `Placeholder::default()` uses the standard fallback extent, default stroke color, and default stroke width.

Attach children through `ParentElement`. Children paint on top of the placeholder strokes. This suits labels or icons centered over the placeholder.

## Options

| Method | Effect |
| --- | --- |
| `.size(width, height)` | Set the fallback width and height |
| `.stroke_width(px)` | Set the stroke width in pixels |
| `.color(Color)` | Set the stroke color |
| `.expand()` | Fill the available bounded space |

The builder methods update the public configuration fields and the outer node border.

Public fields are `fallback_width`, `fallback_height`, `color`, `stroke_width`, and `expand`. The constants `PLACEHOLDER_DEFAULT_FALLBACK`, `PLACEHOLDER_DEFAULT_COLOR`, and `PLACEHOLDER_DEFAULT_STROKE_WIDTH` are exported.

## Behaviour

- By default the placeholder sizes itself to the explicit fallback width and height.
- `.expand()` switches the outer node to `100%` width and height. It fills available bounded space, matching Flutter's bounded-size behavior.
- The fallback dimensions still apply when the surrounding layout is unbounded.
- Styling through `Styled` can adjust extra layout or decoration properties. The builder's border matches the stroke.
- `Overflow::clip` is set on the node, so diagonal geometry stays inside its frame.
- In the demo, **Size** cycles `180×100`, `260×140`, and `320×170` fallbacks. **Stroke** cycles `1`, `2`, and `4 px`. **Color** cycles blue, orange, and green. **Expand** fills the `700×190` slot. **Child label** overlays the "Overlay label" text. A status line reports the current fallback size, stroke, color, expand, and child state.

## Accessibility

The widget creates no semantic label. Screen readers do not receive a description of what the placeholder stands in for. Add adjacent or overlapping labeled text when needed.

## Limitations

The node's final pixel size is resolved only during layout. The diagonal strokes therefore keep using the fallback width and height for their angle and length, even while expanded. Set the fallback to the expected container extent if the cross needs to meet the corners precisely.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-placeholder" title="Placeholder interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-placeholder)

## Try it

- Click **Size** to cycle the `180×100`, `260×140`, and `320×170` fallbacks.
- Click **Stroke** to cycle `1`, `2`, and `4 px`.
- Click **Color** to cycle blue, orange, and green.
- Toggle **Expand** to fill the `700×190` slot.
- Toggle **Child label** to overlay the "Overlay label" text.
- Read the status line for the current fallback size, stroke, color, expand, and child state.

## Minimal example

```rust
Placeholder::new(240.0, 140.0, Color::srgb(0.5, 0.6, 0.7))
    .stroke_width(2.0)
    .color(Color::srgb(0.4, 0.5, 0.8))
    .expand()
    .spawn_into(commands, Some(parent));
```
