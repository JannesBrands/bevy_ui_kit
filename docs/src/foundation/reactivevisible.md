# ReactiveVisible

`ReactiveVisible<R>` is a declarative visibility binding for any entity with a `Node`. Use it to show or hide a subtree from a resource predicate.

## Usage

Build it with `ReactiveVisible::new(|state| -> bool)`. Register the resource using `AppReactiveUiExt::register_reactive_resource::<R>()`.

## Options

| Method | Effect |
| --- | --- |
| `ReactiveVisible::new(predicate)` | Show the node when the predicate returns `true` |
| `.with_display(Display::Grid)` | Return to this display mode when visible |

When the predicate returns `true`, the node gets the display mode stored in `visible_display`. That defaults to `Display::DEFAULT` (flex). Use `with_display(Display::Grid)` or another mode when the element should return to a non-flex layout instead of flex.

## Behaviour

On add or change of the binding, and on every change of the bound resource, `sync_reactive_visible_system::<R>` evaluates the predicate. It writes `Node::display`. When the predicate returns `false`, it sets `Display::None`.

This toggles display, not opacity and not entity lifetime. Setting `Display::None` removes the subtree from layout and hit testing. Surrounding nodes reflow. The hidden node does not flash or fade. The entity and its components stay alive. Their state is preserved for when it becomes visible again.

The sync system only writes when the computed display differs from the current value. Settled frames stay quiet.

In the demo, an `Alpha` card and a `Beta` card each bind a `ReactiveVisible` predicate to a boolean. `Toggle Alpha` and `Toggle Beta` flip those flags. The caption reports the current value. A false predicate collapses that card out of the column via `Display::None`.

## Accessibility

A `Display::None` subtree is absent from layout. It cannot be reached by pointer or normal keyboard traversal.

Visibility is not the same as removing semantics for every assistive-technology path. Avoid relying on display toggles to hide interactive controls from screen readers. Use `ExcludeSemantics` or remove semantics deliberately.

## Limitations

Visibility is binary, without animation. See `AnimatedVisibility` or `AnimatedOpacity` for animated hiding.

The binding affects layout through `display` rather than Bevy's `Visibility` component. Hiding a node does not restore focus automatically. The predicate re-evaluates for every changed binding on each resource update.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-reactivevisible" title="ReactiveVisible interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-reactivevisible)

## Try it

- Press `Toggle Alpha` or `Toggle Beta`. Watch the matching card leave the column when its predicate becomes false. Watch it return when it becomes true.
- The caption reports the flag's new value. It notes `Display::None` when false.
- The other card stays put. Layout reflows around the hidden one.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

#[derive(Resource)]
struct Filter {
    show_archived: bool,
}

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, UiFoundationPlugin))
        .insert_resource(Filter { show_archived: false })
        .register_reactive_resource::<Filter>()
        .add_systems(Startup, spawn_ui)
        .run();
}

fn spawn_ui(mut commands: Commands) {
    commands.spawn((
        Node::default(),
        ReactiveVisible::<Filter>::new(|f| f.show_archived)
            .with_display(Display::Flex),
    ));
}
```
