# CupertinoTextFormFieldRow

`CupertinoTextFormFieldRow` is the form-integrated iOS text row. It pairs a leading label with an expanding borderless text field. Use it for labelled fields in a form.

## Usage

Build the row with `CupertinoTextFormFieldRow::new(label)`. Then call `spawn(commands, parent, theme)`.

The spawned row carries `CupertinoTextFormFieldRowState`. It holds the label, inline error, validator metadata, and autovalidate mode. A `FormFieldState` link keeps field edits and form-side value writes synchronized in both directions.

## Options

| Method | Effect |
|---|---|
| `placeholder` | Sets the placeholder text. |
| `value` | Sets the field value. |
| `label` | Sets the leading label. |
| `validator(CupertinoValidatorId)` | Sets a preset validator. |
| `validator_fn(closure)` | Sets a custom validator closure. |
| `autovalidate_mode(AutovalidateMode)` | Sets when validation runs. Default `Disabled`. |
| `text_input_action` | Sets the text input action. |
| `input_formatter` | Sets the input formatter. |
| `text_capitalization` | Sets text capitalization. |
| `select_all_on_focus` | Controls select-all-on-focus behaviour. |
| `text_field(...)` | Replaces the wrapped `CupertinoTextField` wholesale. |

The deprecated `autovalidate(bool)` maps `true` to `OnUserInteraction` and `false` to `Disabled`.

## Behaviour

### Validators

Preset validators are `Required`, `Email`, `MinLength(n)`, and `MaxLength(n)`. Length is counted in grapheme clusters. A custom closure receives the current string. It returns an optional error message.

### When validation runs

- `AutovalidateMode::OnUserInteraction` re-checks after the first edit.
- `AutovalidateMode::OnUnfocus` validates when focus leaves.
- `AutovalidateMode::Always` checks immediately.
- `AutovalidateMode::Disabled` waits for submit or an explicit `validate()` call. This is the default.

### Errors

Invalid values paint an inline error through `CupertinoTextFormFieldErrorText`, in the error colour.

### Submit and save

`Enter` submits the wrapped field. Validation runs once on submit. The row then emits `CupertinoTextFormFieldSaved { entity, value }` on the row entity.

### Appearance

The row itself is not styled as a card. The demo places it inside an inset-grouped surface. Theme typography drives its label and field text.

### Demo

The demo presents a `Create account` form with `Name`, `Email`, and `Password` rows. A second section shows custom and length validators. It also shows the `OnUserInteraction`, `Always`, and `OnUnfocus` autovalidate modes.

A `Validate All` button forces validation. A log panel reports edits and saves. It masks the secure password.

## Accessibility

Invalid values mark the field's accessibility node invalid. They announce the new message assertively.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinotextformfieldrow" title="CupertinoTextFormFieldRow interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinotextformfieldrow)

## Try it

- Clear `Name` or enter an invalid `Email`, then fix it. Watch inline errors appear and disappear under `OnUserInteraction`.
- Press `Enter` to save and log `CupertinoTextFormFieldSaved`.
- `Password` renders bullets and stays masked in the log.
- Press `Validate All` to force validation across every row.
- In the second section, `Username` and `Bio` show prefilled `Always` errors immediately.
- `Nickname` validates only when focus leaves its row.
- Compare the custom `Username` closure and the `MaxLength(20)` `Bio` variants.

## Minimal example

```rust
use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy_ui_foundation::AutovalidateMode;
use bevy_ui_cupertino::components::text_inputs::{
    CupertinoTextFormFieldRow, CupertinoTextFormFieldSaved, CupertinoValidatorId,
};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

fn spawn_form_row(commands: &mut Commands, parent: Entity, theme: &CupertinoThemeData) {
    let row = CupertinoTextFormFieldRow::new("Email")
        .placeholder("name@example.com")
        .validator(CupertinoValidatorId::Email)
        .autovalidate_mode(AutovalidateMode::OnUserInteraction)
        .spawn(commands, parent, theme);
    commands.entity(row).observe(
        |saved: On<CupertinoTextFormFieldSaved>| info!("saved: {}", saved.value),
    );
}
```
