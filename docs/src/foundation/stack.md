# Stack

`Stack` overlaps children in a relative stacking context, equivalent to Flutter's `Stack`. Every direct child is laid out absolutely; children without explicit edge insets are positioned by `.alignment(Alignment)` or `.alignment_directional(AlignmentDirectional)`, defaulting to `AlignmentDirectional::TopStart`, while a `Positioned` child uses its own insets. `.fit(StackFit)` selects how non-positioned children are sized: `Loose` is the default, `Expand` stretches them to the stack, and `Passthrough` forwards incoming constraints. `.clip(bool)` controls clipping and defaults to `true`, matching Flutter's hard-edge clip; `.text_direction(TextDirection)` resolves directional alignment. Later children paint above earlier ones because paint order follows spawn order.

An auto-sized stack is measured at runtime from the largest non-positioned child, or from the parent's content extent when it only has positioned children; an explicit size always wins. `sync_stack_runtime_system` performs this measurement in `PostLayout`, so the size settles one layout pass after children change. Because stack order drives reading and assistive-technology order as well as painting, keep the logical order in spawn order and use `.pickable_ignore()` or an explicitly hidden semantic wrapper for decoration that should not intercept pointers.

In the demo, a full-size `Stack layer` tile sits under a `Positioned` badge; click **Move badge** to cycle the badge through three offsets within the stack.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-stack" title="Stack interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-stack)

## Try it

Click **Move badge** to cycle the positioned badge through three offsets over the full-size Stack layer tile. The stack size, `StackFit` (`Loose`), alignment, child order, and clipping are fixed in the demo.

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
