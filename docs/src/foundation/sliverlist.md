# SliverList

`SliverList` is a variable-extent list sliver whose per-item extents are known up front. Use it when you know every row height before layout. It models Flutter's `SliverList` with pre-measured children, not dead-reckoning of unknown extents.

## Usage

Create the protocol value with `SliverList::new(item_extents_px)`. Call `prefix_extents()` for the item starts and the total extent. Call `window_range(window_start, window_end)` for the indices that intersect a local window. It uses binary search over the prefix sums.

In a `CustomScrollView`, build the section with `SliverSection::list(item_extents_px, build_item)`. Or use `SliverSection::list_with_extents_fn(item_count, extent_of, build_item)`. That form resolves the closure once at construction into known extents.

The viewport materializes only indices in the cache window. It places each item at its prefix offset. Each factory must actually size its item to the declared main-axis extent. Placement sets the leading edge, while the item owns its content size. Cross-axis sizing follows the section container.

## Behaviour

The demo shows `28` variable-height rows. Their heights repeat the pattern `44`, `64`, `86`, and `54 px`, for a `1,736 px` total extent. The caption reports the known extents and the total.

**Top** jumps to zero. **Jump to row 15** animates to `852 px` over `0.3 s`. **Jump to end** jumps to `1,506 px`.

## Accessibility

Root accessibility exposes scroll actions. `semantic_child_count` reports the item count.

## Limitations

- Item extents cannot be discovered from layout by this type.
- Zero or non-finite entries collapse.
- Rebuilding the extent vector changes offsets.

For uniform rows prefer `SliverFixedExtentList`. For heights measured after layout use `SliverMeasuredList` instead.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-sliverlist" title="SliverList interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-sliverlist)

## Try it

- Scroll through the `28` variable-height rows. Watch the row labels report each row's `44`, `64`, `86`, or `54 px` height.
- Press **Jump to row 15** to animate to the middle of the pattern.
- Press **Jump to end** to jump to the bottom, then **Top** to return to the first row.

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
