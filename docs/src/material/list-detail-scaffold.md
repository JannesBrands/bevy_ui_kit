# List-Detail Scaffold

`ListDetailScaffold` describes a master/detail layout as a value type and component. Use it when a list opens a detail pane that must adapt to the window width.

## Usage

`ListDetailScaffold` stores `detail_selected`. Build it with `new()` or `with_detail(selected)`. Change the selection with `select_detail()` or `clear_detail()`. Call `resolve(context)` for a viewport, or `resolve_from_constraints(constraints)` for a pane.

## Options

| Method | Effect |
|---|---|
| `new()` | Start with no detail selected. |
| `with_detail(selected)` | Start with the detail state set from `selected`. |
| `select_detail()` | Mark a detail as selected. |
| `clear_detail()` | Clear the detail selection. |
| `resolve(context)` | Classify the viewport's raw width class. |
| `resolve_from_constraints(constraints)` | Classify a pane's raw maximum width. |

## Behaviour

On compact windows, one pane shows. The list shows by default. Once a detail is selected, the detail pane shows instead. `show_back` is set, so your UI can show a back affordance. From medium width upward, list and detail sit side by side. `show_back` stays `false`. `detail_empty` indicates that no item has been selected yet.

The result is an `Md3ListDetailLayout`. It carries `panes` (`Md3PaneLayout`), visibility flags, `show_back`, `detail_empty`, and the resolved `breakpoint`.

`sync_canonical_scaffolds_system` manages an entity that carries the scaffold. It spawns pane hosts, or adopts pre-spawned panes supplied through `Md3CanonicalScaffoldState::with_panes`. Across relayouts it keeps those entities alive by toggling `Display` instead of despawning them.

`Md3CanonicalScaffoldState` records the current mode (`Nested` or `Lateral`), visible panes, focused pane, breakpoint, and cached detail arguments.

Pair `select_detail()` with `Md3DetailArguments::new(payload)` so arguments survive compact-to-lateral relayouts. The sync caches them.

In nested mode, the detail host receives a `PopScope`. `request_canonical_detail_pop` or `on_md3_detail_pop_invoked` clears the selection when a back request succeeds while preserving a host veto.

### In the demo

- Five items in a selectable `Md3List`.
- At compact width, `Back` backs out of detail to the list.
- The `480 dp`, `720 dp`, and `1000 dp` width presets switch between nested and lateral modes without losing selection or detail arguments.
- `Select next item` and `Clear detail` drive selection programmatically.

## Accessibility

In nested mode, the detail host receives a semantics block. Focus lands on the first tab-order descendant of the tracked visible pane when a relayout hides the previously focused pane.

## Limitations

Material docks from `600 dp`. Flutter's `about.dart` flow docks laterally from `840 dp`. That divergence is documented as `ADAPT-17`.

## Interactive demo

<iframe src="../../demo/material/?sample=material-list-detail-scaffold" title="List-Detail Scaffold interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-list-detail-scaffold)

## Try it

- Choose a list item, or use `Select next item` at the compact `480 dp` preset. Detail opens.
- Press `Back`. The list shows again.
- Switch to the `720 dp` or `1000 dp` preset. Both panes dock side by side.
- Resize back and forth with a detail selected. Selection and detail arguments survive.
- Use `Clear detail`. The detail pane empties.

## Minimal example

```rust
use bevy_ui_material::adaptive::{ListDetailScaffold, Md3PaneLayout};
use bevy_ui_material::foundations::breakpoints::Md3ViewportContext;

let compact = ListDetailScaffold::new()
    .resolve(&Md3ViewportContext::new(400.0, 800.0));
assert_eq!(compact.panes, Md3PaneLayout::SINGLE);
assert!(compact.list_visible);

let mut selected = ListDetailScaffold::new();
selected.select_detail();
let detail = selected.resolve(&Md3ViewportContext::new(400.0, 800.0));
assert!(detail.detail_visible);
assert!(detail.show_back);

let wide = ListDetailScaffold::with_detail(true)
    .resolve(&Md3ViewportContext::new(900.0, 800.0));
assert_eq!(wide.panes, Md3PaneLayout::TWO);
```
