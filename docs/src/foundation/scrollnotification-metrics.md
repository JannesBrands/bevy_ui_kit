# ScrollNotification & Metrics

`ScrollNotification` reports scrolling activity and viewport metrics as one Bevy message. Use it to react to scroll start, scroll end, overscroll, and size changes. Every notification carries a metrics snapshot of the view at emit time.

## Usage

Listen with a Bevy `MessageReader<ScrollNotification>`. Filter each note with `note.entity()`, `note.metrics()`, `note.depth()`, and `note.user_initiated()`. Keep `depth == 0` to hear only your own top-level view.

`depth` counts the enclosing scroll roots. A top-level listener usually keeps `depth == 0`. The `user_initiated` flag is latched for the whole activity once set.

## Options

| Variant | Meaning |
| --- | --- |
| `Started` | Scrolling activity has started, by drag, fling, programmatic animation, jump, or wheel. |
| `Updated` | The offset changed; it carries `delta` and `offset`. |
| `Ended` | Scrolling has ended. |
| `Overscroll` | Movement went past the edge; it carries the rejected `amount` and the hit `velocity`. |
| `UserScroll` | The scroll direction changed; it carries a `ScrollDirection`. |
| `Metrics` | The viewport or content extent changed, without scrolling. |

Each notification carries a `ScrollMetricsSnapshot` with `pixels`, `min_extent`, `max_extent`, `viewport`, `axis_direction`, and `scale_factor`.

| Helper | Meaning |
| --- | --- |
| `extent_before` | Extent already scrolled past. |
| `extent_after` | Extent still ahead. |
| `extent_inside` | Extent inside the viewport. |
| `extent_total` | Total scrollable extent. |
| `at_edge` | Whether the view is at an edge. |
| `out_of_range` | Whether the offset is outside the legal range. |

## Behaviour

Direction follows Flutter naming. `ScrollDirection::Forward` means moving toward smaller offsets. `Reverse` moves toward larger offsets and the end of the content. Only user-driven motion emits non-idle direction changes.

The first sync pass establishes a baseline and emits no `Metrics`. Programmatic motion never marks `user_initiated`. The demo shows this with a `20`-row list, an event readout with counts for `Started`, `Updated`, `Ended`, `Overscroll`, `UserScroll`, and `Metrics`, and a metrics readout. That readout shows the last notification kind, pixel offset, max extent, `user_initiated`, and `depth`.

## Accessibility

Assistive technology sees the same extents. The scroll root exposes them through its AccessKit scroll properties, so a screen reader and a notification listener describe the same position.

## Limitations

- Nested views are reported by depth counts, not by a separate bubbling object hierarchy.
- Metrics are snapshots at emit time, not a retained history.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-scrollnotification-metrics" title="ScrollNotification & Metrics interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-scrollnotification-metrics)

## Try it

- Scroll the list with the wheel, a drag, or the keyboard. Watch the event readout update its last-notification line and its counts for `Started`, `Updated`, `UserScroll`, `Overscroll`, `Metrics`, and `Ended`.
- Press **Jump to 300 px**, then compare the pixel offset in the metrics readout.
- Press **Animate to end** for programmatic scrolling. Compare the pixel offset, the `0..=max` range, the viewport size, and the axis direction in the metrics readout.

## Minimal example

```rust
use bevy::ecs::message::MessageReader;
use bevy::prelude::*;
use bevy_ui_foundation::*;

fn log_scroll(mut reader: MessageReader<ScrollNotification>) {
    for note in reader.read() {
        if note.depth() == 0 {
            let metrics = note.metrics();
            info!(
                "{:?} pixels={:?} before={:?} after={:?}",
                note,
                metrics.pixels,
                metrics.extent_before(),
                metrics.extent_after()
            );
        }
    }
}
```
