# SliverMeasuredList

`SliverMeasuredList` is the dead-reckoning list sliver for items whose sizes are known only after layout. It starts from an estimate and refines positions as items are measured. Use it when row heights depend on content.

## Usage

Create it with `SliverMeasuredList::new(item_count, estimated_item_extent_px)`. Every item then starts at the estimate. Record observations with `with_measured_extent(index, px)`.

Read positions from the measured values layered over the estimate: `effective_extent`, `effective_extents`, `prefix_extents`, `estimated_scroll_extent`, `window_range`, and `cache_anchor_index`. `dead_reckoning_correction(anchor_index, previous_anchor_prefix_px)` returns how far the anchor's prefix moved after the leading items were measured.

In a `CustomScrollView`, build `SliverSection::measured_list(item_count, estimated_item_extent_px, build_item)`. The factory determines each item's real main-axis size. The position system only places its leading edge.

## Behaviour

While the viewport lays out items in its cache window, the sync pass harvests each materialized item's laid-out main-axis size into a prefix cache. When leading measurements move the cache-window anchor, the viewport applies a one-shot offset correction. The anchor item then stays stationary in the viewport. Measurement also composes through enclosing `SliverPadding` layers.

The demo shows `24` rows whose laid-out heights range from `42` to `90 px`, initially dead-reckoned at `48 px`. The caption compares the `1,152 px` estimate with the `1,584 px` measured total. **Top** jumps to zero, **Animate to lower rows** animates to `760 px` over `0.3 s`, and **Jump to end** jumps to `1,354 px`.

## Accessibility

Root accessibility exposes the scroll node and normal child semantics.

## Limitations

- Unmeasured items contribute the estimate to scrollbar and jump targets until measured.
- Each measurement change can trigger one correction.
- Only items entering the cache window get measured. Distant destinations can refine as you approach them.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-slivermeasuredlist" title="SliverMeasuredList interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-slivermeasuredlist)

## Try it

- Scroll through the `24` measured rows. Watch each row's label report its actual height as the list refines its estimates.
- Press **Animate to lower rows** to move down the list.
- Press **Jump to end** to jump to the bottom near `1,354 px`, then **Top** to return to the start.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::*;

fn spawn_measured_list(mut commands: Commands) {
    CustomScrollView::new()
        .viewport_extent(Vec2::new(360.0, 400.0))
        .sliver(SliverSection::measured_list(
            300,
            48.0,
            |index, commands, parent| {
                let height = 36.0 + (index % 5) as f32 * 14.0;
                Container::new()
                    .w_full()
                    .h_px(height)
                    .child(UiText::new(format!("Measured row {index}")))
                    .spawn_into(commands, Some(parent))
            },
        ))
        .show_scrollbar(true)
        .spawn_into(&mut commands, None);
}
```
