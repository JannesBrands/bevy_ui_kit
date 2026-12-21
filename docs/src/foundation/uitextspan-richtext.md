# UiTextSpan (RichText)

`UiTextSpan` describes one styled run inside a `UiText`, corresponding to Flutter's `TextSpan` and `Text.rich`. Create a span with `UiTextSpan::new("text")` and override only the properties it should change: `.color(Color)`, `.size(px)`, `.weight(FontWeight)`, `.font_width(FontWidth)`, `.background_color(Color)`, `.font_style(FontStyle)`, `.font_features(FontFeatures)`, `.font_variations(FontVariations)`, `.line_height(LineHeight)`, and `.letter_spacing(px)`. The builder also accepts `.child(...)` or `.children(...)` to nest spans, and `From<&str>`/`From<String>` conversions let plain strings mix into span collections. Pass the top-level spans to `UiText::spans(impl IntoIterator<Item = UiTextSpan>)`; the base `UiText::text` string is painted first, followed by each span in order and each span's own text before its children, matching `TextSpan`.

At spawn, spans become Bevy `TextSpan` entities in a recursive hierarchy mirroring the authored tree. Every property inherits per property from the parent span, or from the `UiText` base for top-level spans, and only overridden fields shadow the inherited value. The recorded `UiTextBaseStyle` chain lets the live style sync resolve span to parent to root to nearest ancestor `UiDefaultTextStyle`, while `UiTextBaseFontSize` lets the scaler sync re-size spans live through the root's scaler. `UiTextLimits` enforcement also works across multiple sections: truncation maps global shaped byte offsets onto depth-first section boundaries, shortens the cut section, and empties later ones while widening restores originals. Nested hierarchy changes structure, not effective style inheritance semantics.

Recognizers such as mouse cursors, enter/exit callbacks, and clickable link callbacks are deliberately absent: Bevy 0.20 span picking has no foundation callback surface yet, and spans carry `Pickable::IGNORE` just like flat text. Spans also cannot carry independent underline or strikethrough fields. For selectable text use `UiSelectableText`, which currently supports single-run text only and strips authored spans.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-uitextspan-richtext" title="UiTextSpan (RichText) interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-uitextspan-richtext)

## Try it

Click Bold spans to toggle a uniform bold weight on all nested spans; clicking again restores the authored per-span weights. Highlight likewise toggles a uniform background highlight and restores the authored highlight on the second click. Palette cycles four span color rotations and returns to the authored span colors after the fourth click. Width toggles between 560 px and 280 px. Narrowing the paragraph reflows the rich spans and demonstrates truncation at three lines with an ellipsis; the status line reports bold, highlight, palette, and current width (the initial state reports the authored bold/highlight spans).

## Minimal example

```rust
UiText::new("Read ")
    .size(16.0)
    .spans([
        UiTextSpan::new("the docs")
            .color(Color::srgb(0.4, 0.7, 1.0))
            .weight(FontWeight::BOLD)
            .child(UiTextSpan::new(" (new)").size(12.0)),
        UiTextSpan::new(" before shipping."),
    ])
    .spawn_into(commands, Some(parent));
```
