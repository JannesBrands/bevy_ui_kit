# Focus Traversal & FocusKeyHandler

The focus system separates traversal state from key handling. `FocusScopeState` is a resource tracking registered focus IDs, the current `focused` ID, history, parent links, flags (`skipped`, `cannot_request_focus`, subtree focusability and traversability), geometry rects, and edge behaviors. Register IDs with `register`, order them with `set_order`, focus with `focus`, `focus_next`, `focus_prev`, or `focus_in_direction(FocusDirection::Up/Down/Left/Right)`, and clear with `unfocus(UnfocusDisposition::...)`. `TraversalPolicy` selects `WidgetOrder` (default), `ReadingOrder` from geometry rects and text direction, or `Ordered` from `FocusOrderKey` values. `TraversalEdgeBehavior` supports `ClosedLoop` (default for sequential Tab), `Leave`, `Stop` (default for directional arrows), and `ParentScope`, while `FocusOrderKey` carries numeric or lexical values. `handle_focus_traversal_system` and `handle_focus_directional_system` step these policies and mirror to `InputFocus` when entities are bound.

`FocusKeyHandler` is the per-entity `Focus.onKeyEvent` equivalent: `FocusKeyHandler::new(|entity, event| ...)` receives the owning entity and a `KeyboardInput`, returning `KeyEventResult::Handled`, `Ignored`, or `SkipRemainingHandlers` (`combine_key_event_results` folds several results). `handle_focus_keys_system` routes each key from the focused entity up its `ChildOf` chain; the first stopping result ends the walk, and handled or skipped keys are recorded in `FocusKeyFrameState` so shortcut dispatch and overlay Escape do not handle the same key twice. With no focused entity, nothing is routed. In the demo, card 1 autofocuses; press Tab or Shift+Tab to walk the four ordered cards (One through Four), and press H while a card is focused to see its `FocusKeyHandler` return `Handled` and update the status line. Dispatch is interleaved with shortcuts per ancestor (handler before shortcut) and gates off when native focused-input dispatch owns the event. Focus state has no visual paint; render your own focus indicator from the focused ID and `focus_visible`.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-focus-traversal-focuskeyhandler" title="Focus Traversal & FocusKeyHandler interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-focus-traversal-focuskeyhandler)

## Try it

Use Tab and Shift+Tab to move through the four ordered cards (One through Four) and press H on the focused card to see the `FocusKeyHandler` return `Handled` in the status line. Focus changes highlight the active card and report its label and index.

## Minimal example

```rust
use bevy::input::ButtonState;
use bevy::input::keyboard::KeyCode;
use bevy::prelude::*;
use bevy_ui_foundation::{
    FocusKeyHandler, FocusScopeState, FocusSurface, IntoUiElement, KeyEventResult, ParentElement,
    UiText,
};

fn spawn_focus_demo(commands: &mut Commands, parent: Entity, scope: &mut FocusScopeState) {
    scope.set_order(&["first", "second"]);
    FocusSurface::new("first")
        .autofocus(true)
        .child(UiText::new("First"))
        .spawn_into(commands, Some(parent));
    let second = FocusSurface::new("second")
        .child(UiText::new("Second"))
        .spawn_into(commands, Some(parent));

    commands
        .entity(second)
        .insert(FocusKeyHandler::new(|_entity, event| {
            if event.state == ButtonState::Pressed && event.key_code == KeyCode::KeyK {
                KeyEventResult::Handled
            } else {
                KeyEventResult::Ignored
            }
        }));
}
```
