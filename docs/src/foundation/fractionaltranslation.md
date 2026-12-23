# FractionalTranslation

`FractionalTranslation` shifts its subtree by a fraction of its own size, mirroring Flutter's `FractionalTranslation`. Use it for overlays, swatches, and slide-like effects that move with the node's own size.

## Usage

Construct it with `FractionalTranslation::new(offset)`. Each `Vec2` component is a multiplier of the node's width or height. For example, `(0.25, 0.1)` moves the card right by a quarter of its width and down by ten percent of its height.

Compose children with `ParentElement` and style layout or paint through `Styled`.

## Behaviour

The layout box remains where normal flow placed it. The visual offset does not consume space or push siblings, so content may overlap neighbors or extend outside its parent.

The builder spawns an identity `UiTransform` with translation expressed as `Val::Percent(offset * 100.0)`. There is no `transformHitTests` toggle because hit-testing follows the transform, matching Flutter's default. Bevy picking uses the transformed geometry, so pointer targets follow the shifted tile.

The widget adds no paint or semantics and inherits theming from its children. It performs no implicit animation.

In the demo, click `Offset X` and `Offset Y` to slide the sample tile within a framed container. Its original outlined slot stays empty.

## Accessibility

Keep controls reachable and avoid moving focusable content fully off-screen.

## Limitations

Unlike `TransformBox`, it cannot scale or rotate. Unlike manual absolute positioning, it scales naturally with the node's own size.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-fractionaltranslation" title="FractionalTranslation interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-fractionaltranslation)

## Try it

1. Click `Offset X` to cycle -25%, 0%, +25%, and +50% of the tile's 120×80 size.
2. Click `Offset Y` to cycle -25%, 0%, +10%, and +35% of the tile's size.
3. Read the status line for both percentages and the resulting pixel offset.
4. Click `Reset`, or select 0% on both axes, to return the tile to its outlined layout slot.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::{
    Container, FractionalTranslation, IntoUiElement, ParentElement, Styled, UiText,
};

fn spawn_fractional(commands: &mut Commands, parent: Entity) {
    FractionalTranslation::new(Vec2::new(0.25, 0.1))
        .child(
            Container::new()
                .padding(12.0)
                .bg(Color::srgb(0.2, 0.4, 0.7))
                .child(UiText::new("Shifted by 25% / 10%")),
        )
        .spawn_into(commands, Some(parent));
}
```
