# Md3ButtonGroup

`Md3ButtonGroup` arranges common and icon buttons into a coordinated row. Use it to group related actions with shared size and corner shapes.

## Usage

Create the group with `Md3ButtonGroup::new(Md3ButtonGroupState::Standard)` or `Md3ButtonGroupState::Connected`. Add buttons with `.button(Md3CommonButton)` and icon buttons with `.icon_button(Md3IconButton)`. Finish with `.spawn(commands, parent, theme)`. Spawn returns the container entity.

`md_connected_button_group` is a convenience wrapper for connected rows of common buttons.

## Options

| Method | Effect |
|---|---|
| `.size(Md3ButtonSize)` | Set one shared tier for every child. |
| `.disabled(bool)` | Disable the whole row. Combines with each child's own disabled flag. |

## Behaviour

`Standard` keeps a small gap between buttons. Each child keeps its own corner shape. `Connected` squares off inner corners. Only the outer ends of the first and last entries stay rounded.

`.size(...)` is pushed onto every child at spawn. Spawn inserts `ButtonGroup { state, size, items, disabled }` on the container. `items` exposes the spawned child entities in declaration order, so observers and host logic can wire each button.

Buttons keep their normal activation behaviour. Ordinary actions emit `Activate`. Toggle buttons emit `Md3Toggled`.

### In the demo

- Standard group: `Cut`, `Copy`, and a star icon button.
- Connected group: `Cut`, `Copy`, and `Paste`.
- A toggle button group and a disabled group.
- Clicking any enabled entry reports its activation or toggle state in the status pill.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3buttongroup" title="Md3ButtonGroup interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3buttongroup)

## Try it

- Compare spacing and corner shapes: standard versus connected.
- Click individual buttons. See which one activated.
- Toggle the standalone group button.
- Confirm the disabled group ignores input.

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
