# ClipRect

`ClipRect` is the rectangular clip container. It mirrors Flutter's `ClipRect`. Use it for hard rectangular clipping of strips, image bands, or overflow.

## Usage

Create it with `ClipRect::new()`.

It creates a node with `Overflow::clip()` and the default `UiClipBehavior::HardEdge`.

Add children with `.child(...)`.

Style the box with `Styled` methods such as `.size_px(240.0, 44.0)` or `.w_px(...)`.

Calling `.clip_behavior(UiClipBehavior::None)` disables clipping and restores the default overflow so descendants can paint outside the bounds.

## Behaviour

- The builder stores the resolved overflow on the spawned node.
- It propagates its local opacity to children.
- It does not otherwise change child layout or shrink content.
- Use `ClipRect` for hard AABB clipping of strips, image bands, or scrolling-like overflow.
- The clipped node owns the rectangle.
- Children still lay out at their natural size and are cut at the box edges.
- In the demo, an over-wide row of colored tiles extends past the clip box.
- Toggle between `HardEdge` and `None` and cycle the clip-box width to see the tiles disappear or spill beyond the boundary.
- Theming is inherited from the clipped content because `ClipRect` paints no background or border of its own unless you add style.

## Limitations

- Bevy's UI scissor is axis-aligned, so `ClipRect` only performs rectangular clipping.
- It cannot clip to rounded corners or arbitrary shapes.
- Use `ClipRRect` or `ClipOval` for rounded outlines, with their documented scissor caveats.
- Clipped-away content remains in the layout tree and can still be picked or focused unless you remove it from interaction.
- Avoid relying on clipping to hide interactive controls.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-cliprect" title="ClipRect interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-cliprect)

## Try it

- Click Clip behavior to toggle between `HardEdge` and `None`.
- Reveal or cut the overflowing four-tile strip.
- Click Width to cycle the clip box through `180`, `240`, and `320 px`.
- The status line reports the behavior, width, `360 px` strip length, and how many pixels are clipped.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::{ClipRect, Container, IntoUiElement, ParentElement, Styled, UiClipBehavior};

fn spawn_clip(commands: &mut Commands, parent: Entity) {
    ClipRect::new()
        .clip_behavior(UiClipBehavior::HardEdge)
        .size_px(240.0, 44.0)
        .child(
            Container::new()
                .w_px(300.0)
                .h_px(44.0)
                .bg(Color::srgb(0.3, 0.5, 0.8)),
        )
        .spawn_into(commands, Some(parent));
}
```
