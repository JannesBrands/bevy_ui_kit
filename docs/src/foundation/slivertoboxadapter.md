# SliverToBoxAdapter

`SliverToBoxAdapter` adapts a single box of known main-axis extent into the sliver protocol. Construct it with `SliverToBoxAdapter::new(extent_px)`, inspect `extent_px`, and use `scroll_extent(...)`, which returns that sanitized extent regardless of cross-axis size. `layout(&constraints)` delegates to `standard_box_geometry`, so paint extent, cache extent, paint origin, hit-test extent, and visibility are derived from the supplied `SliverConstraints` windows. Non-finite or negative extents read as `0.0`, and the adapter reports one semantic child.

Inside `CustomScrollView`, a box section is `SliverSection::to_box(extent_px, build_box)`; the factory receives `(&mut Commands, parent)` and parents the box under the section container. Use it for headers, banners, spacers, or footers between list and grid slivers. The important contract is that the declared extent must match the box's laid-out main-axis size: the adapter does not measure the built node, so a taller child would paint beyond the scroll range reserved for it.

The demo stacks four box sections with known extents in a single `CustomScrollView`: a 96 px banner, a 72 px info strip, a 160 px tall section, and a 140 px final section (468 px total), and checks `SliverToBoxAdapter::new(96.0).scroll_extent(760.0)`. **Top** jumps to zero, **Jump to tall box** animates to 180 px over 0.25 s, and **Jump to end** jumps to 238 px. The section container and child participate in ordinary layout and semantics, while the viewport root exposes the AccessKit scroll node. Known limitations: the adapter handles one box and a caller-known extent only; for runtime-sized boxes that must report their own extent, use `SliverMeasuredList` items or wrap content in measured sections instead of guessing an extent.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-slivertoboxadapter" title="SliverToBoxAdapter interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-slivertoboxadapter)

## Try it

Scroll through all four colored box sections and note that each declared extent matches the painted height. Press **Jump to tall box** to animate into the 160 px section, **Jump to end** to jump to the bottom, and **Top** to return to the first banner.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::*;

fn spawn_box_section(mut commands: Commands) {
    let adapter = SliverToBoxAdapter::new(120.0);
    let reserved_px = adapter.scroll_extent(360.0);
    debug_assert_eq!(reserved_px, 120.0);

    CustomScrollView::new()
        .viewport_extent(Vec2::new(360.0, 400.0))
        .sliver(SliverSection::to_box(120.0, |commands, parent| {
            Container::new()
                .w_full()
                .h_px(120.0)
                .spawn_into(commands, Some(parent))
        }))
        .spawn_into(&mut commands, None);
}
```
