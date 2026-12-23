# Baseline

`Baseline` shifts a single child vertically. It places the child's text baseline a fixed number of logical pixels below the top of the box. Use it to align text with different font sizes on one shared baseline.

## Usage

Construct it with `Baseline::new(baseline, TextBaseline::Alphabetic)`.

It is a single-child widget.

`Styled` applies to the outer box.

Position several `Baseline` boxes side by side in a `Row` with `CrossAxisAlignment::Start`.

This aligns different font sizes on one shared baseline.

## Options

| Method | Effect |
|---|---|
| `.baseline(px)` | Change the distance later |
| `.baseline_type(kind)` | Change the kind later |

`BaselineNode` exposes `baseline` and `baseline_type` for live retuning.

## Behaviour

- The runtime reads the alphabetic baseline from the first shaped text line inside the child subtree using `TextLayoutInfo` glyph origins.
- If the subtree contains no shaped text yet, the distance falls back to the child's full height.
- This matches Flutter's null-baseline behavior.
- The shift stamps the child root's `margin.top` with `baseline - childBaselineDistance`.
- The stamp lands on the next layout pass.
- An existing pixel `margin.top` on the child is adopted as a preserved base.
- Percentage or other non-pixel margins are left alone and the child stays unshifted.
- Absolutely positioned children keep their own insets.
- In a flex container, `CrossAxisAlignment::Baseline` plus `.text_baseline(TextBaseline::Alphabetic)` also acts on participating items.
- `Baseline` remains the explicit tool when each child needs its own known anchor.
- The sync runs in `PostLayout` via `sync_baseline_system`, so expect one pass of lag.

## Limitations

- Only the first child root is shifted.
- `TextBaseline::Ideographic` is accepted for parity but currently resolves through the same alphabetic glyph-origin extraction.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-baseline" title="Baseline interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-baseline)

## Try it

Click **Move baseline** to toggle the alphabetic baseline distance between `22 px` and `42 px`.

Watch the `Baseline` text box shift inside the `280×100` frame.

The demo has a single `20 pt` label and no font-size, slider, or guide controls.

## Minimal example

```rust
Row::new()
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .child(
        Baseline::new(40.0, TextBaseline::Alphabetic)
            .child(UiText::new("Small").size(16.0)),
    )
    .child(
        Baseline::new(40.0, TextBaseline::Alphabetic)
            .child(UiText::new("Large").size(32.0)),
    )
    .spawn_into(commands, Some(parent));
```
