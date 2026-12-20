# ScrollbarVisibility

`ScrollbarVisibilityMode` has three states: `Auto` (the default) keeps the thumb hidden at rest and fades it in while scrolling or hovering the bar strip; `ThumbOnly` pins the thumb visible without a track; `ThumbAndTrack` pins both. Builder calls map directly: `.show_scrollbar(true)` enables the overlay, `.thumb_visibility(true)` pins the thumb (and enables the overlay), and `.track_visibility(true)` also paints the track. A visible track always implies a visible thumb. The underlying `ScrollbarVisibility` component stores the mode, opacity, hover color progress, and timings.

Geometry and theming are configurable through `.scrollbar_thickness(base_px, hover_px)`, `.scrollbar_min_thumb_length(px)`, `.scrollbar_min_overscroll_length(Some(px))`, `.scrollbar_main_axis_margin(px)`, `.scrollbar_cross_axis_margin(px)`, `.scrollbar_corner_radius(px)`, `.scrollbar_padding(start, end)`, `.scrollbar_side(ScrollbarSide::Start | End)`, and the thumb, track, hover, and drag color overrides. `End` is the default side. Builder overlays use `RawScrollbar` defaults: 6 dp thickness, 18 dp minimum thumb, square corners. `ScrollbarVisibility::new` keeps Material-compatible 8/12 dp, 48 dp, stadium defaults, while `new_raw` matches the raw defaults. Fades run over 300 ms after a 600 ms idle hold, hover color lerps over 200 ms, and reduced motion snaps transitions. Bars are painted with local `ZIndex` inside the owning scroll view, so ancestor scroll clipping and sibling stacking order still apply.

The demo shows three side-by-side live scroll views that compare the visibility modes directly: **Auto (default)** with `.show_scrollbar(true)`, **ThumbOnly** with `.thumb_visibility(true)` and a custom thumb color, and **ThumbAndTrack** with `.track_visibility(true)`, 8/12 px thickness, 4 px corner radius, and custom thumb and track colors. Auto's thumb fades in on scroll or hover, while ThumbOnly and ThumbAndTrack keep the thumb pinned at rest. Role and value semantics come from the scroll root's AccessKit node; the overlay itself is decorative. Known limits: the bars are a foundation overlay, not Bevy's native `Scrollbar` widget, and corner radius must be set explicitly for non-square thumbs.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-scrollbarvisibility" title="ScrollbarVisibility interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-scrollbarvisibility)

## Try it

Scroll or hover each of the three lists to compare how the scrollbar appears: Auto fades its thumb in and out, ThumbOnly shows a pinned thumb without a track, and ThumbAndTrack shows a pinned thumb over a painted track. Drag a thumb to scroll the list, and watch the hover thickening and fade-out timing in the Auto panel after you stop scrolling.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::*;

fn spawn_with_scrollbar(mut commands: Commands) {
    ScrollView::vertical()
        .show_scrollbar(true)
        .thumb_visibility(true)
        .track_visibility(true)
        .scrollbar_thickness(8.0, 12.0)
        .scrollbar_min_thumb_length(48.0)
        .scrollbar_corner_radius(4.0)
        .scrollbar_padding(8.0, 8.0)
        .scrollbar_side(ScrollbarSide::Start)
        .scrollbar_colors(Color::srgb(0.4, 0.4, 0.5), Color::srgba(0.0, 0.0, 0.0, 0.1))
        .child(SizedBox::from_size(320.0, 1200.0))
        .spawn_into(&mut commands, None);
}
```
