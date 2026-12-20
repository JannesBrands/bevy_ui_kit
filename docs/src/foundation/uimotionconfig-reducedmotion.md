# UiMotionConfig & ReducedMotion

`UiMotionConfig` is the motion resource initialized by `UiFoundationPlugin` with two public fields: `reduced_motion` and `reduced_motion_style`. Construct it with `UiMotionConfig::new(reduced_motion)`, toggle it with `set_reduced_motion(bool)`, and choose how timed motion is reduced with `set_reduced_motion_style(ReducedMotionStyle)` or `with_reduced_motion_style(...)`. `ReducedMotionStyle::Scale` is the default: timed curves and controller runs advance with a `20×` effective delta (duration `×0.05`), and controller flings multiply velocity by `200`. `ReducedMotionStyle::Snap` is an explicit opt-in that jumps timed transitions straight to their targets. Springs always snap immediately under reduced motion in both styles because they have no Flutter duration to scale.

`AnimationBehavior` on `AnimationControllerState` and `TimedConfig` decides whether a run honors reduced motion. `AnimationBehavior::Normal` (the default for bounded controllers) applies the configured style, while `AnimationBehavior::Preserve` ignores reduced motion entirely; unbounded controllers default to `Preserve`. `repeat` runs are never rescaled or snapped, regardless of style. Reduced-motion detection is a host duty: Bevy exposes no reliable OS `prefers-reduced-motion` source, so set `reduced_motion` from platform or theme settings directly, or bridge a theme flag with `sync_reduced_motion(&mut theme_reduced, &mut motion_config, &mut previous)`. That helper propagates changes in either direction and lets the theme win if both sides change to conflicting values in one frame.

The demo places a timed `AnimatedBox` beside a spring-driven one, both initially `110×70`, and starts their mode from the host's current `reduced_motion` flag. **Retarget timed + spring** toggles both between `110×70` and `185×110` (with radius `16`/`30`), while **Cycle motion mode** steps through normal motion, reduced-motion `Scale` (time ×`0.05`, springs snap), and reduced-motion `Snap` (timed and spring jump instantly). The status line reports the active mode or target, and the timed box reports completion. Use `AnimationBehavior::Preserve` when a specific animation must keep its motion. `TickerModeNode` gating is separate: it suppresses writes and events while wall-clock time keeps accruing, then catches up on resume.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-uimotionconfig-reducedmotion" title="UiMotionConfig & ReducedMotion interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-uimotionconfig-reducedmotion)

## Try it

Press **Retarget timed + spring** to toggle both boxes between `110×70` and `185×110` and compare how the timed and spring boxes move. Press **Cycle motion mode** to step through normal motion, reduced-motion `Scale`, and reduced-motion `Snap`, observing that timed motion finishes faster or snaps while the spring box snaps in both reduced modes. Read the status line for the active mode or target and completion of the timed transition.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::motion::{sync_reduced_motion, ReducedMotionStyle};

fn enable_reduced_motion(mut config: ResMut<UiMotionConfig>) {
    config.set_reduced_motion(true);
    config.set_reduced_motion_style(ReducedMotionStyle::Snap);
}

fn bridge_theme(
    theme_reduced: &mut bool,
    config: &mut UiMotionConfig,
    previous: &mut (bool, bool),
) {
    sync_reduced_motion(theme_reduced, config, previous);
}
```
