# UiText

`UiText` is the text primitive mirroring Flutter's `Text`. Create it with `UiText::new("...")`, which defaults to 14 logical pixels and white, then chain style methods such as `.size(f32)`, `.color(Color)`, `.weight(FontWeight)`, `.font_style`, `.line_height(factor)`, `.line_height_px(px)`, `.letter_spacing(px)`, `.underline(Some(color))`, `.strikethrough(Some(color))`, `.background_color(color)`, and `.font(Handle<Font>)`. Layout and behavior methods include `.align(UiTextAlign)` (`Start`, `End`, `Left`, `Right`, `Center`, `Justify`), `.soft_wrap(bool)`, `.no_wrap()`, `.overflow(UiTextOverflow)`, `.max_lines(usize)`, `.text_width_basis(...)`, `.direction(...)`, `.text_scale(f32)`, `.text_scaler(TextScaler)`, `.spans(...)`, and `.semantics_label(...)`. `Styled` controls the node style, and child spans can be added through `UiTextSpan`.

Styles resolve in layers and update live through `sync_ui_text_style_system` and `sync_ui_text_scaler_system`. An explicit value set through a builder wins; otherwise the nearest `UiDefaultTextStyle` ancestor fills unset fields per property, then `UiText` defaults apply. Media-query overrides for `bold_text` and spacing are applied last, and `.inherit(false)` gates only the style merge, not the widget-level fallback of alignment, wrapping, overflow, max lines, or width basis. Builder-set fields are tracked as explicit, so pinning a value to the default works only through the builder; direct field writes count as explicit when they differ from the `UiText` default. Text is scaled through unscaled base sizes recorded on `UiTextBaseFontSize`, and the optional `semantics_label` becomes the accessible label so screen readers announce it instead of glyphs.

Several Flutter features are deliberate documented gaps: there is no strut style, hyphenation, `textHeightBehavior`, custom ellipsis string, word spacing, or intrinsic longest-line sizing effect. `locale` is metadata only with no Parley shaping effect, and `UiTextWidthBasis::LongestLine` is recorded without claiming intrinsic sizing. Underline and strikethrough thickness styles and baseline controls are not fields either.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-uitext" title="UiText interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-uitext)

## Try it

Click Size to cycle 18, 22, 28, and 34 px, Weight to cycle 400 through 700, Color to cycle white, blue, orange, and green, and Align to cycle left, center, right, and justify; the preview text updates live and the status line summarizes the current combination. Click Decoration to cycle none, underline, strikethrough, and both, and watch the paragraph and status readout change.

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
