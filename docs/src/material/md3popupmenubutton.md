# Md3PopupMenuButton

`Md3PopupMenuButton` pairs an icon-button trigger with a Material 3 popup menu. Start with `Md3PopupMenuButton::new()`, which uses the default `MoreVert` icon, then configure `.icon(Md3IconId)`, `.tooltip(...)`, `.items([...])`, `.item(...)`, `.disabled(bool)`, `.offset(...)`, `.elevation(...)`, `.shape(...)`, `.menu_padding(...)`, `.position(Md3PopupMenuPosition)`, `.initial_value_index(...)`, `.initial_value(id)`, `.padding_dp(...)`, and `.icon_color(...)`. `.spawn(commands, parent, theme)` returns `(button_entity, menu_entity)`. For a custom trigger, `.spawn_with_child(commands, parent, theme, |child| { ... })` builds the child subtree inside a text-variant button while keeping the same toggle and menu behavior.

Activating the trigger toggles the popup; a button with no entries does nothing, and a disabled button is inert. The menu spawns with `Md3MenuKind::PopupMenu`, so its opening runs in 300 ms, width is clamped to 112–280 dp, and `.position(...)` can place the panel over the button (the default `Md3PopupMenuPosition::Over`) or under it. Selecting an entry emits `Md3SelectionChanged` on the menu and closes it; opening emits `Md3MenuOpened` and closing without selection emits `Md3MenuCancelled`. Entries accept the full `Md3MenuItem` surface, including icons, shortcuts, dividers, disabled rows, and nested submenus. The demo shows the default MoreVert popup (tooltip `More actions`) with a Share submenu (Copy link, Copy code), Edit, and disabled Delete; a Settings-icon popup that opens under the button (Account, Notifications, Privacy); and a disabled trigger. Choosing an entry reports `Menu selected "<label>"` in the status pill, and dismissing without a selection reports `Popup menu dismissed without a selection`.

The popup surface follows the standard menu theme and semantic container roles and can be refined with elevation, shape, padding, and position options; motion settles immediately under `Md3Theme::reduced_motion`. The trigger carries its tooltip as an accessible label, and rows expose menu-item semantics with keyboard navigation and Escape dismissal. Menu entries use string ids and emit selection events rather than invoking callbacks, so the host connects `Md3SelectionChanged` to its own command handling.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3popupmenubutton" title="Md3PopupMenuButton interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3popupmenubutton)

## Try it

Click the MoreVert button (tooltip `More actions`) to open its popup, then click it again or press Escape to close it without choosing (`Popup menu dismissed without a selection`). Hover Share to reveal its Copy link/Copy code submenu, and activate Copy link, Copy code, or Edit to see `Menu selected "<label>"` reported; confirm Delete ignores input. Try the Settings-icon popup, which opens under the button, then verify the Disabled trigger does not open. Focus a trigger with Tab and open it from the keyboard.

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
