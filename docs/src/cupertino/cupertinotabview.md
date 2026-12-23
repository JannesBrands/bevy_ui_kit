# CupertinoTabView

`CupertinoTabView` is the content container for one tab in a `CupertinoTabScaffold`. Use it for a single tab page. It can hold plain content or its own navigation stack.

## Usage

Create the view with `CupertinoTabView::new()`. Fill the plain slot with `.content("text")` or `.child(entity)`. Or give the tab a navigation stack with `.navigator(CupertinoNavigator)`.

Call `.spawn(commands, parent, theme)`. The root carries `CupertinoTabViewMarker`.

## Options

| Method | Effect |
|---|---|
| `content("text")` | Fills the plain content slot with text. |
| `child(entity)` | Fills the plain content slot with an entity. |
| `navigator(CupertinoNavigator)` | Gives the tab its own navigation stack. |
| `initial_route(CupertinoPageRoute)` | Shorthand for the navigator's initial route. |
| `route("name", CupertinoPageRoute)` | Adds a named route to the tab navigator. |
| `has_navigator()` | Reports whether navigator mode is active. |

## Behaviour

### Two modes

When a navigator is configured, the view spawns that navigator inside the view. It ignores the plain content slot. Otherwise, the view spawns the content through `CupertinoContent`.

### Independent stacks

Each tab's navigator owns its route stack, named routing table, and restoration scope. Pushes and pops in one tab never disturb another tab.

`CupertinoTabScaffold` marks only the visible tab's navigator active. A back-swipe, a navigation-bar back button, or `maybe_pop_cupertino_route` therefore affects the active tab only. Background tab stacks persist.

### Demo

Push details routes in both the `Home` and `Map` tabs. Switch tabs to confirm each stack persists independently. Pop back to each tab's root. The readout tracks both stacks.

## Limitations

- The tab view is not a route in a parent global navigator.
- It does not provide typed results. It relies on navigator events and restoration snapshots.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinotabview" title="CupertinoTabView interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinotabview)

## Try it

- Press `Push Home details`.
- Switch to `Map`. This builds that tab on first activation. Press `Push Map details`.
- Switch back and forth. Confirm each tab retained its own route stack and depth in the readout.
- Use each details page's `Pop details` button to return to its root. The other tab's stack stays unchanged.
- The event log records pushes, pops, and `CupertinoTabChanged`.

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
