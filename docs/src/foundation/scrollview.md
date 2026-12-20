# ScrollView

`ScrollView` is the foundation's clipped, scrollable container builder. Choose its axis with `ScrollView::vertical()`, `ScrollView::horizontal()`, or `ScrollView::new(ScrollAxis::Both)`; the non-scrolling cross axis gets a zero minimum size and clipping so wide or tall content cannot blow out a flex parent. Children are mounted under a `ScrollContentWrapper` rather than directly on the root, which lets bouncing overscroll paint and hit-test past the edge while `ScrollPosition` stays clamped.

Builder options cover `.reverse(true)` or `.axis_direction(...)`, `.clip_behavior(ScrollClipBehavior::HardEdge | None)`, `.show_scrollbar(true)` (the thumb starts hidden until scrolling or hover), `.keyboard_dismiss_behavior(ScrollViewKeyboardDismissBehavior::OnDrag)`, `.primary(true)`, `.restoration_id("...")`, and `.controller("...")`. Extents measure automatically from layout unless pinned with `.extents(viewport, content)`; `.offset(...)`, `.anchor(...)`, and `.min_extent(...)` set initial placement and the legal range. Keyboard scrolling stays available even when `ScrollPhysics::NeverScrollable` blocks pointer input.

The demo shows one pinned vertical viewport (816 × 220 px) with 24 fixed-height rows, a built-in scrollbar, and three buttons that send `ScrollTo`: **Jump to top**, **Animate to middle** (to 408 px over 0.35 s with `EaseInOut`), and **Jump to bottom**. Each root is exposed as an AccessKit scroll node with scroll actions, and reduced motion snaps programmatic and fling animations. Two limitations matter: roots intentionally omit Bevy's stock `ScrollArea` because this crate owns wheel input, and content children live under `ScrollContentWrapper` rather than directly under the root. Reversed axes mirror painted placement instead of changing the pixel-offset convention.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-scrollview" title="ScrollView interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-scrollview)

## Try it

Scroll the 24-row vertical list with the mouse wheel, a drag, the keyboard, or the scrollbar thumb. Press **Jump to top** and **Jump to bottom** to see instant jumps, then press **Animate to middle** to watch a 0.35 s eased movement to the middle of the list. Drag or flick the content and release it to feel the boundary physics, and hover or scroll the edge to fade the scrollbar thumb in.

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
