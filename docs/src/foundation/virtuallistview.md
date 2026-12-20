# VirtualListView

`VirtualListView` virtualizes a long fixed-extent list. Build it with `VirtualListView::new(total_count, item_extent_px, viewport_extent_px, build_item)` for vertical rows, or `VirtualListView::horizontal(...)` for columns. The build closure receives `(index, &mut Commands, parent)` and returns the row entity. Rows are absolutely positioned at `index * item_extent_px` inside a spacer sized to `total_count * item_extent_px`, and only rows intersecting the viewport plus a cache overscan are materialized.

The default pixel cache is `0.8 × viewport` (falling back to 250 px when the viewport is zero); `.cache_extent_px(px)` changes it, while `.overscan(items)` sets an explicit item override that wins over the pixel cache. `.keep_alive_max(max)` retains up to `max` out-of-range rows hidden instead of despawning them, preserving entity state; the default `0` despawns immediately. Configure behavior with `.physics(...)`, `.deceleration_rate(...)`, `.scroll_config(...)`, `.always_scrollable(...)`, `.scroll_offset(...)`, `.clip_behavior(...)`, `.page_snap(...)`, `.fixed_extent_snap(...)`, `.index_offset(...)`, and `.looping(...)`, plus the same scrollbar builders as `ScrollView`.

The demo describes 1,000 logical rows of 32 px each inside a 760 × 220 px viewport with a scrollbar and `.thumb_visibility(true)`, materializing only the visible and cached window. **Top** jumps to zero, **Animate to item 500** animates to 16,000 px over 0.4 s with `EaseInOut`, and **Jump to end** jumps to the bottom. The root is a real scroll root with `ScrollViewState` and `ScrollPosition` (deliberately no stock `ScrollArea`), exposing AccessKit scroll semantics while retained hidden rows stay out of layout. Known limitations: item extent is uniform, the count is fixed, variable heights require slivers or a measured list, and two-axis virtualization is `VirtualGridView`'s role; `looping` changes the representative index passed to the builder without shortening the finite spacer.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-virtuallistview" title="VirtualListView interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-virtuallistview)

## Try it

Scroll or drag through the 1,000-row virtual list and note that only the window around the viewport is materialized, with row labels like "Virtual item 0001" confirming the position. Use **Top**, **Animate to item 500**, and **Jump to end** to travel through the list, and watch the always-visible scrollbar thumb track your position.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::*;

fn spawn_long_list(mut commands: Commands) {
    VirtualListView::new(10_000, 30.0, 240.0, |index, commands, parent| {
        let row = Container::new()
            .w_full()
            .h_px(30.0)
            .padding_xy(8.0, 4.0)
            .spawn_into(commands, Some(parent));
        UiText::new(format!("Row {}", index + 1))
            .spawn_into(commands, Some(row));
        row
    })
    .w_full()
    .h_px(240.0)
    .overscan(4)
    .physics(ScrollPhysics::Bouncing)
    .show_scrollbar(true)
    .spawn_into(&mut commands, None);
}
```
