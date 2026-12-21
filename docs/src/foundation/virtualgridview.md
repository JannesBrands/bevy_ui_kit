# VirtualGridView

`VirtualGridView` virtualizes a vertically scrolling grid with a fixed column count and uniform cells. Construct it with `VirtualGridView::new(total_count, column_count, row_extent_px, column_extent_px, viewport_extent_px, build_item)`. Each item is absolutely positioned at `(column * column_extent_px, row * row_extent_px)` inside a spacer sized to the full grid, and only cells in rows intersecting the viewport plus row overscan are materialized. `VirtualGridState` exposes `row_count`, `content_height_px`, `content_width_px`, `visible_row_range`, `visible_range`, `row_column`, and `effective_overscan_rows`.

Overscan follows the same Flutter cache model as `VirtualListView`: the default pixel cache resolves to `0.8 × viewport` (or 250 px), `.cache_extent_px(px)` overrides it, and `.overscan_rows(rows)` sets an explicit row override with priority. Configure the root with `.scroll_config(...)`, `.physics(...)`, `.deceleration_rate(...)`, `.scroll_offset(...)`, `.clip_behavior(...)`, and scrollbar builders including `.show_scrollbar`, `.thumb_visibility`, and `.track_visibility`. The root carries `ScrollViewState` and `ScrollPosition`, is vertically scrollable only, and exposes AccessKit scroll semantics.

The demo shows 600 numbered rounded tiles in a four-column grid (68 px wide × 72 px tall cells) inside a viewport capped at 400 × 220 px with a pinned scrollbar thumb (the pinned track itself is transparent by default, so only the thumb paints). **Top** jumps to zero, **Animate to middle** animates to 5,400 px over 0.4 s with `EaseInOut`, and **Jump to end** jumps to the bottom. Known limitations: column widths and row heights are uniform, cells cannot span rows or columns, and the grid scrolls only vertically; a small static grid can use a plain `ScrollView` with a Taffy grid child. The build factory owns cell content, while system placement writes cell sizes and positions, so do not fight those dimensions in the factory.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-virtualgridview" title="VirtualGridView interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-virtualgridview)

## Try it

Scroll or drag the four-column grid and watch rows of numbered tiles enter the viewport while the pinned thumb at the right edge paints the scroll range (the track is pinned but transparent, so only the thumb is visible). Press **Top**, **Animate to middle**, and **Jump to end** to move through the 600 items, and note the alternating green and purple tile colors.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::*;

fn spawn_grid(mut commands: Commands) {
    VirtualGridView::new(2_000, 4, 56.0, 80.0, 280.0, |index, commands, parent| {
        Container::new()
            .padding_xy(6.0, 4.0)
            .child(UiText::new(format!("Cell {}", index + 1)))
            .spawn_into(commands, Some(parent))
    })
    .w_full()
    .h_px(280.0)
    .overscan_rows(2)
    .show_scrollbar(true)
    .spawn_into(&mut commands, None);
}
```
