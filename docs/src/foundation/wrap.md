# Wrap

`Wrap` lays children out in runs along one axis, starting a new run when the next child does not fit, mirroring Flutter's `Wrap`. `Wrap::new()` defaults to horizontal flow (`Axis::Horizontal`) with start run alignment and start cross alignment, `0.0` child spacing, and `0.0` run spacing. Configure it with `.direction(Axis)` to switch between `Horizontal` and `Vertical`, `.spacing(px)` for the gap between children inside a run, `.run_spacing(px)` for the gap between runs, `.alignment(MainAxisAlignment)` for distribution inside a run, `.run_alignment(MainAxisAlignment)` for distributing runs, `.wrap_cross_alignment(WrapCrossAlignment)` for `Start`, `End`, or `Center`, or `.cross_alignment(CrossAxisAlignment)` when `Stretch` or `Baseline` is needed. `.text_direction(TextDirection)` and `.vertical_direction(VerticalDirection)` resolve at spawn: RTL or `Up` flips the relevant main or cross axis, using reverse direction or wrap-reverse.

A runtime marker lets `sync_wrap_runtime_system` stamp the incoming min/max interval onto the wrap without rewriting its width or height extents, and an explicitly sized axis releases those stamps. `Wrap` is eager and wraps every child, so large collections belong in a scroll or virtualized view.

Wrapping is visual only; keep chips and labels in a logical order in the entity tree. The demo puts six W0–W5 tiles in a `Wrap` with 8 px spacing and run spacing; click **Toggle wrap width** to narrow the container and watch the tiles reflow into more runs.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-wrap" title="Wrap interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-wrap)

## Try it

Click **Toggle wrap width** to switch the `Wrap` between 340 px and 200 px and watch the six W0–W5 tiles reflow into additional runs. Spacing and run spacing stay at 8 px, and direction and alignment are fixed in this demo.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

fn spawn_chips(mut commands: Commands) {
    Wrap::new()
        .w_px(260.0)
        .spacing(8.0)
        .run_spacing(8.0)
        .wrap_cross_alignment(WrapCrossAlignment::Center)
        .children((0..6).map(|i| {
            Container::new()
                .padding_xy(12.0, 6.0)
                .rounded(999.0)
                .bg(Color::srgb(0.24, 0.42, 0.68))
                .child(UiText::new(format!("Chip {i}")))
        }))
        .spawn_into(&mut commands, None);
}
```

## Related samples

- [OverflowBar](overflowbar.md)
- [Flex](flex.md)
