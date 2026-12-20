# Md3RadioButton + Group

`Md3RadioButton` renders one option of a single-selection group, while `Md3RadioGroupState` owns the selected index. Create the group entity with `Md3RadioGroupState::new(count)`, optionally configure it with `.with_disabled()`, `.with_toggleable()`, `select(index)`, or `.clear()`, and insert it on an entity. Each `Md3RadioButton::new(index)` then takes `.selected(bool)`, `.label(...)`, `.disabled()`, `.toggleable(bool)`, `.semantic_label(...)`, `.group(entity)`, and `.tap_target_size(...)`; `.group(...)` is required when the radio buttons are not direct children of the group owner.

The group validates indices and disabled flags, and activating an option emits `Md3SelectionChanged` with the new index. A toggleable group additionally deselects the current option when activated again and emits `Md3RadioDeselected`. The button mirrors its visual state from the group, so option entities carry `Md3RadioButtonState` while the group component stays authoritative. The demo shows an enabled three-option group (Option A, Option B, Option C), a toggleable Daily/Weekly group that can be cleared by clicking the selected option, and a disabled two-option group (Locked A, Locked B) so selected, unselected, and disabled states can be inspected.

Radios use the primary and on-surface semantic roles with a 200 ms selection transition that snaps under `Md3Theme::reduced_motion`; buttons that are not disabled remain keyboard focusable and expose the radio-button accessibility role inside a radio group. Because the group owns only an index, host code must observe `Md3SelectionChanged` and `Md3RadioDeselected` to update application data. Keep the group `count` aligned with the number of options, and use `Md3RadioGroupState::activate` or `select` for programmatic changes so invalid indices stay ignored.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3radiobutton-group" title="Md3RadioButton + Group interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3radiobutton-group)

## Try it

Click through Option A, Option B, and Option C to move the selection and see the status pill report `Enabled group selected option index <n>`; clicking the already-selected option leaves it selected because the group is not toggleable. In the toggleable Daily/Weekly group, clicking the selected option clears it and reports `Schedule cleared option index <n>`, while picking an option reports `Schedule selected option index <n>`. Compare the disabled Locked A/Locked B group, where neither option responds and the pre-selected value stays visible, and use Tab to move focus between options and activate one from the keyboard.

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
