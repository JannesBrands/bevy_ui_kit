# Md3LoadingIndicator

`Md3LoadingIndicator` is the Expressive shape-morph loading spinner. Use it while work is in progress.

## Usage

Build the default uncontained form with `Md3LoadingIndicator::uncontained()`. Build the filled form with `Md3LoadingIndicator::contained()`.

Call `.spawn(commands, parent, theme)` to spawn it. Spawning returns the indicator entity. The entity carries `Md3LoadingIndicatorState`.

Use `.inactive()` to spawn it paused. Its `active` state starts as `false`. The morph stays paused until a host flips it.

## Behaviour

- The footprint is a fixed `48 × 48 dp` circle.
- The contained variant fills the circle with `PrimaryContainer`. It paints the centred `28 dp` orb in `OnPrimaryContainer`.
- The uncontained variant keeps the container transparent. It paints the orb in `Primary`.
- The orb is a `298°` arc window around a morphing outline. `Md3ShapeMorphState` drives it. The state cycles through `LOADING_SHAPE_CYCLE`.
- `Md3CommunicationPlugin` advances the morph and rotates the orb each frame.
- Headless-safe fallbacks still paint the frozen baseline arc.
- Under Reduced Motion, the morph settles on its target shape. It shows the characteristic bottom gap. It does not rotate through shapes.
- The indicator carries a progress-bar accessibility role.
- The demo shows contained and uncontained loaders, active and paused examples, and `Pause all` and `Resume all` animation controls.

## Limitations

- There is no builder-level size override. There is no `semanticsLabel` setter on `Md3LoadingIndicator`.
- Customise or wrap the spawned nodes if you need different geometry or labels.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3loadingindicator" title="Md3LoadingIndicator interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3loadingindicator)

## Try it

- Compare the contained loader inside its primary-container circle with the transparent uncontained loader.
- Compare the initially paused specimens with the active ones.
- Press `Pause all` and `Resume all`. Watch the shape-morph animation stop and restart on every indicator.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::communication::Md3LoadingIndicator;

fn spawn_loader(commands: &mut Commands, parent: Entity, theme: &Md3Theme) {
    Md3LoadingIndicator::contained()
        .spawn(commands, parent, theme);
}
```
