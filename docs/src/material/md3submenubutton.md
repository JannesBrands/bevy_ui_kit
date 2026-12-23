# Md3SubmenuButton

`Md3SubmenuButton` is a standalone menu button. It mirrors a single `SubmenuButton` outside a menu bar. Clicking it toggles an anchored `Md3Menu` panel.

## Usage

Construct it with `Md3SubmenuButton::new(label)`. Add entries with `.item(Md3MenuItem::new(id, label))` or `.items([...])`.

Call `.spawn(commands, parent, theme)`. It returns `(trigger_entity, menu_entity)`. A button with no entries is disabled automatically.

## Options

| Method | Effect |
| --- | --- |
| `.item(Md3MenuItem)` / `.items([...])` | Add menu entries. |
| `.disabled(bool)` | Disable the button. |
| `.tooltip(...)` | Set the trigger tooltip. |
| `.menu_button_theme_data(...)` | Set the trigger theme data. |
| `.menu_anchor_theme_data(...)` | Set the panel theme data. |

Entries can carry icons, shortcuts, disabled flags, and dividers. They can also carry `.submenu_items(...)` for multi-level menus.

## Behaviour

Activating the trigger opens or closes the panel. It uses the same anchored-menu machinery as dropdowns and the menu bar.

Selecting an entry updates the menu's `selected_index`. It emits `Md3SelectionChanged` on the menu entity. It then closes the panel. Closing without a selection emits `Md3MenuCancelled`.

Submenu rows open on hover. The delay comes from `hover_open_delay_secs` or `hover_open_delay_ms`.

The trigger uses the menu-button theme tokens. The panel uses the anchor-menu theme. Each layers over the active `Md3Theme`. Panel elevation, shape, padding, style, and density follow the `Md3Menu` defaults. They snap under `Md3Theme::reduced_motion`.

Because spawn returns the menu entity, hosts can observe events on either entity. Hosts can also drive `Md3MenuState::open` and `Md3MenuState::close` directly.

The demo shows a **File** button with a nested **Export** submenu (**PDF**, disabled **PNG**, **SVG**). It shows a divider after **Save** and a disabled **Close** entry. It shows an **Edit** button (**Undo** through **Paste**). It also shows an explicitly disabled **Unavailable** button. Choosing a leaf entry reports `Menu selected "<label>"` in the status pill.

## Accessibility

The trigger exposes a button role. The panel and rows use menu and menu-item semantics. The open panel takes keyboard focus for arrow navigation and `Enter` activation. `Escape` or an outside press dismisses it.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3submenubutton" title="Md3SubmenuButton interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3submenubutton)

## Try it

1. Click **File** (tooltip `Open the File menu`) to open its panel.
2. Hover **Export** to reveal the nested submenu (**PDF**, disabled **PNG**, **SVG**). Activate **PDF** to select it and close the panel. The status pill reports `Menu selected "PDF"`.
3. Open **Edit** (tooltip `Open the Edit menu`) and choose an entry, or press `Escape` to close without choosing.
4. Confirm **Close** and **PNG** are disabled. Check that **Unavailable** ignores activation. Compare the tooltips and focus rings on the triggers.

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
