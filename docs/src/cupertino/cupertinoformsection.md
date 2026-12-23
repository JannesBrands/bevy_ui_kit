# CupertinoFormSection

`CupertinoFormSection` groups form rows on a shared card surface with header and footer labels. Use it to collect related fields into one section.

## Usage

Start with `CupertinoFormSection::new()` for the edge-to-edge `Base` style. Or start with `inset_grouped()` for the rounded inset card. Add rows, then spawn the section into its parent. `CupertinoFormSectionRows` holds the grouped surface.

## Options

| Method | Effect |
| --- | --- |
| `header` | Set the header label |
| `footer` | Set the footer label |
| `margin` | Set the margin |
| `row` / `rows` | Add plain `CupertinoFormRow` rows |
| `text_row` / `text_rows` | Add `CupertinoTextFormFieldRow` rows |
| `section_row` / `section_rows` | Add rows wrapped in `CupertinoFormSectionRow` |

## Behaviour

- Hairlines separate adjacent rows.
- Sections accept `CupertinoTextFormFieldRow` builders directly. Labelled text fields share the same card and divider treatment as plain rows.
- Validation belongs to the rows. A `CupertinoFormRow` can carry an explicit `error`, a closure `validator`, or a `CupertinoValidatorId` preset (`Required`, `Email`, `MinLength`, `MaxLength`). A `CupertinoTextFormFieldRow` adds autovalidate modes, error text, and saved/submitted events.
- Errors render in destructive red beneath their row. Helper text stays secondary.
- Rows bind their colours through `CupertinoBgColor` and `CupertinoTextColor`. The section follows theme, brightness, contrast, and RTL changes.

- The demo edits fields and triggers validation to show error and helper states.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinoformsection" title="CupertinoFormSection interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinoformsection)

## Try it

- Edit **Name**, **Email**, or **Password** in the inset-grouped **Account** section. Or press **Validate All** to run the validators.
- Watch error lines appear beneath invalid rows. The status panel reports the validate request.
- Submit a field to see the saved-value status.
- Compare the account section with the base **Preset row validators** section. It shows a validator error, an explicit error, and a helper row.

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
