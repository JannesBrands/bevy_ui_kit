# DefaultTextStyle

`DefaultTextStyle` establishes inherited text defaults for its subtree, equivalent to Flutter's `DefaultTextStyle`. Construct the builder with `DefaultTextStyle::new(UiDefaultTextStyle::new()...)` and add children through `.child(...)`. `UiDefaultTextStyle` is also a component that can be inserted directly on any ancestor entity. Every field is optional, so `None` means the ancestor does not speak for that property and resolution falls through to the next ancestor or to `UiText` defaults (14 pixels, white, normal weight). Fields include `color`, `font_size`, `font_weight`, `font_style`, `font_features`, `font_variations`, `font_width`, `background_color`, `line_height`, `letter_spacing`, `locale`, and layout properties `align`, `soft_wrap`, `overflow`, `max_lines`, and `text_width_basis`. Nested default styles compose per field rather than shadowing wholesale.

Resolved precedence per property is: media-query spacing overrides and `bold_text` first, then an explicit `UiText` builder value, then the nearest `UiDefaultTextStyle` ancestor, then defaults. `UiText` records its authored base in `UiTextBaseStyle`, and `sync_ui_text_style_system` re-derives each owned Bevy text entity when the base, ancestor, or media query changes, so updates land without respawning. Widget-level layout fields such as alignment, wrapping, overflow, max lines, and width basis fall back through the same chain, with the chosen limits written into `TextLayout` and `UiTextLimits` as needed. `max_lines` on a default defers to the next ancestor when `None`; the builder's `.max_lines` stores a concrete value. Setting `inherit(false)` on a `UiText` gates only the ancestor style merge, while layout fallbacks and media overrides still apply. Inside an `AnimatedDefaultTextStyle`, the style sync stands down because the animated host is the single writer.

The `locale` field is metadata consumed through `UiTextLocale`, not a shaping locale; Bevy 0.20 exposes no Parley locale. Direct field writes on `UiText` count as explicit when they differ from the default, so write through builder methods when pinning the default value itself.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-defaulttextstyle" title="DefaultTextStyle interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-defaulttextstyle)

## Try it

Click Outer color, Outer size, and Align to cycle the outer defaults, and Nested color to cycle the nested default color; the status line tracks the current outer color, size, alignment, and nested color. Observe which paragraphs inherit cascading values, which are overridden by the nested default, and how the static explicit-property and `inherit(false)` examples differ.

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
