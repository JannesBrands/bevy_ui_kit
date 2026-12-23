# CupertinoActivityIndicator

`CupertinoActivityIndicator` is an eight-tick radial spinner styled after iOS. Use it to show that work is in progress, either while animating or frozen at a determinate frame.

## Usage

Build an animating spinner with `CupertinoActivityIndicator::new()`. Build a determinate frame with `CupertinoActivityIndicator::partially_revealed(progress)`. Chain options, then call `.spawn(commands, parent, theme)`.

## Options

| Method | Effect |
| --- | --- |
| `CupertinoActivityIndicator::new()` | Fully revealed, animating spinner |
| `CupertinoActivityIndicator::partially_revealed(progress)` | Non-animating determinate frame; `progress` in `0.0..=1.0` reveals `ceil(8 * progress)` ticks |
| `.radius(dp)` | Set the radius; default 10 |
| `.animating(bool)` | Turn animation on or off |
| `.progress(f32)` | Set the progress |
| `.color(CupertinoDynamicColor)` | Set the tick colour |

## Behaviour

- The root entity carries `CupertinoActivityIndicatorState { radius, animating, progress, rotation, color }`. It owns eight `CupertinoActivityTick` children.
- Tick geometry scales with the radius. `rotation` advances one revolution per second through `step_activity_indicators_system`. The ticks are repainted by `sync_activity_indicator_ticks_system`.
- The default tick colour is the light/dark `ACTIVITY_INDICATOR_TICK_COLOR` dynamic colour. It is resolved through the active `CupertinoThemeData`. Dark appearance, a custom `.color(...)`, and independent sizing work without extra setup.
- Under Reduced Motion, rotation freezes on a static frame. Reduced Motion comes from `reduced_motion` on the theme or from `UiMotionConfig`. A muted `TickerMode` stops repainting.

## Accessibility

The widget adds no semantics of its own. Pair it with visible or announced status text when it communicates loading.

## Limitations

The indicator is purely visual and emits no completion event. State changes appear on the next sync pass.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinoactivityindicator" title="CupertinoActivityIndicator interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinoactivityindicator)

## Try it

- Use the **Radius** slider (6–28 dp) and the **Determinate progress** slider (0–100%) to resize the spinner and freeze it at a partially revealed frame.
- Pick **Default**, **System red**, **System green**, or **System blue** in the colour control.
- Press **Toggle Spinning** to resume or pause rotation. Turn on **Reduced motion** to freeze it.
- Watch the status panel for mode, radius, progress, colour, and reduced-motion state.
- Compare the static variants below, including 25%, 50%, and 75% reveals, **Paused**, **Red**, and **Green**.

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
