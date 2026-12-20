# Md3RadioListTile

`Md3RadioListTile` wraps a radio option in a full-width Material 3 list row, making the whole row a single tab stop and activation target. Construct it with `Md3RadioListTile::new(title, index, group)`, where `group` is the entity carrying `Md3RadioGroupState`. Chain `.subtitle(...)`, `.selected(bool)`, `.disabled()`, `.dense(bool)`, `.control_affinity(Md3ListTileControlAffinity)`, and the secondary slot builders `.secondary(...)`, `.secondary_icon(...)`, or `.secondary_entity(...)` before calling `.spawn(commands, parent, theme)`.

Unlike checkboxes and switches, a radio list tile defaults to a leading control, matching the `Md3ListTileControlAffinity::Platform` default; pass `Trailing` to move the radio behind the text. Activating the row forwards an `Activate` event to the embedded radio, which updates the owning `Md3RadioGroupState`, emits `Md3SelectionChanged` (or `Md3RadioDeselected` for a toggleable group), and repaints every sibling radio. The embedded radio is excluded from focus traversal so the row itself carries the focus ring and disabled state. The demo shows four rows sharing one group: a preselected leading row, a trailing row, a platform-default Option C row, and a disabled row.

Row heights follow the standard 56/72 dp tiers, or 48/64 dp when `.dense(true)` is used. Titles use on-surface or secondary text roles when `.selected(true)` is set, and disabled rows dim their content and ignore input. The row exposes the radio-button accessibility role with its checked state, while the underlying group keeps selection authoritative. Host code should keep the group's `count` and initial `selected_index` consistent with the tiles, and observe `Md3SelectionChanged` when it needs to persist the chosen index.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3radiolisttile" title="Md3RadioListTile interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3radiolisttile)

## Try it

Click the text or radio of the Leading radio, Trailing radio, or Option C rows to move the selection within the shared group and see the status pill report `Selected "<label>" (index <n>)`. Confirm that selecting one row clears the previous row's indicator. Focus a row with Tab and activate it from the keyboard, then click the Disabled radio row to see that it ignores interaction.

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
