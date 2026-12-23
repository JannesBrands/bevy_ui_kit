# Md3TextFormField

`Md3TextFormField` adds validation to `Md3TextField`. It mirrors Flutter's `TextFormField`. Use it when a field must check its value and show an error.

## Usage

Create it with `Md3TextFormField::new(label)`. Chain options, then call `.spawn(parent, theme)`.

Spawn creates the standard Material text field under a `ChildSpawnerCommands`. It attaches `Md3TextFormFieldState` to the same entity. That state holds the validator, autovalidation mode, forced text, touched flag, and last-edited bookkeeping.

The returned entity is the field itself. Read `Md3TextFieldState` and `Md3TextFormFieldState` from that one entity.

## Options

| Method | Effect |
| --- | --- |
| `.value(...)` | Set the initial text. |
| `.placeholder(...)` | Set the placeholder text. |
| `.validator(fn(&str) -> Option<String>)` | Set the validator function. |
| `.autovalidate(AutovalidateMode)` | Set when validation runs. See below. |
| `.force_error_text(...)` | Force an error message, or force an empty error decoration. |

## Behaviour

### Validation

`sync_text_form_field_system` runs validation whenever the field state changes. The validator receives the full current text. Return `Some(message)` to mark the field invalid.

| Mode | When it validates |
| --- | --- |
| `Disabled` | Never, automatically. This is the default. |
| `Always` | On every pass. |
| `OnUserInteraction` | After the value changes. |
| `OnUnfocus` | When focus leaves the field. |
| `OnUserInteractionIfError` | While a touched field still has an error. |

Forced error text overrides the validator in every mode. An empty forced string forces an empty error decoration.

The error message lands in the field's error decoration. A newly appearing or changed error is announced assertively for assistive technology.

Form state is read from the component. It is not delivered through a callback. That matches the crate's component-first pattern.

The demo shows on-interaction, on-unfocus, always, valid, forced-error, and access-code-length examples. It has buttons to fill valid or invalid presets and to clear the validated fields. A status pill reports edits and submissions.

## Accessibility

A newly appearing or changed error is announced assertively for assistive technology.

## Limitations

- The wrapper forwards only the label, value, placeholder, validator, and error configuration. It inherits the default filled text-field styling.
- It does not expose variant, counter, prefix/suffix, clear-button, or obscure-text options. Use a configured `Md3TextField` directly if a form needs those decorations.
- The demo's length-validated field is therefore labelled "Access code" and shown in plain text, not as a password.
- Validators are plain function pointers. They capture no state.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3textformfield" title="Md3TextFormField interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3textformfield)

## Try it

1. Edit the **Email** field (`OnUserInteraction`) and type a value. Its validator requires both an `@` and a dot. The message appears or clears as you type.
2. Type into **Full name**, then move focus away. That triggers on-unfocus validation.
3. Notice that the **Username** field shows its error at once, because it validates `Always`.
4. Press `Enter` to see the submission in the status pill.
5. Compare the valid seeded **Contact email**, the forced-error **Seat** field, and the access code that requires at least `8` characters.
6. Use **Fill valid values**, **Fill invalid values**, and **Clear validated fields** to drive the live states. The forced-error field keeps its message.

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
