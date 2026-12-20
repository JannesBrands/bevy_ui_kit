# ReactiveProgress

`ReactiveProgress<R>` drives a horizontal fill node's width from a numeric projection of a resource. Attach it to an entity with a `Node` using `ReactiveProgress::new(|state| -> f32)`, register the resource with `AppReactiveUiExt::register_reactive_resource::<R>()`, and nest that node inside a track whose width is set. Whenever the resource changes or the binding is newly added/changed, `sync_reactive_progress_system::<R>` computes the fraction, clamps it into `0.0..=1.0`, maps non-finite values to `0.0`, and writes `Node::width = Val::Percent(fraction * 100.0)` only if the percent differs from the current width. There is no separate minimum or maximum: scale the model into a fraction in the closure.

The binding is deliberately only the fill geometry. It does not style a track, add rounded corners, choose a color, show a label, or animate width changes; those are host responsibilities, typically a parent container with a background and a child node carrying both a fill color and `ReactiveProgress`. The demo places a fill node inside a fixed-width track and pairs it with a `Progress: N%` readout plus `+25%`, `-25%`, and `Reset` buttons. The buttons step the resource by a quarter and clamp it to 0–100%, so the readout and bar share the same bounded value while the caption logs each action.

Accessibility is not automatic. Because the component only writes `Node::width`, a screen reader sees a plain node unless you also publish progress semantics: use `SemanticsProperties` with role `ProgressIndicator` and a numeric range/value (and update the label or value when the state changes, for example via a `ReactiveEffect`). AccessKit treats a progress indicator as announcing a value without increment/decrement actions, which matches a read-only bar. Known limitations: only horizontal percent width is supported, there is no built-in indeterminate or vertical/radial mode, no implicit easing between values, and each resource change recomputes the binding.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-reactiveprogress" title="ReactiveProgress interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-reactiveprogress)

## Try it

Click `+25%` and `-25%` to step the fill bar and watch the `Progress` readout track the clamped percentage; repeated presses stop at 0% and 100%. Press `Reset` to drop the fill and readout to 0%.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

#[derive(Resource)]
struct Download {
    progress: f32,
}

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, UiFoundationPlugin))
        .insert_resource(Download { progress: 0.35 })
        .register_reactive_resource::<Download>()
        .add_systems(Startup, spawn_ui)
        .run();
}

fn spawn_ui(mut commands: Commands) {
    // A fixed-width track containing the reactive fill child.
    commands
        .spawn(Node {
            width: Val::Percent(100.0),
            height: Val::Px(8.0),
            ..default()
        })
        .with_children(|track| {
            track.spawn((
                Node {
                    height: Val::Percent(100.0),
                    ..default()
                },
                ReactiveProgress::<Download>::new(|d| d.progress),
            ));
        });
}
```
