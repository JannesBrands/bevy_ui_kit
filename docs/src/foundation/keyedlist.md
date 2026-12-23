# KeyedList

`KeyedList<K, R>` reconciles a resource-backed list of child rows by stable key. Use it when rows change over time but surviving rows must keep their state.

## Usage

Construct it on a container entity with `KeyedList::new(extract_keys, build_item)`. `extract_keys` maps `&R` to `Vec<K>` in display order. `build_item` receives `&K`, `&R`, `&mut Commands`, and the container entity to spawn and parent a row.

Register the pair with `AppReactiveUiExt::register_keyed_list::<K, R>()`. Add `register_reactive_resource::<R>()` if other bindings share the resource.

## Options

`.with_update_item(|key, state, commands, entity| ...)` installs an in-place refresh for surviving rows on each resource change.

## Behaviour

- Keys are deduplicated preserving first-seen order. Removed rows are despawned, new keys are built once, and surviving row entities are reordered into the new `Children` sequence.
- Because surviving rows keep their entity identity, focus, scroll position, running animations, and any per-row components stay intact across reordering.
- By default a surviving row is not rebuilt, so its rendered content can go stale when data behind the same key changes.
- The refresh runs after removed rows are despawned and before children are reordered. Brand-new rows are only passed through `build_item`.
- Before the change gate, the system also checks for externally despawned rows and rebuilds them even on an otherwise idle frame.

In the demo, `Add`, `Remove last`, `Reverse`, and `Toggle first` mutate rows labelled `#1 · Alpha [open]` and `#2 · Beta [done]`, while a caption reports key order and row count. `Toggle first` refreshes the row marker via `with_update_item`.

## Accessibility

Keeping row entities alive preserves keyboard focus and semantics, but removing the focused row requires the host to move focus deliberately. Give rows appropriate roles and labels.

## Limitations

- Extraction allocates a key vector per pass.
- Keys must be unique and stable.
- One resource binds per list.
- In-place refresh needs the explicit update callback.
- The list owns the container's `Children` and replaces them with exactly the row entities.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-keyedlist" title="KeyedList interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-keyedlist)

## Try it

1. Press `Add` and `Remove last` and watch the summary caption report the key order and row count.
2. Press `Reverse` to reorder the rows in place.
3. Press `Toggle first` to flip the first row's `[open]`/`[done]` marker as its text refreshes through `with_update_item`.

Added rows use incrementing IDs such as `#3 · Item 3 [open]`.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

#[derive(Resource)]
struct Rows {
    items: Vec<(u32, String)>,
}

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, UiFoundationPlugin))
        .insert_resource(Rows {
            items: vec![(1, "Draft".into()), (2, "Review".into())],
        })
        .register_reactive_resource::<Rows>()
        .register_keyed_list::<u32, Rows>()
        .add_systems(Startup, spawn_list)
        .run();
}

fn spawn_list(mut commands: Commands) {
    commands.spawn((
        Node::default(),
        KeyedList::<u32, Rows>::new(
            |rows| rows.items.iter().map(|(id, _)| *id).collect(),
            |id, rows, commands, parent| {
                let title = rows
                    .items
                    .iter()
                    .find(|(key, _)| key == id)
                    .map_or("Missing", |(_, title)| title.as_str());
                UiText::new(format!("#{id} {title}"))
                    .spawn_into(commands, Some(parent))
            },
        )
        .with_update_item(|id, rows, commands, entity| {
            if let Some((_, title)) = rows.items.iter().find(|(key, _)| key == id) {
                commands
                    .entity(entity)
                    .insert(Text::new(format!("#{id} {title}")));
            }
        }),
    ));
}
```
