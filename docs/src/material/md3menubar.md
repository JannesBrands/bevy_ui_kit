# Md3MenuBar

`Md3MenuBar` lays out a horizontal row of menu triggers. Each trigger opens an anchored `Md3Menu` panel. Use it for a row of menus, such as `File`, `Edit`, and `View`.

## Usage

Create it with `Md3MenuBar::new()`. Add sections with `.labeled_section(label, items)`. Or use `.section(Md3MenuBarSection::new(label).items([...]))`. Or use `.sections([...])`.

Call `.spawn(commands, parent, theme)`. It returns `(bar_entity, section_pairs)`. Each pair holds the trigger and menu entity for one section.

Use `.spawn_scoped(world, parent, fallback)` as an alternative. It resolves the theme from the nearest `ThemeScope`.

## Options

| Method | Effect |
| --- | --- |
| `.labeled_section(label, items)` | Adds a section from a label and its items. |
| `.section(Md3MenuBarSection::new(label).items([...]))` | Adds one section. |
| `.sections([...])` | Adds several sections. |
| `.disabled(true)` on a section | Disables the section. A section with no items is also disabled automatically. |
| `.theme_data(Md3MenuBarThemeData)` | Controls bar fill and trigger styling. Layered over `Md3Theme::menu_bar_theme`. |
| `.menu_button_theme_data(Md3MenuButtonThemeData)` | Controls trigger styling. Layered over `Md3Theme::menu_button_theme`. |

## Behaviour

- Clicking a section trigger toggles its panel.
- While any panel is open, hovering a sibling section switches the open panel to that section.
- Entries behave like any `Md3MenuItem`. They support leading icons, shortcuts, disabled rows, separators, and nested submenus.
- Choosing an item emits `Md3SelectionChanged` on that section's menu. It closes the chain.
- Switching or dismissing without a selection reports `Md3MenuCancelled`.
- Panel appearance follows the standard menu theme and motion rules. Settling is immediate under reduced motion.
- Keyboard focus moves into the open panel. `Escape` or an outside press closes it.
- The demo shows `File`, `Edit`, `View`, and a disabled "Disabled" section.
- All panels start closed. Only the triggers are visible until a section is clicked.
- Choosing an entry reports `Menu selected "<label>"` in the status pill.
- Closing a panel without a selection emits `Md3MenuCancelled`. It is not reported in the pill.

## Accessibility

- Each trigger exposes a button role.
- Each panel uses menu and menu-item semantics.
- Keyboard focus moves into the open panel. `Escape` closes it.

## Limitations

- Sections accept labels and menu items only. They do not accept arbitrary trigger widgets.
- Shortcut strings remain decorative.
- The host observes menu events for application behaviour.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3menubar" title="Md3MenuBar interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3menubar)

## Try it

- Click a section trigger to open its panel. Hover a different section. Watch the open panel switch immediately.
- Use the arrow keys to move through entries. Press `Enter` to choose one. The status pill reports `Menu selected "<label>"`.
- Press `Escape` to dismiss without selecting. There is no status-pill report.
- Click or focus the disabled "Disabled" section. Confirm it does not open.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::selection::{
    Md3MenuBar, Md3MenuBarSection, Md3MenuItem,
};
use bevy_ui_material::Md3Theme;

fn spawn_menu_bar(mut commands: Commands, theme: Res<Md3Theme>, parent: Entity) {
    let (_bar, _sections) = Md3MenuBar::new()
        .labeled_section("File", [
            Md3MenuItem::new("new", "New"),
            Md3MenuItem::new("open", "Open"),
            Md3MenuItem::new("save", "Save").shortcut("Ctrl+S"),
        ])
        .section(
            Md3MenuBarSection::new("Edit")
                .item(Md3MenuItem::new("undo", "Undo"))
                .item(Md3MenuItem::new("redo", "Redo").disabled()),
        )
        .spawn(&mut commands, parent, &theme);
}
```
