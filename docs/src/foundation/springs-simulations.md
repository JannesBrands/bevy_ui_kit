# Springs & Simulations

Springs give you damped, physical motion. Use them when implicit widgets feel too linear, or when you need to sample a spring at exact times.

## Usage

Describe a spring with `SpringDescription::new(mass, stiffness, damping)`. For direct sampling, build `SpringSimulation::new(spring, start, end, velocity)`. It implements the `Simulation` trait. It also adapts into `AnimationSimulation` for `AnimationControllerState::animate_with`.

For implicit widgets, use `SpringScalar::new(initial)`. Call `set_target(value)`, then call `step(dt_secs, reduced_motion)` each frame. The step is an exact analytic solution. So it is frame-rate independent. It preserves in-flight velocity across retargets.

Use `SpringSimulation` or `SpringScalar` directly when you need explicit sampling rather than an implicit widget.

## Options

### `SpringDescription`

- `with_damping_ratio(mass, stiffness, ratio)` — convenience constructor.
- `with_duration_and_bounce(duration_secs, bounce)` — convenience constructor.
- Constants: `DEFAULT`, `FAST`, and `RUBBER_BAND`.

Inspect it through `spring_type()` (`CriticallyDamped`, `UnderDamped`, or `OverDamped`), `damping_ratio()`, `bounce()`, and `duration_secs()`.

### `SpringScalar`

Configure it with `.with_params(stiffness, damping)`, `.with_mass(mass)`, and `.with_velocity(velocity)`.

### `MotionDriver`

- `MotionDriver::timed(duration_secs, curve)` and `MotionDriver::spring(description)` select the driver installed by `Animated*` builders.
- `with_duration` and `with_curve` convert between forms.

### `SpringSimulation` and `Tolerance`

Evaluate `position_at`, `velocity_at`, and `is_done_at` with `Tolerance::DEFAULT` (`±0.001`). Add `.with_snap_to_end(true)` if you want snapping to the end.

Customize the done test with `Tolerance::new`, `for_dpr`, and `with_time`.

Helpers include `friction_through`, `spring`, and `clamped_spring`. There are also friction, gravity, scroll, and clamped variants alongside `AnimationSimulation`.

## Behaviour

Springs snap immediately under reduced motion in both `ReducedMotionStyle` modes. External simulations and `repeat` are not rescaled by reduced motion.

The demo cycles three springs with mass `1.0` and stiffness `300.0`: underdamped (ratio `0.35`), critically damped (`1.0`), and overdamped (`1.8`).

- **Toggle target** retargets the spring-driven box between `110×110` (radius `20`) and `230×150` (radius `42`).
- **Next spring type** changes the damping ratio and retargets the box.
- **Probe SpringSimulation** samples position, velocity, and `is_done_at` at fixed times (`0.05` to `0.80`) using `Tolerance(0.001, 0.01)`. It does not plot a trajectory.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-springs-simulations" title="Springs & Simulations interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-springs-simulations)

## Try it

1. Press **Toggle target** to grow and shrink the spring box.
2. Press **Next spring type** to switch between underdamped, critically damped, and overdamped springs. The box retargets.
3. Press **Probe SpringSimulation** to step through sampled times. Read position, velocity, and done status in the status line.

## Minimal example

```rust
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::motion::{
    AnimationSimulation, SpringSimulation, Tolerance,
};

fn spring_demo() {
    let spring = SpringDescription::with_duration_and_bounce(0.4, 0.25);
    let simulation = SpringSimulation::new(spring, 0.0, 1.0, 0.0)
        .with_tolerance(Tolerance::DEFAULT)
        .with_snap_to_end(true);
    let _midpoint = simulation.position_at(0.2);
    let _controller_run = AnimationSimulation::spring(simulation);

    let mut scalar =
        SpringScalar::new(0.0).with_params(spring.stiffness, spring.damping);
    scalar.set_target(1.0);
    let _ = scalar.step(1.0 / 60.0, false);
}
```
