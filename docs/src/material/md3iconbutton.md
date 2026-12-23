# Md3IconButton

`Md3IconButton` is the icon-only Material action button. Use it for a single action that needs no text label.

## Usage

Build one with `Md3IconButton::new(Md3IconId::Add)`.

Call `.spawn(commands, parent, theme)` to spawn it. The builder wires the headless `Button` footprint, ripple and shape-morph state, and theme colour bindings, just like the common button.

## Options

| Method | Effect |
| --- | --- |
| `.variant(Md3IconButtonVariant::Standard)` | Paints no container. This is the default. |
| `.variant(Md3IconButtonVariant::Filled)` | Paints a filled container. |
| `.variant(Md3IconButtonVariant::Tonal)` | Paints a tonal container. |
| `.variant(Md3IconButtonVariant::Outlined)` | Paints an outlined container. |
| `.size(Md3ButtonSize::…)` | Sets the `XS`–`XL` size tier. |
| `.shape(Md3ButtonShape::Round)` | Sets round corners. |
| `.shape(Md3ButtonShape::Square)` | Sets square corners. |
| `.painted_height_dp` | Sets a fixed painted height. Use it for a gallery-style box. |
| `.painted_width_dp` | Sets a fixed painted width. Use it for a gallery-style box. |
| `.padding_dp` | Sets padding in a fixed gallery-style box. |
| `.constraints(Md3IconButtonConstraints)` | Fine-tunes the painted geometry. |
| `.width(Md3IconButtonWidth)` | Fine-tunes the painted geometry. |
| `.tap_target_size` | Fine-tunes the hit-target geometry. |
| `.label("Favourite")` | Sets the accessible name. |
| `.tooltip("Favourite")` | Adds an optional hover hint. |
| `.toggle(bool)` | Turns the button into a toggle. |
| `.selected(bool)` | Turns the button into a toggle. Sets the selected state. |
| `.selected_icon(Md3IconId)` | Swaps to an alternative glyph while selected. |
| `.disabled(true)` | Removes the button from interaction. |

## Behaviour

- The `Standard` variant paints transparent content. The `Filled`, `Tonal`, and `Outlined` variants render a themed surface inside the `48 dp` tap target.
- Toggle activation flips the state. It emits `Md3Toggled`.
- `.selected_icon(Md3IconId)` swaps the glyph while selected. For example, it swaps `CheckBoxOutlineBlank` to `CheckBox`.
- The demo shows the variant row with a disabled example, toggle buttons with the checkbox glyph pair, the `XS`–`XL` sizes, and round and square shapes.
- Clicking any enabled button updates the status pill with its activation event. Toggling reports the new selected state.

## Accessibility

- `.label("Favourite")` sets the accessible name.
- `.tooltip("Favourite")` adds an optional hover hint.
- `.disabled(true)` removes the button from interaction.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3iconbutton" title="Md3IconButton interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3iconbutton)

## Try it

- Click the `Standard`, `Filled`, `Tonal`, and `Outlined` icon buttons. Watch the status pill report each activation.
- Toggle the checkbox-glyph buttons. Watch their glyph and state change.
- Compare the size and shape rows.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::Md3IconId;
use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::actions::{
    Md3ButtonSize, Md3IconButton, Md3IconButtonVariant,
};

fn spawn_favourite(commands: &mut Commands, parent: Entity, theme: &Md3Theme) {
    Md3IconButton::new(Md3IconId::Favorite)
        .variant(Md3IconButtonVariant::Filled)
        .size(Md3ButtonSize::Medium)
        .label("Favourite")
        .tooltip("Favourite")
        .toggle(false)
        .spawn(commands, parent, theme);
}
```
