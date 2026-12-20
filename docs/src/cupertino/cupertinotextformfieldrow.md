# CupertinoTextFormFieldRow

`CupertinoTextFormFieldRow` is the form-integrated iOS text row: a leading label paired with an expanding borderless text field. Build it with `CupertinoTextFormFieldRow::new(label)`, then set `placeholder`, `value`, `label`, `validator(CupertinoValidatorId)`, `validator_fn(closure)`, `autovalidate_mode(AutovalidateMode)` (default `Disabled`), `text_input_action`, `input_formatter`, `text_capitalization`, `select_all_on_focus`, or replace the wrapped `CupertinoTextField` wholesale with `text_field(...)`. The preset validators are `Required`, `Email`, `MinLength(n)`, and `MaxLength(n)`, with length counted in grapheme clusters; custom closures receive the current string and return an optional error message. The deprecated `autovalidate(bool)` maps `true` to `OnUserInteraction` and `false` to `Disabled`.

The spawned row carries `CupertinoTextFormFieldRowState` (label, inline error, validator metadata, and autovalidate mode) and a `FormFieldState` link that keeps field edits and form-side value writes synchronized in both directions. Invalid values paint an inline error through `CupertinoTextFormFieldErrorText` in the error color, mark the field's accessibility node invalid, and announce the new message assertively. Enter submits the wrapped field: validation runs once on submit and the row emits `CupertinoTextFormFieldSaved { entity, value }` on the row entity. `AutovalidateMode::OnUserInteraction` re-checks after the first edit, `OnUnfocus` validates when focus leaves, `Always` checks immediately, and `Disabled` waits for submit or an explicit `validate()` call. The row itself is not styled as a card; the demo places it inside an inset-grouped surface, with theme typography driving its label and field text.

The demo presents a Create account form with Name, Email, and Password rows plus a second section showing custom and length validators and the OnUserInteraction, Always, and OnUnfocus autovalidate modes. A Validate All button forces validation, and a log panel reports edits and saves while masking the secure password.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinotextformfieldrow" title="CupertinoTextFormFieldRow interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinotextformfieldrow)

## Try it

Clear Name or enter an invalid Email, then fix it to watch inline errors appear and disappear under OnUserInteraction; press Enter to save and log CupertinoTextFormFieldSaved. Password renders bullets and stays masked in the log. Validate All forces validation across every row. In the second section, Username and Bio show prefilled Always errors immediately, while Nickname validates only when focus leaves its row; compare the custom Username closure and MaxLength(20) Bio variants.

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
