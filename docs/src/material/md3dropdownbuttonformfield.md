# Md3DropdownButtonFormField

`Md3DropdownButtonFormField` adds validation to `Md3DropdownButton`, mirroring Flutter's `DropdownButtonFormField`. Start with `Md3DropdownButtonFormField::new()` and configure items using `.items([...])`, `.item(label)`, `.item_with_value(label, value)`, or `.items_with_values([...])`, plus `.selected_index(...)`, `.hint(...)`, `.disabled(bool)`, and `.is_dense(bool)`. For typed entries, visual options, or custom icon/underline slots, supply a configured button with `.button(Md3DropdownButton)`. Attach `.validator(fn(&str) -> Option<String>)`, `.autovalidate(AutovalidateMode)`, and optional `.force_error_text(...)`, then call `.spawn(commands, parent, theme)`, which returns the button root carrying `Md3DropdownButtonFormFieldState`. The demo shows interaction validation on a required Free/Team/Legacy choice (hint `Choose a plan`), an always-validated field preselected to invalid Legacy, a dense valid Team selection, and a disabled Unavailable field; a status pill reports `<name>: <text> (<value>)` after selection.

The validator is called with the selected entry's committed value, or an empty string when nothing is selected, and returns `Some(message)` for invalid input. Autovalidation defaults to `Disabled`; the other `AutovalidateMode` variants run validation after interaction, on unfocus, always, or while an existing error remains. Forced error text overrides the validator in every mode. On the classic dropdown button, the validation result is applied to the trigger's underline colour, accessibility error hint, and `Md3DropdownButtonFormFieldState::error_text` rather than a separate supporting-text line; render the stored text yourself if the design needs a visible message.

Underlying trigger, overlay menu, keyboard navigation, and dismissal follow `Md3DropdownButton`, including its menu elevation, colour, and density options and reduced-motion handling. Errors are stored on the component instead of being delivered through a callback, so hosts should inspect `error_text` or the field state before accepting a form. Validators are plain function pointers and `force_error_text` handles dynamic server errors.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3dropdownbuttonformfield" title="Md3DropdownButtonFormField interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3dropdownbuttonformfield)

## Try it

Open the required-choice dropdown and choose Legacy to paint the trigger underline in the error role with stored error text `Legacy plan is no longer available`, then choose Free or Team to clear it; empty or invalid choices also error. Compare the always-validated field, already invalid from its Legacy preselection, the dense field with valid Team selected, and the disabled Unavailable trigger. Use Tab and Enter to operate the dropdown from the keyboard and watch the status pill report the chosen label and value.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::AutovalidateMode;
use bevy_ui_material::components::selection::Md3DropdownButtonFormField;
use bevy_ui_material::Md3Theme;

fn require_choice(value: &str) -> Option<String> {
    value.is_empty().then(|| String::from("Choose a plan"))
}

fn spawn_dropdown_button_form_field(
    mut commands: Commands,
    theme: Res<Md3Theme>,
    parent: Entity,
) {
    Md3DropdownButtonFormField::new()
        .item_with_value("Free", "free")
        .item_with_value("Team", "team")
        .hint("Choose a plan")
        .validator(require_choice)
        .autovalidate(AutovalidateMode::OnUserInteraction)
        .spawn(&mut commands, parent, &theme);
}
```
