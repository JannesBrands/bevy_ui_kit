# UiTextLimits (Overflow & Truncation)

`UiTextLimits` describes how a `UiText` clamps content when it exceeds line or width bounds. On the `UiText` builder, use `.overflow(UiTextOverflow)` and `.max_lines(usize)`; spawn then records the resolved `UiTextLimits { max_lines, overflow }` on the entity along with a `UiTextTruncationState` that remembers each section's authored original and applied rendering. `UiTextOverflow` has four policies: `Clip` (the default) cuts overflowing glyphs; `Fade` is mapped to clip because a single Bevy `Text` cannot paint a per-glyph alpha gradient; `Ellipsis` shortens the last visible line at a grapheme-cluster boundary and appends the `…` marker; and `Visible` leaves a too-wide `NoWrap` line uncut so it paints past the bounds, while still capping the line count at `max_lines` in clip form without a marker. The builder clamps `max_lines` to at least one.

Enforcement runs after text shaping via `apply_ui_text_limits_system`, registered by `UiFoundationPlugin`, reading shaped lines and cluster advances from `ComputedTextBlock`. It handles both single-section text and multi-section rich text from spans: global byte offsets map onto depth-first section boundaries, the section holding the cut keeps its prefix (possibly ellipsized), and later sections are emptied. Truncation state tracks concatenated `original()` and `applied()` strings, per-section `sections()`, `section_originals()`, and `section_applied()`. Widening the node restores every section's original; editing a `Text` or `TextSpan` component makes the edited string the new authored original. With `LineBreak::NoWrap`, a single line wider than the content box is treated like a line limit even without `max_lines`. In an unconstrained auto-sized node the width grows with the text, so nothing overflows and nothing is rewritten.

The ellipsis advance is measured exactly through `UiEllipsisAdvanceCache` using a temporary probe text entity shaped by Bevy, with a widest-cluster estimate only as fallback. Bounds comparison uses exact physical pixels, and a directly authored `max_lines` of zero renders empty text. There is no custom ellipsis string; the marker is always `…`.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-uitextlimits-overflow-truncation" title="UiTextLimits (Overflow & Truncation) interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-uitextlimits-overflow-truncation)

## Try it

Click Width to cycle 180, 280, 380, and 560 px, Max lines to cycle 1 through 4, and Overflow to cycle Clip, Ellipsis, Fade, and Visible. Click Soft wrap to toggle between word-boundary wrapping and NoWrap, and watch the passage and the status line (width, max lines, overflow, wrap state) update.

## Minimal example

```rust
UiText::new("A long passage that should truncate cleanly at the line limit")
    .size(16.0)
    .max_lines(2)
    .overflow(UiTextOverflow::Ellipsis)
    .size_px(220.0, 64.0)
    .spawn_into(commands, Some(parent));
```
