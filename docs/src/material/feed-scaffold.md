# Feed Scaffold

`FeedScaffold` describes a responsive feed with one to three columns. Use it when cards should reflow as width changes.

## Usage

Its fields are `min_column_width_dp`, `spacing_dp`, and `max_column_width_dp`. Build it with `new()`, `with_min_column_width`, `with_spacing`, and `with_max_column_width`.

Negative or non-finite extents sanitise to zero. Zero means disabled for the minimum and maximum constraints.

## Options

| Method | Effect |
| --- | --- |
| `new()` | Creates a feed scaffold |
| `with_min_column_width` | Sets `min_column_width_dp` |
| `with_spacing` | Sets `spacing_dp` |
| `with_max_column_width` | Sets `max_column_width_dp` |
| `FeedScaffold::base_columns(breakpoint)` | Derives the base column count |
| `resolve(context)` | Classifies the raw window width and uses the raw width as the available width |
| `resolve_from_constraints(constraints)` | Same, from raw pane constraints |

`FeedScaffold::base_columns(breakpoint)` derives the base count from `Breakpoint::recommended_panes`. Compact windows get one column. Medium and expanded windows get two. Large and extra-large windows get three.

## Behaviour

A non-zero minimum column width can reduce the count further. This happens when the available width cannot fit the base number of columns. The count never drops below one.

The resolved `Md3FeedLayout` reports the final `columns`. It reports the computed `column_width_dp` and `breakpoint`. Inter-column spacing is deducted as `spacing * (columns - 1)` before dividing the available width. `max_column_width_dp` caps the reported column width when set.

At runtime, `sync_canonical_scaffolds_system` manages one primary pane host per scaffold. It converts the host to a `Display::Grid` node. Tracks are equal and flexible for the resolved column count. The gap uses the configured column gap.

Relayouts rewrite the grid template on the same host entity. They do not respawn cards. `Md3CanonicalScaffoldState` exposes `feed_columns()` and `feed_column_width_dp()`. It also exposes the resolved mode.

### Demo

The demo shows four cards in a grid. Switch width presets at `480`, `720`, `1000`, `1300`, and `1700 dp`. Cycle spacing at `0`, `8`, `16`, and `24 dp`. Cycle minimum column width at `0`, `180`, `260`, and `360 dp`. Cycle maximum column width at `0`, `280`, `360`, and `480 dp`.

The readout reports the breakpoint, column count, column width, spacing, and constraints. The grid uses equal flexible tracks.

## Limitations

- `with_max_column_width` caps the reported metric. It does not constrain individual tracks.
- Reading order follows entity-tree order as cards reflow.

## Interactive demo

<iframe src="../../demo/material/?sample=material-feed-scaffold" title="Feed Scaffold interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-feed-scaffold)

## Try it

1. Use the width presets to move the feed across breakpoints.
2. Watch it reflow from one to two and three columns without the four cards respawning.
3. Cycle spacing, minimum column width, and maximum column width.
4. See the column count, measured width, and readout update.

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
