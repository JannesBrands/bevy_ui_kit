# TickerMode

`TickerMode` gates animation ticking for its subtree, mirroring Flutter's `TickerMode`. Use it to mute animations in part of the tree without hiding content.

## Usage

Create it with `TickerMode::new(enabled)`. Or use `.enabled(bool)` to change the requested value before spawn. Both stamp `TickerModeNode { enabled }` on the root and spawn children beneath it.

Toggling an existing gate is a runtime flip of the root's `TickerModeNode`. It is not a respawn.

## Options

- `.enabled(bool)` — set the requested value before spawn.
- `.force_frames(bool)` — accepted for API parity. It is a documented no-op in Bevy. Bevy drives `Update` every frame regardless of ticker activity.

## Behaviour

The effective mode for any entity under the gate is the logical AND over the entity itself and every `TickerModeNode` ancestor. This matches Flutter's `TickerModeData.enabled`. A nested `enabled: true` can never re-enable ticking inside a disabled ancestor. No marker anywhere means enabled.

Foundation motion step systems check the gate through `TickerGate::allows(entity)`. While disabled, elapsed time keeps accruing into each animated state. But no property writes occur. No completion or status events fire. This matches a muted Flutter ticker whose callbacks are skipped.

When re-enabled, animations jump to their current wall-clock position. Or they land outright if the muted period outlasted the run. They do not resume from a frozen intermediate value. Timed curves, springs, and controllers all follow this accrual rule.

`Visibility` uses the same marker on the `maintain_state` path without `maintain_animation`. It stamps `enabled: visible` so hidden content mutes rather than disappears.

Care is needed with malformed hierarchy chains. If the ancestor walk exceeds its bound before reaching a root, enabledness is unproven. The gate degrades to muted.

## Accessibility

`TickerMode` itself does not hide content. It does not alter accessibility semantics. It does not prevent pointer input. It only pauses motion driven by foundation systems that consult the gate.

Reduced-motion preferences are separate. They flow through `UiMotionConfig` and the media query's `reduce_motion` field.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-tickermode" title="TickerMode interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-tickermode)

## Try it

1. Press **Fade** to retarget the `AnimatedOpacity` label between opacity `1.0` and `0.2` over its `0.8 s` duration.
2. Press **Ticker on/off** to toggle the `TickerModeNode` and its background color.
3. Disable the ticker during a fade. Then re-enable it. The muted interval accrues elapsed time. The opacity jumps to its wall-clock position.
4. Note the limits. The demo has one gate and no nested-gate control.

## Minimal example

```rust
let gate = TickerMode::new(false)
    .force_frames(true)
    .child(AnimatedOpacity::new(1.0, 1.0))
    .spawn_into(commands, Some(parent));

// Later, flip the live marker instead of respawning:
commands.entity(gate).insert(TickerModeNode { enabled: true });
```
