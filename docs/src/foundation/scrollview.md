# ScrollView

`ScrollView` is the clipped, scrollable container builder of the foundation. Use it for a list, strip, or page that scrolls along one axis or both. The non-scrolling cross axis is clipped, so wide or tall content cannot blow out a flex parent.

## Usage

Choose the axis at spawn:

- `ScrollView::vertical()` scrolls vertically.
- `ScrollView::horizontal()` scrolls horizontally.
- `ScrollView::new(ScrollAxis::Both)` scrolls along both axes.

Add content with `.child(...)` and spawn the view into your parent. Extents measure automatically from layout. Pin them only when you need fixed sizes, with `.extents(viewport, content)`.

## Options

| Method | Effect |
| --- | --- |
| `.reverse(true)` | Reverses the scroll direction. |
| `.axis_direction(...)` | Sets the axis direction explicitly. |
| `.clip_behavior(ScrollClipBehavior::HardEdge)` | Clips content at the viewport edge. |
| `.clip_behavior(ScrollClipBehavior::None)` | Does not clip at the viewport edge. |
| `.show_scrollbar(true)` | Shows the scrollbar; the thumb starts hidden until scrolling or hover. |
| `.keyboard_dismiss_behavior(ScrollViewKeyboardDismissBehavior::OnDrag)` | Dismisses the keyboard when the content is dragged. |
| `.primary(true)` | Marks the view as a primary scroll target. |
| `.restoration_id("...")` | Gives the view a restoration identity. |
| `.controller("...")` | Attaches the view to a named scroll controller. |
| `.extents(viewport, content)` | Pins the viewport and content extents instead of measuring them. |
| `.offset(...)` | Sets the initial scroll offset. |
| `.anchor(...)` | Sets the initial anchor placement. |
| `.min_extent(...)` | Sets the minimum legal extent. |

## Behaviour

The non-scrolling cross axis gets a zero minimum size and clipping. Children mount under a `ScrollContentWrapper`, not directly on the root. This lets bouncing overscroll paint and hit-test past the edge, while `ScrollPosition` stays clamped.

Keyboard scrolling stays available even when `ScrollPhysics::NeverScrollable` blocks pointer input. Reversed axes mirror the painted placement. They do not change the pixel-offset convention.

The demo shows one pinned vertical viewport of `816 × 220 px` with `24` fixed-height rows and a built-in scrollbar. Its buttons send `ScrollTo`: **Jump to top**, **Animate to middle** to `408 px` over `0.35 s` with `EaseInOut`, and **Jump to bottom**.

## Accessibility

Each root is exposed as an AccessKit scroll node with scroll actions. Reduced motion snaps programmatic and fling animations instead of easing them.

## Limitations

- Roots intentionally omit Bevy's stock `ScrollArea`, because this crate owns wheel input.
- Content children live under `ScrollContentWrapper`, rather than directly under the root.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-scrollview" title="ScrollView interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-scrollview)

## Try it

- Scroll the `24`-row vertical list with the mouse wheel, a drag, the keyboard, or the scrollbar thumb.
- Press **Jump to top** and **Jump to bottom** to see instant jumps.
- Press **Animate to middle** to watch a `0.35 s` eased movement to the middle of the list.
- Drag or flick the content and release it to feel the boundary physics. Hover or scroll the edge to fade the scrollbar thumb in.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::*;

fn spawn_scroll(mut commands: Commands) {
    ScrollView::horizontal()
        .reverse(true)
        .clip_behavior(ScrollClipBehavior::HardEdge)
        .keyboard_dismiss_behavior(ScrollViewKeyboardDismissBehavior::OnDrag)
        .primary(true)
        .restoration_id("home-strip")
        .show_scrollbar(true)
        .w_full()
        .h_px(220.0)
        .child(SizedBox::new().w_px(900.0).h_full())
        .spawn_into(&mut commands, None);
}
```
