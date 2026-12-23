# Md3RadioListTile

`Md3RadioListTile` wraps a radio option in a full-width Material 3 list row. The whole row is one tab stop and one activation target. Use it for a radio choice in a list.

## Usage

Construct it with `Md3RadioListTile::new(title, index, group)`. The `group` is the entity that carries `Md3RadioGroupState`. Call `.spawn(commands, parent, theme)`.

## Options

| Method | Effect |
| --- | --- |
| `.subtitle(...)` | Set the subtitle text. |
| `.selected(bool)` | Set whether this row starts selected. |
| `.disabled()` | Disable the row. A disabled row dims and ignores input. |
| `.dense(bool)` | Use dense row heights. |
| `.control_affinity(Md3ListTileControlAffinity)` | Place the radio. The default is `Md3ListTileControlAffinity::Platform`, which gives a leading control. |
| `.secondary(...)` | Set the secondary slot content. |
| `.secondary_icon(...)` | Set a secondary icon. |
| `.secondary_entity(...)` | Set a secondary entity. |

## Behaviour

- Unlike checkboxes and switches, a radio list tile defaults to a leading control.
- Pass `Trailing` to move the radio behind the text.
- Activating the row forwards an `Activate` event to the embedded radio.

- The radio updates the owning `Md3RadioGroupState`.
- It emits `Md3SelectionChanged` (or `Md3RadioDeselected` for a toggleable group).

- It repaints every sibling radio.
- The embedded radio is excluded from focus traversal.
- The row itself carries the focus ring and disabled state.

- Row heights follow the standard 56/72 dp tiers.
- With `.dense(true)`, row heights are 48/64 dp.
- Titles use on-surface or secondary text roles when `.selected(true)` is set.

- Host code keeps the group `count` and initial `selected_index` consistent with the tiles.
- Host code observes `Md3SelectionChanged` to persist the chosen index.

The demo shows four rows that share one group. One row is preselected and leading. One row is trailing. One row is a platform-default `Option C` row. One row is disabled.

## Accessibility

The row exposes the radio-button accessibility role with its checked state. The underlying group keeps the selection authoritative.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3radiolisttile" title="Md3RadioListTile interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3radiolisttile)

## Try it

- Click the text or radio of the `Leading radio`, `Trailing radio`, or `Option C` rows. The status pill reports `Selected "<label>" (index <n>)`.
- Confirm that selecting one row clears the previous row indicator.
- Focus a row with Tab and activate it from the keyboard.
- Click the `Disabled radio` row. It ignores interaction.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::selection::{
    Md3ListTileControlAffinity, Md3RadioGroupState, Md3RadioListTile,
};
use bevy_ui_material::Md3Theme;

fn spawn_radio_tiles(mut commands: Commands, theme: Res<Md3Theme>, parent: Entity) {
    let group = commands.spawn(Node::default()).id();
    let mut state = Md3RadioGroupState::new(2);
    state.select(0);
    commands.entity(group).insert(state);

    Md3RadioListTile::new("Leading radio", 0, group)
        .subtitle("ControlAffinity.leading")
        .selected(true)
        .control_affinity(Md3ListTileControlAffinity::Leading)
        .spawn(&mut commands, parent, &theme);

    Md3RadioListTile::new("Trailing radio", 1, group)
        .subtitle("ControlAffinity.trailing")
        .control_affinity(Md3ListTileControlAffinity::Trailing)
        .spawn(&mut commands, parent, &theme);
}
```
