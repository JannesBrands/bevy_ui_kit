# CupertinoTabScaffold

`CupertinoTabScaffold` combines a `CupertinoTabBar` with a stack of `CupertinoTabView` pages. Use it for a tabbed screen with a bottom bar and one page per tab.

## Usage

Build the scaffold with `CupertinoTabScaffold::new(bar)`. Append one view per bar item. Use `.tab(CupertinoTabView)` for a full tab view. Use `.tab_text("...")` for plain text content. Use `.tab_navigator(CupertinoNavigator)` for a tab with its own navigator.

Then call `.spawn(commands, parent, theme)`. The root carries `CupertinoTabScaffoldMarker`, `CupertinoTabScaffoldState`, `CupertinoTabContentArea`, and `CupertinoTabScaffoldPendingTabs`.

## Options

| Method | Effect |
|---|---|
| `tab(CupertinoTabView)` | Appends a tab view. Add one view per item. |
| `tab_text("...")` | Appends a tab with plain text content. |
| `tab_navigator(CupertinoNavigator)` | Appends a tab with its own navigator. |
| `current_index(usize)` | Sets the active tab index. |
| `background(CupertinoDynamicColor)` | Sets the background colour. |
| `lazy_tabs(bool)` | Defers spawning inactive tabs until first activation. Default `true`. |
| `resize_to_avoid_bottom_inset(bool)` | Controls resizing to avoid the bottom inset. Default `true`. |

## Behaviour

### Layout

The tab bar is absolutely positioned at the bottom. Opaque bars reserve content bottom padding through the scaffold inset sync. Translucent bars let content show through. Bottom safe-area insets are applied. Bar labels run under a no-text-scaling context.

### Lazy tabs

With lazy tabs on, inactive tabs are not spawned until first activation. This matches Flutter's `shouldBuildTab` latch. With `lazy_tabs(false)`, the scaffold spawns every view eagerly. It hides inactive views with `Display::None`.

### Switching tabs

The scaffold observes `CupertinoTabChanged`. It swaps the visible view instantly, with no fade. It clamps mismatched item and view counts.

The scaffold toggles per-tab navigator active flags. System back therefore pops only the active tab's stack.

`CupertinoStatusBarTap` forwards scroll-to-top to the active tab's subtree.

### Demo

Switch among `Home`, `Map`, and `Settings`. Each pane keeps independent state. Tabs activate lazily on first visit. The readout tracks the active index and the built tab views.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinotabscaffold" title="CupertinoTabScaffold interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinotabscaffold)

## Try it

- Switch between `Home`, `Map`, and `Settings`. Each pane keeps its own state.
- Increment the `Home` taps. Toggle `Location sharing` on `Map`. Toggle `Notifications` in `Settings`.
- Watch `Active tab index` and `lazy tab views built` climb from `1 / 3` as unvisited tabs build on first activation.
- Check the event log for `CupertinoTabChanged`.
- The bar stays pinned at the bottom while the visible pane swaps instantly.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::CupertinoThemeData;
use bevy_ui_cupertino::CupertinoIcon;
use bevy_ui_cupertino::components::navigation::{
    CupertinoTabBar, CupertinoTabItem, CupertinoTabScaffold,
};

fn spawn_tab_layout(
    commands: &mut Commands,
    parent: Entity,
    theme: &CupertinoThemeData,
) {
    let bar = CupertinoTabBar::new([
        CupertinoTabItem::new(CupertinoIcon::Home, "Home"),
        CupertinoTabItem::new(CupertinoIcon::Settings, "Settings"),
    ]);
    CupertinoTabScaffold::new(bar)
        .tab_text("Home content")
        .tab_text("Settings content")
        .current_index(0)
        .lazy_tabs(true)
        .spawn(commands, parent, theme);
}
```
