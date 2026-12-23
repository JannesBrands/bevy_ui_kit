# CupertinoLinearActivityIndicator

`CupertinoLinearActivityIndicator` is a custom iOS-style determinate progress bar.

Use it when you know how much work is done. It paints a rounded `SYSTEM_FILL` track across the full width of its parent. It fills the active blue (`ACTIVE_BLUE`) bar to `progress` of the track.

## Usage

Build it with `CupertinoLinearActivityIndicator::new(progress)`. `progress` is in `0.0..=1.0`.

Call `.spawn(commands, parent, theme)` to spawn it.

The root carries `CupertinoLinearActivityIndicatorState { progress, height_dp, color }`.

It spawns two children:

- `CupertinoLinearActivityIndicatorTrack`
- `CupertinoLinearActivityIndicatorBar`

Each child is marked with its owner entity. This makes custom styling or tests straightforward.

`sync_cupertino_linear_activity_indicators_system` repaints size, radius, and colours from changed state.

## Options

| Method | Effect |
| --- | --- |
| `.progress(f32)` | Set progress. Clamped for painting. |
| `.height(dp)` | Set height. Default is `4.5`. |
| `.color(CupertinoDynamicColor)` | Set the bar colour. |

## Behaviour

- Determinate only. There is no built-in indeterminate loop.
- Your host drives progress over time or from real work.
- Values are clamped for painting.
- Radius always follows half the height. Custom heights stay pill-shaped.
- Default colours resolve through the active `CupertinoThemeData` dynamic color map. Light and dark appearances work without extra wiring.
- Reduced motion is not a factor for static progress updates. It matters only if your host animates them.

## Accessibility

The widget provides no accessibility role or value text.

Pair it with a label. Expose progress through your own semantics.

## Limitations

- No indeterminate mode. You must drive `progress` yourself.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinolinearactivityindicator" title="CupertinoLinearActivityIndicator interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinolinearactivityindicator)

## Try it

- Press `Play` / `Pause` or drag the `Progress` and `Speed` sliders (`0.05–1.0` per second) to drive the animated loader.
- Dragging `Progress` pauses the animation.
- Choose `2 dp`, `4.5 dp`, `8 dp`, or `12 dp` under `Bar height`. Choose `Active blue`, `System green`, `System orange`, or `System red` under `Progress colour`.
- Read progress, speed, run state, height, and colour in the status panel.
- Below, compare the `0%`, `25%`, `60%`, and `100%` determinate presets and the mixed height/colour samples.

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
