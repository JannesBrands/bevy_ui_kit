# Md3SubmenuButton

`Md3SubmenuButton` is a standalone Material 3 menu button that toggles an anchored `Md3Menu` panel of entries, mirroring a single `SubmenuButton` outside a menu bar. Construct it with `Md3SubmenuButton::new(label)` and add entries through `.item(Md3MenuItem::new(id, label))` or `.items([...])`. Optional `.disabled(bool)`, `.tooltip(...)`, `.menu_button_theme_data(...)`, and `.menu_anchor_theme_data(...)` calls refine it. `.spawn(commands, parent, theme)` returns `(trigger_entity, menu_entity)`. A button with no entries is disabled automatically, matching the Material behavior.

Activating the trigger opens or closes its panel through the same anchored-menu machinery used by dropdowns and the menu bar. Selecting an entry updates the menu's `selected_index`, emits `Md3SelectionChanged` on the menu entity, and closes the panel, while closing without a selection emits `Md3MenuCancelled`. Entries can carry icons, shortcuts, disabled flags, dividers, and further `.submenu_items(...)` for multi-level menus; submenu rows open on hover after their configured `hover_open_delay_secs` or `hover_open_delay_ms`. The demo shows a File button with a nested Export submenu (PDF, disabled PNG, SVG), a divider after Save, and a disabled Close entry; an Edit button (Undo through Paste); and an explicitly disabled Unavailable button. Choosing a leaf entry reports `Menu selected "<label>"` in the status pill.

The trigger uses the menu-button theme tokens and the panel uses the anchor-menu theme, each layered over the active `Md3Theme`; panel elevation, shape, padding, style, and density follow the `Md3Menu` defaults and snap under `Md3Theme::reduced_motion`. The trigger exposes a button role, while the panel and rows use menu and menu-item semantics; the open panel takes keyboard focus for arrow navigation and Enter activation, and Escape or an outside press dismisses it. Because the button returns the menu entity, hosts can observe events on either entity or drive `Md3MenuState::open`/`close` directly.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3submenubutton" title="Md3SubmenuButton interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3submenubutton)

## Try it

Click File (tooltip `Open the File menu`) to open its panel; hover Export to reveal the nested submenu (PDF, disabled PNG, SVG), and activate PDF to select it and close the panel (reported as `Menu selected "PDF"`). Open Edit (tooltip `Open the Edit menu`) and choose an entry, or press Escape to close without choosing. Confirm Close and PNG are disabled, check that Unavailable ignores activation, and compare the tooltips and focus rings on the triggers.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::selection::{Md3MenuItem, Md3SubmenuButton};
use bevy_ui_material::Md3Theme;

fn spawn_file_button(mut commands: Commands, theme: Res<Md3Theme>, parent: Entity) {
    let (_trigger, _menu) = Md3SubmenuButton::new("File")
        .tooltip("Open the File menu")
        .items([
            Md3MenuItem::new("new", "New"),
            Md3MenuItem::new("export", "Export").submenu_items([
                Md3MenuItem::new("pdf", "PDF"),
                Md3MenuItem::new("png", "PNG").disabled(),
            ]),
            Md3MenuItem::new("close", "Close").disabled(),
        ])
        .spawn(&mut commands, parent, &theme);
}
```
