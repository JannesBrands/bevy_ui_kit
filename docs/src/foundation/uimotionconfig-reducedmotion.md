# UiMotionConfig & ReducedMotion

`UiMotionConfig` controls reduced motion for timed and spring animation. Use it when users need less movement, or when your theme already tracks that setting.

It is a resource initialized by `UiFoundationPlugin`.

## Usage

`UiMotionConfig` has two public fields: `reduced_motion` and `reduced_motion_style`.

Construct it with `UiMotionConfig::new(reduced_motion)`.

Toggle it with `set_reduced_motion(bool)`.

Choose the reduction style with `set_reduced_motion_style(ReducedMotionStyle)` or `with_reduced_motion_style(...)`.

Reduced-motion detection is a host duty.

Bevy exposes no reliable OS `prefers-reduced-motion` source.

Set `reduced_motion` from platform or theme settings directly.

Or bridge a theme flag with `sync_reduced_motion(theme_reduced, motion_reduced, &mut previous)`. It returns the flag to write to both sides.

The side that changed since the last call wins. The theme wins if both changed to conflicting values.

## Options

| Method or value | Effect |
| --- | --- |
| `ReducedMotionStyle::Scale` | Default. Timed curves advance with a `20×` effective delta (duration `×0.05`). |
| `ReducedMotionStyle::Scale` | Controller flings multiply velocity by `200`. |
| `ReducedMotionStyle::Snap` | Explicit opt-in. Jumps timed transitions straight to targets. |
| `AnimationBehavior::Normal` | Default for bounded controllers. Applies the configured style. |
| `AnimationBehavior::Preserve` | Ignores reduced motion entirely. Default for unbounded controllers. |

Springs always snap immediately under reduced motion in both styles.

They have no Flutter duration to scale.

## Behaviour

`AnimationBehavior` sits on `AnimationControllerState` and `TimedConfig`.

It decides whether a run honors reduced motion.

`repeat` runs are never rescaled or snapped, regardless of style.

Use `AnimationBehavior::Preserve` when a specific animation must keep its motion.

`TickerModeNode` gating is separate.

It suppresses writes and events while wall-clock time keeps accruing.

It then catches up on resume.

### Demo contents

The demo places a timed `AnimatedBox` beside a spring-driven one.

Both start at `110×70`.

Both start their mode from the host `reduced_motion` flag.

**Retarget timed + spring** toggles both between `110×70` and `185×110`, with radius `16`/`30`.

**Cycle motion mode** steps through:

- Normal motion.
- Reduced-motion `Scale` (time `×0.05`, springs snap).
- Reduced-motion `Snap` (timed and spring jump instantly).

The status line reports the active mode or target.

The timed box reports completion.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-uimotionconfig-reducedmotion" title="UiMotionConfig & ReducedMotion interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-uimotionconfig-reducedmotion)

## Try it

- Press **Retarget timed + spring** to toggle both boxes between `110×70` and `185×110`.
- Compare how the timed and spring boxes move.
- Press **Cycle motion mode** to step through normal motion, `Scale`, and `Snap`.

In both reduced modes the spring box snaps.

Timed motion finishes faster under `Scale`, or snaps under `Snap`.

Read the status line for the active mode or target and completion of the timed transition.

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
    let reduced = sync_reduced_motion(*theme_reduced, config.reduced_motion, previous);
    *theme_reduced = reduced;
    config.reduced_motion = reduced;
}
```
