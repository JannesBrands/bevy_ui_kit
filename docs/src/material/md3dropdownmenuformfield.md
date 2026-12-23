# Md3DropdownMenuFormField

`Md3DropdownMenuFormField` wraps an `Md3DropdownMenu` with validation state. It mirrors `DropdownMenuFormField` in Flutter. Use it when a dropdown menu value needs validation.

## Usage

Start with `Md3DropdownMenuFormField::new(label)`. Configure entries and field options with the methods below.

For options the wrapper does not expose, pass a fully built menu through `.dropdown(Md3DropdownMenu)`.

Add `.validator(...)`, `.autovalidate(AutovalidateMode)`, and optional `.force_error_text(...)`. Then call `.spawn(commands, parent, theme)`.

`.spawn(commands, parent, theme)` returns the dropdown root. It has `Md3DropdownMenuFormFieldState` attached.

## Options

| Method | Effect |
| --- | --- |
| `.item(...)` | Adds an entry. |
| `.items(...)` | Adds entries. |
| `.selected_index(...)` | Sets the selected index. |
| `.initial_selection_value(...)` | Sets the initial selection value. |
| `.hint_text(...)` | Sets the hint text. |
| `.helper_text(...)` | Sets the helper text. |
| `.enable_filter(bool)` | Sets whether filtering is enabled. |
| `.enable_search(bool)` | Sets whether search is enabled. |
| `.select_only(bool)` | Sets select-only behaviour. |
| `.close_behavior(...)` | Sets the close behaviour. |
| `.width(dp)` | Sets the width. |
| `.disabled()` | Disables the field. |
| `.dropdown(Md3DropdownMenu)` | Passes a fully built menu for options the wrapper does not expose. |
| `.validator(fn(&str) -> Option<String>)` | Sets the validator. It returns the error message when invalid. |
| `.autovalidate(AutovalidateMode)` | Sets the mode. Default is `Disabled`. Choose `Always`, `OnUserInteraction`, `OnUnfocus`, or `OnUserInteractionIfError`. |
| `.force_error_text(...)` | Sets forced error text. It is the hook for server-side and asynchronous errors. |

## Behaviour

### Validation

- The validator receives the selected entry's committed value. It receives an empty string when nothing is selected.
- The validator returns the error message when invalid.
- `AutovalidateMode` defaults to `Disabled`.
- Choose `Always`, `OnUserInteraction`, `OnUnfocus`, or `OnUserInteractionIfError`. This controls when `sync_dropdown_menu_form_field_system` re-runs validation.
- Forced error text always wins over the validator result.

### Display

- The error lands on the inner text field's decoration. The border and label reflect the invalid state.
- The error is also stored in `Md3DropdownMenuFormFieldState::error_text`.
- The supporting line keeps showing the helper text.

### Dropdown behaviour

- The wrapper uses the same trigger and menu as `Md3DropdownMenu`.
- Theming, focus behaviour, menu navigation, and reduced-motion handling are identical.

### Demo

- Required `Destination` field: hint `Choose a destination`, validator `Please choose an option`, helper `Selecting an option clears the error`.
- Always-validated `Destination` field preselected to the rejected `Work` value. Error is `Work is not available here`.
- Disabled `Locked` field.
- `Server check` field with forced error text `This value was rejected by the server`.
- Choosing an entry reports `Form field selected #<n> "<text>"` in the status pill.
- `Inspect validation` lists the stored errors.

## Accessibility

- A newly appearing error is announced assertively.
- Focus behaviour and menu navigation follow `Md3DropdownMenu`.

## Limitations

- The validated state is a component field, not a callback. Read `error_text` or observe field state to gate submission.
- Validators are plain function pointers without captured state.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3dropdownmenuformfield" title="Md3DropdownMenuFormField interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3dropdownmenuformfield)

## Try it

- Open the required `Destination` dropdown, hint `Choose a destination`. Leave it empty. Validation reports `Please choose an option`.
- Choose `Home` or `Work` to clear the error.
- Compare the always-validated `Destination` field preselected to `Work`. It is invalid from the start. Stored error is `Work is not available here`.
- Compare the disabled `Locked` field.
- Compare the `Server check` field. Its forced error text `This value was rejected by the server` remains.
- Use `Inspect validation` to list the stored errors.
- Use `Tab`, the arrow keys, and `Enter` to open, navigate, and confirm a selection.
- The status pill reports `Form field selected #<n> "<text>"`.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::AutovalidateMode;
use bevy_ui_material::components::selection::{
    Md3DropdownMenuFormField, Md3MenuItem,
};
use bevy_ui_material::Md3Theme;

fn require_choice(value: &str) -> Option<String> {
    value.is_empty().then(|| String::from("Pick an option"))
}

fn spawn_validated_dropdown(mut commands: Commands, theme: Res<Md3Theme>, parent: Entity) {
    Md3DropdownMenuFormField::new("Product")
        .items([
            Md3MenuItem::new("basic", "Basic"),
            Md3MenuItem::new("pro", "Pro"),
        ])
        .validator(require_choice)
        .autovalidate(AutovalidateMode::OnUserInteraction)
        .spawn(&mut commands, parent, &theme);
}
```
