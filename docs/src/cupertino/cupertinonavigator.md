# CupertinoNavigator

`CupertinoNavigator` is the route-stack host modeled on Flutter's `Navigator`. Build it with `CupertinoNavigator::new()`, register `.initial_route(CupertinoPageRoute)` for `"/"`, add named pages with `.route("details", route)`, fallbacks with `.on_generate_route(...)` and `.on_unknown_route(...)`, a restoration scope with `.restoration_scope_id("main")`, and optional hero pairing via `.hero_flights(true)`. Route resolution checks the `"/"` initial route, then named routes, then generators. `.spawn(commands, parent, theme)` creates the clipping host carrying `CupertinoNavigatorMarker`, `CupertinoNavigatorState`, and `CupertinoNavigatorRoutes`, mounting `"/"` settled; the entity events `CupertinoRoutePushed`, `CupertinoRoutePopped`, and `CupertinoRouteReplaced` report stack changes.

Mutate the stack with `push_cupertino_page_route`, `push_named_cupertino_route`, `push_cupertino_dialog_route`, `push_cupertino_modal_popup_route`, `push_replacement_cupertino_page_route`, `pop_cupertino_route`, `maybe_pop_cupertino_route`, `remove_cupertino_route`, `pop_until_named_cupertino_route`, and `restore_cupertino_routes`; helpers queue world commands, so stack updates land on the next flush. `maybe_pop` enforces the root guard and honors a `PopScope` component veto. Popped routes animate out and are despawned by `cleanup_popped_cupertino_routes_system`. Delimitations: there are no route-result futures (pops are events), restoration snapshots carry route identity rather than arbitrary payloads, and hero flights require a `HeroRegistry` on the host. In the demo, navigate a small three-page app with push, replacement, pop, maybe-pop, and pop-until while inspecting the live route stack and restoration snapshot.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinonavigator" title="CupertinoNavigator interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinonavigator)

## Try it

Open Details, Summary, or the named About page from Home, then use the in-page buttons or the stack controls to push Summary, replace the top route with Summary, pop one page, or unwind to root. Watch the status headline and log update for CupertinoRoutePushed, CupertinoRoutePopped, and CupertinoRouteReplaced, press Snapshot to log restoration identities, and use Maybe pop (root guard) at depth 1 to confirm the bottom route cannot be popped.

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
