# Md3DropdownMenu

`Md3DropdownMenu` combines a Material 3 text-field trigger with an attached `Md3Menu` panel. Build it with `Md3DropdownMenu::new(label)`, where `label` is the floating field label rather than the current value, then add entries with `.item(Md3MenuItem::new(id, label))` or `.items([...])`. Configure it using `.selected_index(...)`, `.initial_selection_value(...)`, `.initial_text(...)`, `.hint_text(...)`, `.helper_text(...)`, `.error_text(...)`, `.disabled()`, `.width(dp)`, `.menu_height(dp)`, `.select_only(bool)`, `.close_behavior(Md3DropdownCloseBehavior)`, and `.theme_data(Md3DropdownMenuThemeData)`. `.spawn(commands, parent, theme)` returns the root entity carrying `Md3DropdownMenuState`.

Selecting an entry writes its label into the field, updates `selected_index`, closes the attached menu according to `close_behavior`, and emits `Md3DropdownMenuSelected` with the root entity, optional index, displayed text, and committed item id. By default `enable_search` is on, so typing highlights the first matching entry while the full list stays visible; `enable_filter` is off, but turning it on narrows the list using the default case-insensitive substring matcher or `.filter_callback(...)`. The demo shows Flavor preselected to Vanilla, Size with hint `Choose a size` and no selection, Place preselected to Home with a leading icon mirroring the selection, Delivery with helper text `Arrives in 3–5 days`, Country with error text `Shipping is unavailable here`, Locked/Option A disabled, and Fruit with hint `Type to filter` and filter/search enabled; a status pill reports `Dropdown selected #<n> "<text>" (value "<value>")` after selection.

The trigger inherits filled text-field decoration and semantic roles, while the attached panel follows menu container and elevation tokens. Hosts can drive the control through `Md3DropdownMenuState` (`set_text`, `select_index`, `clear_selection`, `selected_value`) or trigger `Md3DropdownOpenRequested` and `Md3DropdownCloseRequested` on the root entity. The field is focusable with arrow-key menu navigation, Enter selection, and Escape dismissal; motion snaps under `Md3Theme::reduced_motion`. Item ids and values are strings only — generic typed payloads are not modeled — so map committed ids to application data in an observer.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3dropdownmenu" title="Md3DropdownMenu interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3dropdownmenu)

## Try it

Click each dropdown field to open its menu, then choose an entry: the label replaces the field text and the status pill reports `Dropdown selected #<n> "<text>" (value "<value>")`. In the Fruit filter dropdown, type while the menu is open to narrow the list or see search highlighting; use the arrow keys and Enter to select without the pointer. Compare the Flavor, Place (leading icon), Delivery (helper), Country (error), and Locked (disabled) triggers, and verify the disabled Locked dropdown does not open.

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
