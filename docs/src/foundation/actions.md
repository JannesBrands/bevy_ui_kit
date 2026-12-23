# Actions

`Actions` maps an intent to a handler. Use it to dispatch shortcuts and other actions in a subtree.

## Usage

Attach `Actions::new()` as a component. You can also build it with the `Shortcuts` surface builder.

Register a handler with `.action(intent, |entity, commands| ...)`. Use `.action_outcome(intent, handler, enabled, consumes_key)` to control dispatch. The `enabled` and `consumes_key` predicates receive the same entity as the handler.

## Options

| Method | Effect |
| --- | --- |
| `.action(intent, handler)` | Run `handler` when `intent` is invoked. |
| `.action_outcome(intent, handler, enabled, consumes_key)` | Run `handler` only if `enabled` passes for the entity. `consumes_key` sets whether the key is consumed. |
| `.enabled(bool)` | Enable or disable the whole map. |
| `.override_action(intent, handler)` | Register an override in `ActionOverrides`. See Behaviour. |
| `.listen(intent, handler)` | Register a passive listener in `ActionListener`. See Behaviour. |
| `invoke(intent, entity, &mut Commands)` | Dispatch `intent` for `entity`. Returns an `InvokeOutcome`. |

## Behaviour

### Outcomes

`invoke(...)` returns one of four outcomes:

- `NotFound`: continue dispatch.
- `FoundDisabled`: stop dispatch. The handler does not run.
- `Invoked`: run the handler and consume the key.
- `InvokedNotConsumed`: run the handler. Dispatch continues upward.

A per-intent `enabled` predicate can disable a handler for a specific entity.

Every successful handler emits `ActionInvoked { entity, intent }` on the entity that owns the map.

### Overrides and listeners

`ActionOverrides` is the preferred alias for `ActionDispatcher`. It is a per-subtree override map. `.override_action(intent, handler)` is checked before local `Actions` and ancestor maps. Overrides always consume the key.

`ActionListener` is a separate component for passive listeners. Create it with `ActionListener::new().listen(intent, |entity, commands| ...)`. `ActionListener::invoke(intent, entity, commands)` runs matching listeners and returns the count that ran.

### In systems

Handler closures receive `&mut Commands` for world mutations. They run outside systems. Use listeners or `ActionInvoked` observers to react inside ECS systems.

## Accessibility

`Actions` has no accessibility or visual semantics. Pair it with labeled, focusable controls. Keep intent IDs stable across the UI.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-actions" title="Actions interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-actions)

## Try it

- Click **Increment +**, **Decrement -**, or **Reset**. The status line reports the `ActionInvoked` intent and the updated count.
- Click **Toggle actions enabled**. Invoke an intent again. The status line reports `FoundDisabled`. The count does not change.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::{ActionListener, ActionOverrides, Actions, InvokeOutcome};

fn build_actions() -> Actions {
    Actions::new()
        .action("save", |entity, _commands| {
            info!("saved from {entity:?}");
        })
        .action_outcome(
            "toggle",
            |entity, _commands| info!("toggle {entity:?}"),
            |_entity| true,
            |_entity| false,
        )
}

fn overrides() -> ActionOverrides {
    ActionOverrides::new().override_action("save", |entity, _commands| {
        info!("override save {entity:?}");
    })
}

fn listeners() -> ActionListener {
    ActionListener::new().listen("save", |entity, _commands| {
        info!("listener on {entity:?}");
    })
}

fn invoke(actions: &Actions, entity: Entity, commands: &mut Commands) -> InvokeOutcome {
    actions.invoke("save", entity, commands)
}
```
