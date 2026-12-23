# Md3Menu

`Md3Menu` is the Material 3 popup surface for menus. Use it for context menus, dropdown panels, and inline previews.

## Usage

Build it with `Md3Menu::new()`. Add entries with `.item(Md3MenuItem::new(id, label))` or `.items([...])`.

Call `.spawn(commands, parent, theme)`. It returns the menu entity. The entity carries `Md3MenuState`.

## Options

Panel-level methods:

| Method | Effect |
| --- | --- |
| `.opened()` | Pins the menu open. Use it for inline previews. |
| `.style(Md3MenuStyle::Standard)` | Uses the standard style. |
| `.style(Md3MenuStyle::Vibrant)` | Uses the vibrant style. |
| `.density(Md3MenuDensity::Baseline)` | Uses baseline density. |
| `.density(Md3MenuDensity::VerticalExpressive)` | Uses vertical expressive density. |
| `.kind(Md3MenuKind::PopupMenu)` | Clamps width to `112–280 dp`. Opens faster than the intrinsic-width anchor and dropdown kinds. |
| `.max_height(dp)` | Sets the maximum height. |
| `.gap(dp)` | Sets the gap. |
| `.dividers()` | Shows dividers. |
| `.disabled()` | Disables the panel. |
| `.offset(...)` | Sets the offset. |
| `.alignment_offset(...)` | Sets the alignment offset. |
| `.anchor(Md3MenuAnchor)` | Anchors the menu. |
| `.dropdown(trigger)` | Opens the menu as a dropdown from a trigger. |
| `.context_menu(cursor)` | Opens the menu as a context menu at a cursor. |
| `.elevation(...)` | Overrides the elevation. |
| `.shape(...)` | Overrides the shape. |
| `.menu_padding(...)` | Overrides the menu padding. |
| `.background_token(...)` | Overrides the background token. |
| `.theme_data(Md3MenuThemeData)` | Overrides theming for this menu. |

Entry-level methods, for use on `Md3MenuItem`:

| Method | Effect |
| --- | --- |
| `.leading_icon(...)` | Sets the leading icon. |
| `.trailing_icon(...)` | Sets the trailing icon. |
| `.shortcut(...)` | Sets the shortcut text. The text is display-only. |
| `.selected()` | Marks the entry as selected. |
| `.disabled()` | Disables the entry. |
| `.divider_after()` | Adds a divider after this entry. |
| `.submenu_items([...])` | Adds nested submenu entries. |

## Behaviour

- Rows are `48 dp` tall. They participate in Bevy's menu focus system.
- Pointer hover highlights a row. Keyboard navigation moves focus between rows.
- Activating a row closes the menu. It records `selected_index`.
- Activation emits `Md3SelectionChanged`, followed by `Md3Dismissed` with the action reason.
- Opening emits `Md3MenuOpened`. Dismissing without a selection emits `Md3MenuCancelled`.
- Surface colour comes from semantic container roles. Standard uses `SurfaceContainer`. Vibrant uses `SecondaryContainer`.
- Density changes row gaps and corner radius.
- The open and close height fade snaps under `Md3Theme::reduced_motion`.
- The selected entry carries no fill in the inline preview. Popup menus receive the highlight fill instead.
- The demo shows three inline previews. `Standard` has a selected `New window` with `Ctrl+N`, `Open`, `Save` with `Ctrl+S` and a divider after it, and a disabled `Delete`. `Vibrant` has `Cut`, `Copy`, and `Paste`. Expressive density has `Home`, `Profile`, and `Settings`.
- Each preview has its own toggle button: `Toggle standard`, `Toggle vibrant`, or `Toggle expressive`.

## Accessibility

- Rows expose menu-item roles with labels and disabled state.
- The panel exposes the menu role.
- In the inline preview, the selection is exposed to assistive technology only. The selected entry carries no fill there.

## Limitations

- Shortcut text is display-only. No key bindings are installed.
- Menu rows emit events instead of invoking callbacks. The host owns the action dispatch.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3menu" title="Md3Menu interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3menu)

## Try it

- Move between rows in the open previews with `Tab` or the arrow keys. Press `Enter` or `Space` to activate one. The status pill reports `Menu selected "<label>"`, and the panel closes.
- Click `Toggle standard`, `Toggle vibrant`, or `Toggle expressive`. Close or reopen that preview. The status pill reports `<Section> menu opened; choose an entry` or `<Section> menu closed`.
- Hover or click the disabled `Delete` entry. Confirm it does not activate.
- Compare the vibrant and expressive-density styling.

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
