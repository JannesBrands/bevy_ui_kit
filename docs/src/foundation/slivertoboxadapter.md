# SliverToBoxAdapter

`SliverToBoxAdapter` adapts a single box into the sliver protocol. Use it for a header, banner, spacer, or footer with a known height inside `CustomScrollView`.

## Usage

Construct it with `SliverToBoxAdapter::new(extent_px)`. Inspect `extent_px` when you need the declared size.

Inside `CustomScrollView`, a box section is `SliverSection::to_box(extent_px, build_box)`. The factory receives `(&mut Commands, parent)` and parents the box under the section container.

Use it between list and grid slivers for headers, banners, spacers, or footers.

The declared extent must match the box's laid-out main-axis size. The adapter does not measure the built node. A taller child would paint beyond the scroll range reserved for it.

## Options

- `scroll_extent(...)` returns the sanitized extent regardless of cross-axis size.
- `layout(&constraints)` delegates to `standard_box_geometry`. Paint extent, cache extent, paint origin, hit-test extent, and visibility come from the supplied `SliverConstraints` windows.

Non-finite or negative extents read as `0.0`.

## Behaviour

The demo stacks four box sections with known extents in a single `CustomScrollView`:

- A `96 px` banner.
- A `72 px` info strip.
- A `160 px` tall section.
- A `140 px` final section (`468 px` total).

It also checks `SliverToBoxAdapter::new(96.0).scroll_extent(760.0)`.

- **Top** jumps to zero.
- **Jump to tall box** animates to `180 px` over `0.25 s`.
- **Jump to end** jumps to `238 px`.

## Accessibility

The adapter reports one semantic child. The section container and child participate in ordinary layout and semantics. The viewport root exposes the AccessKit scroll node.

## Limitations

- The adapter handles one box and a caller-known extent only.
- For runtime-sized boxes that must report their own extent, use `SliverMeasuredList` items or wrap content in measured sections instead of guessing an extent.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-slivertoboxadapter" title="SliverToBoxAdapter interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-slivertoboxadapter)

## Try it

1. Scroll through all four colored box sections. Note that each declared extent matches the painted height.
2. Press **Jump to tall box** to animate into the `160 px` section.
3. Press **Jump to end** to jump to the bottom.
4. Press **Top** to return to the first banner.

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
