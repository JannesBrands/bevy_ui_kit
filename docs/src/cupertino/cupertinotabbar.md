# CupertinoTabBar

`CupertinoTabBar` is the `50` dp translucent bottom tab bar. Use it at the bottom of the screen to switch between top-level sections.

## Usage

Build each tab as a `CupertinoTabItem`. A labelled item uses `CupertinoTabItem::new(CupertinoIcon::Home, "Home")`.

Create the bar with `CupertinoTabBar::new([...])`. You can also add items one by one with `.item(...)`. Then call `spawn(commands, parent, theme)`.

Spawning installs two components on the root. `CupertinoTabBarState { current_index, item_count, disabled }` holds the bar state. `CupertinoTabBarTint { active, inactive }` holds the tint colours.

## Options

### Bar builders

| Method | Effect |
|---|---|
| `current_index(usize)` | Sets the selected tab index. |
| `disabled()` | Disables the bar. Disabled bars ignore input. |
| `active_color(...)` | Sets the active tint colour. |
| `inactive_color(...)` | Sets the inactive tint colour. |
| `background(...)` | Sets the background. |
| `border(...)` | Sets the border. |
| `border_width(dp)` | Sets the border width. |
| `height(dp)` | Sets the height. Default `50` dp. |
| `icon_size(dp)` | Sets the icon size. Default `30` dp. |
| `apply_safe_area(bool)` | Controls safe-area application. |

### Item builders

| Method | Effect |
|---|---|
| `new(icon, label)` | Builds an item with an icon and a visible label. |
| `icon_only(icon)` | Builds an item with an icon and no visible label. |
| `semantic_label("Home")` | Sets a screen-reader name with no visible text. |
| `active_icon(...)` | Sets a separate glyph for the active state. |
| `icon_entity(...)` | Uses a custom icon entity. |
| `active_icon_entity(...)` | Uses a custom icon entity for the active state. |

## Behaviour

### Selection

Selection runs on Bevy's `TabList` and `Tab` widgets with manual activation. Clicks, `Enter`, and `Space` select a tab. Arrow keys, `Home`, and `End` move focus only.

On a real change, the bar writes the selection back to `CupertinoTabBarState`. It retints icons and labels. It updates each item's selected semantics. It emits `CupertinoTabChanged` once per real change.

### Appearance

The bar paints the theme's translucent fill. A `0.5` dp top hairline uses `CupertinoTabBarHairline`. The bar stamps a `10` dp backdrop-filter spec. The host consumes that spec. See Limitations.

Under a tab scaffold, bar labels use a no-text-scaling context.

### Demo

Switch among five tabs with clicks or keyboard navigation. Toggle disabled mode, purple tint, and icon-only mode. Watch the status headline and event log update.

## Accessibility

- Use `semantic_label("Home")` to give an icon-only item a screen-reader name with no visible text.
- Without a semantic label or visible text, the icon identity names the tab.
- Each item's selected semantics update when the selection changes.
- Arrow keys, `Home`, and `End` move focus. `Enter` and `Space` select.

## Limitations

`bevy_ui` has no backdrop pass. The `10` dp backdrop-filter spec is host-consumed only.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinotabbar" title="CupertinoTabBar interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinotabbar)

## Try it

- Click tabs to move the active selection. Watch the tints swap. The changes counter and event log record each `CupertinoTabChanged`.
- Focus the bar. Move with arrow keys plus `Home` and `End`. Select with `Enter` or `Space` to exercise manual activation.
- Toggle `Disabled` to confirm input is ignored.
- Toggle `Purple tint` to override the theme colours.
- Toggle `Icon-only items` to rebuild the bar without labels.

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
