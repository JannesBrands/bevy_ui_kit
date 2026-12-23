# CupertinoFormRow

`CupertinoFormRow` lays out an iOS form line with a prefix, a main child, and helper or error text underneath. Use it for a single labelled form entry with optional validation.

## Usage

Create a row with `CupertinoFormRow::new(child)`. Set the prefix with `prefix`, or use arbitrary `prefix_content` or `prefix_entity`. Set the main child with `child_content` or `child_entity`. Call `spawn` to render the row with a default text child. Or call `spawn_with_child_slot` to populate the end-aligned child slot yourself.

This is the same hook `CupertinoTextFormFieldRow` uses to place a borderless `CupertinoTextField`.

## Options

| Method | Effect |
| --- | --- |
| `prefix` | Set the prefix label |
| `prefix_content` / `prefix_entity` | Set arbitrary prefix content |
| `child_content` / `child_entity` | Set the main child |
| `helper` | Set helper text underneath |
| `error` | Set error text; an explicit error wins over a validator verdict |
| `padding` | Set the padding |
| `child_min_height` | Reserve space for taller field widgets |
| `validator(closure)` | Set a validator closure |
| `validator_id(CupertinoValidatorId)` | Use a preset validator: `Required`, `Email`, `MinLength(n)`, or `MaxLength(n)` |

## Behaviour

- `spawn` renders the standard 20/6/6 dp row padding and a default text child.
- The slot is end-aligned. An expanding (flex) text field fills the slot, and its text stays start-aligned inside the field.
- Without an explicit error or a validator verdict, the row shows no error. `resolved_error`, `is_invalid`, and `effective_child_text` expose the computed state before or after spawn.
- Error text paints in destructive red at weight 500 with no tracking. Helper text uses the theme label colour.
- Row colours are bound through dynamic Cupertino components. Theme switches therefore re-resolve the colours. The prefix/child order mirrors under RTL.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinoformrow" title="CupertinoFormRow interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinoformrow)

## Try it

- Edit or clear the **Email** field in the live validation row to enter an invalid address.
- Watch the helper line swap to a destructive-red validation error. The status panel reports the invalid message.
- Enter a valid address to restore the helper.
- Compare the static variants below: a helper row, a validator-error row, an explicit-error row, and a custom-padding row.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::components::containment::CupertinoFormRow;
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

fn spawn_row(commands: &mut Commands, parent: Entity, theme: &CupertinoThemeData) {
    CupertinoFormRow::new("jane@example.com")
        .prefix("Email")
        .helper("We never share your address.")
        .validator(|value| {
            (!value.contains('@')).then(|| "Enter a valid email address".to_owned())
        })
        .spawn(commands, parent, theme);
}
```
