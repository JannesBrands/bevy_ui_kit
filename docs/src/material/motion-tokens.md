# Motion Tokens

Material motion is exposed as pure token values. Use these tokens when your animation code needs the standard Material curves, durations, or springs.

## Usage

Call `sample(t)` to evaluate a curve at normalised progress. Call `geometry()` to inspect its cubic segments.

Call `control_points()` when one cubic is enough. `EmphasizedCubic` is a three-point cubic. It returns `None` for the single-cubic accessor.

Call `millis()` or `as_secs_f32()` to read a duration. Read `stiffness()`, `damping()`, `is_spatial()`, and `is_standard()` on a spring preset.

## Options

| Method | Effect |
|---|---|
| `sample(t)` | Evaluate an `EasingToken` at normalised progress `t` |
| `geometry()` | Inspect the cubic segments of a curve |
| `control_points()` | Get one cubic, when one cubic is enough |
| `millis()` | Read a `DurationToken` in milliseconds |
| `as_secs_f32()` | Read a `DurationToken` in seconds |
| `stiffness()` | Read spring stiffness as data |
| `damping()` | Read spring damping as data |
| `is_spatial()` | Tell spatial presets from effects presets |
| `is_standard()` | Tell standard presets from expressive presets |

### EasingToken

`EasingToken` contains six official curves:

- `EmphasizedCubic`
- `EmphasizedDecelerate`
- `EmphasizedAccelerate`
- `Standard`
- `StandardDecelerate`
- `StandardAccelerate`

It also contains `Linear` and three legacy Material 2 aliases.

### DurationToken and SpringPreset

`DurationToken` provides sixteen steps. They run from `Short1` (`50 ms`) to `ExtraLong4` (`1000 ms`).

`SpringPreset` supplies nine expressive and standard spatial or effects presets. Host animation systems consume them as data.

## Behaviour

- `sample_cubic` lets effects reuse the same curves.
- The `FAST_OUT_SLOW_IN` and `EASE` control-point constants do the same.
- You do not need to duplicate curve literals.
- MD3 `EasingToken::Standard` corresponds to the foundation crate `EasingCurve::Emphasized`.
- MD3 `Legacy` is Flutter fast-out-slow-in.

## Accessibility

Reduced Motion is handled centrally by `MotionTokens::effective_secs(token, reduced_motion)`.

When reduced motion is active, durations multiply by `REDUCED_MOTION_SCALE` (`0.05`). This matches Flutter `Normal` behaviour. The same state machine plays twenty times faster. It does not snap.

## Limitations

The tokens do not run animations themselves. Widgets and hosts consume them.

## Interactive demo

<iframe src="../../demo/material/?sample=material-motion-tokens" title="Motion Tokens interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-motion-tokens)

## Try it

- Select an easing curve.
- Drag the `Progress t` slider. Watch the marker and ease readout update.
- Scrub normalised progress along the `320×18` track. The marker sits at the eased position.
- Read the curve geometry and progress-to-eased value in the summary.
- Compare the raw and effective duration labels for all 16 `DurationToken` values.
- Inspect all nine `SpringPreset` cards, with stiffness, damping, and spatial/effects and standard/expressive labels.
- Use `Cycle highlighted spring` to inspect each preset in the readout.
- Toggle reduced motion. Every duration scales to `5%`.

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
