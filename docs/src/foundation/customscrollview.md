# CustomScrollView

`CustomScrollView` composes sliver sections on the foundation scroll viewport rather than introducing a second engine. The root is a regular scroll view with `ScrollViewState`, `ScrollPosition`, wheel/drag/keyboard input, notifications, scrollbars, and accessibility; a spacer carries the total scroll extent, section containers are absolutely positioned inside it, and each section materializes only cache-window items. The pure protocol lives in `SliverConstraints`, `SliverGeometry`, and the `Sliver` trait, laid out by `layout_sliver_sequence` and driven by `sync_sliver_viewport_system`. Sections are built from `SliverSection` values or a `SliverSections` collection.

Build the sequence with `.sliver(section)` or `.slivers(vec)`. `SliverSection` constructors cover `to_box`, `fixed_extent_list`, `list`, `list_with_extents_fn`, `measured_list`, `grid`, `padding`, and persistent-header helpers. Viewport options include `.viewport_extent(...)`, `.cache_extent_px(...)`, `.offset_px(...)`, `.physics(...)`, `.scroll_config(...)`, `.show_scrollbar(true)`, `.controller(...)`, `.primary(...)`, `.restoration_id(...)`, `.restoration_bucket(...)`, `.keep_scroll_offset(...)`, `.overscroll_indicator(...)`, and `.overscroll_glow_color(...)`. `.paint_order(SliverPaintOrder::FirstIsTop | LastIsTop)` stamps a local `ZIndex` ramp on section containers (`FirstIsTop` is the default so pinned headers paint above following sections). `.reverse(...)` or `.axis_direction(...)`, `.center_sliver(index)` with `.anchor(fraction)`, and `.shrink_wrap(true)` adjust composition.

The demo composes three sections in one 760 × 230 px viewport: an 84 px banner box sliver, an 18-item fixed-extent list with 38 px rows, and a 30-tile three-column grid section with 4 px spacing. **Top** jumps to zero and **Jump to grid section** animates to 820 px over 0.3 s with `EaseInOut`. Known limitations: the kept offset stays in window-start terms for centered layouts, persistent headers in reverse-growth sections paint at their spacer slot rather than pinning, header stretch and snap animations are not modeled, and custom rendering slivers plug into the protocol helpers rather than adding `SliverSection` variants.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-customscrollview" title="CustomScrollView interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-customscrollview)

## Try it

Scroll with the wheel or drag through the three composited sections: the blue banner, the fixed-extent list rows, and the three-column numbered grid. Press **Jump to grid section** to animate into the grid, then press **Top** to jump back to the banner.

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
