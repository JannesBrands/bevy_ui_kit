# FeedbackRequested

`FeedbackRequested` is a lightweight entity event that requests platform feedback—haptics or sound—for one activation. It is defined by the foundation as a stand-in for Flutter's `Feedback.forTap` and `Feedback.forLongPress` plumbing because Bevy has no haptic or sound surface to drive directly. The event carries the activated `entity` and performs no platform action itself; a host observes it, for example through `commands.entity(button).observe(|event: On<FeedbackRequested>| ...)` or a global observer, and runs its own haptic, audio, or logging code. Surfaces without an interested observer pay only a no-op trigger.

Action runtimes such as the MD3 button surfaces trigger `FeedbackRequested` at their `Activate` point unless the style sets `enable_feedback = Some(false)` or the surface is disabled. Long-press activations request the long-press form through the same event; segmented buttons trigger it per segment activation and long press. Tooltips have their own `Md3TooltipFeedbackRequested` event rather than reusing this one. In the demo, click the Activate (requests feedback) surface while feedback is enabled to trigger `FeedbackRequested` and increment the counter in the status line, or click Toggle feedback on / off to disable the host gate and see activation stay silent without triggering the event. Feedback is an enhancement only: never encode essential state or confirmation solely in a haptic or sound cue, and ensure visual and semantic feedback remains for users who disable or cannot perceive platform feedback. The foundation imposes no rate limiting or debouncing; hosts that care about duplicate requests should filter or coalesce them in their observer.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-feedbackrequested" title="FeedbackRequested interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-feedbackrequested)

## Try it

Click Activate (requests feedback) and watch the status line report the incremented `FeedbackRequested` count. Click Toggle feedback on / off and activate again to see that no `FeedbackRequested` is triggered while the host gate is disabled.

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
