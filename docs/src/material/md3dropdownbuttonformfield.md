# Md3DropdownButtonFormField

`Md3DropdownButtonFormField` adds validation to `Md3DropdownButton`. It mirrors `DropdownButtonFormField` in Flutter. Use it when a dropdown value needs validation.

## Usage

Start with `Md3DropdownButtonFormField::new()`. Configure items, hint, and selection with the methods below.

For typed entries, visual options, or custom icon and underline slots, supply a configured button with `.button(Md3DropdownButton)`.

Attach `.validator(...)`, `.autovalidate(AutovalidateMode)`, and optional `.force_error_text(...)`. Then call `.spawn(commands, parent, theme)`.

`.spawn(commands, parent, theme)` returns the button root. It carries `Md3DropdownButtonFormFieldState`.

## Options

| Method | Effect |
| --- | --- |
| `.items([...])` | Adds items. |
| `.item(label)` | Adds an item with a label. |
| `.item_with_value(label, value)` | Adds an item with a committed value. |
| `.items_with_values([...])` | Adds items with values. |
| `.selected_index(...)` | Sets the selected index. |
| `.hint(...)` | Sets the hint. |
| `.disabled(bool)` | Disables the field. |
| `.is_dense(bool)` | Sets the dense layout. |
| `.button(Md3DropdownButton)` | Supplies a configured button for typed entries, visual options, and custom icon and underline slots. |
| `.validator(fn(&str) -> Option<String>)` | Sets the validator. It returns `Some(message)` for invalid input. |
| `.autovalidate(AutovalidateMode)` | Sets the autovalidation mode. Default is `Disabled`. |
| `.force_error_text(...)` | Sets forced error text. It handles dynamic server errors. |

## Behaviour

### Validation

- The validator is called with the selected entry's committed value.
- The validator is called with an empty string when nothing is selected.
- The validator returns `Some(message)` for invalid input.
- Autovalidation defaults to `Disabled`. The other `AutovalidateMode` variants run validation after interaction, on unfocus, always, or while an existing error remains.
- Forced error text overrides the validator in every mode.

### Display

- The validation result is applied to the trigger's underline colour.
- The result is also applied to `Md3DropdownButtonFormFieldState::error_text`.

### Dropdown behaviour

- Trigger, overlay menu, and dismissal follow `Md3DropdownButton`.
- This includes menu elevation, colour, and density options. It also includes reduced-motion handling.

### Demo

- Required field: hint `Choose a destination`. Validator message `Please choose an option`.
- Always-validated field preselected to the rejected `Work` value. Stored error is `Work is not available here`.
- Disabled field preselected to `Option B`.
- Forced-error field preselected to `Value A`. Error is `This value was rejected by the server`.
- Choosing an entry reports `Button form selected "<text>" (value "<value>")` in the status pill.
- `Inspect validation` lists the stored errors.

## Accessibility

- The validation result sets the accessibility error hint.
- Keyboard navigation follows `Md3DropdownButton`.

## Limitations

- Errors are stored on the component. They are not delivered through a callback. Inspect `error_text` or the field state before accepting a form.
- Validators are plain function pointers.
- The result has no separate supporting-text line. Render the stored text yourself if the design needs a visible message.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3dropdownbuttonformfield" title="Md3DropdownButtonFormField interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3dropdownbuttonformfield)

## Try it

- Open the required-choice dropdown, hint `Choose a destination`, with no selection. Validation stores `Please choose an option`. Then choose `Home` or `Work` to clear it.
- Compare the always-validated field. It is already invalid from its `Work` preselection. Stored error is `Work is not available here`.
- Compare the disabled field preselected to `Option B`.
- Compare the forced-error field preselected to `Value A`.
- Use `Inspect validation` to list the stored errors.
- Use `Tab` and `Enter` to operate the dropdown from the keyboard.
- Watch the status pill report `Button form selected "<text>" (value "<value>")`.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::AutovalidateMode;
use bevy_ui_material::components::selection::Md3DropdownButtonFormField;
use bevy_ui_material::Md3Theme;

fn require_choice(value: &str) -> Option<String> {
    value.is_empty().then(|| String::from("Please choose an option"))
}

fn spawn_dropdown_button_form_field(
    mut commands: Commands,
    theme: Res<Md3Theme>,
    parent: Entity,
) {
    Md3DropdownButtonFormField::new()
        .item_with_value("Free", "free")
        .item_with_value("Team", "team")
        .hint("Choose a destination")
        .validator(require_choice)
        .autovalidate(AutovalidateMode::OnUserInteraction)
        .spawn(&mut commands, parent, &theme);
}
```
