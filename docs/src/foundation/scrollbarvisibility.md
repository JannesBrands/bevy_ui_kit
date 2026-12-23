# ScrollbarVisibility

`ScrollbarVisibilityMode` controls when a scroll view's scrollbar shows. Use `Auto` for a thumb that appears only while scrolling. Use `ThumbOnly` or `ThumbAndTrack` to pin it visible.

## Usage

Builder calls map directly onto the modes. `.show_scrollbar(true)` enables the overlay. `.thumb_visibility(true)` pins the thumb and enables the overlay. `.track_visibility(true)` also paints the track.

A visible track always implies a visible thumb. The underlying `ScrollbarVisibility` component stores the mode, opacity, hover color progress, and timings.

## Options

`ScrollbarVisibilityMode` has three states:

| Mode | Effect |
| --- | --- |
| `Auto` (the default) | Thumb hidden at rest; fades in while scrolling or hovering the bar strip |
| `ThumbOnly` | Thumb pinned visible, without a track |
| `ThumbAndTrack` | Thumb and track both pinned visible |

Geometry and theming are configurable through these builders:

| Method | Effect |
| --- | --- |
| `.scrollbar_thickness(base_px, hover_px)` | Set resting and hovered thickness |
| `.scrollbar_min_thumb_length(px)` | Set the minimum thumb length |
| `.scrollbar_min_overscroll_length(Some(px))` | Set the minimum thumb length while overscrolling |
| `.scrollbar_main_axis_margin(px)` | Set the margin at both track ends |
| `.scrollbar_cross_axis_margin(px)` | Set the margin from the viewport edge |
| `.scrollbar_corner_radius(px)` | Set the thumb corner radius |
| `.scrollbar_padding(start, end)` | Set track padding at both ends |
| `.scrollbar_side(ScrollbarSide::Start \| End)` | Pin the track to the leading or trailing edge |
| `.scrollbar_colors(...)` | Override thumb and track colors |
| `.scrollbar_hover_color(...)` | Override the hovered thumb color |
| `.scrollbar_drag_color(...)` | Override the dragged thumb color |

`End` is the default side.

## Behaviour

Builder overlays use `RawScrollbar` defaults: `6 dp` thickness, `18 dp` minimum thumb, square corners. `ScrollbarVisibility::new` keeps Material-compatible `8/12 dp`, `48 dp`, stadium defaults. `new_raw` matches the raw defaults.

Fades run over `300 ms` after a `600 ms` idle hold. Without a visible track, hover color lerps over `200 ms`. With a visible track, it is painted at once. Reduced motion snaps transitions.

Bars are painted with local `ZIndex` inside the owning scroll view. Ancestor scroll clipping and sibling stacking order still apply.

In the demo, three side-by-side live scroll views compare the modes. **Auto (default)** uses `.show_scrollbar(true)`. **ThumbOnly** uses `.thumb_visibility(true)` and a custom thumb color.

**ThumbAndTrack** uses `.track_visibility(true)`, `8/12 px` thickness, `4 px` corner radius, and custom thumb and track colors. Auto's thumb fades in on scroll or hover. ThumbOnly and ThumbAndTrack keep the thumb pinned at rest.

## Accessibility

Role and value semantics come from the scroll root's AccessKit node. The overlay itself is decorative.

## Limitations

The bars are a foundation overlay, not Bevy's native `Scrollbar` widget. Corner radius must be set explicitly for non-square thumbs.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-scrollbarvisibility" title="ScrollbarVisibility interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-scrollbarvisibility)

## Try it

- Scroll or hover each of the three lists to compare how the scrollbar appears.
- Auto fades its thumb in and out. ThumbOnly shows a pinned thumb without a track. ThumbAndTrack shows a pinned thumb over a painted track.
- Drag a thumb to scroll the list.
- Watch the hover thickening and fade-out timing in the Auto panel after you stop scrolling.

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
