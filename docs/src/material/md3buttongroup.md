# Md3ButtonGroup

`Md3ButtonGroup` arranges common and icon buttons into a coordinated row. Create it with `Md3ButtonGroup::new(Md3ButtonGroupState::Standard)` or `Md3ButtonGroupState::Connected`. `Standard` keeps a small gap and each child's individual corner shape; `Connected` squares off inner corners while rounding only the outer ends of the first and last entries. Apply a shared tier with `.size(Md3ButtonSize)`, which is pushed onto every child at spawn, and disable the whole row with `.disabled(bool)`, which combines with each child's own disabled flag.

Compose the group with `.button(Md3CommonButton)` and `.icon_button(Md3IconButton)`; `md_connected_button_group` is a convenience wrapper for connected rows of common buttons. `spawn(commands, parent, theme)` returns the container entity and inserts `ButtonGroup { state, size, items, disabled }`, exposing the spawned child entities in declaration order so observers and host logic can wire each button. Buttons retain their normal activation behaviour: `Activate` for ordinary actions and `Md3Toggled` for toggle buttons.

The demo presents a standard group of Cut, Copy, and a star icon button, a connected group of Cut, Copy, and Paste, a toggle button group, and a disabled group. Clicking any enabled entry reports its activation or toggle state in the status pill.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3buttongroup" title="Md3ButtonGroup interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3buttongroup)

## Try it

Compare the spacing and corner shapes of the standard versus connected rows. Click individual buttons to see which one activated, toggle the standalone group button, and confirm the disabled group ignores input.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::actions::{
    Md3ButtonGroup, Md3ButtonGroupState, Md3ButtonSize, Md3ButtonVariant, Md3CommonButton,
};

fn spawn_group(commands: &mut Commands, parent: Entity, theme: &Md3Theme) {
    Md3ButtonGroup::new(Md3ButtonGroupState::Connected)
        .size(Md3ButtonSize::Small)
        .button(Md3CommonButton::new("Cut").variant(Md3ButtonVariant::Outlined))
        .button(Md3CommonButton::new("Copy").variant(Md3ButtonVariant::Tonal))
        .spawn(commands, parent, theme);
}
```
