# Text Layout Metrics

`TextLayoutMetrics` answers geometry questions about shaped text lines. Use it with `TextEditCore` when caret or selection movement must respect soft wraps.

## Usage

`TextEditCore` handles grapheme indices and paragraph edits. It does not know where soft wraps fall. `TextLayoutMetrics` snapshots the lines Bevy/Parley shaped into a `ComputedTextBlock`. It answers Flutter-style geometry questions in grapheme coordinates.

Build one with `TextLayoutMetrics::from_computed_text_block(&block, &text)`. This returns `None` for unshaped or stale blocks. Or build one with `TextLayoutMetrics::new(lines)` from host-built `TextLayoutLine` data.

The snapshot is point-in-time. Rebuild it each frame from the current shaped block. Fall back to core paragraph moves when construction returns `None`.

Ensure enough layout width and readable text for meaningful line measurements.

## Options

The snapshot exposes:

- `lines()`, `line_count()`, `grapheme_len()`, and `width()`.
- `longest_word_advance()` and `page_rows(viewport_height)`.
- Navigation: `line_at_grapheme`, `grapheme_above`, `grapheme_below`, `grapheme_page_above`, and `grapheme_page_below`.
- Line bounds: `visual_line_start`, `visual_line_end`, `line_break_start`, and `line_break_end`.
- Geometry: `caret_position` and `selection_rects`.

## Behaviour

Positions use grapheme-cluster indices. `TextAffinity` disambiguates soft-wrap boundaries. One index can be both the end of one line (`Upstream`) and the start of the next (`Downstream`).

Home/End follow Flutter's `continuesAtWrap` rule. `line_break_start` and `line_break_end` expose fixed line boundaries.

RTL runs are measured from leading and trailing cluster edges. `minimal_caret_scroll_offset_x` computes the horizontal scroll offset that reveals a caret with padding.

The text itself is themable through `UiText`. Metrics carry no styling.

In the demo, use the `Next`, `Prev`, `Down`, `Up`, `Home`, `End`, and `Select line` controls to move the caret through the wrapped paragraph. Watch the reported line, affinity, caret rectangle, selection rectangles, and longest-word metric update.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-text-layout-metrics" title="Text Layout Metrics interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-text-layout-metrics)

## Try it

1. Click `Next`, `Prev`, `Down`, `Up`, `Home`, or `End` to move the caret.
2. Click `Select line` to select the current line.
3. Watch the status line. It reports the line index and count, grapheme index, affinity, caret coordinates, longest-word advance, and selection range with its rectangle count.

## Minimal example

```rust
use bevy::text::ComputedTextBlock;
use bevy_ui_foundation::{TextAffinity, TextLayoutMetrics};

fn inspect_layout(block: &ComputedTextBlock, text: &str) {
    let Some(metrics) = TextLayoutMetrics::from_computed_text_block(block, text) else {
        return;
    };
    let line = metrics.line_at_grapheme(4, TextAffinity::Downstream);
    let below = metrics.grapheme_below(4, TextAffinity::Downstream);
    let caret = metrics.caret_position(4, TextAffinity::Downstream);
    let rects = metrics.selection_rects(0, 10);
    let rows = metrics.page_rows(200.0);
    let _ = (line, below, caret, rects, rows, metrics.longest_word_advance());
}
```
