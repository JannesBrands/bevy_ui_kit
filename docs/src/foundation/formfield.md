# FormField

`FormFieldState` is the headless editing and validation state for one text field. Use it for state and validation. Your host or design system paints the field.

## Usage

Construct it with `FormFieldState::new(id, placeholder)`. Start from a value with `.with_value(...)`.

It is a component, not a rendered widget. The foundation supplies state, editing semantics, and the headless keyboard drain, `handle_form_field_keyboard_system`. A host or design-system text field paints the value, placeholder, and error.

## Options

| Method | Effect |
| --- | --- |
| `masked(bool)` | Sets masked editing. |
| `read_only(bool)` | Sets read-only state. |
| `disabled(bool)` | Disables the field. |
| `enabled(bool)` | Enables the field. |
| `max_length(Option<usize>)` | Limits length, in grapheme clusters. |
| `autovalidate_mode(Option<AutovalidateMode>)` | Overrides a group's mode. |
| `validator(fn(&FormFieldState) -> Option<String>)` | Runs automatic blur validation. |

## Behaviour

The state exposes UTF-8-safe editing methods: `insert_str`, `insert_char`, `backspace`, `delete_forward`, and `paste_text`. It also exposes selection and caret movements, `undo` and `redo`, `set_value`, `reset_to_initial`, `validate_with`, `is_valid_with`, `force_error`, `did_change`, and `clear_error`.

Caret and selection indices count extended grapheme clusters. `revision()` is a monotone change counter. Blur validation runs the stored validator. `validate_form_fields_on_blur_system` runs it on `OnUnfocus` fields and announces errors.
- While Bevy's native `TextInputPlugin` is active, the foundation mirrors fields to native text input components. It projects native edits back.
- Otherwise, it drains Bevy `Ime` messages itself.
- User-edit mutators refuse to change a read-only or disabled field. Programmatic `set_value` and selection movement still work.
- Style the field from your theme. Pair the error with visible text, not colour alone.

In the demo, edit the email field and click away to validate on blur. Use Validate, Reset, and Force error. The error label and status readout update.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-formfield" title="FormField interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-formfield)

## Try it

1. Click the email field and type.
2. Click away. `OnUnfocus` blur validation runs against the required `@` and domain checks.
3. Clear the value, or enter an invalid address. Use Validate to see the error.
4. Click Reset to restore `ada@example.com`.
5. Click Force error to inject a server-side error.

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
