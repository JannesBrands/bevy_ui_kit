# Md3IconButton

`Md3IconButton` is the icon-only Material action, built from `Md3IconButton::new(Md3IconId::Add)`. Four emphases are available through `.variant(Md3IconButtonVariant::…)`: `Standard` (the default, painting no container), `Filled`, `Tonal`, and `Outlined`. Use `.size(Md3ButtonSize::…)` for the XS–XL tiers, `.shape(Md3ButtonShape::Round | Square)` for corners, and `.painted_height_dp`, `.painted_width_dp`, and `.padding_dp` when a fixed gallery-style box is needed. `.constraints(Md3IconButtonConstraints)`, `.width(Md3IconButtonWidth)`, and `.tap_target_size` fine-tune the painted and hit-target geometry.

Give the button an accessible name with `.label("Favourite")` and an optional hover hint with `.tooltip("Favourite")`. `.toggle(bool)` or `.selected(bool)` turns it into a toggle; activation flips the state and emits `Md3Toggled`. `.selected_icon(Md3IconId)` swaps to an alternative glyph while selected, such as `CheckBoxOutlineBlank` to `CheckBox`. `.disabled(true)` removes the button from interaction. The builder wires the headless `Button` footprint, ripple and shape-morph state, and theme colour bindings just like the common button. The standard variant paints transparent content while filled, tonal, and outlined variants render a themed surface inside the 48 dp tap target.

The demo presents the variant row with a disabled example, toggle buttons using the checkbox glyph pair, the XS–XL sizes, and round/square shapes. Clicking any enabled button updates the status pill with its activation event; toggling reports the new selected state.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3iconbutton" title="Md3IconButton interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3iconbutton)

## Try it

Click the standard, filled, tonal, and outlined icon buttons to see activations reported. Toggle the checkbox-glyph buttons to watch their glyph and state change, then compare the size and shape rows.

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
