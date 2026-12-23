# PageSnap (PageView pattern)

`PageSnap` gives a scroll view Flutter's `PageView` / `PageScrollPhysics` snapping. Use it when a scroll view should settle on one page at a time.

## Usage

Enable snapping on a `ScrollView` with `ScrollView::page_snap(page_extent_px)`. Use `ScrollView::page_view(initial_page, viewport_fraction)` for the full controller shape.

A `page_extent_px` of `0.0` derives the page size from the measured viewport times `viewport_fraction`. Attach `PageSnap` to a `VirtualListView` with `.page_snap(...)` instead.

Move between pages with `ScrollToPage::jump`, `animate`, `next`, or `previous`. `ScrollControllerHandle` helpers such as `next_page` send the same requests. Requests that arrive before measurement become the pending initial page.

## Options

| Method | Effect |
| --- | --- |
| `ScrollView::page_snap(page_extent_px)` | Enable snapping with an explicit page extent |
| `ScrollView::page_view(initial_page, viewport_fraction)` | Enable snapping with an initial page and a viewport fraction |
| `VirtualListView::page_snap(...)` | Enable snapping on a virtual list |
| `ScrollToPage::jump` / `animate` / `next` / `previous` | Move to a page programmatically |

The component exposes `resolved_page_extent`, `page_for_offset`, `offset_for_page`, and `enabled`.

## Behaviour

- The moment scroll activity ends, a velocity-biased spring carries the view to the target page. There is no idle delay.
- A viewport resize recomputes the offset, so the current page stays selected instead of drifting.
- Page-snap views default `allow_implicit_scrolling` to `false`. A `ScrollPhysicsPolicy` can override it explicitly.
- Reduced motion snaps immediately.
- `FixedExtentSnap` is the sibling policy for a wheel-like fixed-item raster. It wins if both policies are present.
- In the demo, four full-width `280 × 210 px` pages (capped to the viewport width) sit side by side. They are labeled Sky, Amber, Mint, and Violet, with the scrollbar hidden. The demo uses `ScrollView::horizontal().page_view(0.0, 1.0)`.

## Accessibility

Root accessibility remains a scroll node whose value tracks pixel offsets. Programmatic page requests use the same scroll state as pointer input.

## Limitations

Pages are ordinary content children. The builder does not enforce child width or `flex_shrink`, so set each page's width and shrink behavior yourself.

Page snapping operates on raw start-aligned offsets, without center-sliver semantics.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-pagesnap-pageview-pattern" title="PageSnap (PageView pattern) interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-pagesnap-pageview-pattern)

## Try it

- Drag or flick the horizontal pages and release. The velocity-biased `PageSnap` spring settles on the nearest page.
- Press **Previous page** or **Next page** to animate one page at a time.
- Press **Animate to page 3** to jump to the Mint page with an `EaseOut` animation.
- Watch the page colors move while the scrollbar stays hidden.

## Minimal example

```rust
use bevy::ecs::message::MessageWriter;
use bevy::prelude::*;
use bevy_ui_foundation::*;

fn spawn_pages(mut commands: Commands, mut pages_writer: MessageWriter<ScrollToPage>) {
    let pages = ScrollView::horizontal()
        .w_px(300.0)
        .h_px(180.0)
        .extents(Vec2::new(300.0, 180.0), Vec2::new(900.0, 180.0))
        .page_view(1.0, 1.0)
        .child(SizedBox::from_size(300.0, 180.0))
        .child(SizedBox::from_size(300.0, 180.0))
        .child(SizedBox::from_size(300.0, 180.0))
        .spawn_into(&mut commands, None);

    pages_writer.write(ScrollToPage::next(pages, 0.25, EasingCurve::EaseOut));
}
```
