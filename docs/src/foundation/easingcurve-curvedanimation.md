# EasingCurve & CurvedAnimation

`EasingCurve` is a copyable enum of Flutter curve equivalents and Material 3 easings. `CurvedAnimation` is the alias `AnimationValue<f32>`.

## Usage

Create a `CurvedAnimation` with `AnimationValue::curved(begin, end, controller, curve, reverse_curve)`. Or call `set_curve_transform(curve, reverse_curve)` on a handle.

Register the `f32` stepper with `register_animation_value_system::<f32>`. Bind the handle to `FadeTransition` or `ScaleTransition`. Or read it from your own systems.

## Options

`EasingCurve` includes:

- `Linear` (the default), `EaseIn`, `EaseOut`, `EaseInOut`, `Ease`, `FastOutSlowIn`, and `SlowMiddle`.
- `Emphasized` (M3 standard easing) and `EmphasizedCubic` (Flutter's `easeInOutCubicEmphasized`).
- The back curves and the bounce curves.
- `Cubic([f32; 4])` via `cubic_bezier`.
- `Interval` via `try_interval`, `Split` via `try_split`, and `Flipped` via `try_flipped`.
- `Threshold`, `ThreePointCubic`, and `SawTooth(count)`.
- Elastic curves built with `elastic_in`, `elastic_out`, or `elastic_in_out`. The default period is `0.4`.

## Behaviour

- `ease(t)` maps progress in `0.0..=1.0` with exact endpoints.
- Overshoot and undershoot curves may leave that range mid-flight.
- Non-finite input maps to `0.0`.
- The controller remains linear. The binding eases its scalar before interpolating from `begin` to `end`.
- While a run is reversing, the reverse curve is used if supplied.
- Endpoints pass through untransformed.
- Prefer `animate_to_with`/`animate_back_with` or a curved binding over the deprecated controller curve fields.
- Under `UiMotionConfig`, timed controllers follow `ReducedMotionStyle::Scale` or `Snap`. Curve evaluation itself is unaffected.

## Limitations

- `CatmullRomCurve` is not modelled.
- The deprecated `interval`, `split`, and `flipped` constructors fall back to approximations for non-cubic inputs. Prefer the `try_*` variants.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-easingcurve-curvedanimation" title="EasingCurve & CurvedAnimation interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-easingcurve-curvedanimation)

## Try it

The demo cycles seven curves on an `AnimatedScale` tile. The curves are `Linear`, `EaseIn`, `EaseOut`, `EaseInOut`, `EaseOutBack`, `BounceOut`, and `ElasticOut(0.4)`. It toggles the target scale between `1.25` and `0.85` over `0.8 s`. It prints eased values at `0.25`, `0.50`, and `0.75` in the status line.

1. Press **Next curve + toggle scale**. Compare the eased values at `0.25`, `0.50`, and `0.75` in the status line.
2. Press **Toggle scale on current curve**. This retargets on the same curve without changing it. Watch for the curve scale completion message.

A separate tile carries a controller-bound `CurvedAnimation` handle (`0.8→1.25`, `EaseOut` forward and `EaseIn` reverse) feeding `ScaleTransition`. Its controller is never started. No host value stepper is registered. That handle stays static.

## Minimal example

```rust
use bevy::prelude::*;
use bevy::ui::Node;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::motion::{register_animation_value_system, CurvedAnimation};

fn spawn_curved(mut commands: Commands) {
    let controller = commands.spawn(AnimationControllerState::new(1.0)).id();
    let curved: CurvedAnimation = AnimationValue::curved(
        0.0,
        1.0,
        controller,
        EasingCurve::EaseOutBack,
        Some(EasingCurve::EaseIn),
    );
    let handle = commands.spawn(curved).id();
    commands.spawn((
        FadeTransition::new(handle),
        UiOpacity(0.0),
        Node::default(),
    ));
}

fn register(app: &mut App) {
    register_animation_value_system::<f32>(app);
}
```
