# AnimationValue (explicit handles)

`AnimationValue<T>` is an explicitly driven typed animation handle, the ECS reading of Flutter's `Animation<T>`, where `T` implements `AnimationInterpolate` (implemented for `f32` and `Vec2`, and extensible by hosts). A controller-bound handle is created with `AnimationValue::new(begin, end, controller_entity)` and mirrors the `AnimationControllerState` on that entity, mapping the controller's scalar value from `begin` to `end` on every sync. A manual handle is created with `AnimationValue::manual(value)` and has no source; host systems write it through `set_value(value)` and `set_status(status)`. Read `.value`, `.status`, and the accessors `.source()`, `.begin()`, `.end()`, `.curve()`, and `.reverse_curve()`.

Status transitions are reported as `AnimationStatusChanged` events on the handle entity. A muted source freezes the handle and defers status events; if the source entity is despawned, the handle keeps its last value and behaves like a manual handle. Curved bindings are created with `AnimationValue::curved(begin, end, controller, curve, reverse_curve)` or by calling `set_curve_transform(...)`; the `CurvedAnimation` alias is `AnimationValue<f32>`. Importantly, `UiFoundationPlugin` registers no generic value stepper: the host must call `register_animation_value_system::<f32>(&mut app)` and/or `register_animation_value_system::<Vec2>(&mut app)` once per value type it uses.

The demo spawns a controller with a bound `AnimationValue<f32>` handle beside a manual handle; only the manual handle is wired to a `FadeTransition`, while a paired `AnimatedOpacity` proxy visualizes the eased fade and the controller-bound handle stays unsynced because the demo does not register a host stepper for it. **Write manual handle 0.35 / 1.0** sets the manual value and status directly, while **Run controller-bound handle** forwards the controller and reports that a host stepper is needed to sync the bound handle. Under `TickerModeNode` gating, handle syncing is held and catches up when resumed. Reduced motion is owned by the source controller and `UiMotionConfig`, so a `Normal` controller scales or snaps while a `Preserve` controller keeps running unchanged.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animationvalue-explicit-handles" title="AnimationValue (explicit handles) interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animationvalue-explicit-handles)

## Try it

Press **Write manual handle 0.35 / 1.0** to toggle the manual `AnimationValue<f32>` between `0.35` and `1.0` and watch the `FadeTransition` node update immediately while the paired proxy eases. Press **Run controller-bound handle** to forward the controller and confirm the status note that a host stepper must be registered to sync the bound handle; the controller-bound handle stays unwired to any visual in this demo.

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
