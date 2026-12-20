# FadeTransition

`FadeTransition` binds an `AnimationValue<f32>` handle to a node's `UiOpacity`, mirroring Flutter's explicit fade transition. Add the component with `FadeTransition::new(animation_entity)` alongside a node; every frame the plugin's transition step writes the handle's value into `UiOpacity`, clamped into `0.0..=1.0`. The handle can be controller-bound, curved, or manual, so the same transition works with an `AnimationControllerState` timeline or a host-driven scrubber. The plugin does not register a generic handle stepper, so call `register_animation_value_system::<f32>(&mut app)` when building the app.

`UiOpacity` has a single owner per node. Do not co-locate `FadeTransition` with `AnimatedOpacityState`, `AnimatedVisibilityState`, or cross-fade layers; the binding step excludes those entities to avoid competing writes. Removing the component or despawning the handle entity stops the writes and leaves the last opacity in place. Under `TickerModeNode` gating the binding holds its last written opacity while the handle keeps moving, then catches up when re-enabled.

The demo uses a manual `AnimationValue<f32>` handle to drive `FadeTransition` on one node, with a paired `AnimatedOpacity` proxy easing to the same opacity over `0.4 s` with `EaseInOut` for comparison. **Fade out (handle 0.15)** writes `0.15` to the handle and **Fade in (handle 1.0)** writes `1.0`, while the status line reports the manual value and proxy completion. Because the handle itself carries no duration and this demo attaches no controller, the transition snaps directly to the written value; reduced motion is controlled by a driving controller's `AnimationBehavior` and `UiMotionConfig` when one is present, with a `Normal` controller scaling or snapping timed runs and `Preserve` ignoring reduced motion.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-fadetransition" title="FadeTransition interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-fadetransition)

## Try it

Press **Fade out (handle 0.15)** and **Fade in (handle 1.0)** to write the manual handle and watch the bound node's opacity jump to that value while the paired proxy eases toward it. Press the buttons in quick succession to retarget the proxy mid-fade, and watch the status line report the handle value and proxy completion.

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
