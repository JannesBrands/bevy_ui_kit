# CupertinoPageRoute

`CupertinoPageRoute` is the builder for one iOS page route.

Use it to build one page for a `CupertinoNavigator`.

## Usage

Start with `CupertinoPageRoute::new()`.

`.spawn(commands, parent, theme)` mounts the page and plays the push-in transition.

`.spawn_settled(...)` mounts the initial route fully presented.

The root is an absolute, full-size stacking entity. It carries:

- `CupertinoRoute` metadata
- `CupertinoRouteSettings`
- a `CupertinoPageTransition`
- back-swipe observers

`kind()` is `CupertinoRouteKind::Page`. `transition_duration_ms()` is `500`.

## Options

| Method | Effect |
| --- | --- |
| `.content("text")` | Set text content. Or use `.child(entity)`. |
| `.child(entity)` | Set entity content. |
| `.title("Details")` | Set the title. |
| `.name("details")` | Set the route name. Or use `.settings(CupertinoRouteSettings::named(...))`. |
| `.settings(CupertinoRouteSettings::named(...))` | Set named route settings. |
| `.maintain_state(bool)` | Keep state when covered. Default is `true`. |
| `.fullscreen_dialog(bool)` | Present as a fullscreen dialog. Default is `false`. |
| `.pop_gesture_enabled(bool)` | Enable the pop gesture. |
| `.restoration_id("...")` | Set the restoration ID. |
| `.hero_tag("avatar")` | Declare a hero tag. |

## Behaviour

- Inside a `CupertinoNavigator`, routes pair declared `.hero_tag(...)` values with the previous route.
- Restoration snapshots preserve name, restoration ID, kind, and title.
- A popped route animates out before cleanup despawns it.
- `maintain_state(false)` hides a covered page with `Display::None`.
- Restoration replays identities through the named routing table. It does not restore arbitrary state.

## Limitations

- Route results have no Bevy counterpart. There is no `pop(result)` future.
- Pops report through `CupertinoRoutePopped`.
- Keep any selected value in shared state or the event log.
- Real hero flights require `.hero_flights(true)` and a host `HeroRegistry`.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinopageroute" title="CupertinoPageRoute interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinopageroute)

## Try it

- Use the `Home` page buttons to push a slide `Details` route, a `Fullscreen Compose` route, or a color picker.
- The `Fullscreen Compose` route has a `Cancel` leading item and no edge swipe.
- Pick `Red`, `Green`, or `Blue` to store the choice in the host and pop the picker.
- Use the controls to push the text-only named route, pop the top route, inspect the stack names and metadata, or log a restoration snapshot.
- Watch the status headline and event log for pushed/popped records and the selected color.
- The demo pushes slide, fullscreen-dialog, and color-picker routes onto a navigator. It stores the selected color in host state and logs push/pop and restoration details.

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
