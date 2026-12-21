# Md3DropdownButton

`Md3DropdownButton` is the classic underlined Material dropdown trigger that opens an anchored `Md3Menu` overlay. Create it with `Md3DropdownButton::new()` and populate it using `.items([...])`, `.item(...)`, `.item_with_value(label, value)`, `.items_with_values([...])`, or typed entries via `.item_typed(Md3DropdownButtonItem)` and `.items_typed(...)`. Appearance and behavior options include `.selected_index(...)`, `.hint(...)`, `.disabled_hint(...)`, `.disabled(bool)`, `.is_dense(bool)`, `.is_expanded(bool)`, `.item_height(dp)` (default 48 dp), `.width(dp)`, `.elevation(dp)` (default 8 dp), `.dropdown_color(...)`, `.menu_max_height(...)`, `.border_radius(...)`, `.alignment(Md3DropdownButtonAlignment)`, `.show_underline(bool)`, `.underline_color(...)`, `.underline_height(dp)`, `.enable_feedback(bool)`, and custom `.icon(entity)` or `.underline(entity)` slots. `.spawn(commands, parent, theme)` returns the root entity carrying `Md3DropdownButtonState`.

The trigger displays the selected entry label or the hint until an entry is chosen. Activating it opens the menu anchored to the button; activating an enabled entry updates `selected_index`, writes the trigger label (or the `.selected_item_formatter(usize, &str)` result), emits `Md3DropdownButtonSelected` with index, text, and committed value, and closes the menu. Disabled entries are skipped, and a disabled dropdown ignores activation. Values default to labels for label-only entries, letting hosts commit stable ids through `.item_with_value`. The demo shows Alpha preselected, a hint-only trigger (`Select a size`, Small/Medium/Large, no selection), a dense Week trigger (Day/Week/Month, Week preselected), typed values One (`1`) and Two (`2`) with a disabled Unavailable entry, an expanded centered Green trigger (Red/Green/Blue), and a disabled Locked A trigger; a status pill reports `Dropdown button selected "<text>" (#<n>) with value "<value>"` on selection.

The trigger underline uses outline-variant roles, and the overlay menu follows menu theme tokens with the builder's elevation, colour, radius, height, and density overrides. The trigger exposes a button accessibility role with expanded state, while rows use menu-item semantics with keyboard navigation and Escape dismissal; opening and closing transitions snap under `Md3Theme::reduced_motion`. Entry payloads stay string-based — there is no generic value type — and selecting an entry emits an event rather than calling a callback, so host code should observe `Md3DropdownButtonSelected`.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3dropdownbutton" title="Md3DropdownButton interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3dropdownbutton)

## Try it

Click a dropdown-button trigger to open its menu (Alpha starts preselected; the hint trigger shows `Select a size` with no selection), move through its entries, and choose one to see the trigger label update and the status pill report `Dropdown button selected "<text>" (#<n>) with value "<value>"`. In the typed-values dropdown try the disabled Unavailable entry to confirm it ignores activation, compare the dense Week and expanded centered Green triggers, and verify the disabled Locked A dropdown (disabled hint `Unavailable`) does not open. Press Tab to focus a trigger, open it with the keyboard, and select with Enter or dismiss with Escape.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::selection::Md3DropdownButton;
use bevy_ui_material::Md3Theme;

fn spawn_dropdown_button(mut commands: Commands, theme: Res<Md3Theme>, parent: Entity) {
    Md3DropdownButton::new()
        .item_with_value("Small", "sm")
        .item_with_value("Medium", "md")
        .item_with_value("Large", "lg")
        .selected_index(1)
        .hint("Choose a size")
        .spawn(&mut commands, parent, &theme);
}
```
