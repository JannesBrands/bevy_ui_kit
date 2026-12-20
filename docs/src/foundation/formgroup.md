# FormGroup

`FormGroupState` groups field copies for form-level validation, mirroring Flutter's `Form`. It is a resource holding `fields: Vec<FormFieldState>`, `submitted`, `valid`, `autovalidate_mode`, and `pop_scope`. Build it with `FormGroupState::new(fields)`; chain `.with_autovalidate(AutovalidateMode::...)` and `.with_can_pop(bool)`. `AutovalidateMode` selects when automatic passes run: `Disabled` (default), `Always`, `OnUserInteraction`, `OnUnfocus`, or `OnUserInteractionIfError`; a field's own `autovalidate_mode` override takes precedence for automatic passes. Use `field` or `field_mut` to edit state, `any_touched`, `has_error`, `is_valid(validator)`, `first_error()`, `save_with`, `reset_to_initial()` or `reset()`, and `clear_all()`; `revision()` rises whenever any field reports a change, acting as an `onChanged` polling substitute.

`validate_with(validator)` is the explicit submit-style pass: it marks `submitted`, validates every field including disabled ones, stores error messages, updates `valid`, and returns whether the whole form passed. `validate_granularly` returns the invalid field IDs in order, `validate_auto_with` runs the automatic policy without marking submitted (returning `None` when no pass ran), and `validate_field_on_blur(id, validator)` handles blur validation for `OnUnfocus` fields. Fields with a forced error keep it and skip the validator. The group owns copies, so hosts must sync edits into the group, for example with `did_change`, if they want group validation to observe them. `with_can_pop(false)` installs a `PopScope` veto for the form as a unit. In the demo, Name starts as `Ada` and Email starts as `ada@example` (invalid); clicking away validates a field on blur, Submit validates both fields through `FormGroupState` and shows per-field errors plus a valid/first-error status, and Reset restores the initial values and clears errors. Validation error presentation is up to the host UI; never rely on color alone.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-formgroup" title="FormGroup interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-formgroup)

## Try it

Edit the Name and Email fields or click away to validate a single field on blur, then click Submit to validate the group and watch per-field errors plus the valid or first-error status readout. Click Reset to restore the initial values (`Ada` and `ada@example`) and clear the error labels.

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
