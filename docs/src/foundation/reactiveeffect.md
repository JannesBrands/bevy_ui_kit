# ReactiveEffect

`ReactiveEffect<R>` is the general-purpose rebuild and side-effect binding. It is Bevy's equivalent of Flutter's `ListenableBuilder` when a leaf binding is not enough. Use it when a resource change should rebuild a derived subtree through commands.

## Usage

Construct it with `ReactiveEffect::new(|state, commands, entity| ...)`. Register the resource with `AppReactiveUiExt::register_reactive_resource::<R>()`.

The callback runs once when the component is added. It runs again whenever the bound resource changes. It never runs on idle frames.

It receives `&R`, `&mut Commands`, and the effect entity. You have full control over a derived subtree. Typically the callback calls `commands.entity(entity).despawn_children()` and then spawns fresh rows or widgets derived from the current state.

## Options

| Method | Effect |
| --- | --- |
| `ReactiveEffect::new(closure)` | Set the rebuild callback |
| `with_direction(...)` | Override the captured ambient `TextDirection` |
| `with_on_dispose(...)` | Run a callback exactly once when the component is removed or its entity despawns |

## Behaviour

Unlike `ReactiveBuilder`, `ReactiveEffect` mutates the world through commands. It does not return a `ReactiveOutput`. It does not diff or track a previous root for you.

It still captures the ambient `TextDirection` at construction. `with_direction` overrides it.

The dispose callback runs exactly once when the component is removed or the entity despawns. It covers both remove and despawn lifecycle paths. Use it to log cleanup or release handles. Because it runs inside a Bevy lifecycle hook, it cannot issue commands itself.

In the demo, an effect is tied to an item count and a highlight flag. `Add item`, `Remove item`, and `Toggle highlight` each rebuild a row of numbered tiles plus a rebuild label. A caption reports the last action.

## Accessibility

Despawning children also destroys their semantics and focus state. Prefer updating stable entities with leaf bindings such as `ReactiveText` when a list or status label should keep keyboard focus.

## Limitations

Every resource change triggers a full callback, even if the derived output is identical. Equality gating requires a `ValueNotifier`.

The closure must be `Send + Sync + 'static`. Cleanup of spawned children and ownership of the subtree are entirely the caller's responsibility.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-reactiveeffect" title="ReactiveEffect interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-reactiveeffect)

## Try it

- Press `Add item` and `Remove item`. Watch the effect rebuild its numbered tile row and update the `Effect rebuild #N` label. Adding caps the model at six items. Removing stops at zero.
- Press `Toggle highlight` to switch the tile color. Confirm the rebuild line notes when the state is highlighted.
- The caption reports each action. Idle frames trigger no extra rebuilds.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

#[derive(Resource)]
struct Ticker {
    count: u32,
}

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, UiFoundationPlugin))
        .insert_resource(Ticker { count: 0 })
        .register_reactive_resource::<Ticker>()
        .add_systems(Startup, spawn_log)
        .run();
}

fn spawn_log(mut commands: Commands) {
    commands.spawn(
        ReactiveEffect::<Ticker>::new(|ticker, commands, entity| {
            commands.entity(entity).despawn_children();
            UiText::new(format!("Count: {}", ticker.count))
                .spawn_into(commands, Some(entity));
        })
        .with_on_dispose(|entity| {
            info!("ReactiveEffect disposed for {entity:?}");
        }),
    );
}
```
