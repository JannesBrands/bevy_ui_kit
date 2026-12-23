# Positioned

`Positioned` is the absolutely positioned child container for a `Stack`, mirroring Flutter's `Positioned` and `PositionedDirectional`. Use it to pin a child to edges or to an explicit size inside a stack.

## Usage

Start with `Positioned::new()`, or with `Positioned::from_rect(Rect)` for a rectangle. Add children as usual, then place the container in a `Stack`.

`Val::Auto` leaves an edge unset. Use `.fill()` to pin all four edges to zero, so the child spans the stack.

## Options

| Method | Effect |
| --- | --- |
| `.top(Val)` / `.right(Val)` / `.bottom(Val)` / `.left(Val)` | Set a physical edge |
| `.start(Val)` / `.end(Val)` | Set a direction-aware edge |
| `.width(Val)` / `.height(Val)` | Set an explicit size |
| `.fill()` | Pin all four edges to zero |
| `.text_direction(TextDirection)` | Resolve `start`/`end` with this direction at spawn |

`.text_direction(TextDirection)` resolves `start` and `end` at spawn. The ambient `Directionality` is the fallback, and left-to-right is the final default.

## Behaviour

### Per-axis rule

Per axis, set at most two of the leading edge, trailing edge, and explicit size. The implementation debug-asserts this rule.

If both edges are set anyway, the edges win and the explicit width or height is discarded. A single edge keeps the requested size.

### Positioned classification

A `Positioned` counts as positioned only when an inset or a surviving size exists. A naked `Positioned::new()` behaves like an ordinary stack-aligned child. It contributes to the stack's measured size.

### Demo

A `Pinned` tile starts at the left/top edges beside a `Corner` tile fixed at the right/bottom. Click **Flip pinned edge** to swap the pinned tile between the left and right edges.

## Accessibility

Positioning changes only layout, not reading order. Assistive technology and picking still follow the entity tree. Do not let overlapping badges obscure interactive controls.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-positioned" title="Positioned interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-positioned)

## Try it

- Click **Flip pinned edge** to alternate the `Pinned` tile between the top-left and top-right corners. The `Corner` tile stays anchored at bottom-right.
- The demo has no sliders, resizing, edge-conflict, or RTL controls.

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
