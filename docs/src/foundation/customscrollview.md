# CustomScrollView

`CustomScrollView` composes sliver sections on the foundation scroll viewport. It does not introduce a second engine.

## Usage

Build the sequence with `.sliver(section)` or `.slivers(vec)`. Sections are built from `SliverSection` values or a `SliverSections` collection.

The root is a regular scroll view. It has `ScrollViewState`, `ScrollPosition`, wheel/drag/keyboard input, notifications, scrollbars, and accessibility. A spacer carries the total scroll extent. Section containers are absolutely positioned inside it. Each section materializes only cache-window items.

The pure protocol lives in `SliverConstraints`, `SliverGeometry`, and the `Sliver` trait. `layout_sliver_sequence` lays it out. `sync_sliver_viewport_system` drives it.

## Options

`SliverSection` constructors cover `to_box`, `fixed_extent_list`, `list`, `list_with_extents_fn`, `measured_list`, `grid`, `padding`, and persistent-header helpers. Paint order uses `.paint_order(SliverPaintOrder::FirstIsTop | LastIsTop)`.

| Method | Effect |
| --- | --- |
| `.viewport_extent(...)` | Sets the viewport extent. |
| `.cache_extent_px(...)` | Sets the cache extent in pixels. |
| `.offset_px(...)` | Sets the offset in pixels. |
| `.physics(...)` | Sets the scroll physics. |
| `.scroll_config(...)` | Sets the scroll configuration. |
| `.show_scrollbar(true)` | Shows the scrollbar. |
| `.controller(...)` | Sets the controller. |
| `.primary(...)` | Sets the primary flag. |
| `.restoration_id(...)` | Sets the restoration id. |
| `.restoration_bucket(...)` | Sets the restoration bucket. |
| `.keep_scroll_offset(...)` | Sets whether to keep the scroll offset. |
| `.overscroll_indicator(...)` | Sets the overscroll indicator. |
| `.overscroll_glow_color(...)` | Sets the overscroll glow color. |
| `.paint_order(...)` | Stamps a local `ZIndex` ramp on section containers. `FirstIsTop` is the default. |
| `.reverse(...)` | Adjusts composition by reversing. |
| `.axis_direction(...)` | Adjusts composition by axis direction. |
| `.center_sliver(index)` with `.anchor(fraction)` | Adjusts composition around the centered sliver. |
| `.shrink_wrap(true)` | Adjusts composition by shrink-wrapping. |

## Behaviour

- `FirstIsTop` is the default paint order. Pinned headers paint above following sections.

## Limitations

- The kept offset stays in Flutter pixels for centered layouts. Only the spacer and painted position use the window start.
- Persistent headers in reverse-growth sections pin to their flipped leading edge. They paint from their layout paint position, not their spacer slot.
- Custom rendering slivers plug into the protocol helpers. They do not add `SliverSection` variants.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-customscrollview" title="CustomScrollView interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-customscrollview)

## Try it

The demo composes three sections in one `760 × 230 px` viewport. They are an `84 px` banner box sliver, an `18`-item fixed-extent list with `38 px` rows, and a `30`-tile three-column grid section with `4 px` spacing.

1. Scroll with the wheel or drag through the three composited sections. They are the blue banner, the fixed-extent list rows, and the three-column numbered grid.
2. Press **Jump to grid section**. It animates to `820 px` over `0.3 s` with `EaseInOut` into the grid.
3. Press **Top**. It jumps to zero and back to the banner.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::*;

fn spawn_slivers(mut commands: Commands) {
    CustomScrollView::new()
        .viewport_extent(Vec2::new(360.0, 420.0))
        .sliver(SliverSection::to_box(96.0, |commands, parent| {
            Container::new()
                .w_full()
                .h_px(96.0)
                .spawn_into(commands, Some(parent))
        }))
        .sliver(SliverSection::fixed_extent_list(
            40.0,
            200,
            |index, commands, parent| {
                Container::new()
                    .w_full()
                    .h_px(40.0)
                    .child(UiText::new(format!("Item {}", index + 1)))
                    .spawn_into(commands, Some(parent))
            },
        ))
        .show_scrollbar(true)
        .paint_order(SliverPaintOrder::FirstIsTop)
        .spawn_into(&mut commands, None);
}
```
