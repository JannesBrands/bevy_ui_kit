# AspectRatio

`AspectRatio` constrains its children to a width-over-height ratio. It mirrors Flutter's `AspectRatio`. Use it when children must keep a fixed shape.

## Usage

Construct it with `AspectRatio::new(ratio)`.

The ratio is width divided by height.

The type default is `1.0`.

Children are laid out tight against the computed box.

An auto-sized child fills to `100%`.

An explicit child size loses against the ratio-constrained size.

## Behaviour

- The ratio is asserted finite and positive in debug builds.
- Non-positive or non-finite values disable the constraint rather than producing invalid layout.
- When both axes are left auto, the runtime `AspectRatioNode` marker lets `sync_sizing_boxes_system` apply Flutter's `_applyAspectRatio` iteration to the reconstructed incoming interval.
- It chooses the largest allowed width first (or the height when width is unbounded).
- It then respects maxima and minima in order.
- It writes pixel extents.
- Tight incoming constraints return the smallest allowed size.
- A doubly unbounded interval releases the box back to layout fallback because no size can be derived.
- An explicitly sized axis keeps the engine's built-in ratio behavior instead.
- This is a `PostLayout` runtime pass.
- The fitted size settles one layout pass after a resize or parent change.
- `AspectRatio` shapes the box only.
- It does not letterbox or scale content inside it — use `FittedBox` for that.
- In the demo, click **Cycle ratio** to cycle the `AspectRatio` box through `2:1`, `1:1`, and `1:2` inside a fixed `280×112` centered frame.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-aspectratio" title="AspectRatio interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-aspectratio)

## Try it

Click **Cycle ratio** to cycle the width-over-height ratio through `2.0`, `1.0`, and `0.5`.

Watch the centered `AspectRatio` box reshape inside its fixed `280×112` parent while its caption updates from `2 : 1` to `1 : 1` and `1 : 2`.

The demo has no ratio slider or parent-resize control.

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
