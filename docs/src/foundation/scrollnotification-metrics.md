# ScrollNotification & Metrics

`ScrollNotification` collapses Flutter's scroll notification family into one ECS message enum. Variants are `Started`, `Updated` (carrying `delta` and `offset`), `Ended`, `Overscroll` (carrying the rejected or past-edge `amount` and hit `velocity`), `UserScroll` (carrying `ScrollDirection`), and `Metrics` for viewport or content-extent changes without scrolling. Every notification carries a `ScrollMetricsSnapshot` with `pixels`, `min_extent`, `max_extent`, `viewport`, `axis_direction`, and `scale_factor`, plus helpers such as `extent_before`, `extent_after`, `extent_inside`, `extent_total`, `at_edge`, and `out_of_range`.

Listen with a Bevy `MessageReader<ScrollNotification>` and filter through `note.entity()`, `note.metrics()`, `note.depth()`, and `note.user_initiated()`. `depth` counts enclosing scroll roots, so a top-level listener can keep `depth == 0` for its own view. `user_initiated` is latched for the whole activity. Direction follows Flutter's naming: `ScrollDirection::Forward` means moving toward smaller offsets, while `Reverse` moves toward larger offsets and the end of the content. Only user-driven motion emits non-idle direction changes; the first sync pass establishes a baseline and emits no `Metrics`.

The demo pairs a 20-row scrolling list with two live text readouts. The event readout shows the last `ScrollNotification` (kind, pixel offset, max extent, `user_initiated`, and `depth`) alongside running counts for `Started`, `Updated`, `Ended`, `Overscroll`, `UserScroll`, and `Metrics`; the metrics readout reports the current pixel offset, 0..=max range, viewport size, and axis direction. Accessibility consumers see the same extents through the root's AccessKit scroll properties. Known limitations: nested views are reported by depth counts rather than a separate bubbling object hierarchy, programmatic motion never marks `user_initiated`, and metrics are snapshots at emit time rather than a retained history.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-scrollnotification-metrics" title="ScrollNotification & Metrics interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-scrollnotification-metrics)

## Try it

Scroll the list with the wheel, drag, or keyboard and watch the event readout update its last-notification line and variant counts, including `Started`, `Updated`, `UserScroll`, `Overscroll`, `Metrics`, and `Ended`. Press **Jump to 300 px** and **Animate to end** to trigger programmatic scrolling and compare the changing pixel offset, max range, viewport, and axis values in the metrics readout.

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
