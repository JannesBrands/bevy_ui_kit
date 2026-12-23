# Expanded

`Expanded` is a tight flex child. It grows by a configurable factor. It claims its share of the parent's main axis. Use it to let panels share leftover space.

## Usage

Use `Expanded` inside `Row`, `Column`, or `Flex`. It often sits alongside fixed-size children, `Spacer`, or `Flexible`.

| Method | Effect |
| --- | --- |
| `Expanded::new()` | Uses flex factor `1.0`. |
| `Expanded::with_flex(factor)` | Sets an initial factor. |
| `.flex(factor)` | Adjusts the factor. |

## Behaviour

By default it grows from a zero flex basis. It records `FlexChildKind::Expanded`. `sync_flex_runtime_system` fills the child root to `100%` of the allocated main axis in `PostLayout`. It leaves the cross axis alone.

Allocation is proportional to each child's flex factor. Sibling spacing and padding are subtracted first. The remaining space is then divided.

On a known flex main axis, a tight fit overrides an explicit main-axis child size. The cross axis still follows the parent's cross-axis alignment. On a known axis, the runtime write settles one layout pass after a resize. Without a flex parent, the fallback fills auto axes.
- A factor of `0.0` is legal. The wrapper becomes inflexible. It spawns as an ordinary container with `flex_basis: auto` and no flex-child marker. This matches Flutter's `Flexible.flex` rule.
- `Expanded::with_flex` asserts on negative or non-finite factors in debug builds. They clamp to zero in release. The `.flex()` setter has no debug assertion. It only clamps to zero.
- `Expanded` is layout-only. It adds no semantics of its own. Keep logical reading order in child spawn order, even when factors produce asymmetric widths.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-expanded" title="Expanded interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-expanded)

## Try it

1. Click **Cycle flex weights**. The three numbered panels move to `3:1:1`.
2. Click again for `1:2:1`.
3. Click again to return to `1:1:1`.

Spacing stays at `8 px`. The demo has no sliders. It has no add/remove controls.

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
