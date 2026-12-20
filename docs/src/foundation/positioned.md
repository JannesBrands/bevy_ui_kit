# Positioned

`Positioned` is the absolutely positioned child container for a `Stack`, mirroring Flutter's `Positioned` and `PositionedDirectional`. It starts with `Positioned::new()`, or from a rectangle via `Positioned::from_rect(Rect)`. Place it with `.top(Val)`, `.right(Val)`, `.bottom(Val)`, `.left(Val)`, direction-aware `.start(Val)` and `.end(Val)`, and explicit `.width(Val)`/`.height(Val)`; `Val::Auto` leaves an edge unset, while `.fill()` pins all four edges to zero so the child spans the stack. `.text_direction(TextDirection)` resolves `start`/`end` at spawn, with an ambient `Directionality` as fallback and left-to-right as the final default.

Per axis, set at most two of the leading edge, trailing edge, and explicit size. The implementation debug-asserts this rule; if both edges are set anyway, the edges win and the explicit width or height is discarded, while a single edge keeps the requested size. A `Positioned` is classified as positioned only when an inset or surviving size exists — a naked `Positioned::new()` behaves like an ordinary stack-aligned child and contributes to the stack's measured size.

Positioning changes only layout, not reading order; assistive technology and picking still follow the entity tree, so overlapping badges should not obscure interactive controls. In the demo, a `Pinned` tile starts at the left/top edges beside a `Corner` tile fixed at the right/bottom; click **Flip pinned edge** to swap the pinned tile between the left and right edges.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-positioned" title="Positioned interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-positioned)

## Try it

Click **Flip pinned edge** to alternate the `Pinned` tile between the top-left and top-right corners while the `Corner` tile stays anchored at bottom-right. The demo has no sliders, resizing, edge-conflict, or RTL controls.

## Minimal example

```rust
use bevy::prelude::*;
use bevy::ui::Val;
use bevy_ui_foundation::prelude::*;

fn spawn_badge(mut commands: Commands) {
    Stack::new()
        .w_px(240.0)
        .h_px(140.0)
        .child(
            Container::new()
                .size_full()
                .rounded(12.0)
                .bg(Color::srgb(0.18, 0.22, 0.30)),
        )
        .child(
            Positioned::new()
                .top(Val::Px(8.0))
                .right(Val::Px(8.0))
                .width(Val::Px(48.0))
                .height(Val::Px(24.0))
                .child(
                    Container::new()
                        .size_full()
                        .rounded(12.0)
                        .bg(Color::srgb(0.86, 0.32, 0.32)),
                ),
        )
        .spawn_into(&mut commands, None);
}
```

## Related samples

- [Stack](stack.md)
- [Align](align.md)
