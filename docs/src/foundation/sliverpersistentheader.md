# SliverPersistentHeader

`SliverPersistentHeader` models Flutter's header sliver modes. The pure value stores `min_extent_px`, `max_extent_px`, `pinned`, and `floating`; construct it with `new` (scrolling), `pinned`, `floating`, `floating_pinned`, or `with_mode`, and inspect the `PersistentHeaderMode` (`Scrolling`, `Pinned`, `Floating`, `FloatingPinned`). `shrink_offset_for` and `child_extent_for_shrink` describe the shrinking child, while `layout_header` / `layout_resolved` return a `PersistentHeaderLayout` with geometry, child extent, child position, shrink offset, and overlap flag. Floating modes keep history in `FloatingHeaderState`, tracking an effective scroll offset so reverse scrolling reveals the header.

In `CustomScrollView`, use `SliverSection::persistent_header(min_extent_px, max_extent_px, pinned, floating, build_header)`, or the `pinned_header`, `floating_header`, and `floating_pinned_header` helpers. The build closure receives `(shrink_offset, overlaps_content, commands, parent)` when the header first materializes; afterwards placement follows the shrink, so the factory must not rely on its own main-axis size. Pinned headers shrink to minimum and stick to the leading edge while following sections paint underneath (`overlaps_content`); floating headers scroll off and reveal on reverse user scroll; floating-pinned headers combine both. Headers work through padding layers, and the default `SliverPaintOrder::FirstIsTop` keeps earlier sections above later ones.

The demo compares two side-by-side 220 px viewports: the left uses a pinned persistent header (`SliverPersistentHeader::pinned(44.0, 96.0)`) that shrinks to 44 px and sticks at the top, while the right uses a floating header (`SliverPersistentHeader::floating(44.0, 96.0)`) that scrolls off and reveals on reverse scroll. Each header sits above a 20-row fixed-extent list; **Jump both to 320 px** scrolls both views together and **Both to top** returns them to the start. The root keeps AccessKit scroll semantics and the header child keeps its own semantics. Known limitations: stretch and snap animations are not modeled, header containers in reverse-growth sections before a center sliver paint at their spacer slot rather than pinning, and the build factory runs only once.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-sliverpersistentheader" title="SliverPersistentHeader interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-sliverpersistentheader)

## Try it

Scroll the pinned panel down and watch its header shrink from 96 px to 44 px and remain stuck at the top. Scroll the floating panel down to hide its header, then scroll back up to see it reveal again. Press **Jump both to 320 px** to jump both lists at once and **Both to top** to reset them.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::*;

fn spawn_pinned_header(mut commands: Commands) {
    CustomScrollView::new()
        .viewport_extent(Vec2::new(360.0, 420.0))
        .sliver(SliverSection::pinned_header(
            56.0,
            140.0,
            |_shrink, _overlaps, commands, parent| {
                Container::new()
                    .w_full()
                    .h_full()
                    .bg(Color::srgb(0.18, 0.24, 0.32))
                    .spawn_into(commands, Some(parent))
            },
        ))
        .sliver(SliverSection::fixed_extent_list(
            40.0,
            120,
            |index, commands, parent| {
                Container::new()
                    .w_full()
                    .h_px(40.0)
                    .child(UiText::new(format!("Row {}", index + 1)))
                    .spawn_into(commands, Some(parent))
            },
        ))
        .spawn_into(&mut commands, None);
}
```
