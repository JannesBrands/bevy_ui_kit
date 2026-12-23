# ReactiveProgress

`ReactiveProgress<R>` drives a horizontal fill node's width from a numeric projection of a resource. Use it for a read-only progress bar fill.

## Usage

Attach it to an entity with a `Node` using `ReactiveProgress::new(|state| -> f32)`. Register the resource with `AppReactiveUiExt::register_reactive_resource::<R>()`.

Nest that node inside a track whose width is set. Typically the parent container carries a background. The child node carries a fill color and `ReactiveProgress`.

## Options

| Method | Effect |
| --- | --- |
| `ReactiveProgress::new(closure)` | Project the resource to a fraction |

There is no separate minimum or maximum. Scale the model into a fraction in the closure.

## Behaviour

Whenever the resource changes, or the binding is newly added or changed, `sync_reactive_progress_system::<R>` recomputes the fraction. It clamps the fraction into `0.0..=1.0`. It maps non-finite values to `0.0`. It writes `Node::width = Val::Percent(fraction * 100.0)` only if the percent differs from the current width.

The binding is deliberately only the fill geometry. It does not style a track, add rounded corners, choose a color, show a label, or animate width changes. Those are host responsibilities.

In the demo, a fill node sits inside a fixed-width track. It is paired with a `Progress: N%` readout plus `+25%`, `-25%`, and `Reset` buttons. The buttons step the resource by a quarter and clamp it to `0–100%`. The readout and bar share the same bounded value. The caption logs each action.

## Accessibility

Accessibility is not automatic. The component only writes `Node::width`, so a screen reader sees a plain node. Publish progress semantics yourself with `SemanticsProperties`. Use role `ProgressIndicator` and a numeric range/value. Update the label or value when the state changes, for example via a `ReactiveEffect`.

AccessKit treats a progress indicator as announcing a value without increment/decrement actions. That matches a read-only bar.

## Limitations

Only horizontal percent width is supported. There is no built-in indeterminate or vertical/radial mode. There is no implicit easing between values. Each resource change recomputes the binding.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-reactiveprogress" title="ReactiveProgress interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-reactiveprogress)

## Try it

- Click `+25%` and `-25%` to step the fill bar. Watch the `Progress` readout track the clamped percentage. Repeated presses stop at `0%` and `100%`.
- Press `Reset` to drop the fill and readout to `0%`.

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
