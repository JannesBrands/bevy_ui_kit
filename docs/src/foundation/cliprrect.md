# ClipRRect

`ClipRRect` is the rounded-rectangle clip container mirroring Flutter's `ClipRRect`. Construct it with `ClipRRect::new(radius_px)`, which clamps the radius to a non-negative value, sets `border_radius` and `Overflow::clip()`, and defaults `clip_behavior` to `UiClipBehavior::HardEdge`. `.clip_behavior(UiClipBehavior::None)` removes clipping, while `.backdrop_color(color)` enables corner-cutout occluders. The node's own background and children are styled through `Styled` and `ParentElement`; the radius also drives the corner-cutout geometry.

Stock Bevy UI scissors are axis-aligned, so children clip to the rectangle rather than following the rounded arc. Supplying `backdrop_color`—the solid color painted behind the clip node, such as the parent card fill—spawns shader-backed corner quads that paint that color outside each rounded corner over content that bleeds into them. The occluders require the clip-corner render registration available under `UiFoundationPlugin`; without a renderer or backdrop color the node falls back to plain rectangular scissor behavior while its own background still rounds. In the demo, compare a rounded clip with a colored child extending past the corners with `HardEdge` and `None`, and switch to a backdrop color that matches the surface behind the clip node to see the corners cut cleanly. Alpha in the backdrop blends over underlying content, and hosts rebuild or respawn the clip when a theme change alters the backdrop. Like other clip containers, hidden portions stay in layout and picking.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-cliprrect" title="ClipRRect interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-cliprrect)

## Try it

Click Clip behavior to toggle between `HardEdge` and `None`, Radius to cycle 8, 16, and 28 px, and Backdrop to toggle the corner-cutout color (applied while clipping is enabled). The status line reports behavior, radius, and backdrop state, while the oversized blue child bleeds into the corners so the effect is visible.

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
