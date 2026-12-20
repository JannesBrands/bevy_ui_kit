# ReactiveVisible

`ReactiveVisible<R>` is a declarative visibility binding attached to any entity with a `Node`. Build it with `ReactiveVisible::new(|state| -> bool)` and register the resource using `AppReactiveUiExt::register_reactive_resource::<R>()`. On add/change of the binding and on every change of the bound resource, `sync_reactive_visible_system::<R>` evaluates the predicate and writes `Node::display`: when the predicate returns `false` it sets `Display::None`; when it returns `true` it sets the display mode stored in `visible_display`, which defaults to `Display::DEFAULT` (flex). Use `with_display(Display::Grid)` or another mode when the element should return to a non-flex layout instead of flex.

The important mental model is that this toggles display, not opacity and not entity lifetime. Setting `Display::None` removes the subtree from layout and hit testing, so surrounding nodes reflow and the hidden node does not flash or fade; the entity and its components stay alive and their state is preserved for when it becomes visible again. The sync system only writes when the computed display differs from the current value, keeping settled frames quiet. In the demo, an `Alpha` card and a `Beta` card each bind a `ReactiveVisible` predicate to a boolean; `Toggle Alpha` and `Toggle Beta` flip those flags, the caption reports the current value, and a false predicate collapses that card out of the column via `Display::None`.

Accessibility: a `Display::None` subtree is absent from layout and cannot be reached by pointer or normal keyboard traversal, but visibility is not the same as removing semantics for every assistive-technology path, so avoid relying on display toggles to hide interactive controls from screen readers; use `ExcludeSemantics` or remove semantics deliberately. Known limitations: visibility is binary without animation (see `AnimatedVisibility` or `AnimatedOpacity`), the binding affects layout through `display` rather than Bevy's `Visibility` component, hiding a node does not restore focus automatically, and the predicate re-evaluates for every changed binding on each resource update.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-reactivevisible" title="ReactiveVisible interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-reactivevisible)

## Try it

Press `Toggle Alpha` or `Toggle Beta` and watch the matching card leave the column when its predicate becomes false and return when it becomes true; the caption reports the flag's new value and notes `Display::None` when false. The other card stays put and layout reflows around the hidden one.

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
