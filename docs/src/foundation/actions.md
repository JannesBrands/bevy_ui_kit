# Actions

`Actions` is the intent-to-handler map modeled on Flutter's `Actions`. Attach it as a component (`Actions::new()`) or build it through the `Shortcuts` surface builder. Register handlers with `.action(intent, |entity, commands| ...)` or `.action_outcome(intent, handler, enabled, consumes_key)`, where the predicates receive the same entity as the handler. `enabled(bool)` gates the whole map, and per-intent enabled predicates can disable a handler for a specific entity. Calling `invoke(intent, entity, &mut Commands)` returns an `InvokeOutcome`: `NotFound` continues dispatch, `FoundDisabled` stops dispatch without running the handler, `Invoked` runs and consumes the key, and `InvokedNotConsumed` runs but lets dispatch continue upward. Every successful handler triggers `ActionInvoked { entity, intent }` on the entity that owns the map.

`ActionOverrides` is the preferred alias for `ActionDispatcher`, a per-subtree override map: `.override_action(intent, handler)` is consulted before local `Actions` and ancestor maps, and overrides always consume the key. `ActionListener` is a separate component for passive listeners—`ActionListener::new().listen(intent, |entity, commands| ...)`—and `ActionListener::invoke(intent, entity, commands)` runs matching listeners and returns how many ran. In the demo, click Increment +, Decrement -, or Reset to invoke the corresponding intent on an `Actions` map, and click Toggle actions enabled to see `ActionInvoked` update the count or `FoundDisabled` block invocation while disabled. Handler closures receive `&mut Commands` for world mutations and run outside systems; use listeners or `ActionInvoked` observers when you need to react in ECS systems. Actions carry no accessibility or visual semantics, so pair them with labeled, focusable controls and keep intent IDs stable across the UI.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-actions" title="Actions interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-actions)

## Try it

Click Increment +, Decrement -, or Reset to invoke the matching intent and watch the status line report the `ActionInvoked` intent and updated count. Click Toggle actions enabled and invoke again to see `FoundDisabled` reported without changing the count.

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
