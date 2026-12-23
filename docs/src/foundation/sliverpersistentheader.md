# SliverPersistentHeader

`SliverPersistentHeader` is a header sliver for `CustomScrollView`. Use it when a header must shrink as you scroll, stick to the edge, or reappear on reverse scroll.

## Usage

In `CustomScrollView`, add `SliverSection::persistent_header(min_extent_px, max_extent_px, pinned, floating, build_header)`. You can also use the `pinned_header`, `floating_header`, and `floating_pinned_header` helpers.

The build closure receives `(shrink_offset, overlaps_content, commands, parent)` when the header first materializes. It runs again when those build inputs change and the rebuild predicate allows it. The factory must not rely on its own main-axis size.

## Options

The pure value `SliverPersistentHeader` stores `min_extent_px`, `max_extent_px`, `pinned`, and `floating`.

| Method | Effect |
| --- | --- |
| `new` | Create a scrolling header. |
| `pinned` | Create a pinned header. |
| `floating` | Create a floating header. |
| `floating_pinned` | Create a floating-pinned header. |
| `with_mode` | Create a header from the `pinned` and `floating` flags. |

Inspect the behaviour with `PersistentHeaderMode`: `Scrolling`, `Pinned`, `Floating`, or `FloatingPinned`. Optional stretch, snap, and show-on-screen settings live in `SliverHeaderOptions`.

Use `shrink_offset_for` and `child_extent_for_shrink` to describe the shrinking child. Use `layout_header` or `layout_resolved` to get a `PersistentHeaderLayout` with geometry, child extent, child position, shrink offset, and overlap flag.

Floating modes keep history in `FloatingHeaderState`. It tracks an effective scroll offset so reverse scrolling reveals the header.

## Behaviour

- Pinned headers shrink to the minimum. They stick to the leading edge. Following sections paint underneath. This is `overlaps_content`.
- Floating headers scroll off. They reveal again on reverse user scroll.
- Floating-pinned headers combine both behaviours.
- Headers work through padding layers. The default `SliverPaintOrder::FirstIsTop` keeps earlier sections above later ones.

The demo compares two side-by-side `220 px` viewports. The left uses `SliverPersistentHeader::pinned(44.0, 96.0)`. It shrinks to `44 px` and sticks at the top. The right uses `SliverPersistentHeader::floating(44.0, 96.0)`. It scrolls off and reveals on reverse scroll. Each header sits above a `20`-row fixed-extent list.

- **Jump both to 320 px** scrolls both views together.
- **Both to top** returns them to the start.

## Accessibility

The root keeps AccessKit scroll semantics. The header child keeps its own semantics.

## Limitations

- Header containers in reverse-growth sections before a center sliver pin to their flipped leading edge. They paint from their layout paint position, not their spacer slot.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-sliverpersistentheader" title="SliverPersistentHeader interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-sliverpersistentheader)

## Try it

- Scroll the pinned panel down. Watch its header shrink from `96 px` to `44 px`. It remains stuck at the top.
- Scroll the floating panel down to hide its header. Then scroll back up to see it reveal again.
- Press **Jump both to 320 px** to jump both lists at once.
- Press **Both to top** to reset them.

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
