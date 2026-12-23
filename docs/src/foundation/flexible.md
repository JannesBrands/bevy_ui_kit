# Flexible

`Flexible` is a configurable flex child. It grows by a factor. It chooses how tightly it occupies its share of the main axis. Use it when content may stay smaller than the share.

## Usage

| Method | Effect |
| --- | --- |
| `Flexible::new(factor)` | Uses the default fit, `FlexFit::Loose`. |
| `Flexible::with_fit(factor, fit)` | Selects a fit explicitly. |
| `.fit(fit)` | Changes the fit. |

## Behaviour

A loose child may be smaller than the space offered to it. `sync_flex_runtime_system` caps its still-auto main-axis maximum at the available share. It shrink-wraps the wrapper if the wrapper grew past its content. The child keeps its natural size when that fits.

`FlexFit::Tight` uses a zero basis. It fills the allocated main axis. This is the behaviour of `Expanded`. `Expanded` always claims its share. `Flexible` gives the share as an upper bound. It lets content stay smaller.
- Explicit child sizes and maximums win in loose mode.
- A tight fit on a known flex main axis overrides an explicit main-axis child size.
- Runtime tightening settles one layout pass after a resize.
- A factor of `0.0` is legal. The wrapper becomes inflexible, with an `auto` basis and no flex-child marker, as with `Expanded`.
- Negative or non-finite factors assert in debug builds. They clamp to zero.
- `Flexible` children are purely layout wrappers. They add no semantics.

In the demo, a loose `Flexible` tile and a tight `Flexible` child sit side by side. Click **Widen loose child** to toggle the loose tile between `60 px` and `240 px`. The tight child continues to fill its share.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-flexible" title="Flexible interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-flexible)

## Try it

1. Click **Widen loose child**. The loose tile's width toggles between `60 px` and `240 px`.
2. Watch the loose child shrink-wrap or claim more space. The tight child keeps filling its share.

The demo keeps both fits and flex factors fixed. There are no fit, content-length, or factor controls.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

fn spawn_flexible_row(mut commands: Commands) {
    Row::new()
        .spacing(8.0)
        .child(UiText::new("Label"))
        .child(
            Flexible::with_fit(1.0, FlexFit::Loose).child(
                Container::new()
                    .w_px(40.0)
                    .h_px(40.0)
                    .rounded(8.0)
                    .bg(Color::srgb(0.30, 0.62, 0.48)),
            ),
        )
        .spawn_into(&mut commands, None);
}
```

## Related samples

- [Expanded](expanded.md)
- [Flex](flex.md)
