# FeedbackRequested

`FeedbackRequested` is a lightweight entity event. It requests platform feedback, such as haptics or sound, for one activation. The foundation defines it as a stand-in for Flutter's `Feedback.forTap` and `Feedback.forLongPress` plumbing.

## Usage

Bevy has no haptic or sound surface to drive directly. The event performs no platform action itself.

Observe it in your host code. For example, use `commands.entity(button).observe(|event: On<FeedbackRequested>| ...)` on an entity. Use a global observer instead. Run your own haptic, audio, or logging code in the observer.

The event carries the activated `entity`. Surfaces without an interested observer pay only a no-op trigger.

## Behaviour

- MD3 button surfaces trigger `FeedbackRequested` at their `Activate` point.
- They do not trigger it if the style sets `enable_feedback = Some(false)`.
- They do not trigger it if the surface is disabled.
- Long-press activations request the long-press form through the same event.
- Segmented buttons trigger it per segment activation and long press.
- Tooltips use their own `Md3TooltipFeedbackRequested` event. They do not reuse this one.

In the demo, click the Activate (requests feedback) surface while feedback is enabled. This triggers `FeedbackRequested` and increments the counter in the status line. Click Toggle feedback on / off to disable the host gate. Activation then stays silent. No event is triggered.

## Accessibility

Feedback is an enhancement only. Never encode essential state or confirmation solely in a haptic or sound cue. Keep visual and semantic feedback. Users may disable platform feedback, or may not perceive it.

## Limitations

The foundation imposes no rate limiting. It imposes no debouncing. If duplicate requests matter, filter or coalesce them in your observer.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-feedbackrequested" title="FeedbackRequested interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-feedbackrequested)

## Try it

1. Click Activate (requests feedback). Watch the status line. It reports the incremented `FeedbackRequested` count.
2. Click Toggle feedback on / off.
3. Activate again. No `FeedbackRequested` is triggered while the host gate is disabled.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::FeedbackRequested;

fn spawn_feedback_observer(commands: &mut Commands, button: Entity) {
    commands.entity(button).observe(|event: On<FeedbackRequested>| {
        info!("feedback requested for {:?}", event.entity);
    });
}

fn request_tap_feedback(mut commands: Commands, button: Entity) {
    commands.trigger(FeedbackRequested { entity: button });
}
```
