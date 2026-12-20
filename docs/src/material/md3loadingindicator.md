# Md3LoadingIndicator

`Md3LoadingIndicator` is the Expressive shape-morph loading spinner. Build the default uncontained form with `Md3LoadingIndicator::uncontained()` or the filled form with `Md3LoadingIndicator::contained()`. `.inactive()` spawns the state with `active` already `false`, pausing the morph until a host flips it; `spawn(commands, parent, theme)` returns the indicator entity carrying `Md3LoadingIndicatorState`.

The footprint is a fixed 48 × 48 dp circle. The contained variant fills it with `PrimaryContainer` and paints the centred 28 dp orb in `OnPrimaryContainer`; the uncontained variant keeps the container transparent and paints the orb in `Primary`. The orb is a 298° arc window around a morphing outline, driven by `Md3ShapeMorphState` cycling through `LOADING_SHAPE_CYCLE`. `Md3CommunicationPlugin` advances the morph and rotates the orb each frame; headless-safe fallbacks still paint the frozen baseline arc. Under Reduced Motion the morph settles on its target shape with the characteristic bottom gap instead of rotating through shapes. The indicator carries a progress-bar accessibility role; there is no builder-level size override or `semanticsLabel` setter on `Md3LoadingIndicator` — customise or wrap the spawned nodes if you need different geometry or labels.

The demo shows contained and uncontained loaders, active and paused examples, and Pause all / Resume all animation controls.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3loadingindicator" title="Md3LoadingIndicator interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3loadingindicator)

## Try it

Compare the contained loader inside its primary-container circle with the transparent uncontained loader and the initially paused specimens. Press Pause all and Resume all to stop and restart the shape-morph animation across every indicator.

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
