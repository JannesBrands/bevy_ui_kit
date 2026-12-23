# ReactiveText

`ReactiveText<R>` is the leaf text binding of the native ECS reactive layer. Use it to render a projected `String` from a resource.

## Usage

Attach the component to an entity that renders `bevy::ui::widget::Text`. Give it a projection closure with `ReactiveText::new(|state| ...)`. The closure receives the bound resource `&R` and returns a `String`.

No macros, observers, or external runtime are involved. Registration is explicit. Call `AppReactiveUiExt::register_reactive_resource::<R>()` once per resource type, after inserting or initialising the resource.

## Options

| Method | Effect |
| --- | --- |
| `ReactiveText::new(closure)` | Project the resource to a `String` |

The component requires `Text`, which is inserted automatically when missing.

## Behaviour

The sync system `sync_reactive_text_system::<R>` runs in `Update` inside `ReactiveSyncSet`. It is change-gated. It recomputes only when the resource changed, or when a `ReactiveText<R>` binding was just added or changed. Settled bindings are skipped on idle frames.

A newly attached binding still renders immediately on its first update. That holds even if the resource has not changed since the app started.

Writes are compared against the current text. An unchanged projection does not churn text layout or measurement.

In the demo, `+1`, `-1`, and `Reset` buttons mutate a shared resource. Three `ReactiveText` labels show the count, its doubled value, and a combined parity, title, and sign projection. A caption logs each resource write.

## Accessibility

This binding only writes `Text`. It writes no accessibility metadata or announcements. Dynamic text that conveys status should sit inside a clearly labelled region. Follow it with `announce` when a one-shot announcement is needed. Use `SemanticsProperties` for roles and labels on interactive controls.

## Limitations

One binding watches one resource type. The compute closure must be `Send + Sync + 'static` and may run after every resource change. Output is plain `String` only. The binding has no opinion on layout, visibility, styling, or transitions.

Wrap a `ValueNotifier<T>` as the bound resource if you want same-value writes to skip these recomputations.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-reactivetext" title="ReactiveText interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-reactivetext)

## Try it

- Click `+1` or `-1`. Watch the `Count`, `Doubled`, and `Parity`/title/sign labels update together. The caption reports the new count.
- Press `Reset` to return the count to `0` and confirm all three projections refresh. The title stays `Status` because no demo control edits it.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

#[derive(Resource)]
struct Profile {
    name: String,
    volume: u8,
}

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, UiFoundationPlugin))
        .insert_resource(Profile { name: "Ada".into(), volume: 40 })
        .register_reactive_resource::<Profile>()
        .add_systems(Startup, spawn_ui)
        .run();
}

fn spawn_ui(mut commands: Commands) {
    commands.spawn((
        Text::new(""),
        ReactiveText::<Profile>::new(|p| format!("{} · volume {}%", p.name, p.volume)),
    ));
}
```
