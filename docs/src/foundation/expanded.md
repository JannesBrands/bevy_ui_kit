# Expanded

`Expanded` is a tight flex child that grows by a configurable factor and claims its share of the parent's main axis. `Expanded::new()` uses flex factor `1.0`, `Expanded::with_flex(factor)` sets an initial factor, and `.flex(factor)` adjusts it. By default it grows from a zero flex basis and records `FlexChildKind::Expanded`; `sync_flex_runtime_system` then fills the child root to `100%` of the allocated main axis in `PostLayout`, leaving the cross axis alone. A factor of `0.0` is legal and makes the wrapper inflexible: it spawns as an ordinary container with `flex_basis: auto` and no flex-child marker, matching Flutter's `Flexible.flex` rule. Negative or non-finite factors assert in debug builds and clamp to zero in release.

Use `Expanded` inside `Row`, `Column`, or `Flex` to let panels share leftover space, often alongside fixed-size children, `Spacer`, or `Flexible`. The allocation is proportional to each child's flex factor; sibling spacing and padding are subtracted before the remaining space is divided. On a known flex main axis a tight fit overrides an explicit main-axis child size, while the cross axis is still governed by the parent's cross-axis alignment. On a known axis the runtime write settles one layout pass after a resize; without a flex parent the fallback fills auto axes.

`Expanded` is layout-only and adds no semantics of its own. Keep logical reading order in child spawn order even when factors produce asymmetric widths.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-expanded" title="Expanded interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-expanded)

## Try it

Click **Cycle flex weights** to move the three numbered panels through the 1:1:1, 3:1:1, and 1:2:1 layouts and back to 1:1:1 on the next click. Spacing stays at 8 px; the demo has no sliders or add/remove controls.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

fn spawn_expanded_row(mut commands: Commands) {
    Row::new()
        .spacing(8.0)
        .padding(12.0)
        .child(
            Expanded::with_flex(2.0).child(
                Container::new()
                    .h_px(56.0)
                    .rounded(8.0)
                    .bg(Color::srgb(0.26, 0.45, 0.86)),
            ),
        )
        .child(
            Expanded::new().child(
                Container::new()
                    .h_px(56.0)
                    .rounded(8.0)
                    .bg(Color::srgb(0.85, 0.55, 0.20)),
            ),
        )
        .spawn_into(&mut commands, None);
}
```

## Related samples

- [Flexible](flexible.md)
- [Row](row.md)
