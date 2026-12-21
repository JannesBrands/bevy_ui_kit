# CupertinoFormRow

`CupertinoFormRow` lays out an iOS form line: an optional `prefix` label or arbitrary `prefix_content`/`prefix_entity`, an end-aligned main child, and optional helper or error text underneath. Create it with `CupertinoFormRow::new(child)` and refine it with `prefix`, `child_content`/`child_entity`, `helper`, `error`, `padding`, `child_min_height`, `validator(closure)`, or `validator_id(CupertinoValidatorId)`. Preset validators cover `Required`, `Email`, `MinLength(n)`, and `MaxLength(n)`. An explicit `error` wins over a validator verdict; without either, the row shows no error. `resolved_error`, `is_invalid`, and `effective_child_text` expose the computed state before or after spawn.

`spawn` renders the standard 20/6/6 dp row padding and a default text child. For a real input, use `spawn_with_child_slot`, which hands you the end-aligned child-slot entity to populate — the same hook `CupertinoTextFormFieldRow` uses to place a borderless `CupertinoTextField`. Note the alignment split: the slot is end-aligned, but an expanding (flex) text field fills the slot and its text stays start-aligned inside the field. Error text paints in destructive red at weight 500 with no tracking, while helper text uses the theme label colour. Row colours are bound through dynamic Cupertino components, so theme switches re-resolve them, and the prefix/child order mirrors under RTL. Use `child_min_height` to reserve space for taller field widgets.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinoformrow" title="CupertinoFormRow interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinoformrow)

## Try it

Edit or clear the Email field in the live validation row to enter an invalid address, and watch the helper line swap to a destructive-red validation error while the status panel reports the invalid message; enter a valid address to restore the helper. Below, compare the static Form row variants: a helper row, a validator-error row, an explicit-error row, and a custom-padding row.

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
