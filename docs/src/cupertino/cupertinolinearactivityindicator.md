# CupertinoLinearActivityIndicator

`CupertinoLinearActivityIndicator` is a custom iOS-style determinate progress bar. It paints a rounded `SYSTEM_FILL` track across the full width of its parent and fills the active blue (`ACTIVE_BLUE`) bar to `progress` of the track. Build it with `CupertinoLinearActivityIndicator::new(progress)` where progress is in `0.0..=1.0`, then chain `.progress(f32)`, `.height(dp)` (default 4.5), `.color(CupertinoDynamicColor)`, and call `.spawn(commands, parent, theme)`. The root carries `CupertinoLinearActivityIndicatorState { progress, height_dp, color }` and spawns `CupertinoLinearActivityIndicatorTrack` and `CupertinoLinearActivityIndicatorBar` children whose size, radius, and colours are repainted from changed state by `sync_cupertino_linear_activity_indicators_system`.

The bar is determinate only: there is no built-in indeterminate loop, so the host drives progress over time or from real work. Values are clamped for painting, and the radius always follows half the height so custom heights stay pill-shaped. The default colors resolve through the active `CupertinoThemeData` dynamic color map, letting light/dark appearances work without extra wiring; reduced motion is not a factor for static progress updates unless your host animates them. The widget provides no accessibility role or value text, so pair it with a label and expose progress through your own semantics. In the demo, adjust the Progress and Speed sliders, toggle Play / Pause, and compare custom heights and colours. The track and bar are marked with their owner entity, which makes custom styling or tests straightforward.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinolinearactivityindicator" title="CupertinoLinearActivityIndicator interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinolinearactivityindicator)

## Try it

Press Play / Pause or drag the Progress and Speed sliders (0.05–1.0 per second) to drive the animated loader; dragging Progress pauses the animation. Choose 2 dp, 4.5 dp, 8 dp, or 12 dp under Bar height and Active blue, System green, System orange, or System red under Progress colour, and read progress, speed, run state, height, and colour in the status panel. Below, compare the 0%, 25%, 60%, and 100% determinate presets and the mixed height/colour samples.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::CupertinoThemeData;
use bevy_ui_cupertino::components::feedback::CupertinoLinearActivityIndicator;

fn spawn_linear_progress(
    mut commands: Commands,
    parent: Entity,
    theme: &CupertinoThemeData,
) {
    let root = CupertinoLinearActivityIndicator::new(0.4)
        .height(6.0)
        .spawn(&mut commands, parent, theme);

    commands
        .entity(root)
        .entry::<bevy_ui_cupertino::CupertinoLinearActivityIndicatorState>()
        .and_modify(|state| state.progress = 0.75);
}
```
