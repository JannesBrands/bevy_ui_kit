# Md3CommonButton

`Md3CommonButton` is the labelled Material Design 3 action button. Build one with `Md3CommonButton::new("Save")` and choose its emphasis with `.variant(Md3ButtonVariant::…)`: `Filled` is the default, with `Elevated`, `Tonal`, `Outlined`, and `Text` providing progressively lower emphasis. `.size(Md3ButtonSize::…)` selects one of the expressive tiers from `Xs` through `Xl`, while `Baseline` is the default 40 dp Material baseline. `.shape(Md3ButtonShape::Round)` or `Square` picks the corner treatment, and `.minimum_height_dp` overrides the painted height inside the 48 dp tap footprint.

Add a leading or trailing glyph with `.icon(Md3IconId)` and `.icon_alignment(Md3IconAlignment::Start | End)`, or mark the button as a toggle with `.toggle(bool)` or `.selected(bool)`. `.disabled(true)` dims and blocks activation, `.tooltip("…")` attaches a hover/long-press hint, and `.spawn(commands, parent, theme)` performs the three-layer wiring (headless `Button` footprint, theme bindings, and ripple/shape-morph state). Toggle buttons flip on `Activate` and emit `Md3Toggled`; ordinary buttons emit the stock `Activate` event. Keyboard focus and outlined-border focus swaps are handled for you.

Geometry and colours snapshot the `Md3Theme` at spawn; runtime mutations to the `CommonButton` spec repaint the mirrors, but geometry fields are not relaid out. The demo lists every variant, the XS–XL size row, round and square shapes with start/end icons, toggle buttons, and disabled examples, and reports activations in the status pill.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3commonbutton" title="Md3CommonButton interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3commonbutton)

## Try it

Click the filled, tonal, outlined, elevated, and text buttons to see the activation message update. Compare the XS–XL sizes and shapes, then toggle the star buttons and confirm that disabled buttons ignore clicks.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::Md3IconId;
use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::actions::{
    Md3ButtonShape, Md3ButtonSize, Md3ButtonVariant, Md3CommonButton, Md3IconAlignment,
};

fn spawn_save(commands: &mut Commands, parent: Entity, theme: &Md3Theme) {
    Md3CommonButton::new("Save")
        .variant(Md3ButtonVariant::Filled)
        .size(Md3ButtonSize::Medium)
        .shape(Md3ButtonShape::Round)
        .icon(Md3IconId::Check)
        .icon_alignment(Md3IconAlignment::Start)
        .spawn(commands, parent, theme);
}
```
