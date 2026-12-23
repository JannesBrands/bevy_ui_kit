# FadeTransition

`FadeTransition` binds an `AnimationValue<f32>` handle to a node's `UiOpacity`. It mirrors Flutter's explicit fade transition. Use it when a value should drive opacity.

## Usage

Add `FadeTransition::new(animation_entity)` alongside a node.

Call `register_animation_value_system::<f32>(&mut app)` when building the app. The plugin does not register a generic handle stepper.

The handle can be controller-bound, curved, or manual. The same transition works with an `AnimationControllerState` timeline. It also works with a host-driven scrubber.

## Behaviour

Every frame, the plugin's transition step writes the handle value into `UiOpacity`. The value is clamped into `0.0..=1.0`. Removing the component stops the writes. Despawning the handle entity also stops them. The last opacity stays in place.
- Under `TickerModeNode` gating, the binding holds its last written opacity. The handle keeps moving. The binding catches up when re-enabled.
- The handle itself carries no duration. With no controller attached, the transition snaps to the written value.
- Reduced motion is controlled by a driving controller's `AnimationBehavior` and `UiMotionConfig`, when one is present. A `Normal` controller scales or snaps timed runs. `Preserve` ignores reduced motion.

In the demo, a manual `AnimationValue<f32>` handle drives `FadeTransition` on one node. A paired `AnimatedOpacity` proxy eases to the same opacity over `0.4 s` with `EaseInOut`, for comparison. **Fade out (handle 0.15)** writes `0.15` to the handle. **Fade in (handle 1.0)** writes `1.0`. The status line reports the manual value and proxy completion.

## Limitations

- `UiOpacity` has a single owner per node.
- Do not co-locate `FadeTransition` with `AnimatedOpacityState`, `AnimatedVisibilityState`, or cross-fade layers.
- The binding step excludes those entities. This avoids competing writes.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-fadetransition" title="FadeTransition interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-fadetransition)

## Try it

1. Press **Fade out (handle 0.15)**. Press **Fade in (handle 1.0)**. Each press writes the manual handle.
2. Watch the bound node's opacity jump to that value. Watch the paired proxy ease toward it.
3. Press the buttons in quick succession. The proxy retargets mid-fade.
4. Watch the status line. It reports the handle value and proxy completion.

## Minimal example

```rust
use bevy::prelude::*;
use bevy::ui::Node;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::motion::register_animation_value_system;

fn spawn_fade(mut commands: Commands) {
    let controller = commands.spawn(AnimationControllerState::new(0.8)).id();
    let opacity = commands
        .spawn(AnimationValue::curved(
            0.0,
            1.0,
            controller,
            EasingCurve::EaseOut,
            None,
        ))
        .id();
    commands.spawn((
        FadeTransition::new(opacity),
        UiOpacity(0.0),
        Node::default(),
    ));
}

fn register(app: &mut App) {
    register_animation_value_system::<f32>(app);
}
```
