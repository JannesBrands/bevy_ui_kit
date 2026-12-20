# List-Detail Scaffold

`ListDetailScaffold` is a value type and component describing a master/detail layout. It stores `detail_selected`; build it with `new()`, `with_detail(selected)`, and mutate it with `select_detail()` or `clear_detail()`. `resolve(context)` classifies the viewport's effective width and `resolve_from_constraints(constraints)` classifies a pane's raw maximum width. Compact windows show one pane: the list by default, or the detail pane once a detail is selected, with `show_back` set to signal that a back affordance is needed. From medium width upward the list and detail sit side by side; `show_back` stays false and `detail_empty` indicates that no item has been selected yet. The returned `Md3ListDetailLayout` carries `panes` (`Md3PaneLayout`), visibility flags, `show_back`, `detail_empty`, and the resolved `breakpoint`.

At runtime, `sync_canonical_scaffolds_system` manages an entity carrying the scaffold. It spawns pane hosts, or adopts pre-spawned panes supplied through `Md3CanonicalScaffoldState::with_panes`, and keeps those entities alive across relayouts by toggling `Display` instead of despawning. `Md3CanonicalScaffoldState` records the current mode (`Nested` or `Lateral`), visible panes, focused pane, breakpoint, and cached detail arguments. Pair `select_detail()` with `Md3DetailArguments::new(payload)` so arguments survive compact-to-lateral relayouts; the sync caches them. In nested mode the detail host receives a `PopScope` and semantics block, and `request_canonical_detail_pop` or `on_md3_detail_pop_invoked` clears the selection when a back request succeeds while preserving a host veto. Focus lands on the first tab-order descendant of the tracked visible pane when relayout hides the previously focused pane.

The demo lists five items in a selectable `Md3List`, opens and backs out of detail with the `Back` button on compact width, and uses `480`, `720`, and `1000 dp` width presets to switch between nested and lateral modes without losing selection or detail arguments; `Select next item` and `Clear detail` drive selection programmatically. Material's threshold docks from `600 dp`, whereas Flutter's `about.dart` flow docks laterally from `840 dp`; that divergence is documented as ADAPT-17.

## Interactive demo

<iframe src="../../demo/material/?sample=material-list-detail-scaffold" title="List-Detail Scaffold interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-list-detail-scaffold)

## Try it

Choose a list item or use `Select next item` at the compact `480 dp` preset to open detail, then press `Back` to return to the list. Switch to the `720` or `1000 dp` preset to dock both panes side by side, and resize back and forth with a detail selected to confirm the selection and detail arguments survive; use `Clear detail` to empty the detail pane.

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
