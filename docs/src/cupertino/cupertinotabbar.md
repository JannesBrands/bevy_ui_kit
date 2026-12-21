# CupertinoTabBar

`CupertinoTabBar` is the 50 dp translucent bottom tab bar. Create it from `CupertinoTabItem`s with `CupertinoTabBar::new([...])` or `.item(...)`; each item is built with `CupertinoTabItem::new(CupertinoIcon::Home, "Home")`, `CupertinoTabItem::icon_only(icon)` (optionally `.semantic_label("Home")` for a screen-reader name without visible text; without either, the icon identity names the tab), and optional `.active_icon(...)`, `.icon_entity(...)`, or `.active_icon_entity(...)` for separate active glyphs or custom icon entities. Tune `.current_index(usize)`, `.disabled()`, `.active_color(...)`, `.inactive_color(...)`, `.background(...)`, `.border(...)`, `.border_width(dp)`, `.height(dp)` (default 50), `.icon_size(dp)` (default 30), and `.apply_safe_area(bool)`. Spawning installs `CupertinoTabBarState { current_index, item_count, disabled }` and `CupertinoTabBarTint { active, inactive }` on the root.

Selection runs on Bevy's `TabList`/`Tab` widgets with manual activation: clicks, `Enter`, and `Space` select, while arrow keys, `Home`, and `End` move focus. The bar writes the selection back to `CupertinoTabBarState`, retints icons and labels, updates each item's selected semantics, and emits `CupertinoTabChanged` once per real change; disabled bars ignore input. The bar paints the theme's translucent fill, a 0.5 dp top hairline (`CupertinoTabBarHairline`), and stamps a 10 dp backdrop-filter spec (host-consumed, since `bevy_ui` has no backdrop pass). Under a tab scaffold its labels use a no-text-scaling context. In the demo, switch among five tabs with clicks or keyboard navigation, toggle disabled, purple tint, and icon-only modes, and watch the status headline and event log update.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinotabbar" title="CupertinoTabBar interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinotabbar)

## Try it

Click tabs to move the active selection and watch the tints swap while the changes counter and event log record each CupertinoTabChanged. Focus the bar, move with arrow keys plus Home and End, and select with Enter or Space to exercise manual activation. Toggle Disabled to confirm input is ignored, Purple tint to override the theme colors, and Icon-only items to rebuild the bar without labels.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::CupertinoThemeData;
use bevy_ui_cupertino::CupertinoIcon;
use bevy_ui_cupertino::components::navigation::{CupertinoTabBar, CupertinoTabItem};

fn spawn_tab_bar(
    commands: &mut Commands,
    parent: Entity,
    theme: &CupertinoThemeData,
) {
    CupertinoTabBar::new([
        CupertinoTabItem::new(CupertinoIcon::Home, "Home"),
        CupertinoTabItem::new(CupertinoIcon::Map, "Map"),
        CupertinoTabItem::new(CupertinoIcon::Settings, "Settings"),
    ])
    .current_index(0)
    .height(50.0)
    .spawn(commands, parent, theme);
}
```
