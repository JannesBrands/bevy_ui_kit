# SliverGrid

`SliverGrid` lays out regular tiles in a grid sliver. Use it for a uniformly sized tile grid inside a scroll view. Tile sizes come from a delegate, not from each item.

## Usage

Construct it with `SliverGrid::new(delegate, item_count)`. In a `CustomScrollView`, create the section with `SliverSection::grid(delegate, item_count, build_item)`. The section container supplies the cross-axis extent.

`SliverGridDelegate` is a non-exhaustive enum. `FixedCrossAxisCount` carries `cross_axis_count`, `main_axis_spacing_px`, `cross_axis_spacing_px`, `child_aspect_ratio`, and `main_axis_extent_px`. `MaxCrossAxisExtent` carries `max_cross_axis_extent_px` plus the other delegate fields.

Call `layout(cross_axis_extent)` to resolve a `SliverGridLayout`. Then read `grid_layout` and `row_count`. Use `child_geometry(index, layout)` for the scroll and cross offsets plus the cell extents. `window_range(cross_axis_extent, start, end)` returns whole rows that intersect the window.

## Behaviour

The viewport materializes only items in the cache window, and placement writes each cell.

- A positive `main_axis_extent_px` overrides the aspect ratio.
- `child_aspect_ratio <= 0.0` reads as `1.0`.
- Zero spacing is allowed. Sanitized non-positive extents fall back to safe values.
- Counts are exact. The total scroll extent grows by the spacing plus `row_count * child_main_extent`.

The demo renders `72` numbered tiles in a four-column grid with `FixedCrossAxisCount(4, 58 px tiles, 6 px spacing)`. The viewport is `760 × 230 px`, and the caption reports the `18` rows and the total extent. **Top** jumps to zero, **Animate to middle rows** animates to half the total extent over `0.3 s`, and **Jump to end** jumps to the bottom.

## Accessibility

The root keeps normal AccessKit scroll semantics. Tiles are ordinary semantic children.

## Limitations

- This implements only Flutter's regular-tile delegates. There are no variable spans, no masonry, and no independently sized columns and rows.
- For a single vertically virtualized grid surface outside slivers, `VirtualGridView` is the fixed-extent alternative.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-slivergrid" title="SliverGrid interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-slivergrid)

## Try it

- Scroll through the grid. Watch rows of numbered tiles enter the viewport, colored in a repeating green, purple, and blue cycle.
- Press **Animate to middle rows** to move to the middle of the grid.
- Press **Jump to end** to jump to the last rows, then **Top** to return to the first row.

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
