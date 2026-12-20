# ReactiveEffect

`ReactiveEffect<R>` is the general-purpose rebuild and side-effect binding. Construct it with `ReactiveEffect::new(|state, commands, entity| ...)` and register the resource with `AppReactiveUiExt::register_reactive_resource::<R>()`. The callback runs once when the component is added and again whenever the bound resource changes, never on idle frames. It receives `&R`, `&mut Commands`, and the effect entity, giving it full control over a derived subtree: typically it calls `commands.entity(entity).despawn_children()` and then spawns fresh rows or widgets derived from the current state. This is Bevy's equivalent of Flutter's `ListenableBuilder` when a leaf binding such as `ReactiveText` or `ReactiveBuilder` is not enough.

The difference from `ReactiveBuilder` is that `ReactiveEffect` mutates the world through commands instead of returning a `ReactiveOutput`; it does not diff or track a previous root for you. It still captures the ambient `TextDirection` at construction (`with_direction` overrides it) and supports `with_on_dispose(|entity| ...)`. The dispose callback runs exactly once when the component is removed or the entity despawns, on both remove and despawn lifecycle paths, and is the place to log cleanup or release handles. Because it runs inside a Bevy lifecycle hook it cannot issue commands itself. The demo ties an effect to an item count and highlight flag: `Add item`, `Remove item`, and `Toggle highlight` each rebuild a row of numbered tiles plus a rebuild label, while a caption reports the last action.

For accessibility, remember that despawning children also destroys their semantics and focus state; prefer updating stable entities with leaf bindings when a list or status label should keep keyboard focus. Limitations: every resource change triggers a full callback even if the derived output is identical (equality gating requires a `ValueNotifier`), the closure must be `Send + Sync + 'static`, and cleanup of spawned children and ownership of the subtree are entirely the caller's responsibility.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-reactiveeffect" title="ReactiveEffect interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-reactiveeffect)

## Try it

Press `Add item` and `Remove item` and watch the effect rebuild its numbered tile row and update the `Effect rebuild #N` label; adding caps the model at six items and removing stops at zero. Press `Toggle highlight` to switch the tile color and confirm the rebuild line notes when the state is highlighted. The caption reports each action, and idle frames trigger no extra rebuilds.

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
