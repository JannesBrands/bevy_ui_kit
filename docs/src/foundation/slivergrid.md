# SliverGrid

`SliverGrid` lays out regular tiles in a grid sliver. Construct it with `SliverGrid::new(delegate, item_count)`. `SliverGridDelegate` is a non-exhaustive enum with `FixedCrossAxisCount { cross_axis_count, main_axis_spacing_px, cross_axis_spacing_px, child_aspect_ratio, main_axis_extent_px }` and `MaxCrossAxisExtent { max_cross_axis_extent_px, ... }`. `layout(cross_axis_extent)` resolves a `SliverGridLayout`; `SliverGrid` adds `grid_layout`, `row_count`, `child_geometry(index, layout)` (scroll and cross offsets plus cell extents), and `window_range(cross_axis_extent, start, end)`, which returns whole rows intersecting the window.

In `CustomScrollView`, create `SliverSection::grid(delegate, item_count, build_item)`. The section container supplies the cross-axis extent, the viewport materializes only items in the cache window, and placement writes each cell. A positive `main_axis_extent_px` overrides the aspect ratio, `child_aspect_ratio <= 0.0` reads as `1.0`, zero spacing is allowed, and sanitized non-positive extents fall back to safe values. Counts are exact, and the grid's total scroll extent expands by spacing plus `row_count * child_main_extent`.

The demo renders 72 numbered tiles in a four-column `SliverGrid` with `FixedCrossAxisCount(4, 58 px tiles, 6 px spacing)` in a 760 × 230 px viewport; the caption reports the 18 rows and total extent. **Top** jumps to zero, **Animate to middle rows** animates to half the total extent over 0.3 s, and **Jump to end** jumps to the bottom. The root keeps normal AccessKit scroll semantics; tiles are ordinary semantic children. Known limitations: this implements Flutter's regular-tile delegates only, with no variable spans, masonry, or independently sized columns and rows; for a single vertically virtualized grid surface outside slivers, `VirtualGridView` is the fixed-extent alternative.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-slivergrid" title="SliverGrid interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-slivergrid)

## Try it

Scroll through the grid and watch rows of numbered tiles enter the viewport, colored in a repeating green, purple, and blue cycle. Press **Animate to middle rows** to move to the middle of the grid, **Jump to end** to jump to the last rows, and **Top** to return to the first row.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::*;

fn spawn_grid_section(mut commands: Commands) {
    let delegate = SliverGridDelegate::FixedCrossAxisCount {
        cross_axis_count: 3,
        main_axis_spacing_px: 8.0,
        cross_axis_spacing_px: 8.0,
        child_aspect_ratio: 1.0,
        main_axis_extent_px: Some(72.0),
    };

    CustomScrollView::new()
        .viewport_extent(Vec2::new(360.0, 420.0))
        .sliver(SliverSection::grid(
            delegate,
            120,
            |index, commands, parent| {
                Container::new()
                    .padding_xy(8.0, 4.0)
                    .child(UiText::new(format!("Tile {}", index + 1)))
                    .spawn_into(commands, Some(parent))
            },
        ))
        .spawn_into(&mut commands, None);
}
```
