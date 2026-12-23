# AnimationValue (explicit handles)

`AnimationValue<T>` is an explicitly driven typed animation handle. It is the ECS reading of Flutter's `Animation<T>`. Use it to map a controller value or drive a value manually.

## Usage

Create a controller-bound handle with `AnimationValue::new(begin, end, controller_entity)`.

Create a manual handle with `AnimationValue::manual(value)`.

A manual handle has no source.

Create a curved binding with `AnimationValue::curved(begin, end, controller, curve, reverse_curve)`.

You can also call `set_curve_transform(...)`.

Register a stepper for each value type you use.

Call `register_animation_value_system::<f32>(&mut app)` and/or `register_animation_value_system::<Vec2>(&mut app)` once per value type.

Read `.value` and `.status`.

## Options

| Method | Effect |
|---|---|
| `set_value(value)` | Write the manual value |
| `set_status(status)` | Write the manual status |
| `.source()` | Read the source |
| `.begin()` | Read `begin` |
| `.end()` | Read `end` |
| `.curve()` | Read the curve |
| `.reverse_curve()` | Read the reverse curve |

## Behaviour

- `T` implements `AnimationInterpolate`.
- It is implemented for `f32` and `Vec2`, and is extensible by hosts.
- A controller-bound handle mirrors the `AnimationControllerState` on that entity.
- It maps the controller's scalar value from `begin` to `end` on every sync.
- Host systems write a manual handle through `set_value(value)` and `set_status(status)`.
- Status transitions are reported as `AnimationStatusChanged` events on the handle entity.
- A muted source freezes the handle and defers status events.
- If the source entity is despawned, the handle keeps its last value.
- After despawn, it behaves like a manual handle.
- The `CurvedAnimation` alias is `AnimationValue<f32>`.
- `UiFoundationPlugin` registers no generic value stepper.
- Under `TickerModeNode` gating, handle syncing is held and catches up when resumed.
- Reduced motion is owned by the source controller and `UiMotionConfig`.
- A `Normal` controller scales or snaps.
- A `Preserve` controller keeps running unchanged.
- The demo spawns a controller with a bound `AnimationValue<f32>` handle beside a manual handle.
- Only the manual handle is wired to a `FadeTransition`.
- A paired `AnimatedOpacity` proxy visualizes the eased fade.
- The controller-bound handle stays unsynced because the demo does not register a host stepper for it.
- **Write manual handle 0.35 / 1.0** sets the manual value and status directly.
- **Run controller-bound handle** forwards the controller and reports that a host stepper is needed to sync the bound handle.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animationvalue-explicit-handles" title="AnimationValue (explicit handles) interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animationvalue-explicit-handles)

## Try it

- Press **Write manual handle 0.35 / 1.0** to toggle the manual `AnimationValue<f32>` between `0.35` and `1.0`.
- Watch the `FadeTransition` node update immediately while the paired proxy eases.
- Press **Run controller-bound handle** to forward the controller.
- Confirm the status note that a host stepper must be registered to sync the bound handle.
- The controller-bound handle stays unwired to any visual in this demo.

## Minimal example

```rust
use bevy::prelude::*;
use bevy::ui::Node;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::motion::register_animation_value_system;

fn spawn_handle(mut commands: Commands) {
    let controller = commands.spawn(AnimationControllerState::new(1.0)).id();
    let handle = commands
        .spawn(AnimationValue::new(0.0, 1.0, controller))
        .id();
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
