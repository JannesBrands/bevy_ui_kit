# Motion Tokens

Material motion is exposed as pure token values. `EasingToken` contains the six official curves (`EmphasizedCubic`, `EmphasizedDecelerate`, `EmphasizedAccelerate`, `Standard`, `StandardDecelerate`, and `StandardAccelerate`) plus `Linear` and the three legacy Material 2 aliases. Call `sample(t)` to evaluate a curve at normalised progress, `geometry()` to inspect its cubic segments, or `control_points()` when one cubic is enough; `EmphasizedCubic` is a three-point cubic and returns `None` for the single-cubic accessor. `DurationToken` provides sixteen steps from `Short1` (`50 ms`) to `ExtraLong4` (`1000 ms`) through `millis()` and `as_secs_f32()`. `SpringPreset` supplies nine expressive and standard spatial or effects spring presets, exposing `stiffness()`, `damping()`, `is_spatial()`, and `is_standard()` as data for host animation systems.

Reduced Motion is handled centrally by `MotionTokens::effective_secs(token, reduced_motion)`, which multiplies duration by `REDUCED_MOTION_SCALE` (`0.05`) when reduced motion is active, matching Flutter's Normal behaviour of playing the same state machine twenty times faster rather than snapping. `sample_cubic` and the `FAST_OUT_SLOW_IN` and `EASE` control-point constants let effects reuse the same curves without duplicating literals. Be aware that MD3's `EasingToken::Standard` corresponds to the foundation crate's `EasingCurve::Emphasized`, while MD3's `Legacy` is Flutter's fast-out-slow-in.

The demo lets you select any `EasingToken`, scrub normalized progress along a `320×18` track with a marker at the eased position, and read the curve's geometry, progress-to-eased value, and highlighted spring parameters in a summary. It lists all 16 `DurationToken` values side by side with raw and effective milliseconds, shows all nine `SpringPreset` cards with stiffness, damping, spatial/effects, and standard/expressive labels, and offers `Cycle highlighted spring` plus `Toggle reduced motion` to see durations scale to five percent. The tokens do not run animations themselves; widgets and hosts consume them.

## Interactive demo

<iframe src="../../demo/material/?sample=material-motion-tokens" title="Motion Tokens interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-motion-tokens)

## Try it

Select an easing curve and drag the `Progress t` slider to watch the marker and ease readout update. Compare the raw and effective duration labels, toggle reduced motion to scale every duration to `5%`, and use `Cycle highlighted spring` to inspect each preset's stiffness and damping in the readout.

## Minimal example

```rust
use bevy_ui_material::{
    DurationToken, EasingToken, MotionTokens, SpringPreset,
};

let eased = EasingToken::EmphasizedCubic.sample(0.4);
let seconds = MotionTokens::effective_secs(DurationToken::Medium4, false);
assert_eq!(seconds, 0.4);
let reduced = MotionTokens::effective_secs(DurationToken::Long2, true);
assert!((reduced - 0.025).abs() < 1.0e-6);

let spring = SpringPreset::DefaultSpatial;
let _stiffness = spring.stiffness();
let _damping = spring.damping();
let _ = eased;
```
