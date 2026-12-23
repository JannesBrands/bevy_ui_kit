# Md3RadioButton + Group

`Md3RadioButton` renders one option of a single-selection group. `Md3RadioGroupState` owns the selected index. Use this pair when the user must pick one option.

## Usage

Create the group entity with `Md3RadioGroupState::new(count)`. Insert it on an entity.

Create each button with `Md3RadioButton::new(index)`. Spawn each button as a child of the group owner, or set `.group(entity)`.

## Options

| Method | Effect |
| --- | --- |
| `.with_disabled()` | Disable the group state. |
| `.with_toggleable()` | Make the group toggleable. Activating the selected option clears it. |
| `select(index)` | Select an index in the group state. |
| `.clear()` | Clear the group selection. |
| `Md3RadioGroupState::activate` | Activate an index programmatically. |
| `.selected(bool)` | Set whether this button starts selected. |
| `.label(...)` | Set the button label. |
| `.disabled()` | Disable this button. |
| `.toggleable(bool)` | Set whether this button is toggleable. |
| `.semantic_label(...)` | Set the semantic label. |
| `.group(entity)` | Set the group entity. This is required when the radio buttons are not direct children of the group owner. |
| `.tap_target_size(...)` | Set the tap target size. |

## Behaviour

- The group validates indices and disabled flags.
- Activating an option emits `Md3SelectionChanged` with the new index.

- A toggleable group deselects the current option when you activate it again.
- That second activation emits `Md3RadioDeselected`.

- The button mirrors its visual state from the group.
- Option entities carry `Md3RadioButtonState`.
- The group component stays authoritative.

- Host code observes `Md3SelectionChanged` and `Md3RadioDeselected` to update application data.
- Keep the group `count` aligned with the number of options.
- Use `Md3RadioGroupState::activate` or `select` for programmatic changes. Invalid indices stay ignored.

The demo shows an enabled three-option group with `Option A`, `Option B`, and `Option C`. It also shows a toggleable `Daily` and `Weekly` group. Click the selected option there to clear it. It also shows a disabled two-option group with `Locked A` and `Locked B`. Use the demo to inspect selected, unselected, and disabled states.

## Accessibility

Radios use the primary and on-surface semantic roles. Buttons that are not disabled remain keyboard focusable. They expose the radio-button accessibility role inside a radio group. Selection takes 200 ms. It snaps under `Md3Theme::reduced_motion`.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3radiobutton-group" title="Md3RadioButton + Group interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3radiobutton-group)

## Try it

- Click `Option A`, `Option B`, and `Option C` to move the selection. The status pill reports `Enabled group selected option index <n>`.
- Click the already-selected option. It stays selected. The group is not toggleable.

- In the toggleable `Daily` and `Weekly` group, click the selected option to clear it. You see `Schedule cleared option index <n>`.
- Pick an option in that group. You see `Schedule selected option index <n>`.

- Compare the disabled `Locked A` and `Locked B` group. Neither option responds. The pre-selected value stays visible.
- Use Tab to move focus between options and activate one from the keyboard.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::selection::{Md3RadioButton, Md3RadioGroupState};
use bevy_ui_material::Md3Theme;

fn spawn_radio_group(mut commands: Commands, theme: Res<Md3Theme>) {
    let group = commands.spawn(Node::default()).id();
    let mut state = Md3RadioGroupState::new(3);
    state.select(0);
    commands.entity(group).insert(state);

    for (index, label) in ["Option A", "Option B", "Option C"].into_iter().enumerate() {
        Md3RadioButton::new(index)
            .group(group)
            .selected(index == 0)
            .label(label)
            .spawn(&mut commands, group, &theme);
    }
}
```
