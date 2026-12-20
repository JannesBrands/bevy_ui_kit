# EasingCurve & CurvedAnimation

`EasingCurve` is a copyable enum of Flutter curve equivalents and Material 3 easings. It includes `Linear` (the default), `EaseIn`, `EaseOut`, `EaseInOut`, `Emphasized` (M3 standard easing), `EmphasizedCubic` (Flutter's `easeInOutCubicEmphasized`), `Ease`, `FastOutSlowIn`, `SlowMiddle`, the back curves, `Cubic([f32; 4])` via `cubic_bezier`, `Interval` via `try_interval`, `Split` via `try_split`, `Flipped` via `try_flipped`, `Threshold`, `ThreePointCubic`, the bounce curves, elastic curves built with `elastic_in`, `elastic_out`, or `elastic_in_out` (default period `0.4`), and `SawTooth(count)`. `ease(t)` maps progress in `0.0..=1.0` with exact endpoints; overshoot and undershoot curves may leave that range mid-flight, and non-finite input maps to `0.0`. `CatmullRomCurve` is not modelled, and the deprecated `interval`, `split`, and `flipped` constructors fall back to approximations for non-cubic inputs; prefer the `try_*` variants.

`CurvedAnimation` is the alias `AnimationValue<f32>`. Create one with `AnimationValue::curved(begin, end, controller, curve, reverse_curve)` or call `set_curve_transform(curve, reverse_curve)` on a handle. The controller remains linear while the binding eases its scalar before interpolating from `begin` to `end`; while a run is reversing, the reverse curve is used if supplied, and endpoints pass through untransformed. Register the `f32` stepper with `register_animation_value_system::<f32>` and bind the handle to `FadeTransition` or `ScaleTransition`, or read it from your own systems.

The demo cycles seven curves (`Linear`, `EaseIn`, `EaseOut`, `EaseInOut`, `EaseOutBack`, `BounceOut`, and `ElasticOut(0.4)`) on an `AnimatedScale` tile, toggling its target scale between `1.25` and `0.85` over `0.8 s` and printing eased values at `0.25`, `0.50`, and `0.75` in the status line. A separate tile carries a controller-bound `CurvedAnimation` handle (`0.8→1.25`, `EaseOut` forward and `EaseIn` reverse) feeding `ScaleTransition`, but its controller is never started and no host value stepper is registered, so that handle stays static. Prefer `animate_to_with`/`animate_back_with` or a curved binding over the deprecated controller curve fields. Under `UiMotionConfig`, timed controllers follow `ReducedMotionStyle::Scale` or `Snap`; curve evaluation itself is unaffected.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-easingcurve-curvedanimation" title="EasingCurve & CurvedAnimation interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-easingcurve-curvedanimation)

## Try it

Press **Next curve + toggle scale** to cycle the seven curves while toggling the `AnimatedScale` tile between `1.25` and `0.85`, and compare the eased values at `0.25`, `0.50`, and `0.75` in the status line. Press **Toggle scale on current curve** to retarget on the same curve without changing it, and watch for the curve scale completion message.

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
