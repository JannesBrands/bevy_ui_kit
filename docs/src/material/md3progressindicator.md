# Md3ProgressIndicator

`Md3ProgressIndicator` reports determinate or indeterminate progress in a linear or circular form. Start with `Md3ProgressIndicator::linear()` or `Md3ProgressIndicator::circular()`; both begin indeterminate. Switch with `.determinate(value)` (clamped to `0.0..=1.0`) or `.indeterminate()`. Geometry builders include `.with_track_height(height_dp)`, `.with_stroke_width`, `.with_size`, `.with_circular_track_padding`, `.with_track_gap`, `.with_track_radius`, `.with_stop_radius`, and `.with_stroke_align(Md3ProgressStrokeAlign::…)`. `.wavy()` selects the Expressive sampled-dot track and `.flat()` restores the solid track.

The default style is Flutter's 2023 baseline (`year2023(true)`); `.year2023(false)` selects the post-2023 style with its track gap and end stop. Explicit stop control comes from `.with_end_stop()` and `.without_end_stop()`, and `.four_color()` cycles a circular indeterminate ring through `primary`, `primaryContainer`, `tertiary`, and `tertiaryContainer`. Colour overrides use `.with_color`, `.with_track_color`, and `.with_stop_color`; semantics can be customised with `.with_semantics_label` and `.with_semantics_value`. `spawn(commands, parent, theme)` installs `Md3ProgressState` and the painter nodes. Linear fills mirror in RTL, indeterminate animations freeze under Reduced Motion, determinate indicators expose a progress-bar role with a 0–100 value, and indeterminate ones expose a loading-spinner role.

The demo pairs an interactive determinate linear bar with Advance 10%, Reset, and Toggle indeterminate controls, followed by static linear and circular rows covering flat, wavy, indeterminate, and four-colour indicators.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3progressindicator" title="Md3ProgressIndicator interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3progressindicator)

## Try it

Press Advance 10% to step the interactive linear bar and Reset to clear it, then Toggle indeterminate to compare the sweeping animation with a fixed determinate value. Use the static rows to compare flat and wavy linear tracks, circular rings, and the four-colour spinner.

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
