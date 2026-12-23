# CupertinoNavigator

`CupertinoNavigator` is the route-stack host modeled on Flutter's `Navigator`.

Use it to manage a stack of routes.

## Usage

Build it with `CupertinoNavigator::new()`.

Call `.spawn(commands, parent, theme)`. This creates the clipping host.

- The host carries `CupertinoNavigatorMarker`, `CupertinoNavigatorState`, and `CupertinoNavigatorRoutes`.
- It mounts `"/"` settled.

### Routes

- Register `/`: `.initial_route(CupertinoPageRoute)`.
- Add named pages: `.route("details", route)`.
- Add fallbacks: `.on_generate_route(...)` and `.on_unknown_route(...)`.
- Add a restoration scope: `.restoration_scope_id("main")`.
- Enable hero pairing: `.hero_flights(true)`.

Route resolution checks in this order:

1. The `"/"` initial route.
2. Named routes.
3. Generators.

## Options

| Method | Effect |
| --- | --- |
| `.initial_route(CupertinoPageRoute)` | Register the `"/"` route. |
| `.route("details", route)` | Add a named page. |
| `.on_generate_route(...)` | Add a route generator fallback. |
| `.on_unknown_route(...)` | Add an unknown-route fallback. |
| `.restoration_scope_id("main")` | Set the restoration scope ID. |
| `.hero_flights(true)` | Enable hero pairing. |

## Behaviour

### Stack changes

Mutate the stack with these helpers:

- `push_cupertino_page_route`
- `push_named_cupertino_route`
- `push_cupertino_dialog_route`
- `push_cupertino_modal_popup_route`
- `push_replacement_cupertino_page_route`
- `pop_cupertino_route`
- `maybe_pop_cupertino_route`
- `remove_cupertino_route`
- `pop_until_named_cupertino_route`
- `restore_cupertino_routes`

Helpers queue world commands. Stack updates land on the next flush.

Entity events report stack changes:

- `CupertinoRoutePushed`
- `CupertinoRoutePopped`
- `CupertinoRouteReplaced`

### Popping

- `maybe_pop` enforces the root guard. It honors a `PopScope` component veto.
- Popped routes animate out.
- `cleanup_popped_cupertino_routes_system` despawns them.

## Limitations

- There are no route-result futures. Pops are events.
- Restoration snapshots carry route identity. They do not carry arbitrary payloads.
- Hero flights require a `HeroRegistry` on the host.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinonavigator" title="CupertinoNavigator interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinonavigator)

## Try it

- Open `Details`, `Summary`, or the named `About` page from `Home`.
- Use the in-page buttons or the stack controls to push `Summary`, replace the top route with `Summary`, pop one page, or unwind to root.
- Watch the status headline and log update for `CupertinoRoutePushed`, `CupertinoRoutePopped`, and `CupertinoRouteReplaced`.
- Press `Snapshot` to log restoration identities.
- Use `Maybe pop (root guard)` at depth `1`. Confirm the bottom route cannot be popped.
- In the demo, navigate a small three-page app with push, replacement, pop, maybe-pop, and pop-until. Inspect the live route stack and restoration snapshot.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::CupertinoThemeData;
use bevy_ui_cupertino::components::navigation::{
    CupertinoNavigator, CupertinoPageRoute, pop_cupertino_route,
    push_cupertino_page_route,
};

fn build_navigator(
    commands: &mut Commands,
    parent: Entity,
    theme: &CupertinoThemeData,
) {
    let navigator = CupertinoNavigator::new()
        .initial_route(CupertinoPageRoute::new().content("Home").title("Home"))
        .route("details", CupertinoPageRoute::new().content("Details").title("Details"))
        .restoration_scope_id("main")
        .hero_flights(true)
        .spawn(commands, parent, theme);

    let _page = push_cupertino_page_route(
        commands,
        navigator,
        CupertinoPageRoute::new().content("Next").name("next"),
        theme,
    );
    pop_cupertino_route(commands, navigator);
}
```
