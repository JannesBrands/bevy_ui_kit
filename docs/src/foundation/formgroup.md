# FormGroup

`FormGroupState` groups copies of form fields for form-level validation, mirroring Flutter's `Form`. Use it when several fields must be validated together on submit, on blur, or automatically.

## Usage

`FormGroupState` is a resource. It holds `fields: Vec<FormFieldState>` plus `submitted`, `valid`, `autovalidate_mode`, and `pop_scope`.

Build it with `FormGroupState::new(fields)` and insert it as a resource. Chain `.with_autovalidate(AutovalidateMode::...)` and `.with_can_pop(bool)` to set options.

## Options

`AutovalidateMode` selects when automatic validation passes run. The values are `Disabled` (the default), `Always`, `OnUserInteraction`, `OnUnfocus`, and `OnUserInteractionIfError`.

A field's own `autovalidate_mode` override takes precedence over the group mode for automatic passes.

| Method | Effect |
| --- | --- |
| `.with_autovalidate(AutovalidateMode::...)` | Set the group's automatic validation mode. |
| `.with_can_pop(bool)` | `false` installs a `PopScope` veto for the form as a unit. |

## Behaviour

- `validate_with(validator)` is the explicit submit-style pass. It marks `submitted`, validates every field including disabled ones, stores error messages, updates `valid`, and returns whether the whole form passed.
- `validate_granularly` returns the invalid field IDs in order. `validate_auto_with` runs the automatic policy without marking `submitted` and returns `None` when no pass ran.
- `validate_field_on_blur(id, validator)` handles blur validation for `OnUnfocus` fields.
- Fields with a forced error keep that error and skip the validator.
- Use `field` or `field_mut` to edit state. Use `any_touched`, `has_error`, `is_valid(validator)`, `first_error()`, `save_with`, `reset_to_initial()` or `reset()`, and `clear_all()` to inspect or reset the group.
- `revision()` rises whenever any field reports a change. It acts as an `onChanged` polling substitute.

In the demo, `Name` starts as `Ada` and `Email` starts as `ada@example`, which is invalid. Clicking away validates a field on blur. `Submit` validates both fields through `FormGroupState` and shows per-field errors plus a valid/first-error status. `Reset` restores the initial values and clears errors.

## Accessibility

Validation error presentation is up to the host UI. Never rely on color alone.

## Limitations

The group owns copies of its fields. Hosts must sync edits into the group, for example with `did_change`, if they want group validation to observe them.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-formgroup" title="FormGroup interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-formgroup)

## Try it

1. Edit `Name` or `Email`, or click away to validate a single field on blur.
2. Click `Submit` to validate the group. Watch the per-field errors and the valid or first-error status.
3. Click `Reset` to restore the initial values `Ada` and `ada@example` and clear the error labels.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::{AutovalidateMode, FormFieldState, FormGroupState};

fn spawn_form(mut commands: Commands) {
    let fields = vec![
        FormFieldState::new("email", "Email").with_value(""),
        FormFieldState::new("name", "Name").with_value("Ada"),
    ];
    commands.insert_resource(
        FormGroupState::new(fields)
            .with_autovalidate(AutovalidateMode::OnUserInteraction)
            .with_can_pop(false),
    );
}

fn submit_form(mut form: ResMut<FormGroupState>) {
    let valid = form.validate_with(|field| match field.id.as_str() {
        "email" if !field.value.contains('@') => Some("Enter a valid email".to_owned()),
        "name" if field.value.is_empty() => Some("Name is required".to_owned()),
        _ => None,
    });
    info!("form valid: {valid}, first error: {:?}", form.first_error());
}
```
