# Md3MenuBar

`Md3MenuBar` lays out a horizontal row of menu triggers, each opening an anchored `Md3Menu` panel of `Md3MenuItem` entries. Create it with `Md3MenuBar::new()` and add sections using `.labeled_section(label, items)`, `.section(Md3MenuBarSection::new(label).items([...]))`, or `.sections([...])`. A section can be marked `.disabled(true)` or left with no items, in which case its trigger is disabled automatically. `.spawn(commands, parent, theme)` returns `(bar_entity, section_pairs)` where each pair contains the trigger and menu entity for one section; `.spawn_scoped(world, parent, fallback)` resolves the theme from the nearest `ThemeScope`.

Clicking a section trigger toggles its panel, and while any panel is open, hovering a sibling section switches the open panel to that section. Entries behave like any `Md3MenuItem`, including leading icons, shortcuts, disabled rows, separators, and nested submenus; choosing an item emits `Md3SelectionChanged` on that section's menu and closes the chain, while switching or dismissing without a selection reports `Md3MenuCancelled`. The demo shows File, Edit, View, and a disabled "Disabled" section. All panels start closed, so only the triggers are visible until a section is clicked; choosing an entry reports `Menu selected "<label>"` in the status pill, while closing a panel without a selection emits `Md3MenuCancelled` but is not reported in the pill.

Bar fill and trigger styling are controlled through `.theme_data(Md3MenuBarThemeData)` and `.menu_button_theme_data(Md3MenuButtonThemeData)`, layered over `Md3Theme::menu_bar_theme` and `Md3Theme::menu_button_theme`; panel appearance follows the standard menu theme and motion rules, including immediate settling under reduced motion. Each trigger exposes a button role and each panel uses menu and menu-item semantics, with keyboard focus moving into the open panel and Escape or an outside press closing it. Sections accept labels and menu items only, not arbitrary trigger widgets, and shortcut strings remain decorative; the host observes menu events for application behavior.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3menubar" title="Md3MenuBar interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3menubar)

## Try it

Click a section trigger to open its panel, then hover a different section to see the open panel switch immediately. Use the arrow keys to move through entries and Enter to choose one (the status pill reports `Menu selected "<label>"`), or press Escape to dismiss without selecting (no status-pill report). Verify that the disabled "Disabled" section does not open when clicked or focused.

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
