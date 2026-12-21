# Md3DropdownMenuFormField

`Md3DropdownMenuFormField` wraps an `Md3DropdownMenu` with validation state, mirroring Flutter's `DropdownMenuFormField`. Start with `Md3DropdownMenuFormField::new(label)` and configure entries through `.item(...)`, `.items(...)`, `.selected_index(...)`, `.initial_selection_value(...)`, `.hint_text(...)`, `.helper_text(...)`, `.enable_filter(bool)`, `.enable_search(bool)`, `.select_only(bool)`, `.close_behavior(...)`, `.width(dp)`, and `.disabled()`. For options the wrapper does not expose, pass a fully built menu through `.dropdown(Md3DropdownMenu)`. Add `.validator(fn(&str) -> Option<String>)`, `.autovalidate(AutovalidateMode)`, and optional `.force_error_text(...)` before `.spawn(commands, parent, theme)`, which returns the dropdown root with `Md3DropdownMenuFormFieldState` attached.

The validator receives the selected entry's committed value, or an empty string when nothing is selected, and returns the error message when invalid. `AutovalidateMode` defaults to `Disabled`; choose `Always`, `OnUserInteraction`, `OnUnfocus`, or `OnUserInteractionIfError` to control when `sync_dropdown_menu_form_field_system` re-runs validation. Forced error text always wins over the validator result, and a newly appearing error message is announced assertively. The error lands on the inner text field's decoration so the border and label reflect the invalid state alongside `Md3DropdownMenuFormFieldState::error_text` (the supporting line keeps showing the helper text). The demo shows a required Destination field (hint `Choose a destination`, validator `Please choose an option`, helper `Selecting an option clears the error`), an always-validated Destination field preselected to the rejected Work value (`Work is not available here`), a disabled Locked field, and a Server check field with forced error text `This value was rejected by the server`; choosing an entry reports `Form field selected #<n> "<text>"` in the status pill, and Inspect validation lists the stored errors.

Because the wrapper layers on the same trigger and menu as `Md3DropdownMenu`, theming, focus behavior, menu navigation, and reduced-motion handling are identical. The validated state is exposed as a component field rather than a callback, so read `error_text` or observe field state when the host needs to gate submission. Validators are plain function pointers without captured state, and `force_error_text` is the intended hook for server-side or asynchronous errors.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3dropdownmenuformfield" title="Md3DropdownMenuFormField interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3dropdownmenuformfield)

## Try it

Open the required Destination dropdown (hint `Choose a destination`) and leave it empty so validation reports `Please choose an option`, then choose Home or Work to clear the error. Compare the always-validated Destination field preselected to Work (invalid from the start, stored error `Work is not available here`), the disabled Locked field, and the Server check field, whose forced `This value was rejected by the server` error text remains. Use Inspect validation to list the stored errors, and Tab, arrow keys, and Enter to open, navigate, and confirm a selection; the status pill reports `Form field selected #<n> "<text>"`.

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
