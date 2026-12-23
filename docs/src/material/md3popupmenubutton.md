# Md3PopupMenuButton

`Md3PopupMenuButton` pairs an icon-button trigger with a Material 3 popup menu. Use it when a button must open a short list of actions.

## Usage

Start with `Md3PopupMenuButton::new()`. It uses the default `MoreVert` icon. Call `.spawn(commands, parent, theme)`. It returns `(button_entity, menu_entity)`.

For a custom trigger, call `.spawn_with_child(commands, parent, theme, |child| { ... })`. It builds the child subtree inside a text-variant button. Toggle and menu behaviour stay the same.

## Options

| Method | Effect |
| --- | --- |
| `.icon(Md3IconId)` | Set the trigger icon. |
| `.tooltip(...)` | Set the trigger tooltip. |
| `.items([...])` | Set all menu entries. |
| `.item(...)` | Add one menu entry. |
| `.disabled(bool)` | Disable the button. A disabled button is inert. |
| `.offset(...)` | Set the menu offset. |
| `.elevation(...)` | Set the menu elevation. |
| `.shape(...)` | Set the menu shape. |
| `.menu_padding(...)` | Set the menu padding. |
| `.position(Md3PopupMenuPosition)` | Place the menu. `Md3PopupMenuPosition::Over` is the default. It places the panel over the button. |
| `.initial_value_index(...)` | Set the initial value by index. |
| `.initial_value(id)` | Set the initial value by id. |
| `.padding_dp(...)` | Set the button padding in dp. |
| `.icon_color(...)` | Set the trigger icon colour. |

## Behaviour

- Activating the trigger toggles the popup.
- A button with no entries does nothing.
- The menu spawns with `Md3MenuKind::PopupMenu`.

- Opening takes 300 ms.
- Menu width is clamped to 112–280 dp.
- `.position(...)` can place the panel over the button, or under it.

- Selecting an entry emits `Md3SelectionChanged` on the menu and closes it.
- Opening emits `Md3MenuOpened`.

- Closing without selection emits `Md3MenuCancelled`.
- Entries accept the full `Md3MenuItem` surface. This includes icons, shortcuts, dividers, disabled rows, and nested submenus.

- The popup surface follows the standard menu theme and semantic container roles.
- You can refine it with elevation, shape, padding, and position options.
- Motion settles immediately under `Md3Theme::reduced_motion`.

- Entries use string ids. They emit selection events. They do not invoke callbacks.
- Host code connects `Md3SelectionChanged` to its own command handling.

The demo shows the default `MoreVert` popup. Its tooltip is `More actions`. It has a `Share` submenu with `Copy link` and `Copy code`, plus `Edit` and disabled `Delete`.

A `Settings`-icon popup opens under the button. It has `Account`, `Notifications`, and `Privacy`. The demo also shows a disabled trigger. Choosing an entry reports `Menu selected "<label>"` in the status pill. Dismissing without a selection reports `Popup menu dismissed without a selection`.

## Accessibility

The trigger carries its tooltip as an accessible label. Rows expose menu-item semantics. They support keyboard navigation and Escape dismissal.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3popupmenubutton" title="Md3PopupMenuButton interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3popupmenubutton)

## Try it

- Click the `MoreVert` button with tooltip `More actions` to open its popup.
- Click it again or press Escape to close it without choosing. You see `Popup menu dismissed without a selection`.

- Hover `Share` to reveal its `Copy link` and `Copy code` submenu.
- Activate `Copy link`, `Copy code`, or `Edit`. You see `Menu selected "<label>"`.

- Try `Delete`. It ignores input.
- Try the `Settings`-icon popup. It opens under the button.
- Check the disabled trigger. It does not open.
- Focus a trigger with Tab and open it from the keyboard.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::selection::{Md3MenuItem, Md3PopupMenuButton};
use bevy_ui_material::Md3Theme;

fn spawn_popup_button(mut commands: Commands, theme: Res<Md3Theme>, parent: Entity) {
    let (_button, _menu) = Md3PopupMenuButton::new()
        .tooltip("More actions")
        .items([
            Md3MenuItem::new("share", "Share").submenu_items([
                Md3MenuItem::new("link", "Copy link"),
                Md3MenuItem::new("code", "Copy code"),
            ]),
            Md3MenuItem::new("edit", "Edit").leading_icon("edit"),
            Md3MenuItem::new("delete", "Delete")
                .leading_icon("delete")
                .disabled(),
        ])
        .spawn(&mut commands, parent, &theme);
}
```
