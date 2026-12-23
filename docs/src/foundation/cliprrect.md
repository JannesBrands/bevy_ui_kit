# ClipRRect

`ClipRRect` is the rounded-rectangle clip container. It mirrors Flutter's `ClipRRect`. Use it to clip content to a rounded rectangle.

## Usage

Construct it with `ClipRRect::new(radius_px)`.

It clamps the radius to a non-negative value.

It sets `border_radius` and `Overflow::clip()`.

`clip_behavior` defaults to `UiClipBehavior::HardEdge`.

Style the node's own background and children through `Styled` and `ParentElement`.

## Options

| Method | Effect |
|---|---|
| `.clip_behavior(UiClipBehavior::None)` | Remove clipping |
| `.backdrop_color(color)` | Enable corner-cutout occluders |

## Behaviour

- The radius also drives the corner-cutout geometry.
- Stock Bevy UI scissors are axis-aligned, so children clip to the rectangle rather than following the rounded arc.
- Supplying `backdrop_color` spawns shader-backed corner quads.
- The `backdrop_color` is the solid color painted behind the clip node, such as the parent card fill.
- The quads paint that color outside each rounded corner over content that bleeds into them.
- The occluders require the clip-corner render registration available under `UiFoundationPlugin`.
- Alpha in the backdrop blends over underlying content.
- Hosts rebuild or respawn the clip when a theme change alters the backdrop.
- In the demo, compare a rounded clip with a colored child extending past the corners with `HardEdge` and `None`.
- Switch to a backdrop color that matches the surface behind the clip node to see the corners cut cleanly.

## Limitations

- Without a renderer or backdrop color the node falls back to plain rectangular scissor behavior while its own background still rounds.
- Like other clip containers, hidden portions stay in layout and picking.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-cliprrect" title="ClipRRect interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-cliprrect)

## Try it

- Click Clip behavior to toggle between `HardEdge` and `None`.
- Click Radius to cycle `8`, `16`, and `28 px`.
- Click Backdrop to toggle the corner-cutout color (applied while clipping is enabled).
- The status line reports behavior, radius, and backdrop state.
- The oversized blue child bleeds into the corners so the effect is visible.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::{ClipRRect, Container, IntoUiElement, ParentElement, Styled};

fn spawn_rounded_clip(commands: &mut Commands, parent: Entity) {
    ClipRRect::new(16.0)
        .backdrop_color(Color::srgb(0.12, 0.13, 0.16))
        .size_px(160.0, 96.0)
        .child(
            Container::new()
                .size_full()
                .bg(Color::srgb(0.85, 0.55, 0.25)),
        )
        .spawn_into(commands, Some(parent));
}
```
