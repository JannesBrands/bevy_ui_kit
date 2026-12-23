# Focus Traversal & FocusKeyHandler

The focus system separates traversal state from key handling. Use `FocusScopeState` for traversal. Use `FocusKeyHandler` for keys on one entity.

## Usage

`FocusScopeState` is a resource. It tracks registered focus IDs, the current `focused` ID, history, and parent links. It also tracks flags: `skipped`, `cannot_request_focus`, subtree focusability, and subtree traversability. It tracks geometry rects and edge behaviours.

- Register IDs with `register`. Order them with `set_order`.
- Focus with `focus`, `focus_next`, or `focus_prev`.
- Focus by direction with `focus_in_direction(FocusDirection::Up/Down/Left/Right)`.
- Clear focus with `unfocus(UnfocusDisposition::...)`.

`FocusKeyHandler` is the per-entity `Focus.onKeyEvent` equivalent. Create it with `FocusKeyHandler::new(|entity, event| ...)`. It receives the owning entity and a `KeyboardInput`. It returns `KeyEventResult::Handled`, `Ignored`, or `SkipRemainingHandlers`. `combine_key_event_results` folds several results.

## Options

`TraversalPolicy` selects the traversal order.

| Value | Effect |
| --- | --- |
| `WidgetOrder` | Uses widget order. It is the default. |
| `ReadingOrder` | Uses geometry rects and text direction. |
| `Ordered` | Uses `FocusOrderKey` values. |

`FocusOrderKey` carries numeric or lexical values.

`TraversalEdgeBehavior` values:

- `ClosedLoop` is the default for sequential Tab.
- `Leave` clears focus when traversing past the last or first entry.
- `Stop` is the default for directional arrows.
- `ParentScope` moves to the parent scope.

## Behaviour

- `handle_focus_traversal_system` and `handle_focus_directional_system` step these policies.
- They mirror to `InputFocus` when entities are bound.
- `handle_focus_keys_system` routes each key from the focused entity up its `ChildOf` chain.
- The first stopping result ends the walk.
- Handled or skipped keys are recorded in `FocusKeyFrameState`. Shortcut dispatch and overlay Escape then do not handle the same key twice.
- With no focused entity, nothing is routed.
- Dispatch is interleaved with shortcuts per ancestor. The handler runs before the shortcut.
- Dispatch gates off when native focused-input dispatch owns the event.

In the demo, card 1 autofocuses. Press Tab or Shift+Tab to walk the four ordered cards, One through Four. Press H while a card is focused. Its `FocusKeyHandler` returns `Handled`. The status line updates.

## Accessibility

Focus state has no visual paint. Render your own focus indicator. Use the focused ID and `focus_visible`.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-focus-traversal-focuskeyhandler" title="Focus Traversal & FocusKeyHandler interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-focus-traversal-focuskeyhandler)

## Try it

1. Use Tab and Shift+Tab. Move through the four ordered cards, One through Four.
2. Press H on the focused card. The `FocusKeyHandler` returns `Handled` in the status line.
3. Change focus. The active card is highlighted. The status reports its label and index.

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
