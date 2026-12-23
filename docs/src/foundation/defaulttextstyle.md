# DefaultTextStyle

`DefaultTextStyle` establishes inherited text defaults for its subtree. It is equivalent to Flutter's `DefaultTextStyle`.

## Usage

Construct the builder with `DefaultTextStyle::new(UiDefaultTextStyle::new()...)`. Add children through `.child(...)`.

`UiDefaultTextStyle` is also a component. Insert it directly on any ancestor entity.

## Options

Every field is optional. Fields include:

- Style fields: `color`, `font_size`, `font_weight`, `font_style`, `font_features`, `font_variations`, and `font_width`.
- Other text fields: `background_color`, `line_height`, `letter_spacing`, and `locale`.
- Layout properties: `align`, `soft_wrap`, `overflow`, `max_lines`, and `text_width_basis`.

## Behaviour

- `None` means the ancestor does not speak for that property. Resolution falls through to the next ancestor. It then falls through to `UiText` defaults. The defaults are `14` pixels, white, and normal weight.
- Nested default styles compose per field. They do not shadow wholesale.
- Precedence per property is resolved in this order:
  1. Media-query spacing overrides and `bold_text`.
  2. An explicit `UiText` builder value.
  3. The nearest `UiDefaultTextStyle` ancestor.
  4. Defaults.
- `UiText` records its authored base in `UiTextBaseStyle`. `sync_ui_text_style_system` re-derives each owned Bevy text entity when the base, ancestor, or media query changes. Updates land without respawning.
- Widget-level layout fields fall back through the same chain. Examples are alignment, wrapping, overflow, max lines, and width basis. The chosen limits are written into `TextLayout` and `UiTextLimits` as needed.
- `max_lines` on a default defers to the next ancestor when `None`. The builder's `.max_lines` stores a concrete value.
- Setting `inherit(false)` on a `UiText` gates only the ancestor style merge. Layout fallbacks and media overrides still apply.
- Direct field writes on `UiText` count as explicit when they differ from the default. Write through builder methods when pinning the default value itself.

## Limitations

- The `locale` field is metadata consumed through `UiTextLocale`. It is not a shaping locale. Bevy `0.20` exposes no Parley locale.
- Inside an `AnimatedDefaultTextStyle`, the style sync stands down. The animated host is the single writer.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-defaulttextstyle" title="DefaultTextStyle interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-defaulttextstyle)

## Try it

1. Click **Outer color**, **Outer size**, or **Align** to cycle the outer defaults.
2. Click **Nested color** to cycle the nested default color.

The status line tracks the current outer color, size, alignment, and nested color. Observe which paragraphs inherit cascading values. Observe which are overridden by the nested default. Observe how the static explicit-property and `inherit(false)` examples differ.

## Minimal example

```rust
DefaultTextStyle::new(
    UiDefaultTextStyle::new()
        .color(Color::WHITE)
        .font_size(18.0)
        .line_height(LineHeight::RelativeToFont(1.4))
        .align(UiTextAlign::Center),
)
.child(UiText::new("Inherits the ancestor style"))
.child(UiText::new("Overrides color").color(Color::srgb(1.0, 0.7, 0.2)))
.spawn_into(commands, Some(parent));
```
