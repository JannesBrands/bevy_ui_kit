# AspectRatio

`AspectRatio` constrains its children to a width-over-height ratio and mirrors Flutter's `AspectRatio`. Construct it with `AspectRatio::new(ratio)`, where the ratio is width divided by height; the type default is `1.0`. The ratio is asserted finite and positive in debug builds, and non-positive or non-finite values disable the constraint rather than producing invalid layout. Children are laid out tight against the computed box, so an auto-sized child fills to `100%` while an explicit child size loses against the ratio-constrained size.

When both axes are left auto, the runtime `AspectRatioNode` marker lets `sync_sizing_boxes_system` apply Flutter's `_applyAspectRatio` iteration to the reconstructed incoming interval: it chooses the largest allowed width first (or the height when width is unbounded), then respects maxima and minima in order, and writes pixel extents. Tight incoming constraints return the smallest allowed size, and a doubly unbounded interval releases the box back to layout fallback because no size can be derived. An explicitly sized axis keeps the engine's built-in ratio behavior instead. Because this is a `PostLayout` runtime pass, the fitted size settles one layout pass after a resize or parent change.

`AspectRatio` shapes the box only; it does not letterbox or scale content inside it — use `FittedBox` for that. In the demo, click **Cycle ratio** to cycle the `AspectRatio` box through 2:1, 1:1, and 1:2 inside a fixed 280×112 centered frame.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-aspectratio" title="AspectRatio interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-aspectratio)

## Try it

Click **Cycle ratio** to cycle the width-over-height ratio through 2.0, 1.0, and 0.5 and watch the centered AspectRatio box reshape inside its fixed 280×112 parent while its caption updates from `2 : 1` to `1 : 1` and `1 : 2`. The demo has no ratio slider or parent-resize control.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

fn spawn_aspect_ratio(mut commands: Commands) {
    Container::new()
        .size_px(240.0, 160.0)
        .rounded(12.0)
        .bg(Color::srgb(0.16, 0.19, 0.26))
        .child(
            AspectRatio::new(16.0 / 9.0).child(
                Container::new()
                    .w_full()
                    .h_full()
                    .rounded(8.0)
                    .bg(Color::srgb(0.34, 0.40, 0.78))
                    .child(UiText::new("16:9")),
            ),
        )
        .spawn_into(&mut commands, None);
}
```

## Related samples

- [FractionallySizedBox](fractionallysizedbox.md)
- [FittedBox](fittedbox.md)
