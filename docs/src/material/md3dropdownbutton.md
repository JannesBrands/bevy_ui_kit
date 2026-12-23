# Md3DropdownButton

`Md3DropdownButton` is the classic underlined Material dropdown trigger. It opens an anchored `Md3Menu` overlay. Use it when the user must choose one entry from a list.

## Usage

Create it with `Md3DropdownButton::new()`. Populate it with the item methods below. Then call `.spawn(commands, parent, theme)`.

`.spawn(commands, parent, theme)` returns the root entity. The root entity carries `Md3DropdownButtonState`.

## Options

| Method | Effect |
| --- | --- |
| `.items([...])` | Adds items. |
| `.item(...)` | Adds an item. |
| `.item_with_value(label, value)` | Adds an item with a committed value. |
| `.items_with_values([...])` | Adds items with values. |
| `.item_typed(Md3DropdownButtonItem)` | Adds a typed entry. |
| `.items_typed(...)` | Adds typed entries. |
| `.selected_index(...)` | Sets the selected index. |
| `.hint(...)` | Sets the hint shown until an entry is chosen. |
| `.disabled_hint(...)` | Sets the hint shown when disabled. |
| `.disabled(bool)` | A disabled dropdown ignores activation. |
| `.is_dense(bool)` | Sets the dense layout. |
| `.is_expanded(bool)` | Sets the expanded layout. |
| `.item_height(dp)` | Sets the item height. Default is `48 dp`. |
| `.width(dp)` | Sets the width. |
| `.elevation(dp)` | Sets the overlay elevation. Default is `8 dp`. |
| `.dropdown_color(...)` | Sets the dropdown colour. |
| `.menu_max_height(...)` | Sets the menu maximum height. |
| `.border_radius(...)` | Sets the border radius. |
| `.alignment(Md3DropdownButtonAlignment)` | Sets the alignment. |
| `.show_underline(bool)` | Sets underline visibility. |
| `.underline_color(...)` | Sets the underline colour. |
| `.underline_height(dp)` | Sets the underline height. |
| `.enable_feedback(bool)` | Sets whether feedback is enabled. |
| `.icon(entity)` | Sets a custom icon slot. |
| `.underline(entity)` | Sets a custom underline slot. |
| `.selected_item_formatter(usize, &str)` | Its result replaces the trigger label. |

## Behaviour

### Display and selection

- The trigger displays the selected entry label. It displays the hint until an entry is chosen.
- Activating the trigger opens the menu. The menu is anchored to the button.
- Activating an enabled entry updates `selected_index`. It writes the trigger label, or the `.selected_item_formatter(usize, &str)` result.
- Activating an enabled entry emits `Md3DropdownButtonSelected` with index, text, and committed value. It closes the menu.
- Disabled entries are skipped.
- Values default to labels for label-only entries. Hosts commit stable ids through `.item_with_value`.

### Appearance and motion

- The trigger underline uses outline-variant roles.
- The overlay menu follows menu theme tokens. Builder overrides apply for elevation, colour, radius, height, and density.
- Opening and closing transitions snap under `Md3Theme::reduced_motion`.

### Demo

- The demo shows `Alpha`, preselected, and a hint-only trigger. The hint trigger shows `Select a size` with entries `Small`, `Medium`, and `Large`, and no selection.
- The demo shows a dense `Week` trigger. Entries are `Day`, `Week`, and `Month`. `Week` is preselected.
- The demo shows typed values `One` (`1`) and `Two` (`2`). The entry `Unavailable` is disabled.
- The demo shows an expanded centered `Green` trigger. Entries are `Red`, `Green`, and `Blue`.
- The demo shows a disabled `Locked A` trigger.
- The status pill reports `Dropdown button selected "<text>" (#<n>) with value "<value>"` on selection.

## Accessibility

- The trigger exposes a button role with expanded state.
- Rows use menu-item semantics.
- Rows support keyboard navigation and `Escape` dismissal.

## Limitations

- Entry payloads stay string-based. There is no generic value type.
- Selecting an entry emits an event. It does not call a callback. Host code should observe `Md3DropdownButtonSelected`.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3dropdownbutton" title="Md3DropdownButton interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3dropdownbutton)

## Try it

- Click a dropdown-button trigger to open its menu. `Alpha` starts preselected. The hint trigger shows `Select a size` with no selection.
- Move through the entries. Choose one. See the trigger label update and the status pill report `Dropdown button selected "<text>" (#<n>) with value "<value>"`.
- In the typed-values dropdown, try the disabled `Unavailable` entry. Confirm it ignores activation.
- Compare the dense `Week` and expanded centered `Green` triggers.
- Verify the disabled `Locked A` dropdown does not open. Its disabled hint is `Unavailable`.
- Press `Tab` to focus a trigger. Open it with the keyboard. Select with `Enter` or dismiss with `Escape`.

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
