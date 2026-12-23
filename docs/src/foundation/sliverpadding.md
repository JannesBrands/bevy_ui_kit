# SliverPadding

`SliverPadding` insets another sliver. Use it to add space before, after, or beside the inner sliver. It changes layout only; it paints no decoration of its own.

## Usage

The pure struct stores `leading_px`, `trailing_px`, `cross_leading_px`, and `cross_trailing_px`. It also stores an `inner: Arc<dyn Sliver>`. All lengths are expressed in growth-forward terms and sanitized.

In a `CustomScrollView`, use `SliverSection::padding(leading_px, trailing_px, cross_leading_px, cross_trailing_px, inner)`. There is no separate empty-padding variant. Wrap an empty `to_box(0.0, ...)` to create a pure gap.

Call `main_axis_padding_px()` and `cross_axis_padding_px()` for the summed insets on each axis.

## Behaviour

Layout ports Flutter's `RenderSliverEdgeInsetsPadding`. It adds the main-axis padding to the scroll extent. It shifts the inner `scroll_offset` and adjusts `cache_origin`, overlap, and the remaining paint and cache extents. It reduces the cross-axis extent. It also propagates any inner `scroll_offset_correction`.

Padding composes with measured lists and persistent headers. The sync pass descends padding layers when it harvests measured items or resolves header placement. Leading padding counts toward section and item positioning. Cache-window calculations include the padded children naturally.

The demo places an `18`-row fixed-extent list of `38 px` rows inside this padding. The insets are leading `22 px`, trailing `28 px`, and cross-axis `24 px`, for a `50 px` main-axis total. A `76 px` header box sits before it and a `110 px` footer box after it.

The caption reports those inset values. **Top** jumps to zero, **Animate into padded list** animates to `400 px` over `0.3 s`, and **Jump to footer** jumps to `690 px`.

## Accessibility

The root's AccessKit scroll semantics are unchanged. `semantic_child_count` forwards to the inner sliver.

## Limitations

- Padding only affects sliver layout. There is no decoration, clipping, or border painting.
- The inner sliver must exist.
- Insets are growth-forward. Reversal is handled by the viewport's placement mirroring, not by rewriting the padding fields.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-sliverpadding" title="SliverPadding interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-sliverpadding)

## Try it

- Scroll through the layout. Notice how the `22 px` leading, `28 px` trailing, and `24 px` cross-axis padding insets the eighteen padded rows between the header and footer boxes.
- Press **Animate into padded list** to move into the list.
- Press **Jump to footer** to reach the bottom, then **Top** to return to the header.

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
