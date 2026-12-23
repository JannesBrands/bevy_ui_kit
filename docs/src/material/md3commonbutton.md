# Md3CommonButton

`Md3CommonButton` is the labelled Material Design 3 action button. Choose a variant when the action needs a specific level of emphasis.

## Usage

Build one with `Md3CommonButton::new("Save")`. Spawn it with `.spawn(commands, parent, theme)`.

By default it uses the `Filled` variant. It also uses the `Baseline` size. The default height is the `40 dp` Material baseline.

## Options

| Method | Effect |
| --- | --- |
| `.variant(Md3ButtonVariant::…)` | Sets emphasis. `Filled` is the default. `Elevated`, `Tonal`, `Outlined`, and `Text` give progressively lower emphasis. |
| `.size(Md3ButtonSize::…)` | Selects a size tier from `Xs` through `Xl`. `Baseline` is the default `40 dp` Material baseline. |
| `.shape(Md3ButtonShape::Round)` | Picks the corner treatment. Use `Square` for square corners. |
| `.minimum_height_dp` | Overrides the painted height inside the `48 dp` tap footprint. |
| `.icon(Md3IconId)` | Adds a leading or trailing glyph. |
| `.icon_alignment(Md3IconAlignment::Start)` | Places the icon at the start. Use `End` for the trailing position. |
| `.toggle(bool)` | Marks the button as a toggle. |
| `.selected(bool)` | Marks the button as a toggle and sets its selected state. |
| `.disabled(true)` | Dims the button and blocks activation. |
| `.tooltip("…")` | Attaches a hover and long-press hint. |

## Behaviour

- `.spawn(commands, parent, theme)` performs the three-layer wiring. The layers are the headless `Button` footprint, theme bindings, and ripple and shape-morph state.
- Toggle buttons flip on `Activate`. They emit `Md3Toggled`.
- Ordinary buttons emit the stock `Activate` event.
- Geometry and colours snapshot the `Md3Theme` at spawn. Runtime mutations to the `CommonButton` spec repaint the mirrors.
- Geometry fields are not relaid out after a runtime mutation.
- The demo lists every variant, the `XS`–`XL` size row, and round and square shapes with start and end icons.
- The demo also lists toggle buttons and disabled examples. It reports activations in the status pill.

## Accessibility

- Keyboard focus is handled for you.
- Outlined-border focus swaps are handled for you.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3commonbutton" title="Md3CommonButton interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3commonbutton)

## Try it

- Click the filled, tonal, outlined, elevated, and text buttons. See the activation message update.
- Compare the `XS`–`XL` sizes and shapes.
- Toggle the star buttons.
- Confirm that disabled buttons ignore clicks.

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
