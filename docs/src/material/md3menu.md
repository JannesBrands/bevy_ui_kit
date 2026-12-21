# Md3Menu

`Md3Menu` is the Material 3 popup surface used for menus, context menus, dropdown panels, and inline previews. Build it with `Md3Menu::new()` and add entries using `.item(Md3MenuItem::new(id, label))` or `.items([...])`. Entries support `.leading_icon(...)`, `.trailing_icon(...)`, `.shortcut(...)`, `.selected()`, `.disabled()`, `.divider_after()`, and nested `.submenu_items([...])`. The panel itself offers `.opened()` (pinned open, ideal for inline previews), `.style(Md3MenuStyle::Standard | Vibrant)`, `.density(Md3MenuDensity::Baseline | VerticalExpressive)`, `.max_height(dp)`, `.gap(dp)`, `.dividers()`, `.disabled()`, `.offset(...)`, `.alignment_offset(...)`, `.anchor(Md3MenuAnchor)`, `.dropdown(trigger)`, and `.context_menu(cursor)`. `.spawn(commands, parent, theme)` returns the menu entity carrying `Md3MenuState`.

Rows are 48 dp tall and participate in Bevy's menu focus system: pointer hover highlights, keyboard navigation moves focus between rows, and activating a row closes the menu, records `selected_index`, and emits `Md3SelectionChanged` followed by `Md3Dismissed` with the action reason. Opening emits `Md3MenuOpened`; dismissing without a selection emits `Md3MenuCancelled`. Setting `.kind(Md3MenuKind::PopupMenu)` clamps width to 112–280 dp and opens faster than the intrinsic-width anchor and dropdown kinds. The demo presents Standard (selected New window with Ctrl+N shortcut, Open, Save with Ctrl+S shortcut and a divider after it, disabled Delete), Vibrant (Cut, Copy, Paste), and Expressive density (Home, Profile, Settings) inline previews, each with its own Toggle standard / Toggle vibrant / Toggle expressive button. The selected entry carries no fill in the inline preview (the selection is exposed to assistive technology only there); popup menus receive the highlight fill instead.

Surface colour comes from semantic container roles (`SurfaceContainer` for standard, `SecondaryContainer` for vibrant), with `.elevation(...)`, `.shape(...)`, `.menu_padding(...)`, `.background_token(...)`, and `.theme_data(Md3MenuThemeData)` overrides. Density changes row gaps and corner radius, and the open/close height fade snaps under `Md3Theme::reduced_motion`. Rows expose menu-item roles with labels and disabled state, while the panel exposes the menu role. Shortcut text is display-only: no key bindings are installed, and menu rows emit events instead of invoking callbacks, so the host owns the action dispatch.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3menu" title="Md3Menu interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3menu)

## Try it

Use Tab or arrow keys to move between rows in the open previews and press Enter or Space to activate one; the status pill reports `Menu selected "<label>"` and the panel closes. Click Toggle standard, Toggle vibrant, or Toggle expressive to close or reopen that preview; the pill reports `<Section> menu opened; choose an entry` or `<Section> menu closed`. Hover or click the disabled Delete entry to confirm it does not activate, then compare the vibrant and expressive-density styling.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::selection::{Md3Menu, Md3MenuItem, Md3MenuStyle};
use bevy_ui_material::Md3Theme;

fn spawn_menu(mut commands: Commands, theme: Res<Md3Theme>, parent: Entity) {
    Md3Menu::new()
        .opened()
        .style(Md3MenuStyle::Vibrant)
        .items([
            Md3MenuItem::new("new", "New window").selected(),
            Md3MenuItem::new("open", "Open"),
            Md3MenuItem::new("share", "Share").submenu_items([
                Md3MenuItem::new("link", "Copy link"),
                Md3MenuItem::new("code", "Copy code"),
            ]),
            Md3MenuItem::new("delete", "Delete").disabled(),
        ])
        .spawn(&mut commands, parent, &theme);
}
```
