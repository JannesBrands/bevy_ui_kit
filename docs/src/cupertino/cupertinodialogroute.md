# CupertinoDialogRoute

`CupertinoDialogRoute` is the route form of `CupertinoAlertDialog`, as in Flutter's `showCupertinoDialog`. Use it when a dialog must be pushed and popped as part of navigation.

## Usage

Create a route with `CupertinoDialogRoute::new()`. Configure it with `.dialog(CupertinoAlertDialog)`, then push it onto a `CupertinoNavigator` with `push_cupertino_dialog_route(commands, navigator, route, theme)`. Or spawn it standalone under a parent for a host-managed overlay. `.kind()` is `CupertinoRouteKind::Dialog` and `.transition_duration_ms()` is 250 ms.

## Options

| Method | Effect |
| --- | --- |
| `.dialog(CupertinoAlertDialog)` | Set the wrapped dialog |
| `.title("Allow notifications?")` | Set the dialog title |
| `.content("...")` | Set the dialog content |
| `.barrier_dismissible(bool)` | Dismiss from the barrier; default `false`, matching `showCupertinoDialog` |
| `.barrier_color(Color)` | Set the barrier colour |
| `.barrier_label("...")` | Set the barrier label; default `MODAL_BARRIER_DISMISS_LABEL`, `"Dismiss"` |
| `.name(...)` | Set the route name |
| `.restoration_id(...)` | Set the restoration ID |
| `.hero_tag(...)` | Set the hero tag |

## Behaviour

- Spawning delegates to the wrapped alert dialog's modal barrier, spring fade/scale (1.3 down to 1.0), and exit animation. It then stamps `CupertinoRoute` metadata with the barrier flag and label on the returned surface.
- Barrier taps dismiss only when `barrier_dismissible(true)`. The settled dismissal is reported through `CupertinoAlertDialogDismissed` before the navigator's cleanup despawns the route.
- Actions are ordinary `CupertinoDialogAction` buttons inside the dialog.
- The barrier uses the theme's dynamic scrim colour unless overridden. The barrier label feeds accessibility metadata.
- The route has no typed result payload. Observe dismissal or your own action events instead.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinodialogroute" title="CupertinoDialogRoute interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinodialogroute)

## Try it

- Toggle **Barrier dismissible** (off by default) and press **Open dialog route** to push the **Allow notifications?** alert with **Don't Allow** and **Allow** actions.
- With barrier dismissal off, scrim taps and Escape are ignored.
- Turn it on to dismiss through the scrim.
- Tap either action to pop the route. Watch the 250 ms fade/scale exit, the status panel, and the `CupertinoAlertDialogDismissed` event recorded once the exit settles.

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
