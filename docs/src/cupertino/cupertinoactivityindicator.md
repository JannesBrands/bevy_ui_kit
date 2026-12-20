# CupertinoActivityIndicator

`CupertinoActivityIndicator` is the eight-tick radial spinner styled after iOS. Build it with `CupertinoActivityIndicator::new()` for a fully revealed, animating spinner or `CupertinoActivityIndicator::partially_revealed(progress)` for a non-animating determinate frame whose `progress` in `0.0..=1.0` reveals `ceil(8 * progress)` ticks. Chain `.radius(dp)` (default 10), `.animating(bool)`, `.progress(f32)`, and `.color(CupertinoDynamicColor)` before calling `.spawn(commands, parent, theme)`. The root entity carries `CupertinoActivityIndicatorState { radius, animating, progress, rotation, color }` and owns eight `CupertinoActivityTick` children; tick geometry scales with the radius while `rotation` advances one revolution per second through `step_activity_indicators_system` and is repainted by `sync_activity_indicator_ticks_system`.

The default tick colour is the light/dark `ACTIVITY_INDICATOR_TICK_COLOR` dynamic colour, resolved through the active `CupertinoThemeData`; dark appearance, custom `.color(...)`, and independent sizing work without extra setup. Under Reduced Motion (`reduced_motion` on the theme or `UiMotionConfig`) rotation freezes on a static frame, and a muted `TickerMode` stops repainting. The widget adds no semantics of its own, so pair it with visible or announced status text when it communicates loading. In the demo, compare spinner sizes, toggle spinning on and off, switch tick colour, and drag the determinate progress slider to freeze a partially revealed frame. Note that the indicator is purely visual and emits no completion event; state changes are reflected on the next sync pass.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinoactivityindicator" title="CupertinoActivityIndicator interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinoactivityindicator)

## Try it

Use the Radius slider (6–28 dp) and the Determinate progress slider (0–100%) to resize the spinner and freeze it at a partially revealed frame. Pick Default, System red, System green, or System blue in the colour control, press Toggle Spinning to resume or pause rotation, and turn on Reduced motion to freeze it; watch the status panel for mode, radius, progress, colour, and reduced-motion state. Compare the static variants below, including 25%, 50%, and 75% reveals, Paused, Red, and Green.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::CupertinoThemeData;
use bevy_ui_cupertino::components::feedback::CupertinoActivityIndicator;

fn spawn_indicators(
    mut commands: Commands,
    parent: Entity,
    theme: &CupertinoThemeData,
) {
    CupertinoActivityIndicator::new()
        .radius(12.0)
        .spawn(&mut commands, parent, theme);

    CupertinoActivityIndicator::partially_revealed(0.6)
        .radius(12.0)
        .spawn(&mut commands, parent, theme);
}
```
