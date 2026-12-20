# TransformBox

`TransformBox` is the transform container mirroring Flutter's `Transform`. `TransformBox::new(translation, scale, rotation_rad)` takes a translation in logical pixels, a non-uniform `Vec2` scale, and a clockwise rotation in radians; `TransformBox::default()` is the identity (`Vec2::ZERO`, `Vec2::ONE`, `0.0`). Chainable setters `translate`, `scale`, and `rotate_rad` update individual components, and children are queued through `ParentElement` while `Styled` handles layout and paint. On spawn the builder inserts a Bevy `UiTransform` whose translation uses `Val::Px` values, preserving the supplied scale and `Rot2::radians(rotation_rad)` rotation.

Transforms are visual: the node's layout box and parent-relative position stay in place, so transformed children do not reflow siblings, while Bevy picking follows the transformed coordinates. In the demo, adjust translation, scale, and rotation controls to move, stretch, and spin the sample card over its surrounding layout. Because the transform applies to the whole subtree, hover, click, and focus targets move with the painted result; keep hit areas reachable when you push content far off-screen. `TransformBox` has no animation or reduced-motion handling of its own—drive the values from your own state or animation timer, and respect reduced-motion preferences. Theme the child content normally; the box adds no paint or semantics. For a fractional offset expressed relative to the node's own size, use `FractionalTranslation` instead.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-transformbox" title="TransformBox interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-transformbox)

## Try it

Click Translate to cycle (0, 0), (24, -16), (-32, 18), and (48, 28) px, Scale to cycle (1.00, 1.00), (1.25, 0.80), (0.75, 1.25), and (1.40, 1.40), and Rotate to cycle 0, 0.25, -0.35, and 0.70 rad; click Reset to return to identity. Watch the card's painted bounds move while its layout box and the "Sibling stays put" card keep their places, and read the transform status line.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::{Container, IntoUiElement, ParentElement, Styled, TransformBox, UiText};

fn spawn_transformed(commands: &mut Commands, parent: Entity) {
    TransformBox::new(Vec2::new(12.0, -8.0), Vec2::new(1.25, 1.0), 0.2)
        .child(
            Container::new()
                .padding(12.0)
                .bg(Color::srgb(0.35, 0.5, 0.85))
                .child(UiText::new("Transformed")),
        )
        .spawn_into(commands, Some(parent));
}
```
