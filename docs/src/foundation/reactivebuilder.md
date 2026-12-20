# ReactiveBuilder

`ReactiveBuilder<R>` is the widget-returning reactive binding, the Bevy counterpart of Flutter's `ListenableBuilder` with a cached `child`. Give it a decision closure with `ReactiveBuilder::new(|state, previous| -> ReactiveOutput)` and register the resource through `AppReactiveUiExt::register_reactive_resource::<R>()`. The closure runs when the binding is added and whenever the bound resource changes. It receives the current resource and `previous: Option<Entity>`, the root entity spawned by the last `ReactiveOutput::spawn` pass if that entity is still alive, then returns either `ReactiveOutput::Keep` or `ReactiveOutput::spawn(element)`.

The two outcomes have different state semantics. `ReactiveOutput::spawn` despawns the binding's previous spawned root (never host-added siblings alongside it) and spawns the new `IntoUiElement` child in its place, so any focus, in-progress text edit, scroll position, or animation inside that old child is lost. `ReactiveOutput::Keep` leaves the existing child untouched, which preserves that state; on a first pass with no previous child, `Keep` leaves the binding childless. The binding also captures the ambient `TextDirection` at construction (`with_direction` overrides it), and `with_on_dispose` runs a callback exactly once when the component is removed or its entity despawns; that dispose hook runs inside lifecycle code and cannot issue commands. In the demo, `Cycle variant` runs the builder over a blue, amber, or green card while `Toggle Keep` switches between `ReactiveOutput::Spawn` and `ReactiveOutput::Keep`; a status caption reports the action or that `Keep` preserved the previous child.

Accessibility: replacing child entities can drop assistive-technology and keyboard focus, so use `Keep` when interactive content should not be rebuilt, and give meaningful semantics to the container when its child changes. Limitations: the callback replaces a full spawned root rather than diffing internals, only one resource is bound per builder, and a previous root that was externally despawned simply reads as `None`.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-reactivebuilder" title="ReactiveBuilder interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-reactivebuilder)

## Try it

Press `Cycle variant` to rebuild the card through `ReactiveOutput::Spawn` and watch its label and color cycle from blue `Variant 0` to amber `Variant 1` to green `Variant 2`. Press `Toggle Keep`, then press `Cycle variant` again: the status caption reports `ReactiveOutput::Keep` and the displayed card stays on its previous variant while the resource advances. Disable `Keep` to spawn the current variant on the next pass.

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
