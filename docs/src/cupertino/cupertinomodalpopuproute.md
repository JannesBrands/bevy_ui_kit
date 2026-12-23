# CupertinoModalPopupRoute

`CupertinoModalPopupRoute` is the modal popup route form of `CupertinoActionSheet` (`showCupertinoModalPopup`).

Use it to present an action sheet as a route.

## Usage

Create it with `CupertinoModalPopupRoute::new()`. Set the sheet with `.sheet(CupertinoActionSheet)`.

Push it with `push_cupertino_modal_popup_route(commands, navigator, route, theme)`.

Or spawn it standalone under a parent. Use this for a host-managed overlay.

Spawning delegates to the action sheet's bottom slide-up over the modal barrier. It stamps `CupertinoRoute` metadata on the sheet root.

`.kind()` is `CupertinoRouteKind::ModalPopup`.

`.transition_duration_ms()` is `335 ms`.

`.action_sheet()` exposes the wrapped builder.

## Options

| Method | Effect |
| --- | --- |
| `.sheet(CupertinoActionSheet)` | Set the wrapped action sheet. |
| `.barrier_dismissible(bool)` | Allow barrier dismissal. Default is `true`. This is unlike dialog routes. |
| `.barrier_color(Color)` | Set the barrier colour. |
| `.barrier_label("...")` | Set the barrier label. Default is `"Dismiss"`. |
| `.semantics_dismissible(bool)` | Record semantics dismissible metadata. Default is `false`. |
| `.name(...)` | Set the route name. |
| `.restoration_id(...)` | Set the restoration ID. |
| `.hero_tag(...)` | Set the hero tag. |

## Behaviour

- The route wraps an action sheet specifically. A general `CupertinoSheet` is a separate widget. It is not a payload of this route.
- Dismissal goes through the sheet's settled `CupertinoActionSheetDismissed` event. The navigator's cleanup observes it before despawning.
- Barrier dismissal respects the theme's dynamic scrim colour.
- Barrier dismissal respects the accessibility barrier label.
- `semantics_dismissible` is recorded on the route metadata for hosts.

## Accessibility

- The barrier label is `"Dismiss"` by default.
- Barrier dismissal respects the accessibility barrier label.

## Limitations

- There is no typed route result. React to dismissal events or your own action observers.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinomodalpopuproute" title="CupertinoModalPopupRoute interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinomodalpopuproute)

## Try it

- Toggle `Barrier dismissible` (on by default) and `Semantics dismissible` (off by default).
- Press `Open popup route`. The `Choose a photo` action sheet slides up. It has `Camera`, `Photo Library`, `Delete Photo`, and `Cancel`.
- Choose any action to pop the route.
- Or tap the barrier or press `Escape` when barrier dismissal is enabled. The sheet slides down.
- The event log records action activation, `CupertinoRoutePopped`, and the settled `CupertinoActionSheetDismissed` event.
- In the demo, toggle barrier dismissal and semantics metadata, open the popup route, and choose an action. Watch the sheet slide away. The event log reports dismissal.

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
