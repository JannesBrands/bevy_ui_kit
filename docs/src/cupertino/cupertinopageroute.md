# CupertinoPageRoute

`CupertinoPageRoute` is the builder for one iOS page route. Start with `CupertinoPageRoute::new()`, then set `.content("text")` or `.child(entity)`, `.title("Details")`, `.name("details")` or `.settings(CupertinoRouteSettings::named(...))`, `.maintain_state(bool)` (default `true`), `.fullscreen_dialog(bool)` (default `false`), `.pop_gesture_enabled(bool)`, `.restoration_id("...")`, and `.hero_tag("avatar")` declarations. `.spawn(commands, parent, theme)` mounts the page and plays the push-in transition, while `.spawn_settled(...)` mounts the initial route fully presented. The root is an absolute, full-size stacking entity carrying `CupertinoRoute` metadata, `CupertinoRouteSettings`, a `CupertinoPageTransition`, and back-swipe observers. `kind()` is `CupertinoRouteKind::Page` and `transition_duration_ms()` is 500.

Inside a `CupertinoNavigator`, routes pair declared `.hero_tag(...)` values with the previous route (real flights require `.hero_flights(true)` and a host `HeroRegistry`), restoration snapshots preserve name, restoration id, kind, and title, and a popped route animates out before cleanup despawns it. Important limitation: route results have no Bevy counterpart — there is no `pop(result)` future — so pops report through `CupertinoRoutePopped` and hosts should keep any selected value in shared state or the event log. `maintain_state(false)` hides a covered page with `Display::None`, while restoration replays identities through the named routing table rather than arbitrary state. The demo pushes slide, fullscreen-dialog, and color-picker routes onto a navigator, stores the selected color in host state, and logs push/pop and restoration details.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinopageroute" title="CupertinoPageRoute interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinopageroute)

## Try it

Use the Home page buttons to push a slide Details route, a Fullscreen Compose route (Cancel leading, no edge swipe), or a color picker; pick Red, Green, or Blue to store the choice in the host and pop the picker. Use the controls to push the text-only named route, pop the top route, inspect the stack names and metadata, or log a restoration snapshot. Watch the status headline and event log for pushed/popped records and the selected color.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::CupertinoThemeData;
use bevy_ui_cupertino::components::navigation::{
    CupertinoPageRoute, push_cupertino_page_route,
};

fn open_details(
    commands: &mut Commands,
    navigator: Entity,
    theme: &CupertinoThemeData,
) {
    let route = CupertinoPageRoute::new()
        .content("Details")
        .title("Details")
        .name("details")
        .restoration_id("details-page")
        .hero_tag("avatar");
    let _page = push_cupertino_page_route(commands, navigator, route, theme);
}
```
