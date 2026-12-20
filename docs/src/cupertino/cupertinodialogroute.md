# CupertinoDialogRoute

`CupertinoDialogRoute` is the route form of `CupertinoAlertDialog` (`showCupertinoDialog` in Flutter). Create one with `CupertinoDialogRoute::new()`, configure the wrapped dialog using `.dialog(CupertinoAlertDialog)`, `.title("Allow notifications?")`, `.content("...")`, `.barrier_dismissible(bool)` (default `false`, matching `showCupertinoDialog`), `.barrier_color(Color)`, and `.barrier_label("...")` (default `MODAL_BARRIER_DISMISS_LABEL`, `"Dismiss"`). Route identity adds `.name(...)`, `.restoration_id(...)`, and `.hero_tag(...)`; `.kind()` is `CupertinoRouteKind::Dialog` and `.transition_duration_ms()` is 250 ms. Spawning delegates to the wrapped alert dialog's modal barrier, spring fade/scale (1.3 down to 1.0), and exit animation, then stamps `CupertinoRoute` metadata with the barrier flag and label on the returned surface.

Push it onto a `CupertinoNavigator` with `push_cupertino_dialog_route(commands, navigator, route, theme)`, or spawn it standalone under a parent for a host-managed overlay. Barrier taps dismiss only when `barrier_dismissible(true)`, and the settled dismissal is reported through `CupertinoAlertDialogDismissed` before the navigator's cleanup despawns the route. Actions are ordinary `CupertinoDialogAction` buttons inside the dialog; the route has no typed result payload, so observe dismissal or your own action events instead. The barrier uses the theme's dynamic scrim colour unless overridden, and the barrier label feeds accessibility metadata. In the demo, toggle barrier dismissal (off by default), open the dialog route, choose an action, and watch the route settle closed.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinodialogroute" title="CupertinoDialogRoute interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinodialogroute)

## Try it

Toggle Barrier dismissible (off by default) and press Open dialog route to push the Allow notifications? alert with Don't Allow and Allow actions. With barrier dismissal off, scrim taps and Escape are ignored; turn it on to dismiss through the scrim. Tap either action to pop the route and watch the 250 ms fade/scale exit, the status panel, and the CupertinoAlertDialogDismissed event recorded once the exit settles.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::CupertinoThemeData;
use bevy_ui_cupertino::components::containment::CupertinoDialogAction;
use bevy_ui_cupertino::components::navigation::{
    CupertinoDialogRoute, push_cupertino_dialog_route,
};

fn open_dialog(
    commands: &mut Commands,
    navigator: Entity,
    theme: &CupertinoThemeData,
) {
    let route = CupertinoDialogRoute::new()
        .dialog(
            bevy_ui_cupertino::CupertinoAlertDialog::new()
                .title("Allow notifications?")
                .content("Notifications may include alerts and sounds.")
                .action(CupertinoDialogAction::new("Don't Allow"))
                .action(CupertinoDialogAction::new("Allow").default_action(true)),
        )
        .barrier_dismissible(false)
        .barrier_label("Dismiss");
    let _surface = push_cupertino_dialog_route(commands, navigator, route, theme);
}
```
