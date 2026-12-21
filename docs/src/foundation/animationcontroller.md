# AnimationController

`AnimationControllerState` is the ECS animation controller, mirroring Flutter's `AnimationController` without a ticker provider. `AnimationControllerState::new(duration_secs)` creates a controller bounded to `0.0..=1.0` that starts dismissed at `0.0`; `unbounded(duration_secs)` creates infinite bounds with `AnimationBehavior::Preserve`. Builder methods include `.with_bounds(lower, upper)`, `.with_value(value)`, `.with_duration(...)`, `.with_reverse_duration_secs(...)`, `.with_behavior(AnimationBehavior::Normal | Preserve)`, `.with_muted(bool)`, and `from_timed_config(TimedConfig)`.

Drive the controller with `forward()`, `reverse()`, `toggle()`, `animate_to(target)`, `animate_back(target)`, `animate_to_with(target, duration, curve)`, `animate_back_with(...)`, `repeat(period, count, reverse)`, `fling(velocity)`, `fling_with_spring(...)`, `animate_with(AnimationSimulation)`, `stop()`, `reset()`, `set_value(value)`, and `resync()`. Read `value()`, `status()` (`Dismissed`, `Forward`, `Reverse`, or `Completed`), `is_animating()`, `last_elapsed_secs()`, and `velocity()`. `UiFoundationPlugin` steps controllers each frame. Status transitions are delivered in order as `AnimationStatusChanged` entity events, while value changes can be observed through Bevy's `Changed<AnimationControllerState>` filter.

`animate_to` and `animate_back` retarget proportionally to the remaining bound fraction; `animate_to_with` and `animate_back_with` use the explicit duration verbatim. `repeat` ignores reduced motion, and `fling` uses Flutter's critically damped default spring with a 200× velocity boost under `ReducedMotionStyle::Scale`. Muting keeps accruing wall-clock time but freezes the visible value and defers events until unmuted. The demo drives a `1.2 s` controller with **Forward**, **Reverse**, **Repeat ×2**, and **Fling** buttons, reports `AnimationStatusChanged` events and completion in the status line, and runs a paired `AnimatedBox` bar as a visible progress proxy rather than rendering the controller value directly: Forward/Reverse legs are proportional to the remaining value fraction, Repeat runs two `0.6 s` legs (out, then back to dismissed via the proxy's completion), and Fling spring-drives the proxy on the default fling spring.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animationcontroller" title="AnimationController interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animationcontroller)

## Try it

Press **Forward** and **Reverse** to drive the controller and its paired progress bar, or press **Repeat ×2** to run a `0.6 s` period twice with alternating direction. Press **Fling** to launch the controller at velocity `2.5` on the default fling spring, and watch the status line report `AnimationStatusChanged` transitions and completion.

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
