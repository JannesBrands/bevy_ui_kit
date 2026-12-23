# Md3Slider

`Md3Slider` is the Material 3 value slider. It supports continuous, discrete, range, and centered input. Use it to pick a numeric value.

## Usage

Start with `Md3Slider::new()` for a standard 0–1 continuous slider. Use `Md3Slider::range()` for two handles. Use `Md3Slider::centered()` for a zero-centered track.

Call `.spawn(&mut commands, parent, &theme)` as in the minimal example below.

## Options

| Method | Effect |
| --- | --- |
| `.bounds(min, max)` | Set the minimum and maximum values. |
| `.value(...)` | Set the current value. |
| `.range_end(...)` | Set the end value of a range slider. |
| `.steps(Some(n))` | Use discrete steps. Dragging quantizes to the step count. |
| `.orientation(Md3SliderOrientation::Vertical)` | Use a vertical slider. |
| `.length(dp)` | Set the length in dp. |
| `.label(...)` | Set the slider label. |
| `.disabled()` | Disable the slider. |
| `.allowed_interaction(...)` | Set the allowed interaction. |
| `.value_label()` | Opt in to a value indicator. |
| `.value_label_text(...)` | Set the value label text. |
| `.value_labels(start, end)` | Set the range value labels. |
| `.show_value_indicator(Md3ShowValueIndicator)` | Set when the value indicator shows. Value indicators are opt-in. |
| `.inset_icon()` | Reserve a leading icon slot. |
| `.theme_data(Md3SliderThemeData)` | Supply slider theme data. Tracks and thumbs use semantic colour roles. |
| `.active_track_color(...)` | Set the active track colour for a state. |
| `.thumb_color(...)` | Set the thumb colour for a state. |
| `.value_indicator_color(...)` | Set the value indicator colour for a state. |
| `.track_height(dp)` | Override the track height geometry. |
| `.min_thumb_separation(dp)` | Override the minimum thumb separation. |
| shape setters | Override slider shapes. |
| `.generation(Md3SliderGeneration::M2024)` | Switch to the expressive bar-handle track. |
| `.size(...)` | Deprecated 2023-era diameter override. Use it only as that. |

## Behaviour

- Pointer dragging updates the active thumb.
- Tapping the track snaps to that position.
- Discrete sliders quantize to their step count.

- Keyboard users move the focused handle with the arrow keys. Each press moves 5% or one step.
- Home and End jump to the bounds.

- RTL mirrors horizontal arrows.
- Changes emit `Md3SliderChanged`. It carries the current value, an optional range end, and a `committed` flag.

- Drag or keyboard gestures are bracketed by `Md3SliderChangeStart` and `Md3SliderChangeEnd`.
- The value bubble is animated separately from programmatic state writes.
- Transitions snap under `Md3Theme::reduced_motion`.

The demo offers continuous, discrete with value label, range, and centered sliders. It offers an inset icon slider with accessible label `Volume`. That label is accessible-only. It is not painted as visible text. The demo also offers expressive 2024 discrete, disabled, vertical, and slide-thumb-only examples.

A status pill reports `<label>: <value>` or the range endpoints. It adds a ` (committed)` suffix when a change commits.

## Accessibility

The control exposes the slider accessibility role. It exposes a numeric range and increment and decrement actions. It shows a focus ring.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3slider" title="Md3Slider interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3slider)

## Try it

- Drag the handles on the continuous, discrete, expressive, centered, inset-icon, and vertical sliders.
- Click a track on the tap-and-slide sliders to jump there.
- On the `Slide-thumb interaction only` slider, only thumb dragging works.

- Drag both thumbs of the range slider.
- Watch the value labels on the discrete and expressive variants.
- Note the status pill ` (committed)` suffix when a change commits.

- Focus a slider with Tab. Adjust it with the arrow keys, Home, and End.
- Compare the disabled and vertical examples.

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
