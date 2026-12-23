# Wrap

`Wrap` lays out children in runs along one axis and starts a new run when the next child does not fit. It mirrors Flutter's `Wrap`. Use it when chips or labels should flow into runs and reflow in a new container width.

## Usage

Create it with `Wrap::new()`. Add children with `.children(...)`, chain options, and spawn it with `spawn_into(...)`.

## Options

`Wrap::new()` defaults to horizontal flow with `Axis::Horizontal`. Run alignment and cross alignment start at the start. Child spacing and run spacing are both `0.0`.

| Method | Effect |
| --- | --- |
| `.direction(Axis)` | Switch between `Horizontal` and `Vertical` flow. |
| `.spacing(px)` | Set the gap between children inside a run. |
| `.run_spacing(px)` | Set the gap between runs. |
| `.alignment(MainAxisAlignment)` | Set the distribution of children inside a run. |
| `.run_alignment(MainAxisAlignment)` | Set the distribution of runs. |
| `.wrap_cross_alignment(WrapCrossAlignment)` | Align children in a run to `Start` (default), `End`, or `Center`. |
| `.cross_alignment(CrossAxisAlignment)` | Align children in a run when `Stretch` or `Baseline` is needed. |
| `.text_direction(TextDirection)` | Set the text direction. It resolves at spawn. |
| `.vertical_direction(VerticalDirection)` | Set the vertical direction. It resolves at spawn. |

## Behaviour

- Children flow in runs along the main axis. A new run starts when the next child does not fit.
- `.text_direction(...)` and `.vertical_direction(...)` resolve at spawn. `RTL` or `Up` flips the relevant main or cross axis. A flipped main axis uses a reverse direction. A flipped cross axis uses wrap-reverse.
- A runtime marker lets `sync_wrap_runtime_system` stamp the incoming min/max interval onto the wrap. It does not rewrite the wrap's width or height extents. An explicitly sized axis releases those stamps.
- Wrapping is visual only. Keep chips and labels in a logical order in the entity tree.

## Limitations

- `Wrap` is eager. It wraps every child.
- Large collections belong in a scroll or virtualized view.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-wrap" title="Wrap interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-wrap)

## Try it

1. Click **Toggle wrap width** to switch the `Wrap` between `340 px` and `200 px`.
2. Watch the six `W0`–`W5` tiles reflow into additional runs.

Spacing and run spacing stay at `8 px`. Direction and alignment are fixed in this demo.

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
