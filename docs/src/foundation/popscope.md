# PopScope

`PopScope` is the veto guard for modal dismissal, mirroring Flutter's `PopScope`. It is a component with one field, `can_pop` (default `true`), created with `PopScope::new()` and configured with `.can_pop(bool)`. Insert it next to an `OverlayPortal`—or use `OverlayPortalBuilder::pop_scope(PopScope)` or `OverlayPortalBuilder::can_pop(false)`—to intercept `Escape` and scrim-click dismissals. A `FormGroupState::with_can_pop(false)` vetoes the same path for a form as a unit. When `can_pop` is `false`, the portal stays open and a `PopInvoked` event reports `did_pop: false`.

Dismissal is funneled through `request_pop(commands, entity)` or `request_pop_with_result(commands, entity, value)`, which emit `PopRequested`; the registered resolver consults any `PopScope` or form pop-scope and either closes the portal or emits `PopInvoked` with `did_pop: true` or `false`. For the result-carrying form, `PopInvoked::result` is a `PopResult` wrapper that can be downcast back to the original type. Escape handling only offers the press to the topmost open, escape-dismissable portal—inside the focused entity's ancestor chain when focus exists, otherwise the topmost candidate—and a veto stops the press rather than falling through to a portal below. In the demo, the guarded modal starts open; press Escape, click the scrim, or press Try pop to see `PopInvoked` with `did_pop: false` keep it open, press Unlock & close to allow dismissal, and use Reopen guarded dialog to restore the guarded state. `PopScope` itself paints and announces nothing; it is behavior, so style the client surface and communicate why dismissal is blocked if the veto protects unsaved changes.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-popscope" title="PopScope interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-popscope)

## Try it

With the guarded modal open, press Escape, click the scrim, or click Try pop to see the `PopInvoked` veto keep it open and report `did_pop: false`. Click Unlock & close to allow dismissal, then Reopen guarded dialog to restore the modal with `can_pop` reset to `false`.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::{
    GestureActivated, GestureDetector, IntoUiElement, OverlayPortal, OverlayPortalBuilder,
    ParentElement, PopInvoked, PopScope, UiText,
};

fn spawn_guarded_menu(commands: &mut Commands, parent: Entity) {
    let anchor = GestureDetector::new()
        .child(UiText::new("Open menu"))
        .spawn_into(commands, Some(parent));

    let portal = OverlayPortalBuilder::new()
        .open(false)
        .anchor(anchor)
        .anchor_below()
        .child(UiText::new("Cannot dismiss yet"))
        .spawn_into(commands, Some(parent));
    commands.entity(portal).insert(PopScope::new().can_pop(false));

    commands.entity(portal).observe(|event: On<PopInvoked>| {
        info!("pop invoked: did_pop={}", event.did_pop);
    });
    commands.entity(anchor).observe(
        move |_: On<GestureActivated>, mut portals: Query<&mut OverlayPortal>| {
            if let Ok(mut portal) = portals.get_mut(portal) {
                portal.toggle();
            }
        },
    );
}
```
