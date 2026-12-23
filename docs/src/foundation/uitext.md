# UiText

`UiText` shows styled text. It mirrors Flutter `Text`.

Use it for any label, heading, or paragraph that needs styling, wrapping, or truncation.

## Usage

Create it with `UiText::new("...")`.

It defaults to `14` logical pixels and white.

Chain style methods to change it.

Style methods include:

- `.size(f32)`, `.color(Color)`, `.weight(FontWeight)`
- `.font_style`, `.line_height(factor)`, `.line_height_px(px)`
- `.letter_spacing(px)`, `.underline(Some(color))`, `.strikethrough(Some(color))`
- `.background_color(color)`, `.font(Handle<Font>)`

Layout and behaviour methods include:

- `.align(UiTextAlign)` with `Start`, `End`, `Left`, `Right`, `Center`, `Justify`
- `.soft_wrap(bool)`, `.no_wrap()`, `.overflow(UiTextOverflow)`, `.max_lines(usize)`
- `.text_width_basis(...)`, `.direction(...)`
- `.text_scale(f32)`, `.text_scaler(TextScaler)`
- `.spans(...)`, `.semantics_label(...)`

`Styled` controls the node style.

Child spans can be added through `UiTextSpan`.

## Behaviour

Styles resolve in layers. They update live through `sync_ui_text_style_system` and `sync_ui_text_scaler_system`.

Resolution order per property:

1. An explicit builder value wins.
2. The nearest `UiDefaultTextStyle` ancestor fills unset fields.
3. `UiText` defaults apply.

Media-query overrides for `bold_text` and spacing are applied last.

`.inherit(false)` gates only the style merge.

It does not gate the widget-level fallback of alignment, wrapping, overflow, max lines, or width basis.

Builder-set fields are tracked as explicit.

Pinning a value to the default works only through the builder.

Direct field writes count as explicit when they differ from the `UiText` default.

Text is scaled through unscaled base sizes recorded on `UiTextBaseFontSize`.

## Accessibility

The optional `semantics_label` becomes the accessible label.

Screen readers announce it instead of the glyphs.

## Limitations

These Flutter features are deliberate gaps:

- No strut style.
- No hyphenation.
- No `textHeightBehavior`.
- No custom ellipsis string.
- No word spacing.
- No intrinsic longest-line sizing effect.

`locale` is metadata only. It has no Parley shaping effect.

`UiTextWidthBasis::LongestLine` is recorded without claiming intrinsic sizing.

Underline and strikethrough thickness styles are not fields.

Baseline controls are not fields either.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-uitext" title="UiText interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-uitext)

## Try it

- Click `Size` to cycle `18`, `22`, `28`, and `34` px.
- Click `Weight` to cycle `400` through `700`.
- Click `Color` to cycle white, blue, orange, and green.
- Click `Align` to cycle left, center, right, and justify.
- Click `Decoration` to cycle none, underline, strikethrough, and both.

The preview text updates live.

The status line summarizes the current combination.

Watch the paragraph and status readout change with `Decoration`.

## Minimal example

```rust
UiText::new("The quick brown fox")
    .size(20.0)
    .color(Color::WHITE)
    .weight(FontWeight::BOLD)
    .line_height(1.4)
    .align(UiTextAlign::Center)
    .max_lines(2)
    .overflow(UiTextOverflow::Ellipsis)
    .spawn_into(commands, Some(parent));
```
