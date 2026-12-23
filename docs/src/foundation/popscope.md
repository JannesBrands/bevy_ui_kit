# PopScope

`PopScope` is the veto guard for modal dismissal, mirroring Flutter's `PopScope`. Use it when a portal should stay open until a condition allows closing.

## Usage

Create the guard with `PopScope::new()`. It has one field, `can_pop`, which defaults to `true`. Set it with `.can_pop(bool)`.

Insert `PopScope` next to an `OverlayPortal`. Or configure it through the builder with `OverlayPortalBuilder::pop_scope(PopScope)` or `OverlayPortalBuilder::can_pop(false)`.

A `FormGroupState::with_can_pop(false)` vetoes the same path for a form as a unit.

## Options

| Method | Effect |
| --- | --- |
| `PopScope::new()` | Create a guard that allows popping (`can_pop` defaults to `true`) |
| `.can_pop(bool)` | Set whether the portal may close |
| `OverlayPortalBuilder::pop_scope(PopScope)` | Attach a guard through the builder |
| `OverlayPortalBuilder::can_pop(false)` | Attach a guard with `can_pop` set to `false` |
| `FormGroupState::with_can_pop(false)` | Veto dismissal for a whole form |

## Behaviour

### Dismissal flow

Route dismissal through `request_pop(commands, entity)` or `request_pop_with_result(commands, entity, value)`. Both emit `PopRequested`.

The registered resolver consults any `PopScope` or form pop-scope. It either closes the portal or emits `PopInvoked` with `did_pop: true` or `false`.

When `can_pop` is `false`, the portal stays open. `PopInvoked` reports `did_pop: false`. This intercepts `Escape` and scrim-click dismissals.

For the result-carrying form, `PopInvoked::result` is a `PopResult` wrapper. It can be downcast back to the original type.

### Escape handling

Escape handling offers the press only to the topmost open, escape-dismissable portal. With focus, that portal is inside the focused entity's ancestor chain. Without focus, it is the topmost candidate.

A veto stops the press. It does not fall through to a portal below.

### Demo

The guarded modal starts open. Press `Escape`, click the scrim, or press **Try pop** to see `PopInvoked` with `did_pop: false` keep it open. Press **Unlock & close** to allow dismissal. Use **Reopen guarded dialog** to restore the guarded state.

## Accessibility

`PopScope` itself paints and announces nothing. It is behavior only. Style the client surface yourself. Tell the user why dismissal is blocked if the veto protects unsaved changes.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-popscope" title="PopScope interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-popscope)

## Try it

- With the guarded modal open, press `Escape`, click the scrim, or click **Try pop**. The `PopInvoked` veto keeps it open and reports `did_pop: false`.
- Click **Unlock & close** to allow dismissal.
- Click **Reopen guarded dialog** to restore the modal with `can_pop` reset to `false`.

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
