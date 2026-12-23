# CupertinoRadio + Group

`CupertinoRadio` is the iOS radio button.

Use it for a single-selection choice. `CupertinoRadio::new(value)` takes an application-defined `u32` option value.

## Usage

Build each radio, then call `.spawn(commands, parent, theme)`.

Radios automatically join a single-selection group. The spawn parent owns the group by default.

Pass an explicit entity to `group(Entity)` to use a different owner.

The first spawn lazily inserts on the owner:

- Bevy's `RadioGroup`
- `CupertinoRadioGroupState`
- the synchronization marker

A host can pre-spawn the owner with `CupertinoRadioGroupState::with_selected_value(Some(value))` or `with_disabled()`. Its state wins when members are added later.

## Options

| Method | Effect |
| --- | --- |
| `.selected(bool)` | Mark the radio as selected. |
| `.disabled()` | Disable the radio. |
| `.use_checkmark_style()` | Use the macOS-style checkmark. The default is a filled dot. |
| `.active_color(...)` | Set the active colour. |
| `.inactive_color(...)` | Set the inactive colour. |
| `.fill_color(...)` | Set the fill colour. |
| `.toggleable(bool)` | Allow re-activation to clear the selection. See `Behaviour`. |
| `.label(...)` | Set the accessible name. See `Accessibility`. |
| `.group(Entity)` | Set the explicit group owner. |

## Behaviour

### Layout

- The visible control is an `18 dp` box.
- It contains a `14 dp` ring and a `5.95 dp` inner dot.

### Selection

- Selecting a radio emits `CupertinoRadioChanged { entity, value }` on the selected radio entity.
- With `toggleable(true)`, re-activating the selected radio clears the group selection.
- Clearing updates group state. It does not emit a new value event.

### Disabled state

Disabled radios receive no tab stop, focus halo, or pointer activation.

### Theming

Colours resolve through the active light or dark theme.

## Accessibility

- The group follows the WAI-ARIA roving tab-stop model.
- The selected enabled radio is the single `TabIndex(0)` stop. If none is selected, the first enabled radio is.
- Arrow keys and `Home`/`End` rove selection and focus.
- `Space`/`Enter` activates the focused item.
- The `label` builder supplies the accessible name for role `RadioButton`.
- Disabled radios have no tab stop, focus halo, or pointer activation.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinoradio-group" title="CupertinoRadio + Group interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinoradio-group)

## Try it

- The demo shows two cards.
- The first card is a single-selection shipping group. `Standard` is selected. The other options are `Express`, `Pickup`, and a disabled `Freight`.
- The second card compares a macOS checkmark-style group (`Small`, `Medium`, `Large`) with a custom active/fill color group (`Basic`, `Pro`, `Team`).
- A status pill reports each `CupertinoRadioChanged` selection.
- Click options in any group to move its selection. Watch the status pill report the chosen label and value.
- Confirm the disabled `Freight` option ignores pointer input. It has no tab stop.
- Press `Tab` to focus the selected enabled radio in a group.
- Use the arrow keys and `Home`/`End` to rove selection. Use `Space`/`Enter` to activate the focused option.
- Compare the default dot with the checkmark-style and custom-color variants.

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
