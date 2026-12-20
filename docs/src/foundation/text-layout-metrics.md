# Text Layout Metrics

`TextLayoutMetrics` is the layout-aware companion to `TextEditCore`. Where the editing core handles grapheme indices and paragraph edits without knowing where soft wraps fall, `TextLayoutMetrics` snapshots the lines Bevy/Parley shaped into a `ComputedTextBlock` and answers Flutter-style geometry questions in grapheme coordinates. Build one with `TextLayoutMetrics::from_computed_text_block(&block, &text)` (returns `None` for unshaped or stale blocks) or `TextLayoutMetrics::new(lines)` from host-built `TextLayoutLine` data. The snapshot exposes `lines()`, `line_count()`, `grapheme_len()`, `width()`, `longest_word_advance()`, `page_rows(viewport_height)`, and navigation helpers such as `line_at_grapheme`, `grapheme_above`, `grapheme_below`, `grapheme_page_above`, `grapheme_page_below`, `visual_line_start`, `visual_line_end`, `line_break_start`, `line_break_end`, `caret_position`, and `selection_rects`.

Positions use grapheme-cluster indices, and `TextAffinity` disambiguates soft-wrap boundaries where one index is both the end of one line (`Upstream`) and the start of the next (`Downstream`). Home/End follow Flutter's `continuesAtWrap` rule, while `line_break_start` and `line_break_end` expose fixed line boundaries. RTL runs are measured from leading and trailing cluster edges. `minimal_caret_scroll_offset_x` computes the horizontal scroll offset that reveals a caret with padding. In the demo, use the Next, Prev, Down, Up, Home, End, and Select line controls to move the caret through the wrapped paragraph and see the reported line, affinity, caret rectangle, selection rectangles, and longest-word metric update. The snapshot is point-in-time: rebuild it each frame from the current shaped block and fall back to core paragraph moves when construction returns `None`. The text itself is themable through `UiText`; metrics carry no styling. Ensure enough layout width and readable text for meaningful line measurements.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-text-layout-metrics" title="Text Layout Metrics interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-text-layout-metrics)

## Try it

Click Next, Prev, Down, Up, Home, or End to move the caret, and click Select line to select the current line. Watch the status line report the line index and count, grapheme index, affinity, caret coordinates, longest-word advance, and selection range with its rectangle count.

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
