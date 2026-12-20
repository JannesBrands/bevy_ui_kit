# CupertinoRadio + Group

`CupertinoRadio` is the iOS radio button, constructed with `CupertinoRadio::new(value)` using an application-defined `u32` option value. Builders cover `selected(bool)`, `disabled()`, `use_checkmark_style()` for the macOS-style checkmark instead of the filled dot, `active_color`, `inactive_color`, `fill_color`, `toggleable(bool)`, `label`, and `group(Entity)`. The visible control is an 18 dp box containing a 14 dp ring and 5.95 dp inner dot. Radios automatically join a single-selection group owned by the spawn parent, or by the explicit entity passed to `group`; the first spawn lazily inserts Bevy's `RadioGroup`, `CupertinoRadioGroupState`, and the synchronization marker. A host can pre-spawn the owner with `CupertinoRadioGroupState::with_selected_value(Some(value))` or `with_disabled()` so that its state wins when members are added later.

The group follows the WAI-ARIA roving tab-stop model: the selected enabled radio, otherwise the first enabled radio, is the single `TabIndex(0)` stop. Arrow keys and `Home`/`End` rove selection and focus, while `Space`/`Enter` activates the focused item. Selecting a radio emits `CupertinoRadioChanged { entity, value }` on the selected radio entity; typing `toggleable(true)` lets re-activating the selected radio clear the group selection, which updates group state without emitting a new value event. Disabled radios receive no tab stop, focus halo, or pointer activation. The `label` builder supplies the accessible name for role `RadioButton`, and colors resolve through the active light or dark theme.

The demo shows two cards. The first presents a single-selection shipping group with `Standard` selected and `Express`, `Pickup`, and a disabled `Freight` option; the second compares a macOS checkmark-style group (`Small`, `Medium`, `Large`) with a custom active/fill color group (`Basic`, `Pro`, `Team`). A status pill reports each `CupertinoRadioChanged` selection.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinoradio-group" title="CupertinoRadio + Group interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinoradio-group)

## Try it

Click options in any group to move its selection and watch the status pill report the chosen label and value. Confirm that the disabled `Freight` option ignores pointer input and has no tab stop. Press Tab to focus the selected enabled radio in a group, then use the arrow keys and `Home`/`End` to rove selection and `Space`/`Enter` to activate the focused option; compare the default dot with the checkmark-style and custom-color variants.

## Minimal example

```rust
use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy_ui_cupertino::components::selection::{CupertinoRadio, CupertinoRadioChanged};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

fn on_radio_changed(changed: On<CupertinoRadioChanged>) {
    info!("selected option {}", changed.value);
}

fn spawn_radios(commands: &mut Commands, parent: Entity, theme: &CupertinoThemeData) {
    let first = CupertinoRadio::new(0)
        .selected(true)
        .label("Standard")
        .spawn(commands, parent, theme);
    let second = CupertinoRadio::new(1)
        .label("Express")
        .spawn(commands, parent, theme);
    commands.entity(first).observe(on_radio_changed);
    commands.entity(second).observe(on_radio_changed);
}
```
