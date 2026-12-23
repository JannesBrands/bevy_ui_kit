# Md3DropdownMenu

`Md3DropdownMenu` combines a Material 3 text-field trigger with an attached `Md3Menu` panel. Use it when the selection should show in a text field.

## Usage

Build it with `Md3DropdownMenu::new(label)`. The `label` is the floating field label. It is not the current value.

Add entries with `.item(Md3MenuItem::new(id, label))` or `.items([...])`. Then call `.spawn(commands, parent, theme)`.

`.spawn(commands, parent, theme)` returns the root entity. It carries `Md3DropdownMenuState`.

## Options

| Method | Effect |
| --- | --- |
| `.selected_index(...)` | Sets the selected index. |
| `.initial_selection_value(...)` | Sets the initial selection value. |
| `.initial_text(...)` | Sets the initial text. |
| `.hint_text(...)` | Sets the hint text. |
| `.helper_text(...)` | Sets the helper text. |
| `.error_text(...)` | Sets the error text. |
| `.disabled()` | Disables the dropdown. A disabled dropdown does not open. |
| `.width(dp)` | Sets the width. |
| `.menu_height(dp)` | Sets the menu height. |
| `.select_only(bool)` | Sets select-only behaviour. |
| `.close_behavior(Md3DropdownCloseBehavior)` | Sets the close behaviour. |
| `.theme_data(Md3DropdownMenuThemeData)` | Sets the theme data. |

## Behaviour

### Selection

- Selecting an entry writes its label into the field.
- Selecting an entry updates `selected_index`.
- Selecting an entry closes the attached menu according to `close_behavior`.
- Selecting an entry emits `Md3DropdownMenuSelected` with the root entity, optional index, displayed text, and committed item id.

### Search and filter

- `enable_search` is on by default. Typing highlights the first matching entry. The full list stays visible.
- `enable_filter` is off by default. Turning it on narrows the list.
- Filtering uses the default case-insensitive substring matcher. Or use `.filter_callback(...)`.

### Appearance and motion

- The trigger inherits filled text-field decoration and semantic roles.
- The attached panel follows menu container and elevation tokens.
- Motion snaps under `Md3Theme::reduced_motion`.

### Host control

- Drive the control through `Md3DropdownMenuState`. Its methods are `set_text`, `select_index`, `clear_selection`, and `selected_value`.
- Or trigger `Md3DropdownOpenRequested` and `Md3DropdownCloseRequested` on the root entity.

### Demo

- `Flavor` is preselected to `Vanilla`.
- `Size` has hint `Choose a size` and no selection.
- `Place` is preselected to `Home`. Its leading icon mirrors the selection.
- `Delivery` has helper text `Arrives in 3–5 days`.
- `Country` has error text `Shipping is unavailable here`.
- `Locked` is the disabled dropdown, at `Option A`.
- `Fruit` has hint `Type to filter`, with filter and search enabled.
- The status pill reports `Dropdown selected #<n> "<text>" (value "<value>")` after selection.

## Accessibility

- The field is focusable.
- Use arrow-key menu navigation. Use `Enter` to select. Use `Escape` to dismiss.

## Limitations

- Item ids and values are strings only. Generic typed payloads are not modeled.
- Map committed ids to application data in an observer.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3dropdownmenu" title="Md3DropdownMenu interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3dropdownmenu)

## Try it

- Click each dropdown field to open its menu. Then choose an entry. The label replaces the field text. The status pill reports `Dropdown selected #<n> "<text>" (value "<value>")`.
- In the `Fruit` filter dropdown, type while the menu is open. Narrow the list or see search highlighting.
- Use the arrow keys and `Enter` to select without the pointer.
- Compare the `Flavor`, `Place` (leading icon), `Delivery` (helper), `Country` (error), and `Locked` (disabled) triggers.
- Verify the disabled `Locked` dropdown does not open.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::selection::{Md3DropdownMenu, Md3MenuItem};
use bevy_ui_material::Md3Theme;

fn spawn_dropdown(mut commands: Commands, theme: Res<Md3Theme>, parent: Entity) {
    Md3DropdownMenu::new("")
        .items([
            Md3MenuItem::new("circle", "Alpha"),
            Md3MenuItem::new("square", "Beta"),
            Md3MenuItem::new("star", "Gamma"),
        ])
        .selected_index(0)
        .helper_text("Choose a shape")
        .spawn(&mut commands, parent, &theme);
}
```
