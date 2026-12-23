# Ripple, Splash & Highlights

Press feedback is driven by `Md3RippleState`, a headless state machine. Attach it to an interactive surface when presses need ripple or splash feedback.

## Usage

Create the state machine with `Md3RippleState::new(base_token)`. Optionally add `.with_state_layer(token)` or `.with_corner_radii_array`.

Call `press(origin)` to start an expanding ripple. `origin` is a normalised `Vec2`.

Then call `release()` or `confirm()` for a confirmed fade-out. Call `cancel()` for a shorter cancelled fade-out. Use `start_confirmed` to model keyboard activation.

Step time with `advance(delta_secs)`. Or use `advance_with_factory(delta, factory)` to step with a splash factory.

## Options

| Method | Effect |
|---|---|
| `Md3RippleState::new(base_token)` | Create the state machine |
| `.with_state_layer(token)` | Set the state-layer token |
| `.with_corner_radii_array` | Set corner radii |
| `press(origin)` | Start an expanding ripple from a normalised `Vec2` |
| `release()` | Start a confirmed fade-out |
| `confirm()` | Start a confirmed fade-out |
| `cancel()` | Start a shorter cancelled fade-out |
| `start_confirmed` | Model keyboard activation |
| `advance(delta_secs)` | Step the phases by `delta_secs` |
| `advance_with_factory(delta, factory)` | Step with a `Md3SplashFactory` |

`Md3SplashFactory` selects `InkRipple`, `InkSparkle`, or `NoSplash` per surface.

## Behaviour

### Phases and timings

`advance` steps the phases `Expanding`, `Held`, `FadingOutConfirmed`, and `FadingOutCancelled`.

- Fade-in: `75 ms`.
- Unconfirmed radius crawl: one second.
- Confirmed radius completion: `225 ms`.
- Confirmed fade: `375 ms`.
- Cancel fade: `75 ms`.

### Rendering

- The GPU `Md3RippleMaterial` and its WGSL shader register only when a renderer exists.
- Observers on `Pressed` start and settle ripples automatically.
- Headless runs still advance the state machine.

### Highlights

Plain `InkWell` surfaces use `Md3StackedHighlights`. It keeps independent hover, focus, and pressed fade channels. Each channel fades over its own duration. Channels compose source-over. `Md3HighlightChannel` exposes per-channel progress.

`Md3MaxSplashes` caps additional splash child entities on repeated presses. The system `cleanup_md3_splash_children_system` removes finished children.

### Factories

- `InkSparkle` always runs its single `617 ms` timeline.
- `InkSparkle` ignores confirm or cancel.
- `NoSplash` still paints the state layer.
- Reduced Motion advances effects at twenty times speed.

## Interactive demo

<iframe src="../../demo/material/?sample=material-ripple-splash-highlights" title="Ripple, Splash & Highlights interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-ripple-splash-highlights)

## Try it

- Press and hold the surface.
- Release normally. Then drag the pointer out before releasing.
- Compare confirmed and cancelled fades. Watch the live ripple readout.
- Cycle `InkRipple`, `InkSparkle`, and `NoSplash`.
- Press repeatedly to see the three-splash cap.
- Use `Simulate keyboard activation` and `Simulate cancelled press`.
- Toggle pill corners between `16` and `54 dp`.
- Add or remove `Md3StackedHighlights`.
- Read phase, ripple alpha, radius progress, state layer alpha, and active factory.
- Effect-token cards summarise the timelines.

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
