# CupertinoModalPopupRoute

`CupertinoModalPopupRoute` is the modal popup route form of `CupertinoActionSheet` (`showCupertinoModalPopup`). Create it with `CupertinoModalPopupRoute::new()`, set the sheet with `.sheet(CupertinoActionSheet)`, and tune `.barrier_dismissible(bool)` (default `true`, unlike dialog routes), `.barrier_color(Color)`, `.barrier_label("...")` (default `"Dismiss"`), and `.semantics_dismissible(bool)` (default `false`). Route identity adds `.name(...)`, `.restoration_id(...)`, and `.hero_tag(...)`; `.kind()` is `CupertinoRouteKind::ModalPopup`, `.transition_duration_ms()` is 335 ms, and `.action_sheet()` exposes the wrapped builder. Spawning delegates to the action sheet's bottom slide-up over the modal barrier and stamps `CupertinoRoute` metadata on the sheet root.

Push it with `push_cupertino_modal_popup_route(commands, navigator, route, theme)`, or spawn it standalone under a parent for a host-managed overlay. The route wraps an action sheet specifically — a general `CupertinoSheet` is a separate widget rather than a payload of this route — and dismisses through the sheet's settled `CupertinoActionSheetDismissed` event, which the navigator's cleanup observes before despawning. Barrier dismissal respects the theme's dynamic scrim colour and the accessibility barrier label; `semantics_dismissible` is recorded on the route metadata for hosts. There is no typed route result, so react to dismissal events or your own action observers. In the demo, toggle barrier dismissal and semantics metadata, open the popup route, choose an action, and watch the sheet slide away while the event log reports dismissal.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinomodalpopuproute" title="CupertinoModalPopupRoute interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinomodalpopuproute)

## Try it

Toggle Barrier dismissible (on by default) and Semantics dismissible (off by default), then press Open popup route to slide up the Choose a photo action sheet with Camera, Photo Library, Delete Photo, and Cancel. Choose any action to pop the route, or tap the barrier or press Escape when barrier dismissal is enabled; the sheet slides down and the event log records action activation, CupertinoRoutePopped, and the settled CupertinoActionSheetDismissed event.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::CupertinoThemeData;
use bevy_ui_cupertino::components::containment::{
    CupertinoActionSheet, CupertinoActionSheetAction,
};
use bevy_ui_cupertino::components::navigation::{
    CupertinoModalPopupRoute, push_cupertino_modal_popup_route,
};

fn open_popup(
    commands: &mut Commands,
    navigator: Entity,
    theme: &CupertinoThemeData,
) {
    let route = CupertinoModalPopupRoute::new()
        .sheet(
            CupertinoActionSheet::new()
                .title("Choose a photo")
                .action(CupertinoActionSheetAction::new("Camera"))
                .action(CupertinoActionSheetAction::new("Delete").destructive(true))
                .cancel(CupertinoActionSheetAction::new("Cancel")),
        )
        .barrier_dismissible(true)
        .barrier_label("Dismiss");
    let _sheet = push_cupertino_modal_popup_route(commands, navigator, route, theme);
}
```
