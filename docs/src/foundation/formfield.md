# FormField

`FormFieldState` is the headless editing and validation state for one text field. Construct it with `FormFieldState::new(id, placeholder)` and optionally start from a value using `.with_value(...)`. Builder options include `masked(bool)`, `read_only(bool)`, `disabled(bool)` or `enabled(bool)`, `max_length(Option<usize>)` in grapheme clusters, `autovalidate_mode(Option<AutovalidateMode>)` to override a group's mode, and `validator(fn(&FormFieldState) -> Option<String>)` for automatic blur validation. The state exposes UTF-8-safe editing methods: `insert_str`, `insert_char`, `backspace`, `delete_forward`, `paste_text`, selection and caret movements, `undo`/`redo`, `set_value`, `reset_to_initial`, `validate_with`, `is_valid_with`, `force_error`, `did_change`, and `clear_error`. Caret and selection indices count extended grapheme clusters, and `revision()` is a monotone change counter.

`FormFieldState` is a component, not a rendered widget: the foundation layer supplies state, editing semantics, and the headless keyboard drain (`handle_form_field_keyboard_system`) while a host or design-system text field paints the value, placeholder, and error. Blur validation (`validate_form_fields_on_blur_system`) runs the stored validator on `OnUnfocus` fields and announces errors. While Bevy's native `TextInputPlugin` is active, the foundation mirrors fields to native text input components and projects native edits back; otherwise it drains Bevy `Ime` messages itself. In the demo, edit the email field and click away to validate on blur, or use Validate, Reset, and Force error to see the error label and status readout update. User-edit mutators refuse to change a read-only or disabled field, while programmatic `set_value` and selection movement still work. Style the field from your theme and make sure the error is paired with visible text, not color alone.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-formfield" title="FormField interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-formfield)

## Try it

Click the email field and type; click away to run `OnUnfocus` blur validation against the required `@` and domain checks. Clear the value or enter an invalid address and use Validate to see the error, click Reset to restore `ada@example.com`, or click Force error to inject a server-side error.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::{AutovalidateMode, FormFieldState};

fn name_validator(field: &FormFieldState) -> Option<String> {
    (field.value.trim().len() < 3).then(|| "Enter at least 3 characters".to_owned())
}

fn spawn_field(mut commands: Commands) {
    commands.spawn(
        FormFieldState::new("name", "Your name")
            .autovalidate_mode(Some(AutovalidateMode::OnUnfocus))
            .validator(name_validator)
            .max_length(Some(32)),
    );
}
```
