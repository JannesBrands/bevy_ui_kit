# Feed Scaffold

`FeedScaffold` describes a responsive feed with one to three columns. Its fields are `min_column_width_dp`, `spacing_dp`, and `max_column_width_dp`; build it with `new()`, `with_min_column_width`, `with_spacing`, and `with_max_column_width`, where negative or non-finite extents sanitise to zero (meaning disabled for the minimum and maximum constraints). `FeedScaffold::base_columns(breakpoint)` derives the base count from `Breakpoint::recommended_panes`: one column on compact windows, two on medium and expanded windows, and three on large and extra-large windows. A non-zero minimum column width can further reduce the count when the available width cannot fit the base number of columns, never dropping below one. `resolve(context)` classifies the effective width and usable extent, and `resolve_from_constraints(constraints)` does the same from raw pane constraints.

The resolved `Md3FeedLayout` reports the final `columns`, computed `column_width_dp`, and `breakpoint`. Inter-column spacing is deducted as `spacing * (columns - 1)` before dividing the available width, and `max_column_width_dp` caps the reported column width when set. At runtime, `sync_canonical_scaffolds_system` manages one primary pane host per scaffold and converts it to a `Display::Grid` node with equal flexible tracks for the resolved column count and the configured column gap. Relayouts rewrite the grid template on the same host entity rather than respawning cards, and `Md3CanonicalScaffoldState` exposes `feed_columns()` and `feed_column_width_dp()` plus the resolved mode.

The demo shows four cards in a grid and lets you switch among `480`, `720`, `1000`, `1300`, and `1700 dp` width presets and cycle spacing (`0`, `8`, `16`, `24 dp`), minimum column width (`0`, `180`, `260`, `360 dp`), and maximum column width (`0`, `280`, `360`, `480 dp`) while a readout reports the breakpoint, column count, column width, spacing, and constraints. The grid uses equal flexible tracks; `with_max_column_width` caps the reported metric rather than constraining individual tracks, and reading order still follows entity-tree order as cards reflow.

## Interactive demo

<iframe src="../../demo/material/?sample=material-feed-scaffold" title="Feed Scaffold interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-feed-scaffold)

## Try it

Use the width presets to move the feed across breakpoints and watch it reflow from one to two and three columns without the four cards respawning. Cycle spacing, minimum column width, and maximum column width to see the column count, measured width, and readout update.

## Minimal example

```rust
use bevy_ui_material::adaptive::FeedScaffold;
use bevy_ui_material::foundations::breakpoints::Md3ViewportContext;

let feed = FeedScaffold::new()
    .with_min_column_width(220.0)
    .with_max_column_width(360.0)
    .with_spacing(16.0);
let layout = feed.resolve(&Md3ViewportContext::new(1300.0, 900.0));
assert_eq!(layout.columns, 3);
assert_eq!(layout.column_width_dp, 360.0);
```
