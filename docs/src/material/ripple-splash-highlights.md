# Ripple, Splash & Highlights

Press feedback is driven by `Md3RippleState`, a headless state machine attached to an interactive surface. Create it with `Md3RippleState::new(base_token)` and optionally `.with_state_layer(token)` or `.with_corner_radii_array`. `press(origin)` starts an expanding ripple from a normalised `Vec2`; `release()` or `confirm()` moves it into a confirmed fade-out, `cancel()` starts the shorter cancelled fade-out, and `start_confirmed` models keyboard activation. `advance(delta_secs)` or `advance_with_factory(delta, factory)` steps the phases `Expanding`, `Held`, `FadingOutConfirmed`, and `FadingOutCancelled`, tracking a `75 ms` fade-in, a one-second unconfirmed radius crawl, a `225 ms` confirmed radius completion, a `375 ms` confirmed fade, and a `75 ms` cancel fade. `Md3SplashFactory` selects `InkRipple`, `InkSparkle`, or `NoSplash` per surface.

The GPU `Md3RippleMaterial` and its WGSL shader are registered only when a renderer exists, and observers on `Pressed` start and settle ripples automatically; headless runs still advance the state machine. Plain `InkWell` surfaces use `Md3StackedHighlights`, which keeps independent hover, focus, and pressed fade channels faded over their own durations and composed source-over, with `Md3HighlightChannel` exposing per-channel progress. `Md3MaxSplashes` caps additional splash child entities when a surface is pressed repeatedly, and `cleanup_md3_splash_children_system` removes finished children. Reduced Motion advances effects at twenty times speed.

The demo lets you press, hold, release, drag out of, or keyboard-activate a real ripple surface while cycling splash factories (`InkRipple`, `InkSparkle`, `NoSplash`), toggling pill corners between `16` and `54 dp`, and adding or removing `Md3StackedHighlights`; `Simulate keyboard activation` and `Simulate cancelled press` drive the state machine directly. A live readout reports phase, ripple alpha, radius progress, state layer alpha, and active factory, and effect-token cards summarise the timelines. `InkSparkle` always runs its single 617 ms timeline and ignores confirm or cancel, while `NoSplash` still paints the state layer.

## Interactive demo

<iframe src="../../demo/material/?sample=material-ripple-splash-highlights" title="Ripple, Splash & Highlights interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-ripple-splash-highlights)

## Try it

Press and hold the surface, release normally, and drag the pointer out before releasing to compare confirmed and cancelled fades while watching the live ripple readout. Cycle `InkRipple`, `InkSparkle`, and `NoSplash`, press repeatedly to see the three-splash cap, try the keyboard-activation and cancelled-press simulation buttons, and toggle pill corners and stacked highlights.

## Minimal example

```rust
use bevy::math::Vec2;
use bevy_ui_material::{Md3RippleState, Md3SplashFactory, SemanticToken};

let mut ripple = Md3RippleState::new(SemanticToken::Primary)
    .with_state_layer(SemanticToken::OnPrimary)
    .with_corner_radii_array([12.0; 4]);
ripple.press(Vec2::new(0.25, 0.5));
ripple.advance_with_factory(0.08, Md3SplashFactory::InkRipple);
ripple.release();
ripple.advance_with_factory(0.375, Md3SplashFactory::InkRipple);
```
