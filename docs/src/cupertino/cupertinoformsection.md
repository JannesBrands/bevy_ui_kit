# CupertinoFormSection

`CupertinoFormSection` groups form rows on a shared card surface with header and footer labels. Start with `CupertinoFormSection::new()` for the edge-to-edge `Base` style or `inset_grouped()` for the rounded inset card, then add `header`, `footer`, and `margin`. Rows can be plain `CupertinoFormRow` values through `row`/`rows`, `CupertinoTextFormFieldRow` values through `text_row`/`text_rows`, or either variant wrapped in `CupertinoFormSectionRow` through `section_row`/`section_rows`. `CupertinoFormSectionRows` holds the grouped surface, and hairlines separate adjacent rows.

Sections also accept `CupertinoTextFormFieldRow` builders directly so labelled text fields share the same card and divider treatment as plain rows. Validation belongs to the rows: a `CupertinoFormRow` can carry an explicit `error`, a closure `validator`, or a `CupertinoValidatorId` preset (`Required`, `Email`, `MinLength`, `MaxLength`), while `CupertinoTextFormFieldRow` adds autovalidate modes, error text, and saved/submitted events. Errors render in destructive red beneath their row while helper text stays secondary. Rows bind their colours through `CupertinoBgColor` and `CupertinoTextColor`, so the section follows theme, brightness, contrast, and RTL changes. The demo edits fields and triggers validation to show error and helper states.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinoformsection" title="CupertinoFormSection interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinoformsection)

## Try it

Edit Name, Email, or Password in the inset-grouped Account section or press Validate All to run the validators, and watch error lines appear beneath invalid rows while the status panel reports the validate request. Submit a field to see the saved-value status, and compare the account section with the base Preset row validators section, which shows a validator error, an explicit error, and a helper row.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::components::containment::{CupertinoFormRow, CupertinoFormSection};
use bevy_ui_cupertino::components::text_inputs::{
    CupertinoTextFormFieldRow, CupertinoValidatorId,
};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

fn spawn_form(commands: &mut Commands, parent: Entity, theme: &CupertinoThemeData) {
    CupertinoFormSection::inset_grouped()
        .header("Account")
        .footer("Changes save automatically.")
        .row(
            CupertinoFormRow::new("jane@example.com")
                .prefix("Email")
                .validator_id(CupertinoValidatorId::Email),
        )
        .text_row(CupertinoTextFormFieldRow::new("Name").placeholder("Jane Doe"))
        .spawn(commands, parent, theme);
}
```
