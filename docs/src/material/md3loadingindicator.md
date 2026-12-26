# Md3LoadingIndicator

`Md3LoadingIndicator` is the Material 3 Expressive loading indicator: a filled shape morphing through seven shapes while it rotates. Use it while work is in progress.

## Usage

Build the default uncontained form with `Md3LoadingIndicator::uncontained()`. Build the filled form with `Md3LoadingIndicator::contained()`.

Call `.spawn(commands, parent, theme)` to spawn it. Spawning returns the indicator entity. The entity carries `Md3LoadingIndicatorState`.

Use `.inactive()` to spawn it paused. Its `active` state starts as `false`. The morph stays paused until a host flips it.

## Behaviour

- The footprint is a fixed `48 × 48 dp` circle.
- The contained variant fills the circle with `PrimaryContainer`. It paints the filled shape in `OnPrimaryContainer`.
- The uncontained variant keeps the container transparent. It paints the shape in `Primary`.
- The shape morphs through SoftBurst, Cookie9Sided, Pentagon, Pill, Sunny, Cookie4Sided and Oval, starting a new morph every 650 ms with a spring (damping ratio 0.6, stiffness 200) that overshoots. It keeps rotating clockwise.
- `Md3CommunicationPlugin` advances the morph and rotation clocks each frame.
- Under Reduced Motion, the first shape is painted without morphing or rotating.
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
