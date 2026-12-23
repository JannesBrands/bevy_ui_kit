# Supporting-Pane Scaffold

`SupportingPaneScaffold` models a main content pane with optional supporting content. Use it when supporting content should dock on wide windows. On compact windows, the host presents it as a sheet instead.

## Usage

Construct the scaffold with `new()` or `with_supporting_open(open)`. It stores `supporting_open`.

Change the state with `open_supporting()` or `close_supporting()`.

For a pure layout result, call `resolve(context)` or `resolve_from_constraints(constraints)`.

For runtime use, attach `SupportingPaneScaffold` to an entity. Optionally seed `Md3CanonicalScaffoldState` with pre-spawned panes through `with_panes`.

## Options

| Method | Effect |
|---|---|
| `new()` | Create the scaffold |
| `with_supporting_open(open)` | Create with `supporting_open` set |
| `open_supporting()` | Open the supporting content |
| `close_supporting()` | Close the supporting content |
| `resolve(context)` | Resolve with the raw width class |
| `resolve_from_constraints(constraints)` | Classify a raw maximum width |

The result `Md3SupportingPaneLayout` exposes:

- `panes`
- `main_visible`
- `supporting_visible`
- `supporting_as_sheet`
- `breakpoint`

## Behaviour

### Pure resolve

`resolve(context)` uses the raw width class. `resolve_from_constraints(constraints)` classifies a pane raw maximum width.

- With supporting content closed, only the main pane is shown.
- From medium width upward, opening the supporting content docks it as a second side-by-side pane.
- On compact windows, supporting content cannot dock.
- On compact windows, `main_visible` stays `true`, `supporting_as_sheet` is `true`, and `supporting_visible` is `false`.

### Runtime sync

- The system `sync_canonical_scaffolds_system` preserves the pane entities.
- It toggles their `Display` as the layout changes.
- On compact windows with supporting content open, it records `supporting_as_sheet()` in `Md3CanonicalScaffoldState`.
- It keeps the docked secondary pane hidden, so the host can present a sheet.
- Widening the viewport docks the same secondary pane. Mounted content is preserved.
- Sync updates the tracked focused pane. Keyboard focus lands on the visible tracked pane.
- `Md3CanonicalPane` marks managed hosts.
- The scaffold state also reports the layout mode and breakpoint.

## Limitations

- The pure resolve is width-driven, with no compact-height gate.
- Canonical syncs manage at most the primary and secondary pair.

## Interactive demo

<iframe src="../../demo/material/?sample=material-supporting-pane-scaffold" title="Supporting-Pane Scaffold interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-supporting-pane-scaffold)

## Try it

- Start with the `480 dp` compact preset active.
- Click `Toggle supporting pane`.
- Confirm the supporting content previews as a bottom sheet.
- Confirm `supporting_as_sheet` is `true`.
- Switch to the `720 dp` or `1000 dp` preset while open. The same pane docks beside the main content.
- Resize back to compact. Confirm the pane content persists.
- Read the breakpoint, pane count, visibility flags, sheet flag, and open state.
- The main pane holds a switch, checkbox, and primary action.
- Supporting content includes progress and action controls.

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
