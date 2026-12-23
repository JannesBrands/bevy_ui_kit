# View

`View` renders a subtree into one window. It mirrors Flutter `View` under the Bevy ECS model.

Use it to bind a subtree to a window and provide media query and focus context.

## Usage

Create a view bound to a window entity with `View::new(window)`.

Or let it resolve a window at sync time with `View::inheriting()`.

`View::inheriting()` checks the nearest `Window` ancestor, then the primary window.

Binding is by reference, not parenting.

Bevy UI roots are parentless, so the wrapper is not moved under its window entity.

Each window should host one `View` subtree at a time.

Two wrappers bound to the same window simply publish the same media query.

## Options

| Method | Effect |
| --- | --- |
| `.window(window)` | Binds the view to a window. |
| `.window_opt(Option<Entity>)` | Binds the view to an optional window. |
| `.tab_group_order(i32)` | Configures the focus scope. |
| `.modal_tab_group(bool)` | Configures the focus scope. |

The default wrapper fills its parent at `100%` width and height.

It uses a column flex direction.

The wrapper carries `ViewNode`, a placeholder `MediaQueryDataComponent`, and a Bevy `TabGroup`.

`TabGroup` is the focus-scope container.

## Behaviour

`sync_view_wrappers_system` publishes the bound window logical size and pixel ratio from its `Window` component.

It mirrors resource fields.

It feeds the subtree `nearest_media_query` lookups.

It also forwards focus in both directions like Flutter view state.

- Gaining platform focus focuses the first stop in the subtree.
- Losing it parks focus and clears `InputFocus` when it points inside.
- Scope focus gained while the platform is unfocused is recorded as a request on the view node for the host to service.

The first sync observation is a baseline.

It does not synthesize a focus gain.

Spawning into an already-focused window never steals focus.

Winit reports only focused/unfocused, rather than directional focus events.

So only the forward case exists.

The last request step belongs to the host.

Bevy exposes no request-focus call headlessly.

### Finding context

Descendants find context through lookup helpers:

- `View::of`, `View::maybe_of`
- `view_of`, `maybe_view_of`, `view_context_of`
- `ViewContext { view, window }`

## Accessibility

Focus forwarding and media fallback defaults support headless hosts.

Headless hosts still work with inert focus forwarding.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-view" title="View interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-view)

## Try it

- Click **Toggle view width** to switch the inheriting `View` between `100%` and `55%` width.
- Read the nested `LayoutBuilder` label for the new content max width.

The label changes its background color below the `200` px compact threshold.

The demo has no window-focus, simulated-window-size, explicit-binding, or focus-scope controls.

## Minimal example

```rust
View::new(window)
    .tab_group_order(0)
    .modal_tab_group(false)
    .child(UiText::new("Rendered into the bound window"))
    .spawn_into(commands, Some(parent));

// Look up the nearest view and window from any descendant:
let context = view_context_of(entity, &views, &windows, &parents);
```
