# UiTextSpan (RichText)

`UiTextSpan` is one styled run inside a `UiText`. It corresponds to Flutter `TextSpan` and `Text.rich`.

Use it when one paragraph needs mixed styles, such as bold or coloured words.

## Usage

Create a span with `UiTextSpan::new("text")`.

Override only the properties it should change. See Options.

Nest spans with `.child(...)` or `.children(...)`.

`From<&str>` and `From<String>` let plain strings mix into span collections.

Pass top-level spans to `UiText::spans(impl IntoIterator<Item = UiTextSpan>)`.

Paint order matches `TextSpan`:

1. The base `UiText::text` string paints first.
2. Each span paints in order.
3. Each span own text paints before its children.

## Options

| Method | Effect |
| --- | --- |
| `.color(Color)` | Sets span color. |
| `.size(px)` | Sets span size. |
| `.weight(FontWeight)` | Sets span weight. |
| `.font_width(FontWidth)` | Sets span font width. |
| `.background_color(Color)` | Sets span background. |
| `.font_style(FontStyle)` | Sets span font style. |
| `.font_features(FontFeatures)` | Sets span font features. |
| `.font_variations(FontVariations)` | Sets span font variations. |
| `.line_height(LineHeight)` | Sets span line height. |
| `.letter_spacing(px)` | Sets span letter spacing. |

## Behaviour

At spawn, spans become Bevy `TextSpan` entities.

They form a recursive hierarchy mirroring the authored tree.

Every property inherits per property from the parent span.

Top-level spans inherit from the `UiText` base.

Only overridden fields shadow the inherited value.

The recorded `UiTextBaseStyle` chain resolves span to parent to root.

It then resolves to the nearest ancestor `UiDefaultTextStyle`.

`UiTextBaseFontSize` lets the scaler sync re-size spans live through the root scaler.

`UiTextLimits` enforcement also works across multiple sections.

Truncation maps global shaped byte offsets onto depth-first section boundaries.

It shortens the cut section and empties later ones.

Widening restores originals.

Nested hierarchy changes structure, not effective style inheritance semantics.

## Limitations

Recognizers are deliberately absent.

That includes mouse cursors, enter/exit callbacks, and clickable link callbacks.

Bevy `0.20` span picking has no foundation callback surface yet.

Spans carry `Pickable::IGNORE` just like flat text.

Spans cannot carry independent underline or strikethrough fields.

For selectable text use `UiSelectableText`.

It supports single-run text only and strips authored spans.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-uitextspan-richtext" title="UiTextSpan (RichText) interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-uitextspan-richtext)

## Try it

- Click `Bold spans` to toggle a uniform bold weight on all nested spans.
- Click again to restore the authored per-span weights.
- Click `Highlight` to toggle a uniform background highlight, then restore it.
- Click `Palette` to cycle four span color rotations.
- Click `Width` to toggle between `560` px and `280` px.

The palette returns to the authored span colors after the fourth click.

Narrowing the paragraph reflows the rich spans.

It demonstrates truncation at three lines with an ellipsis.

The status line reports bold, highlight, palette, and current width.

The initial state reports the authored bold/highlight spans.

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
