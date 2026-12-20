# SliverFixedExtentList

`SliverFixedExtentList` is the uniformly sized list sliver. The pure value is `SliverFixedExtentList::new(item_extent_px, item_count)`; it exposes `item_offset(index)` as `index * item_extent_px`, `window_range(...)` by simple division, and a total scroll extent of `item_extent_px * item_count`. Constant-size arithmetic makes placement and window lookup O(1) and avoids the prefix-sum table required by `SliverList`.

In `CustomScrollView`, use `SliverSection::fixed_extent_list(item_extent_px, item_count, build_item)`. Only items inside the viewport plus cache extent are materialized; each builds under the section container and is positioned at its uniform offset. The factory should keep content within that fixed main-axis extent, and the viewport sync places the leading edge while cross-axis sizing is tight to the section. Cache extent comes from `.cache_extent_px(...)` on the view, defaulting to the usual viewport-derived cache.

The demo shows 60 uniform 34 px rows (2,040 px total) in a 760 × 230 px viewport with a scrollbar, and the caption reports `item_offset(30) = 1,020 px`. **Top** jumps to zero, **Animate to item 30** animates to 1,020 px over 0.3 s, and **Jump to end** jumps to 1,810 px. Scroll roots retain AccessKit semantics and `semantic_child_count` reports the item count. Benefits are predictable geometry, cheap indexing, and stable scrollbar extents; costs are loss of variable row heights and the need to rebuild the section when item count or extent policy changes. For mixed heights use `SliverList` or `SliverMeasuredList`, and for two-axis tiles use `SliverGrid`.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-sliverfixedextentlist" title="SliverFixedExtentList interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-sliverfixedextentlist)

## Try it

Scroll through the sixty 34 px rows and note that only items in the cache window are materialized. Press **Animate to item 30** to watch the uniform rows pass by, **Jump to end** to jump to item 60, and **Top** to return to item 1.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::*;

fn spawn_fixed_list(mut commands: Commands) {
    let list = SliverFixedExtentList::new(48.0, 1_000);
    debug_assert_eq!(list.item_offset(10), 480.0);

    CustomScrollView::new()
        .viewport_extent(Vec2::new(360.0, 400.0))
        .sliver(SliverSection::fixed_extent_list(
            48.0,
            1_000,
            |index, commands, parent| {
                Container::new()
                    .w_full()
                    .h_px(48.0)
                    .child(UiText::new(format!("Entry {}", index + 1)))
                    .spawn_into(commands, Some(parent))
            },
        ))
        .show_scrollbar(true)
        .spawn_into(&mut commands, None);
}
```
