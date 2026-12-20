# TickerMode

`TickerMode` gates animation ticking for its subtree, mirroring Flutter's `TickerMode`. Create it with `TickerMode::new(enabled)` or use `.enabled(bool)` to change the requested value before spawn; both stamp `TickerModeNode { enabled }` on the root and spawn children beneath it. `.force_frames(bool)` is accepted for API parity but is a documented no-op in Bevy, which drives `Update` every frame regardless of ticker activity. The effective mode for any entity under the gate is the logical AND over the entity itself and every `TickerModeNode` ancestor, matching Flutter's `TickerModeData.enabled`: a nested `enabled: true` can never re-enable ticking inside a disabled ancestor, and no marker anywhere means enabled.

Foundation motion step systems check the gate through `TickerGate::allows(entity)`. While disabled, elapsed time keeps accruing into each animated state, but no property writes occur and no completion or status events fire, matching a muted Flutter ticker whose callbacks are skipped. When re-enabled, animations jump to their current wall-clock position, or land outright if the muted period outlasted the run; they do not resume from a frozen intermediate value. Timed curves, springs, and controllers all follow this accrual rule. Toggling an existing gate is a runtime flip of the root's `TickerModeNode`, not a respawn.

`Visibility` uses the same marker on the `maintain_state` path without `maintain_animation`, stamping `enabled: visible` so hidden content mutes rather than disappears. `TickerMode` itself does not hide content, alter accessibility semantics, or prevent pointer input; it only pauses motion driven by foundation systems that consult the gate. Reduced-motion preferences are separate and flow through `UiMotionConfig` and the media query's `reduce_motion` field. Care is needed with malformed hierarchy chains: if the ancestor walk exceeds its bound before reaching a root, enabledness is unproven and the gate degrades to muted.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-tickermode" title="TickerMode interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-tickermode)

## Try it

Press **Fade** to retarget the AnimatedOpacity label between opacity 1.0 and 0.2 over its 0.8 s duration, and press **Ticker on/off** to toggle the `TickerModeNode` and its background color. Disable the ticker during a fade and re-enable it to see the muted interval accrue elapsed time and the opacity jump to its wall-clock position; the demo has one gate and no nested-gate control.

## Minimal example

```rust
let gate = TickerMode::new(false)
    .force_frames(true)
    .child(AnimatedOpacity::new(1.0, 1.0))
    .spawn_into(commands, Some(parent));

// Later, flip the live marker instead of respawning:
commands.entity(gate).insert(TickerModeNode { enabled: true });
```
