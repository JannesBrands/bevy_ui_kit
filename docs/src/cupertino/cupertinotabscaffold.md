# CupertinoTabScaffold

`CupertinoTabScaffold` combines a `CupertinoTabBar` with a stack of `CupertinoTabView` pages. Build it as `CupertinoTabScaffold::new(bar)`, append one view per item using `.tab(CupertinoTabView)`, `.tab_text("...")`, or `.tab_navigator(CupertinoNavigator)`, then configure `.current_index(usize)`, `.background(CupertinoDynamicColor)`, `.lazy_tabs(bool)` (default `true`), and `.resize_to_avoid_bottom_inset(bool)` (default `true`). `.spawn(commands, parent, theme)` creates the root with `CupertinoTabScaffoldMarker`, `CupertinoTabScaffoldState`, `CupertinoTabContentArea`, and `CupertinoTabScaffoldPendingTabs`. The tab bar is absolutely positioned at the bottom; opaque bars reserve content bottom padding via the scaffold inset sync, translucent bars let content show through, and bottom safe-area insets are applied.

Inactive tabs are not spawned until first activation when lazy tabs are on, matching Flutter's `shouldBuildTab` latch; `lazy_tabs(false)` spawns every view eagerly and hides inactive ones with `Display::None`. The scaffold observes `CupertinoTabChanged`, swaps the visible view instantly (with no invented fade), clamps mismatched item/view counts, and toggles per-tab navigator active flags so system back pops only the active tab's stack. `CupertinoStatusBarTap` forwards scroll-to-top to the active tab's subtree, and the bar labels run under a no-text-scaling context. In the demo, switch among Home, Map, and Settings to see independent pane state and lazy activation, while the readout tracks the active index and built tab views.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinotabscaffold" title="CupertinoTabScaffold interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinotabscaffold)

## Try it

Switch between Home, Map, and Settings to watch each pane keep its own state: increment Home taps, toggle Location sharing on Map, and toggle Notifications in Settings. Watch Active tab index and lazy tab views built climb from 1 / 3 as unvisited tabs are built on first activation, and check the event log for CupertinoTabChanged. The bar stays pinned at the bottom while the visible pane swaps instantly.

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
