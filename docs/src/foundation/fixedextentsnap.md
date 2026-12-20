# FixedExtentSnap

`FixedExtentSnap` adds Flutter's `ListWheelScrollView` / `FixedExtentScrollPhysics` behavior to a scroll view. The snap lattice is `offset = (index - index_offset) * item_extent_px`: on release the natural landing is projected through the iOS friction simulation, rounded to the nearest item, and settled by a spring or exact-landing friction flight. Attach it with `ScrollView::fixed_extent_snap(...)` or `VirtualListView::fixed_extent_snap(...)`, or insert the component directly. `FixedExtentSnap::new(px)` is unbounded (`total_count: None`); `FixedExtentSnap::bounded(px, count)` limits the wheel; `.with_looping(true)` wraps representatives modulo the count, while `.with_initial_item`, `.with_index_offset`, `.with_enabled`, and `.with_total_count` configure placement and toggling.

Query results with `selected_index`, `logical_index_for_offset`, `representative_index`, `offset_for_index`, `normalized_offset`, `fractional_index`, and `ballistic_target_offset`, or drive movement with `jump_to_item` / `animate_to_item` against `ScrollViewState`. When both `FixedExtentSnap` and `PageSnap` sit on one view, the fixed-extent policy wins; do not stack them. Reduced motion snaps immediately. Because the policy works on raw start-aligned pixel offsets, centering the selected slot is the paint layer's responsibility, and a looping wheel paints normalized offsets through its finite spacer.

The demo is a bounded `FixedExtentSnap::bounded(36.0, 20)` vertical list of 20 thirty-six-pixel rows with a visible scrollbar. Releasing a wheel step or drag fling projects the motion and settles on the nearest 36 px item, while **Previous item** and **Next item** call `animate_to_item` to move one item at a time (0.18 s, `EaseOutCubic`), clamped to the scrollable range. Root accessibility exposes scroll actions; individual slot labels are ordinary semantic children. Known limitations: unbounded snapping alone does not virtualize items, but `VirtualListView` can combine `looping()` and `index_offset()` with the snap policy; for a viewport showing several items, make the snap ring agree with the spacer range or pad the content. Invalid item extents make the policy inert.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-fixedextentsnap" title="FixedExtentSnap interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-fixedextentsnap)

## Try it

Drag, flick, or wheel-scroll the 20-item list and watch it settle on the nearest 36 px row when the motion ends. Press **Previous item** and **Next item** to animate between adjacent items, and keep pressing at either end to see the target clamp at the scroll limit.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::*;

fn spawn_wheel(mut commands: Commands) {
    let snap = FixedExtentSnap::bounded(44.0, 12)
        .with_looping(true)
        .with_initial_item(5);

    VirtualListView::new(12, 44.0, 44.0, |index, commands, parent| {
        let row = Container::new()
            .w_full()
            .h_px(44.0)
            .spawn_into(commands, Some(parent));
        UiText::new(format!("Slot {index}"))
            .spawn_into(commands, Some(row));
        row
    })
    .w_px(260.0)
    .h_px(44.0)
    .fixed_extent_snap(snap)
    .spawn_into(&mut commands, None);
}
```
