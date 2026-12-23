# SliverFixedExtentList

`SliverFixedExtentList` is the uniformly sized list sliver. Use it when every row has the same main-axis extent. Constant-size arithmetic keeps placement and window lookup at `O(1)`.

## Usage

The pure value is `SliverFixedExtentList::new(item_extent_px, item_count)`. In a `CustomScrollView`, build the section with `SliverSection::fixed_extent_list(item_extent_px, item_count, build_item)`. Each item builds under the section container.

Its helpers are plain arithmetic. `item_offset(index)` is `index * item_extent_px`. `window_range(...)` uses simple division. The total scroll extent is `item_extent_px * item_count`. This avoids the prefix-sum table that `SliverList` needs.

## Options

| Method | Effect |
| --- | --- |
| `.cache_extent_px(...)` | Sets the cache extent on the view. It defaults to the usual viewport-derived cache. |

Only items inside the viewport plus the cache extent are materialized. The factory should keep each item's content within the fixed main-axis extent. The viewport sync places the leading edge. Cross-axis sizing is tight to the section.

## Behaviour

The demo shows `60` uniform `34 px` rows, for `2,040 px` total, in a `760 × 230 px` viewport with a scrollbar. The caption reports `item_offset(30) = 1,020 px`.

**Top** jumps to zero. **Animate to item 30** animates to `1,020 px` over `0.3 s`. **Jump to end** jumps to `1,810 px`. You get predictable geometry, cheap indexing, and stable scrollbar extents.

## Accessibility

Scroll roots retain AccessKit semantics. `semantic_child_count` reports the item count.

## Limitations

- Uniform rows only, so variable row heights are lost.
- Rebuild the section when the item count or the extent policy changes.

For mixed heights use `SliverList` or `SliverMeasuredList`. For two-axis tiles use `SliverGrid`.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-sliverfixedextentlist" title="SliverFixedExtentList interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-sliverfixedextentlist)

## Try it

- Scroll through the sixty `34 px` rows. Note that only items in the cache window are materialized.
- Press **Animate to item 30** to watch the uniform rows pass by.
- Press **Jump to end** to jump to item `60`, then **Top** to return to item `1`.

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
