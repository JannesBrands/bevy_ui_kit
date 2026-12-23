# ClipOval

`ClipOval` is the oval clip container. It mirrors Flutter's `ClipOval`. Use it as a frame for circular avatars or badges.

## Usage

Create it with `ClipOval::new()` (also available through `Default`).

It creates a node with `BorderRadius::MAX` and `Overflow::clip()`.

`clip_behavior` defaults to `UiClipBehavior::HardEdge`.

Use `.clip_behavior(UiClipBehavior::None)` to stop clipping.

Compose children with `ParentElement` plus layout or paint styling through `Styled`.

## Behaviour

- The node's own background is painted as an oval because of the maximum border radius.
- Bevy's UI scissor is axis-aligned, so child content is cut to the node's rectangular bounds while the node itself shows the rounded oval silhouette.
- For content that must be masked strictly to a circle, size children to fit inside the oval.
- Or combine this container with an image whose visible pixels already sit within the circle.
- In the demo, an oversized child with contrasting content overflows the oval.
- Toggling between `HardEdge` and `None` shows the bounds clipping versus unclipped overflow.
- Theming is inherited from the children.
- `ClipOval` adds no fill, border, or shadow unless you apply `Styled` values.

## Limitations

- There is no backdrop-color corner occluder variant on `ClipOval`.
- Use `ClipRRect` with a large radius and `backdrop_color` if you need a painted corner cut behind overflowing content.
- Clipped-away paint remains laid out and pickable unless you exclude or hide it.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-clipoval" title="ClipOval interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-clipoval)

## Try it

- Click Clip behavior to toggle between `HardEdge` and `None`.
- See the oversized child clipped at the oval container's bounds or spill out.
- Click Shape to switch between the `200×130` ellipse and the `140×140` circle.
- Click Child color to cycle blue, orange, and green.
- The status line reports clip behavior, shape/size, and child color.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::{ClipOval, Container, IntoUiElement, ParentElement, Styled};

fn spawn_oval(commands: &mut Commands, parent: Entity) {
    ClipOval::new()
        .size_px(120.0, 120.0)
        .bg(Color::srgb(0.18, 0.22, 0.30))
        .child(
            Container::new()
                .size_full()
                .bg(Color::srgb(0.95, 0.72, 0.30)),
        )
        .spawn_into(commands, Some(parent));
}
```
