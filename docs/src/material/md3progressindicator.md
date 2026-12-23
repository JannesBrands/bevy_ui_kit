# Md3ProgressIndicator

`Md3ProgressIndicator` reports determinate or indeterminate progress. It comes in linear and circular forms. Use it while work is running or to show how far it has got.

## Usage

Start with `Md3ProgressIndicator::linear()` or `Md3ProgressIndicator::circular()`. Both begin indeterminate. Call `spawn(commands, parent, theme)`. It installs `Md3ProgressState` and the painter nodes.

## Options

| Method | Effect |
| --- | --- |
| `.determinate(value)` | Set a determinate value. It is clamped to `0.0..=1.0`. |
| `.indeterminate()` | Switch back to indeterminate. |
| `.with_track_height(height_dp)` | Set the track height in dp. |
| `.with_stroke_width` | Set the stroke width. |
| `.with_size` | Set the indicator size. |
| `.with_circular_track_padding` | Set the circular track padding. |
| `.with_track_gap` | Set the track gap. |
| `.with_track_radius` | Set the track radius. |
| `.with_stop_radius` | Set the stop radius. |
| `.with_stroke_align(Md3ProgressStrokeAlign::…)` | Set the stroke alignment. |
| `.wavy()` | Select the Expressive sampled-dot track. |
| `.flat()` | Restore the solid track. |
| `.with_end_stop()` | Add an explicit end stop. |
| `.without_end_stop()` | Remove the end stop. |
| `.four_color()` | Cycle a circular indeterminate ring through `primary`, `primaryContainer`, `tertiary`, and `tertiaryContainer`. |

The default style is Flutter's 2023 baseline. Set it with `.year2023(true)`. Use `.year2023(false)` for the post-2023 style. That style has its own track gap and end stop.

Colour overrides use `.with_color`, `.with_track_color`, and `.with_stop_color`. Customise semantics with `.with_semantics_label` and `.with_semantics_value`.

## Behaviour

- Linear fills mirror in RTL.
- Indeterminate animations freeze under Reduced Motion.
- `.wavy()` and `.flat()` switch between the sampled-dot track and the solid track.

- The demo pairs an interactive determinate linear bar with `Advance 10%`, `Reset`, and `Toggle indeterminate` controls.
- Static linear and circular rows follow in the demo. They cover flat, wavy, indeterminate, and four-colour indicators.

## Accessibility

Determinate indicators expose a progress-bar role with a 0–100 value. Indeterminate indicators expose a loading-spinner role.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3progressindicator" title="Md3ProgressIndicator interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3progressindicator)

## Try it

- Press `Advance 10%` to step the interactive linear bar.
- Press `Reset` to clear it.
- Press `Toggle indeterminate` to compare the sweeping animation with a fixed determinate value.

- Use the static rows to compare flat and wavy linear tracks and circular rings.
- Compare the four-colour spinner in the static rows.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::communication::Md3ProgressIndicator;

fn spawn_progress(commands: &mut Commands, parent: Entity, theme: &Md3Theme) {
    Md3ProgressIndicator::linear()
        .determinate(0.6)
        .with_track_height(6.0)
        .with_end_stop()
        .spawn(commands, parent, theme);
}
```
