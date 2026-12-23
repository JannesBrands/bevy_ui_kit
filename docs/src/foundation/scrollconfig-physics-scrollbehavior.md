# ScrollConfig, Physics & ScrollBehavior

`ScrollConfig` controls how scrolling behaves at the edge of a view. Use it to choose the boundary feel, the allowed drag devices, and related options. Set it on one view, on a pane, or for the whole app.

## Usage

Build a platform preset with `ScrollConfig::platform(...)` and pass the platform yourself. There is no OS auto-detection; the host passes the platform explicitly.

- `ScrollConfig::platform(ScrollPlatform::Ios)` gives bouncing physics with normal deceleration.
- `ScrollConfig::platform(ScrollPlatform::MacOs)` gives bouncing physics with fast deceleration.
- `ScrollPlatform::Android`, `Fuchsia`, `Linux`, and `Windows` use clamping physics.

Put `ScrollBehaviorComponent::platform(ScrollPlatform::Ios)` on a panel ancestor to give its lists iOS behaviour. Or set the app-wide `ScrollBehaviorResource`. Builder calls on the view override config fields at spawn.

## Options

| Method | Effect |
| --- | --- |
| `.physics(...)` | Overrides the boundary physics for the view at spawn. |
| `.deceleration_rate(...)` | Overrides the deceleration rate for the view at spawn. |
| `.always_scrollable(...)` | Overrides the always-scrollable setting at spawn. |
| `.scroll_config(...)` | Passes a whole config; it replaces inherited values wholesale. |
| `.physics_policy(...)` | Overrides the physics policy at spawn. |

`ScrollConfig` groups the physics, the deceleration rate, the allowed `drag_devices`, pointer-axis modifiers, reversal, safe-area padding, shrink-wrap, slop overrides, and the keyboard-dismiss behaviour.

## Behaviour

### Boundary physics

- `Clamping` is the default. It rejects excess movement at the edge.
- `Bouncing` permits rubber-banded travel past the edge, then springs back.
- `NeverScrollable` rejects user input. Programmatic scrolling still works.
- `ScrollDecelerationRate::Normal` and `Fast` tune the friction of bouncing.

### Inheritance and defaults

Builder-spawned roots inherit live from the nearest `ScrollBehaviorComponent` pane ancestor. If there is none, they inherit from the app-wide `ScrollBehaviorResource`. Explicit builder settings win over inherited values.

The default allows all `ScrollDragDevices`, including mouse drags. This is a documented deviation from Flutter's touch-only default. Reduced motion snaps programmatic and spring animations instead of animating them.

## Accessibility

Roots remain keyboard-scrollable unless disabled by policy. Pointer drags are filtered per device, so a key-only user can still scroll a view that rejects pointer input.

## Limitations

- Platform physics is a three-variant physics set. It is not Flutter's full `ScrollPhysics` subclass hierarchy.
- Live inheritance skips `shrink_wrap`, because root sizing happens at spawn.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-scrollconfig-physics-scrollbehavior" title="ScrollConfig, Physics & ScrollBehavior interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-scrollconfig-physics-scrollbehavior)

## Try it

- Press **Cycle physics** to move the left list through `Clamping`, `Bouncing`, and `NeverScrollable`. The left panel sets `ScrollConfig::platform(ScrollPlatform::Android)` explicitly, and the status line shows the current physics each time.
- Drag or fling each list past an edge. Compare the left list with the right panel, which inherits iOS bouncing physics from its panel ancestor.
- Note that `NeverScrollable` blocks pointer input on the left list. The right list stays unchanged, and its label reads "Bouncing physics · normal deceleration".

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::*;

fn spawn_behavior_and_view(mut commands: Commands) {
    let pane = commands
        .spawn((
            Node::default(),
            ScrollBehaviorComponent::new(
                ScrollBehaviorResource::platform(ScrollPlatform::Ios).with_config(
                    ScrollConfig::platform(ScrollPlatform::Ios)
                        .with_drag_devices(ScrollDragDevices::TOUCH),
                ),
            ),
        ))
        .id();

    ScrollView::vertical()
        .physics(ScrollPhysics::Bouncing)
        .deceleration_rate(ScrollDecelerationRate::Normal)
        .child(SizedBox::from_size(320.0, 1200.0))
        .spawn_into(&mut commands, Some(pane));
}
```
