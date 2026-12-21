# Md3Slider

`Md3Slider` is the Material 3 value slider for continuous, discrete, range, and centered input. Start with `Md3Slider::new()` for a standard 0–1 continuous slider, `Md3Slider::range()` for two handles, or `Md3Slider::centered()` for a zero-centered track, then configure `.bounds(min, max)`, `.value(...)`, `.range_end(...)`, `.steps(Some(n))`, `.orientation(Md3SliderOrientation::Vertical)`, `.length(dp)`, `.label(...)`, `.disabled()`, and `.allowed_interaction(...)`. Value indicators are opt-in through `.value_label()`, `.value_label_text(...)`, `.value_labels(start, end)`, or `.show_value_indicator(Md3ShowValueIndicator)`, and `.inset_icon()` reserves a leading icon slot.

Pointer dragging updates the active thumb, tapping the track snaps to that position, and discrete sliders quantize to their step count. Keyboard users move the focused handle with the arrow keys (5% or one step per press), or jump to the bounds with Home and End; RTL mirrors horizontal arrows. Changes emit `Md3SliderChanged` with the current value, optional range end, and a `committed` flag, bracketed by `Md3SliderChangeStart` and `Md3SliderChangeEnd` for drag or keyboard gestures. The demo offers continuous, discrete with value label, range, centered, inset icon with accessible label Volume (the label is accessible-only, not painted as visible text), expressive 2024 discrete, disabled, vertical, and slide-thumb-only examples; a status pill reports `<label>: <value>` or the range endpoints, with a ` (committed)` suffix when a change commits.

Tracks and thumbs use semantic colour roles through `.theme_data(Md3SliderThemeData)`, per-state properties such as `.active_track_color(...)`, `.thumb_color(...)`, and `.value_indicator_color(...)`, plus geometry overrides like `.track_height(dp)`, `.min_thumb_separation(dp)`, and shape setters; `.generation(Md3SliderGeneration::M2024)` switches to the expressive bar-handle track. The control exposes the slider accessibility role with numeric range and increment/decrement actions and a focus ring, while transitions snap under `Md3Theme::reduced_motion`. `.size(...)` remains only as a deprecated 2023-era diameter override, and the value bubble is animated separately from programmatic state writes.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3slider" title="Md3Slider interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3slider)

## Try it

Drag the handles on the continuous, discrete, expressive, centered, inset-icon, and vertical sliders, or click a track on the tap-and-slide sliders to jump there; the Slide-thumb interaction only slider accepts only thumb dragging. Drag both thumbs of the range slider and watch the value labels on the discrete and expressive variants; note the status pill's ` (committed)` suffix when a change commits. Focus a slider with Tab and adjust it with the arrow keys, Home, and End, then compare the disabled and vertical examples.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::selection::{Md3Slider, Md3SliderOrientation};
use bevy_ui_material::Md3Theme;

fn spawn_sliders(mut commands: Commands, theme: Res<Md3Theme>, parent: Entity) {
    Md3Slider::new()
        .bounds(0.0, 100.0)
        .value(40.0)
        .steps(Some(5))
        .value_label()
        .spawn(&mut commands, parent, &theme);

    Md3Slider::range()
        .bounds(0.0, 100.0)
        .value(20.0)
        .range_end(80.0)
        .spawn(&mut commands, parent, &theme);

    Md3Slider::new()
        .orientation(Md3SliderOrientation::Vertical)
        .bounds(0.0, 100.0)
        .value(65.0)
        .spawn(&mut commands, parent, &theme);
}
```
