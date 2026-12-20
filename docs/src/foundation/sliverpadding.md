# SliverPadding

`SliverPadding` insets another sliver. The pure struct stores `leading_px`, `trailing_px`, `cross_leading_px`, and `cross_trailing_px` plus an `inner: Arc<dyn Sliver>`; all lengths are expressed in growth-forward terms and sanitized. Its layout ports Flutter's `RenderSliverEdgeInsetsPadding`: it adds main-axis padding to the scroll extent, shifts the inner `scroll_offset`, adjusts `cache_origin`, overlap, remaining paint and cache extents, reduces the cross-axis extent, and propagates any inner `scroll_offset_correction`. `main_axis_padding_px()` and `cross_axis_padding_px()` expose the summed insets.

In `CustomScrollView` use `SliverSection::padding(leading_px, trailing_px, cross_leading_px, cross_trailing_px, inner)`. There is no separate empty-padding variant; wrap an empty `to_box(0.0, ...)` to create a pure gap. Padding composes with measured lists and persistent headers: the sync pass descends padding layers when harvesting measured items or resolving header placement, and leading padding counts toward section and item positioning. Cache-window calculations include the padded children naturally.

The demo places an 18-row fixed-extent list (38 px rows) inside a `SliverPadding` with leading 22 px, trailing 28 px, and cross-axis 24 px insets, for a 50 px main-axis total, between a 76 px header box and a 110 px footer box; the caption reports those inset values. **Top** jumps to zero, **Animate into padded list** animates to 400 px over 0.3 s, and **Jump to footer** jumps to 690 px. The root's AccessKit scroll semantics are unchanged, and `semantic_child_count` forwards to the inner sliver. Known limitations: padding only affects sliver layout, without decoration, clipping, or border painting; the inner sliver must exist; and because insets are growth-forward, reversal is handled by the viewport's placement mirroring rather than by rewriting the padding fields.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-sliverpadding" title="SliverPadding interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-sliverpadding)

## Try it

Scroll through the layout and notice how the 22 px leading, 28 px trailing, and 24 px cross-axis padding insets the eighteen padded rows between the header and footer boxes. Press **Animate into padded list** to move into the list, **Jump to footer** to reach the bottom, and **Top** to return to the header.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::*;

fn spawn_padded_list(mut commands: Commands) {
    let section = SliverSection::padding(
        24.0,
        24.0,
        16.0,
        16.0,
        SliverSection::fixed_extent_list(40.0, 120, |index, commands, parent| {
            Container::new()
                .w_full()
                .h_px(40.0)
                .child(UiText::new(format!("Item {}", index + 1)))
                .spawn_into(commands, Some(parent))
        }),
    );

    CustomScrollView::new()
        .viewport_extent(Vec2::new(360.0, 400.0))
        .sliver(section)
        .spawn_into(&mut commands, None);
}
```
