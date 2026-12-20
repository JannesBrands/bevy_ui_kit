# View

`View` bootstraps a subtree rendered into one window, mirroring Flutter's `View` under Bevy's ECS model. Create a view bound to a window entity with `View::new(window)` or let it resolve a window at sync time with `View::inheriting()`, which checks the nearest `Window` ancestor and then the primary window. The default wrapper fills its parent at `100%` width and height with a column flex direction. Builder methods `.window(window)`, `.window_opt(Option<Entity>)`, `.tab_group_order(i32)`, and `.modal_tab_group(bool)` configure the binding and focus scope. The wrapper carries `ViewNode`, a placeholder `MediaQueryDataComponent`, and a Bevy `TabGroup` used as the focus-scope container.

`sync_view_wrappers_system` publishes the bound window's logical size and pixel ratio from its `Window` component, mirrors resource fields, and feeds the subtree's `nearest_media_query` lookups. It also forwards focus in both directions like Flutter's view state: gaining platform focus focuses the first stop in the subtree, losing it parks focus and clears `InputFocus` when it points inside, and scope focus gained while the platform is unfocused is recorded as a request on the view node for the host to service. The first sync observation is a baseline and does not synthesize a focus gain, so spawning into an already-focused window never steals focus. Winit reports only focused/unfocused rather than directional focus events, so only the forward case exists; the last request step belongs to the host because Bevy exposes no request-focus call headlessly.

Binding is by reference, not parenting: Bevy UI roots are parentless so the wrapper is not moved under its window entity. Descendants find context through lookup helpers such as `View::of`, `View::maybe_of`, `view_of`, `maybe_view_of`, `view_context_of`, and `ViewContext { view, window }`. Each window should host one `View` subtree at a time; two wrappers bound to the same window simply publish the same media query. Headless hosts still work with inert focus forwarding and media fallback defaults.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-view" title="View interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-view)

## Try it

Click **Toggle view width** to switch the inheriting `View` between 100% and 55% width; the nested `LayoutBuilder` label reports the new content max width and changes its background color below the 200 px compact threshold. The demo has no window-focus, simulated-window-size, explicit-binding, or focus-scope controls.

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
