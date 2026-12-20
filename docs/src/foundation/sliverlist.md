# SliverList

`SliverList` is a variable-extent list sliver whose per-item extents are known up front. Create the protocol value with `SliverList::new(item_extents_px)`; `prefix_extents()` produces item starts and total extent, and `window_range(window_start, window_end)` returns indices intersecting a local window using binary search over the prefix sums. This models Flutter's `SliverList` with pre-measured children, not its dead-reckoning of unknown extents.

In a `CustomScrollView`, build the section with `SliverSection::list(item_extents_px, build_item)` or `SliverSection::list_with_extents_fn(item_count, extent_of, build_item)`, which resolves the closure once at construction into known extents. The viewport materializes only indices in the cache window and places each item at its prefix offset. Each factory must actually size its item to the declared main-axis extent, because placement sets the leading edge while the item owns its content size; cross-axis sizing follows the section container.

The demo shows 28 variable-height rows using the repeating 44, 64, 86, and 54 px extent pattern for a 1,736 px total extent; the caption reports the known extents and total. **Top** jumps to zero, **Jump to row 15** animates to 852 px over 0.3 s, and **Jump to end** jumps to 1,506 px. Root accessibility exposes scroll actions, and `semantic_child_count` reports the item count. Known limitations: item extents cannot be discovered from layout by this type, zero or non-finite entries collapse, and rebuilding the extent vector changes offsets. For uniform rows prefer `SliverFixedExtentList`; for heights measured after layout use `SliverMeasuredList` instead.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-sliverlist" title="SliverList interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-sliverlist)

## Try it

Scroll through the 28 variable-height rows and watch the row labels report each row's 44, 64, 86, or 54 px height. Press **Jump to row 15** to animate to the middle of the pattern, **Jump to end** to jump to the bottom, and **Top** to return to the first row.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::*;

fn spawn_variable_list(mut commands: Commands) {
    let heights: Vec<f32> = (0..200)
        .map(|index| 36.0 + (index % 4) as f32 * 12.0)
        .collect();

    CustomScrollView::new()
        .viewport_extent(Vec2::new(360.0, 400.0))
        .sliver(SliverSection::list(heights, |index, commands, parent| {
            let height = 36.0 + (index % 4) as f32 * 12.0;
            Container::new()
                .w_full()
                .h_px(height)
                .child(UiText::new(format!("Row {index}")))
                .spawn_into(commands, Some(parent))
        }))
        .spawn_into(&mut commands, None);
}
```
