# Supporting-Pane Scaffold

`SupportingPaneScaffold` models a main content pane paired with optional supporting content. It stores `supporting_open`; construct it with `new()` or `with_supporting_open(open)` and change it with `open_supporting()` or `close_supporting()`. `resolve(context)` uses the effective width class, while `resolve_from_constraints(constraints)` classifies a pane's raw maximum width. With the supporting content closed, only the main pane is shown. From medium width upward, opening the supporting content docks it as a second side-by-side pane. On compact windows the supporting content cannot dock, so the layout keeps `main_visible` true, sets `supporting_as_sheet` true, and leaves `supporting_visible` false. The result `Md3SupportingPaneLayout` exposes `panes`, `main_visible`, `supporting_visible`, `supporting_as_sheet`, and `breakpoint`.

For runtime use, attach `SupportingPaneScaffold` to an entity, optionally seeding `Md3CanonicalScaffoldState` with pre-spawned primary and secondary panes through `with_panes`. `sync_canonical_scaffolds_system` preserves those pane entities and toggles their `Display` as the layout changes. On compact windows with supporting content open it records `supporting_as_sheet()` in `Md3CanonicalScaffoldState` and keeps the docked secondary pane hidden, so the host can present the supporting content as a sheet. Widening the viewport docks the same secondary pane without losing its mounted content, updates the tracked focused pane, and lands keyboard focus on the visible tracked pane. `Md3CanonicalPane` marks managed hosts, and the scaffold state also reports the layout mode and breakpoint.

The demo toggles the supporting pane and switches among `480`, `720`, and `1000 dp` presets; when open on compact width the pane is previewed as a bottom sheet with `supporting_as_sheet` set, while medium and expanded widths dock the same pane beside the main content. The readout reports the breakpoint, pane count, visibility flags, sheet flag, and open state; the main pane holds a switch, checkbox, and primary action, and supporting content includes progress and action controls. The pure resolve is width-driven with no compact-height gate, and canonical syncs manage at most the primary/secondary pair.

## Interactive demo

<iframe src="../../demo/material/?sample=material-supporting-pane-scaffold" title="Supporting-Pane Scaffold interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-supporting-pane-scaffold)

## Try it

With the `480 dp` compact preset active, click `Toggle supporting pane` to see the supporting content previewed as a bottom sheet and confirm `supporting_as_sheet` is true. Switch to the `720` or `1000 dp` preset while open to dock the same pane beside the main content, then resize back to compact to confirm the pane content persists.

## Minimal example

```rust
use bevy_ui_material::adaptive::SupportingPaneScaffold;
use bevy_ui_material::foundations::breakpoints::Md3ViewportContext;

let compact = SupportingPaneScaffold::with_supporting_open(true)
    .resolve(&Md3ViewportContext::new(420.0, 900.0));
assert!(compact.main_visible);
assert!(compact.supporting_as_sheet);
assert!(!compact.supporting_visible);

let wide = SupportingPaneScaffold::with_supporting_open(true)
    .resolve(&Md3ViewportContext::new(900.0, 900.0));
assert!(wide.supporting_visible);
assert!(!wide.supporting_as_sheet);
```
