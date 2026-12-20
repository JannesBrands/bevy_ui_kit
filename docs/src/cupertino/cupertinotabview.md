# CupertinoTabView

`CupertinoTabView` is the content container for one tab in a `CupertinoTabScaffold`. Create it with `CupertinoTabView::new()` and either fill a plain slot using `.content("text")` or `.child(entity)`, or give it an independent navigation stack: `.navigator(CupertinoNavigator)`, shorthand `.initial_route(CupertinoPageRoute)`, and `.route("name", CupertinoPageRoute)`. `.spawn(commands, parent, theme)` produces a root carrying `CupertinoTabViewMarker`. When a navigator is configured, the view spawns that navigator inside the view and ignores the plain content slot; otherwise it spawns the content via `CupertinoContent`. `has_navigator()` reports which mode is active.

Each tab's navigator owns its own route stack, named routing table, and restoration scope, so pushes and pops in one tab never disturb another. `CupertinoTabScaffold` marks only the visible tab's navigator active, so a back-swipe, navigation-bar back button, or `maybe_pop_cupertino_route` affects the active tab only and background tab stacks persist. The tab view itself is not a route in a parent global navigator and does not provide typed results; it relies on navigator events and restoration snapshots. In the demo, push details routes in both Home and Map tabs, switch tabs to confirm each stack persists independently, and pop back to each tab's root while the readout tracks both stacks.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinotabview" title="CupertinoTabView interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinotabview)

## Try it

Press Push Home details, then switch to Map (building that tab on first activation) and press Push Map details. Switch back and forth to confirm each tab retained its own route stack and depth in the readout, then use each details page's Pop details button to return to its root without affecting the other tab's stack. The event log records pushes, pops, and CupertinoTabChanged.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::CupertinoThemeData;
use bevy_ui_cupertino::components::navigation::{CupertinoPageRoute, CupertinoTabView};

fn spawn_tab_view(
    commands: &mut Commands,
    parent: Entity,
    theme: &CupertinoThemeData,
) {
    CupertinoTabView::new()
        .initial_route(CupertinoPageRoute::new().content("Tab root").title("Root"))
        .route(
            "details",
            CupertinoPageRoute::new().content("Details").title("Details"),
        )
        .spawn(commands, parent, theme);
}
```
