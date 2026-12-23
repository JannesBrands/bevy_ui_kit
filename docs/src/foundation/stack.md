# Stack

`Stack` overlaps children in a relative stacking context, equivalent to Flutter's `Stack`. Use it when widgets must layer on top of each other, such as a badge over a tile.

## Usage

Every direct child is laid out absolutely. Children without explicit edge insets are positioned by `.alignment(Alignment)` or `.alignment_directional(AlignmentDirectional)`. The default is `AlignmentDirectional::TopStart`. A `Positioned` child uses its own insets.

Later children paint above earlier ones. Paint order follows spawn order.

## Options

| Method | Effect |
| --- | --- |
| `.alignment(Alignment)` | Position non-positioned children. |
| `.alignment_directional(AlignmentDirectional)` | Position non-positioned children directionally. |
| `.fit(StackFit)` | Size non-positioned children. See below. |
| `.clip(bool)` | Control clipping. Defaults to `true`. |
| `.text_direction(TextDirection)` | Resolve directional alignment. |

`.fit(StackFit)` selects how non-positioned children are sized:

- `Loose` is the default.
- `Expand` stretches them to the stack.
- `Passthrough` forwards incoming constraints.

`.clip(true)` matches Flutter's hard-edge clip.

## Behaviour

An auto-sized stack is measured at runtime. It takes the largest non-positioned child. If it only has positioned children, it takes the parent's content extent. An explicit size always wins.

`sync_stack_runtime_system` performs this measurement in `PostLayout`. So the size settles one layout pass after children change.

In the demo, a full-size `Stack layer` tile sits under a `Positioned` badge. Click **Move badge** to cycle the badge through three offsets within the stack.

## Accessibility

Stack order drives reading and assistive-technology order as well as painting. Keep the logical order in spawn order. Use `.pickable_ignore()` or an explicitly hidden semantic wrapper for decoration that should not intercept pointers.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-stack" title="Stack interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-stack)

## Try it

1. Click **Move badge**. The positioned badge cycles through three offsets over the full-size `Stack layer` tile.
2. Note what is fixed. The stack size, `StackFit` (`Loose`), alignment, child order, and clipping do not change in the demo.

## Minimal example

```rust
use bevy::prelude::*;
use bevy::ui::Val;
use bevy_ui_foundation::prelude::*;

fn spawn_stack(mut commands: Commands) {
    Stack::new()
        .w_px(220.0)
        .h_px(140.0)
        .fit(StackFit::Expand)
        .alignment(Alignment::Center)
        .child(
            Container::new()
                .size_full()
                .rounded(12.0)
                .bg(Color::srgb(0.18, 0.22, 0.30)),
        )
        .child(
            Positioned::new()
                .top(Val::Px(10.0))
                .right(Val::Px(10.0))
                .child(
                    Container::new()
                        .size_px(36.0, 20.0)
                        .rounded(10.0)
                        .bg(Color::srgb(0.86, 0.32, 0.32)),
                ),
        )
        .spawn_into(&mut commands, None);
}
```

## Related samples

- [Positioned](positioned.md)
- [IndexedStack](indexedstack.md)
