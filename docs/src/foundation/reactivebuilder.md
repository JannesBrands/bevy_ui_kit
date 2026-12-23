# ReactiveBuilder

`ReactiveBuilder<R>` is the widget-returning reactive binding. It is the Bevy counterpart of Flutter's `ListenableBuilder` with a cached `child`. Use it when a resource change should replace or keep a child widget.

## Usage

Give it a decision closure with `ReactiveBuilder::new(|state, previous| -> ReactiveOutput)`. Register the resource through `AppReactiveUiExt::register_reactive_resource::<R>()`.

The closure runs when the binding is added. It runs again whenever the bound resource changes. It receives the current resource and `previous: Option<Entity>`. That is the root entity spawned by the last `ReactiveOutput::spawn` pass, if that entity is still alive.

Return either `ReactiveOutput::Keep` or `ReactiveOutput::spawn(element)`.

## Options

| Method | Effect |
| --- | --- |
| `ReactiveBuilder::new(closure)` | Set the decision closure |
| `with_direction(...)` | Override the captured ambient `TextDirection` |
| `with_on_dispose(...)` | Run a callback exactly once when the component is removed or its entity despawns |

## Behaviour

### Spawn

`ReactiveOutput::spawn` despawns the binding's previous spawned root. It never despawns host-added siblings alongside it. It spawns the new `IntoUiElement` child in its place.

Any focus, in-progress text edit, scroll position, or animation inside that old child is lost.

### Keep

`ReactiveOutput::Keep` leaves the existing child untouched. That preserves its state. On a first pass with no previous child, `Keep` leaves the binding childless.

### Direction and dispose

The binding captures the ambient `TextDirection` at construction. `with_direction` overrides it.

`with_on_dispose` runs a callback exactly once when the component is removed or its entity despawns. That dispose hook runs inside lifecycle code. It cannot issue commands.

### Demo

`Cycle variant` runs the builder over a blue, amber, or green card. `Toggle Keep` switches between `ReactiveOutput::Spawn` and `ReactiveOutput::Keep`. A status caption reports the action, or that `Keep` preserved the previous child.

## Accessibility

Replacing child entities can drop assistive-technology and keyboard focus. Use `Keep` when interactive content should not be rebuilt. Give meaningful semantics to the container when its child changes.

## Limitations

The callback replaces a full spawned root rather than diffing internals. Only one resource is bound per builder. A previous root that was externally despawned simply reads as `None`.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-reactivebuilder" title="ReactiveBuilder interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-reactivebuilder)

## Try it

- Press `Cycle variant` to rebuild the card through `ReactiveOutput::Spawn`. Watch its label and color cycle from blue `Variant 0` to amber `Variant 1` to green `Variant 2`.
- Press `Toggle Keep`, then press `Cycle variant` again. The status caption reports `ReactiveOutput::Keep`, and the displayed card stays on its previous variant while the resource advances.
- Disable `Keep` to spawn the current variant on the next pass.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

#[derive(Resource)]
struct Counter {
    count: u32,
    freeze: bool,
}

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, UiFoundationPlugin))
        .insert_resource(Counter { count: 0, freeze: false })
        .register_reactive_resource::<Counter>()
        .add_systems(Startup, spawn_ui)
        .run();
}

fn spawn_ui(mut commands: Commands) {
    commands.spawn((
        Node::default(),
        ReactiveBuilder::<Counter>::new(|state, _previous| {
            if state.freeze {
                ReactiveOutput::Keep
            } else {
                ReactiveOutput::spawn(UiText::new(format!("Count: {}", state.count)))
            }
        }),
    ));
}
```
