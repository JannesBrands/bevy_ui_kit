# Grid

`Grid` is an eager CSS-grid container with a fixed number of equal-width flexible columns, the equivalent of a Flutter `GridView` with a fixed `crossAxisCount`. Use it for a uniform matrix of tiles.

## Usage

Construct it with `Grid::new(columns)`. Zero columns are clamped to one and asserted in debug builds.

## Options

| Method | Effect |
| --- | --- |
| `.child_aspect_ratio(ratio)` | Set tile aspect ratio. Defaults to `1.0`, so auto-height children become square tiles. |
| `.main_axis_extent(px)` | Fix the row height. Takes precedence over the ratio. |
| `.max_cross_axis_extent(px)` | Let `sync_grid_runtime_system` derive the column count from the measured width as roughly `ceil(width / (extent + spacing))`. |
| `.main_axis_spacing(px)` | Set spacing between rows. |
| `.cross_axis_spacing(px)` | Set spacing between columns. |
| `Styled::gap(px)` | Set spacing through `Styled`. |

## Behaviour

The runtime marker `GridNode` is always spawned. Hosts can retune delegate parameters and attach children imperatively.

Derived column counts and tightened row heights settle one layout pass after a resize. The fixed count from `Grid::new` serves as the pre-measurement fallback.

Choose `Grid` for a uniform matrix, `Wrap` for content-driven flow, and `Table` for per-column width policies and cell alignment.

In the demo, click **Cycle grid width** to cycle the container through 320 px, 220 px, and 400 px and watch the six numbered tiles reflow.

## Accessibility

Grid placement is visual. Keep item order logical for keyboard and screen-reader traversal.

## Limitations

`Grid` has no lazy building, scrolling, or caching. Use `VirtualListView` or `VirtualGridView` for large collections.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-grid" title="Grid interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-grid)

## Try it

1. Click **Cycle grid width** to cycle the grid width through 320 px, 220 px, and 400 px.
2. Watch the six numbered tiles reflow.

The demo keeps the requested 3-column count, 96 px max cross-axis extent, 36 px row extent, 8 px gaps, and six items fixed. Compare it with the related `Wrap` sample.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

fn spawn_grid(mut commands: Commands) {
    Grid::new(3)
        .max_cross_axis_extent(160.0)
        .main_axis_spacing(8.0)
        .cross_axis_spacing(8.0)
        .children((0..9).map(|i| {
            Container::new()
                .h_px(80.0)
                .rounded(8.0)
                .bg(Color::srgb(0.24, 0.42, 0.68))
                .align_items(AlignItems::Center)
                .justify_content(JustifyContent::Center)
                .child(UiText::new(format!("Tile {i}")))
        }))
        .spawn_into(&mut commands, None);
}
```

## Related samples

- [Wrap](wrap.md)
- [Table](table.md)
