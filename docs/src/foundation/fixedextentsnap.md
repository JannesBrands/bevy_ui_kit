# FixedExtentSnap

`FixedExtentSnap` adds Flutter's `ListWheelScrollView` and `FixedExtentScrollPhysics` behaviour to a scroll view. Use it when scrolling must settle on one fixed-size item.

## Usage

Attach it with `ScrollView::fixed_extent_snap(...)`. Attach it with `VirtualListView::fixed_extent_snap(...)` instead. Or insert the component directly.

## Options

| Method | Effect |
| --- | --- |
| `FixedExtentSnap::new(px)` | Creates an unbounded snap. `total_count` is `None`. |
| `FixedExtentSnap::bounded(px, count)` | Limits the wheel to `count` items. |
| `.with_looping(true)` | Wraps representatives modulo the count. |
| `.with_initial_item` | Sets the initial item. |
| `.with_index_offset` | Sets the index offset. |
| `.with_enabled` | Toggles the policy. |
| `.with_total_count` | Sets the total count. |

## Behaviour

The snap lattice is `offset = (index - index_offset) * item_extent_px`.

On release, the natural landing is projected through the iOS friction simulation. The projection is rounded to the nearest item. A spring settles it. Or, an exact-landing friction flight settles it.
- Reduced motion snaps at once.
- The policy uses raw start-aligned pixel offsets. Centring the selected slot is the paint layer's job.
- A looping wheel paints normalized offsets through its finite spacer.
- When `FixedExtentSnap` and `PageSnap` sit on one view, the fixed-extent policy wins. Do not stack them.

Query the result with `selected_index`, `logical_index_for_offset`, `representative_index`, `offset_for_index`, `normalized_offset`, `fractional_index`, and `ballistic_target_offset`. Drive movement with `jump_to_item` or `animate_to_item` against `ScrollViewState`.

In the demo, `FixedExtentSnap::bounded(36.0, 20)` snaps a vertical list. The list has 20 rows of `36 px`. A scrollbar is visible. A wheel step or drag fling settles on the nearest `36 px` item. **Previous item** and **Next item** call `animate_to_item`. They move one item at a time, over `0.18 s` with `EaseOutCubic`. The target clamps to the scrollable range.

## Accessibility

The root exposes scroll actions. Individual slot labels are ordinary semantic children.

## Limitations

- Unbounded snapping alone does not virtualize items. `VirtualListView` can combine `looping()` and `index_offset()` with the snap policy.
- For a viewport showing several items, make the snap ring agree with the spacer range. Or pad the content.
- Invalid item extents make the policy inert.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-fixedextentsnap" title="FixedExtentSnap interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-fixedextentsnap)

## Try it

1. Drag, flick, or wheel-scroll the 20-item list. Watch it settle on the nearest `36 px` row when the motion ends.
2. Press **Previous item** and **Next item**. The list animates between adjacent items.
3. Keep pressing at either end. The target clamps at the scroll limit.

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
