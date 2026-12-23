# Adaptive Navigation Scaffold

`AdaptiveNavigationScaffold` maps a viewport context onto Material's three navigation forms. Use it when navigation should change between a bottom bar and a side rail as the window size changes.

## Usage

Create the scaffold with `AdaptiveNavigationScaffold::new(destinations)`. This stores the destination count. Set the starting destination with `with_selected_index`.

For runtime use, attach `AdaptiveNavigationScaffold` and `AdaptiveNavigationDestinations` to an entity. You can also attach `Md3ViewportContextComponent` for pane-scoped sizing. Destination data uses `Md3NavigationDestination` from `components::navigation`. It supports selected icons, badges, and tooltips.

## Options

| Method | Effect |
| --- | --- |
| `AdaptiveNavigationScaffold::new(destinations)` | Stores the destination count |
| `with_selected_index` | Sets the initial selection |
| `pattern_for(context)` | Picks a pattern from height, then width |
| `pattern_for_constraints` | Makes the same choice from raw pane `BoxConstraints` |
| `pattern_for_with_hysteresis` | Adds a widening band at the width boundaries |
| `resolve(context)` | Returns an `Md3AdaptiveNavigationLayout` |

`pattern_for(context)` checks the height class first. A compact-height window below `480 dp` always gets the bottom `Bar`, even when wide. Otherwise the raw window width class decides. Safe-area insets are not subtracted again. Compact windows get `Bar`. Medium windows get `CollapsedRail`. Expanded windows and up get `ExpandedRail`.

`pattern_for_with_hysteresis` adds a `24 dp` widening band around the `600` and `840 dp` boundaries. Narrowing switches immediately.

`resolve(context)` returns the pattern, destination count, label visibility, recommended pane count, and breakpoint. It also returns the extent and the clamped selected index. The extent is `80 dp` for the bar or collapsed rail. It is `256 dp` for the expanded rail.

## Behaviour

### Runtime sync

`sync_adaptive_navigation_system` spawns the bar or rail on first sight. It swaps collapsed and expanded rails in place. It hard-swaps bar and rail when the form changes.

Hard swaps carry the live `Md3NavigationState` selection across. They also restore keyboard focus to the active destination. `AdaptiveNavigationPatternState` and `AdaptiveNavigationChild` expose the bookkeeping. `sync_adaptive_pane_contexts_system` derives per-pane contexts from measured content boxes.

### Demo readout

The demo uses width presets at `480`, `720`, `1000`, and `1500 dp`. A `Toggle compact height 420` button switches height between `900` and `420 dp`. A `Select next destination` button changes the selection.

The readout shows the active pattern, breakpoint, label visibility, extent, pane count, and selected destination. Bar and rail previews stay mounted while visibility swaps with the resolved pattern. Selection therefore survives the pattern change. Transitions are deliberate swaps, not crossfades.

## Interactive demo

<iframe src="../../demo/material/?sample=material-adaptive-navigation-scaffold" title="Adaptive Navigation Scaffold interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-adaptive-navigation-scaffold)

## Try it

1. Use the width presets to move from compact bottom bar to collapsed and expanded rail.
2. Use `Select next destination` or the visible navigation controls to choose a destination.
3. Confirm the selection survives width and compact-height changes.
4. Toggle compact height `420 dp` at a wide width to force the bottom bar.

## Minimal example

```rust
use bevy_ui_material::foundations::breakpoints::Md3ViewportContext;
use bevy_ui_material::{AdaptiveNavigationScaffold, Md3NavigationPattern};

let context = Md3ViewportContext::new(720.0, 900.0);
let layout = AdaptiveNavigationScaffold::new(3)
    .with_selected_index(1)
    .resolve(&context);
assert_eq!(layout.pattern, Md3NavigationPattern::CollapsedRail);
assert_eq!(layout.pane_count, 2);
assert_eq!(layout.navigation_extent_dp, 80.0);
```
