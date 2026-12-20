# ScrollConfig, Physics & ScrollBehavior

`ScrollPhysics` selects the boundary model: `Clamping` is the default, rejecting excess at the edge; `Bouncing` permits rubber-banded travel and springs back; `NeverScrollable` rejects user input while programmatic scrolling still works. `ScrollDecelerationRate::Normal` and `Fast` tune bouncing friction. Platform presets come from `ScrollConfig::platform(ScrollPlatform::Ios | MacOs | Android | Fuchsia | Linux | Windows)`: iOS uses bouncing/normal, macOS bouncing/fast, and the others clamp. There is no OS auto-detection; the host passes the platform explicitly.

`ScrollConfig` groups physics, deceleration rate, allowed `drag_devices`, pointer-axis modifiers, reversal, safe-area padding, shrink-wrap, slop overrides, and keyboard-dismiss behavior. Builder calls such as `.physics(...)`, `.deceleration_rate(...)`, `.always_scrollable(...)`, `.scroll_config(...)`, and `.physics_policy(...)` override config fields at spawn. Builder-spawned roots also inherit live from the nearest `ScrollBehaviorComponent` pane ancestor, then the app-wide `ScrollBehaviorResource`; explicit builder settings win, and a passed whole config replaces inherited values wholesale. The default allows all `ScrollDragDevices`, including mouse drags, a documented deviation from Flutter's touch-only default.

The demo shows two side-by-side panels. The left panel uses an explicit `ScrollConfig::platform(ScrollPlatform::Android)` with `ScrollPhysics::Clamping`, a live **Cycle physics** button that rotates `Clamping` → `Bouncing` → `NeverScrollable`, and a status line showing the current physics. The right panel places `ScrollBehaviorComponent::platform(ScrollPlatform::Ios)` on the panel ancestor so its list inherits bouncing physics and normal deceleration, labeled "Bouncing physics · normal deceleration". Reduced motion snaps programmatic and spring animations rather than animating them. Accessibility notes: roots remain keyboard-scrollable unless disabled by policy, though pointer drags are filtered per device. Known limits: platform physics is a three-variant physics set, not Flutter's full `ScrollPhysics` subclass hierarchy, and live inheritance skips `shrink_wrap` because root sizing happens at spawn.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-scrollconfig-physics-scrollbehavior" title="ScrollConfig, Physics & ScrollBehavior interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-scrollconfig-physics-scrollbehavior)

## Try it

Press **Cycle physics** to move the left list through `Clamping`, `Bouncing`, and `NeverScrollable`, watching the status line update each time. Drag or fling each list past an edge to compare the left list's rejection or rubber-band behavior with the right panel's inherited iOS bouncing physics. Note that `NeverScrollable` blocks pointer input on the left list while the right list remains unchanged.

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
