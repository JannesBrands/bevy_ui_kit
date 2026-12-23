# VirtualGridView

`VirtualGridView` virtualizes a vertically scrolling grid. Use it for many cells with a fixed column count and uniform cell sizes.

Only cells near the viewport are materialized.

## Usage

Construct it with `VirtualGridView::new(total_count, column_count, row_extent_px, column_extent_px, viewport_extent_px, build_item)`.

Each item is absolutely positioned at `(column * column_extent_px, row * row_extent_px)`.

Items sit inside a spacer sized to the full grid.

Only cells in rows intersecting the viewport plus row overscan are materialized.

`VirtualGridState` exposes:

- `row_count`, `content_height_px`, `content_width_px`
- `visible_row_range`, `visible_range`
- `row_column`, `effective_overscan_rows`

The build factory owns cell content.

System placement writes cell sizes and positions.

Do not fight those dimensions in the factory.

## Options

Overscan follows the same Flutter cache model as `VirtualListView`.

| Method | Effect |
| --- | --- |
| `.cache_extent_px(px)` | Overrides the default pixel cache. |
| `.overscan_rows(rows)` | Sets an explicit row override, with priority. |
| `.scroll_config(...)` | Configures the root scroll. |
| `.physics(...)` | Configures the root scroll. |
| `.deceleration_rate(...)` | Configures the root scroll. |
| `.scroll_offset(...)` | Configures the root scroll. |
| `.clip_behavior(...)` | Configures the root scroll. |
| `.show_scrollbar` | Scrollbar builder. |
| `.thumb_visibility` | Scrollbar builder. |
| `.track_visibility` | Scrollbar builder. |

The default pixel cache resolves to `0.8 × viewport`, or `250` px.

## Behaviour

The root carries `ScrollViewState` and `ScrollPosition`.

It is vertically scrollable only.

### Accessibility

The root exposes AccessKit scroll semantics.

### Demo contents

The demo shows `600` numbered rounded tiles in a four-column grid.

- Cell size: `68` px wide × `72` px tall.
- Viewport: capped at `400 × 220` px.
- Scrollbar thumb: pinned.
- Scrollbar track: pinned but transparent by default, so only the thumb paints.

**Top** jumps to zero.

**Animate to middle** animates to `5,400` px over `0.4` s with `EaseInOut`.

**Jump to end** jumps to the bottom.

## Limitations

Column widths and row heights are uniform.

Cells cannot span rows or columns.

The grid scrolls only vertically.

A small static grid can use a plain `ScrollView` with a Taffy grid child.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-virtualgridview" title="VirtualGridView interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-virtualgridview)

## Try it

- Scroll or drag the four-column grid.
- Watch rows of numbered tiles enter the viewport.
- Press **Top**, **Animate to middle**, and **Jump to end** to move through the `600` items.

The pinned thumb at the right edge paints the scroll range.

The track is pinned but transparent, so only the thumb is visible.

Note the alternating green and purple tile colors.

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
