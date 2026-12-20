# Flexible

`Flexible` is a configurable flex child that grows by a factor and chooses how tightly it occupies its share of the main axis. `Flexible::new(factor)` uses the default `FlexFit::Loose`, `Flexible::with_fit(factor, fit)` selects a fit explicitly, and `.fit(fit)` changes it. A loose child may be smaller than the space offered to it: `sync_flex_runtime_system` caps its still-auto main-axis maximum at the available share and shrink-wraps the wrapper if it grew past its content, so the child keeps its natural size when that fits. `FlexFit::Tight` instead uses a zero basis and fills the allocated main axis, which is the behavior of `Expanded`. Like `Expanded`, a factor of `0.0` is legal and makes the wrapper inflexible with an `auto` basis and no flex-child marker; negative or non-finite factors assert in debug builds and clamp to zero.

The practical difference is who decides the final size: `Expanded` always claims its share, while `Flexible` gives the share as an upper bound and lets content stay smaller. Explicit child sizes and maximums win in loose mode, whereas a tight fit on a known flex main axis overrides an explicit main-axis child size. Runtime tightening settles one layout pass after a resize.

Flexible children are purely layout wrappers with no added semantics. In the demo, a loose `Flexible` tile and a tight `Flexible` child sit side by side; click **Widen loose child** to toggle the loose tile between 60 px and 240 px while the tight child continues to fill its share.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-flexible" title="Flexible interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-flexible)

## Try it

Click **Widen loose child** to toggle the loose tile's width between 60 px and 240 px and watch how the loose child shrink-wraps or claims more space while the tight child keeps filling its share. The demo keeps both fits and flex factors fixed, so there are no fit, content-length, or factor controls.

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
