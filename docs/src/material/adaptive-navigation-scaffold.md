# Adaptive Navigation Scaffold

`AdaptiveNavigationScaffold` maps a viewport context onto Material's three navigation forms. `AdaptiveNavigationScaffold::new(destinations)` stores the destination count and an initial selection settable with `with_selected_index`. `pattern_for(context)` checks the height class first: a compact-height window below `480 dp` always receives the bottom `Bar` even when wide. Otherwise the effective width class selects `Bar` on compact windows, `CollapsedRail` on medium windows, and `ExpandedRail` from expanded upward. `pattern_for_constraints` performs the same classification from raw pane `BoxConstraints`, and `pattern_for_with_hysteresis` adds a `24 dp` widening band around the `600` and `840 dp` boundaries while narrowing switches immediately. `resolve(context)` returns an `Md3AdaptiveNavigationLayout` with the pattern, destination count, label visibility, recommended pane count, extent (`80 dp` bar or collapsed rail, `256 dp` expanded rail), breakpoint, and clamped selected index.

For runtime use, attach `AdaptiveNavigationScaffold` and `AdaptiveNavigationDestinations` to an entity, optionally with `Md3ViewportContextComponent` for pane-scoped sizing. `sync_adaptive_navigation_system` spawns the bar or rail on first sight, swaps collapsed and expanded rails in place, and hard-swaps bar and rail while carrying the live `Md3NavigationState` selection and restoring keyboard focus to the active destination. `AdaptiveNavigationPatternState` and `AdaptiveNavigationChild` expose bookkeeping, and `sync_adaptive_pane_contexts_system` derives per-pane contexts from measured content boxes. Destination data uses `Md3NavigationDestination` from `components::navigation`, supporting selected icons, badges, and tooltips.

The demo uses width presets (`480`, `720`, `1000`, and `1500 dp`), a `Toggle compact height 420` button that switches between `900` and `420 dp`, and `Select next destination`, and shows the active pattern, breakpoint, labels visibility, extent, pane count, and selected destination in a readout. Bar and rail previews stay mounted while visibility swaps with the resolved pattern, so selection survives the pattern change; transitions are deliberate swaps rather than crossfades.

## Interactive demo

<iframe src="../../demo/material/?sample=material-adaptive-navigation-scaffold" title="Adaptive Navigation Scaffold interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-adaptive-navigation-scaffold)

## Try it

Use the width presets to move from compact bottom bar to collapsed and expanded rail, and use `Select next destination` or the visible navigation controls to choose a destination. Confirm the selection survives width and compact-height changes, then toggle compact height `420 dp` at a wide width to force the bottom bar.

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
