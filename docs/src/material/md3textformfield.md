# Md3TextFormField

`Md3TextFormField` is a thin validation wrapper over `Md3TextField`, mirroring Flutter's `TextFormField`. Create it with `Md3TextFormField::new(label)` and chain `.value(...)`, `.placeholder(...)`, `.validator(fn(&str) -> Option<String>)`, `.autovalidate(AutovalidateMode)`, and `.force_error_text(...)`. Calling `.spawn(parent, theme)` spawns the standard Material text field below a `ChildSpawnerCommands` and attaches `Md3TextFormFieldState` with the validator, autovalidation mode, forced text, touched flag, and last-edited bookkeeping. The returned entity is the field itself, so you can read `Md3TextFieldState` and `Md3TextFormFieldState` from the same entity.

Validation runs in `sync_text_form_field_system` whenever the field state changes. The validator receives the full current text and returns `Some(message)` to mark the field invalid. `AutovalidateMode::Disabled` is the default; `Always` validates on every pass, `OnUserInteraction` after the value changes, `OnUnfocus` when focus leaves, and `OnUserInteractionIfError` while a touched field still has an error. Forced error text overrides the validator in every mode, including forcing an empty error decoration when the string is empty. A newly appearing or changed error is announced assertively for assistive technology, and the message lands in the field's error decoration. The demo shows on-interaction, on-unfocus, always, valid, forced-error, and access-code-length examples, plus buttons that fill valid or invalid presets and clear the validated fields, with a status pill for edits and submissions.

Because the wrapper only forwards the label, value, placeholder, validator, and error configuration, it inherits the default filled text-field styling and does not expose variant, counter, prefix/suffix, clear-button, or obscure-text options; use a configured `Md3TextField` directly if a form needs those decorations (the demo's length-validated field is therefore labelled "Access code" and shown in plain text rather than as a password). Validators are plain function pointers with no captured state, and the form state is read from the component rather than delivered through a callback, matching the crate's component-first pattern.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3textformfield" title="Md3TextFormField interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3textformfield)

## Try it

Edit the Email field (on user interaction) and type a value; its validator requires both an @ and a dot, so the message appears or clears as you type. Type into Full name and move focus away to trigger on-unfocus validation, and notice that the Username field shows its error immediately because it validates always. Press Enter to see the submission reported in the status pill, compare the valid seeded Contact email, forced-error Seat field, and access code requiring at least 8 characters, and use Fill valid values, Fill invalid values, and Clear validated fields to drive the live states; the forced-error field keeps its message.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::AutovalidateMode;
use bevy_ui_material::components::text_inputs::Md3TextFormField;
use bevy_ui_material::Md3Theme;

fn require_email(value: &str) -> Option<String> {
    (!value.contains('@')).then(|| String::from("Enter a valid email"))
}

fn spawn_email_form(mut commands: Commands, theme: Res<Md3Theme>, parent: Entity) {
    commands.entity(parent).with_children(|parent| {
        Md3TextFormField::new("Email")
            .placeholder("ada@example.com")
            .validator(require_email)
            .autovalidate(AutovalidateMode::OnUserInteraction)
            .spawn(parent, &theme);
    });
}
```
