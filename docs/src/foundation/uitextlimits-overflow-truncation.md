# UiTextLimits (Overflow & Truncation)

`UiTextLimits` clamps `UiText` when it exceeds line or width bounds. Use it to cap lines or shorten overflowing text.

Set it on the `UiText` builder with `.overflow(UiTextOverflow)` and `.max_lines(usize)`.

## Usage

Spawn records the resolved `UiTextLimits { max_lines, overflow }` on the entity.

It also records a `UiTextTruncationState`.

That state remembers each section authored original and applied rendering.

The builder clamps `max_lines` to at least one.

A directly authored `max_lines` of zero renders empty text.

## Options

`UiTextOverflow` has four policies:

| Value | Effect |
| --- | --- |
| `Clip` | Default. Cuts overflowing glyphs. |
| `Fade` | Mapped to clip. One Bevy `Text` cannot paint a per-glyph alpha gradient. |
| `Ellipsis` | Shortens the last visible line at a grapheme-cluster boundary and appends `…`. |
| `Visible` | Leaves a too-wide `NoWrap` line uncut so it paints past the bounds. |

For `Visible`, line count is still capped at `max_lines` in clip form without a marker.

## Behaviour

Enforcement runs after text shaping via `apply_ui_text_limits_system`.

`UiFoundationPlugin` registers it.

It reads shaped lines and cluster advances from `ComputedTextBlock`.

It handles single-section text and multi-section rich text from spans.

Global byte offsets map onto depth-first section boundaries.

The section holding the cut keeps its prefix, possibly ellipsized.

Later sections are emptied.

Truncation state tracks:

- Concatenated `original()` and `applied()` strings.
- Per-section `sections()`, `section_originals()`, and `section_applied()`.

Widening the node restores every section original.

Editing a `Text` or `TextSpan` component makes the edited string the new authored original.

With `LineBreak::NoWrap`, a single line wider than the content box is treated like a line limit.

This applies even without `max_lines`.

In an unconstrained auto-sized node the width grows with the text.

So nothing overflows and nothing is rewritten.

The ellipsis advance is measured exactly through `UiEllipsisAdvanceCache`.

It uses a temporary probe text entity shaped by Bevy.

A widest-cluster estimate is only a fallback.

Bounds comparison uses exact physical pixels.

## Limitations

There is no custom ellipsis string.

The marker is always `…`.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-uitextlimits-overflow-truncation" title="UiTextLimits (Overflow & Truncation) interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-uitextlimits-overflow-truncation)

## Try it

- Click `Width` to cycle `180`, `280`, `380`, and `560` px.
- Click `Max lines` to cycle `1` through `4`.
- Click `Overflow` to cycle `Clip`, `Ellipsis`, `Fade`, and `Visible`.
- Click `Soft wrap` to toggle between word-boundary wrapping and `NoWrap`.

Watch the passage and the status line update.

The status line shows width, max lines, overflow, and wrap state.

## Minimal example

```rust
UiText::new("A long passage that should truncate cleanly at the line limit")
    .size(16.0)
    .max_lines(2)
    .overflow(UiTextOverflow::Ellipsis)
    .size_px(220.0, 64.0)
    .spawn_into(commands, Some(parent));
```
