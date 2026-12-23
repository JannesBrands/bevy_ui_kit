# AnimationController

`AnimationControllerState` is the ECS animation controller. It mirrors Flutter's `AnimationController` without a ticker provider. Use it when you need a driven animation value with configurable bounds.

## Usage

Create a bounded controller with `AnimationControllerState::new(duration_secs)`.

It is bounded to `0.0..=1.0` and starts dismissed at `0.0`.

Create an unbounded controller with `unbounded(duration_secs)`.

It has infinite bounds with `AnimationBehavior::Preserve`.

Drive it in these groups:

- Direction: `forward()`, `reverse()`, `toggle()`.
- Target: `animate_to(target)`, `animate_back(target)`.
- Explicit target: `animate_to_with(target, duration, curve)`, `animate_back_with(...)`.
- Repeat and fling: `repeat(period, count, reverse)`, `fling(velocity)`, `fling_with_spring(...)`, `animate_with(AnimationSimulation)`.
- Control: `stop()`, `reset()`, `set_value(value)`, `resync()`.

Read `value()`, `status()`, `is_animating()`, `last_elapsed_secs()`, and `velocity()`.

`status()` returns `Dismissed`, `Forward`, `Reverse`, or `Completed`.

## Options

| Method | Effect |
|---|---|
| `.with_bounds(lower, upper)` | Set bounds |
| `.with_value(value)` | Set value |
| `.with_duration(...)` | Set duration |
| `.with_reverse_duration_secs(...)` | Set reverse duration |
| `.with_behavior(AnimationBehavior::Normal \| Preserve)` | Set behavior |
| `.with_muted(bool)` | Set muted state |
| `from_timed_config(TimedConfig)` | Create from a timed config |

## Behaviour

- `UiFoundationPlugin` steps controllers each frame.
- `animate_to` and `animate_back` retarget proportionally to the remaining bound fraction.
- `animate_to_with` and `animate_back_with` use the explicit duration verbatim.
- `repeat` ignores reduced motion.
- `fling` uses Flutter's critically damped default spring.
- `fling` has a `200×` velocity boost under `ReducedMotionStyle::Scale`.
- Muting keeps accruing wall-clock time.
- Muting freezes the visible value.
- Muting defers events until unmuted.
- Status transitions are delivered in order as `AnimationStatusChanged` entity events.
- Value changes can be observed through Bevy's `Changed<AnimationControllerState>` filter.
- The demo drives a `1.2 s` controller with **Forward**, **Reverse**, **Repeat ×2**, and **Fling** buttons.
- The status line reports `AnimationStatusChanged` events and completion.
- The demo runs a paired `AnimatedBox` bar as a visible progress proxy rather than rendering the controller value directly.
- Forward and Reverse legs are proportional to the remaining value fraction.
- Repeat runs two `0.6 s` legs (out, then back to dismissed via the proxy's completion).
- Fling spring-drives the proxy on the default fling spring.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animationcontroller" title="AnimationController interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animationcontroller)

## Try it

- Press **Forward** and **Reverse** to drive the controller and its paired progress bar.
- Press **Repeat ×2** to run a `0.6 s` period twice with alternating direction.
- Press **Fling** to launch the controller at velocity `2.5` on the default fling spring.
- Watch the status line report `AnimationStatusChanged` transitions and completion.

## Minimal example

```rust
use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::motion::AnimationStatusChanged;

#[derive(Component)]
struct DemoController;

fn spawn_controller(mut commands: Commands) {
    commands.spawn((
        AnimationControllerState::new(1.2).with_behavior(AnimationBehavior::Normal),
        DemoController,
    ));
}

fn play(mut controllers: Query<&mut AnimationControllerState, With<DemoController>>) {
    for mut controller in &mut controllers {
        controller.animate_to_with(1.0, 0.8, EasingCurve::EaseInOut);
    }
}

fn log_status(event: On<AnimationStatusChanged>) {
    info!("{:?} -> {:?}", event.previous_status, event.status);
}
```
