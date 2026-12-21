# CupertinoTimerPicker

`CupertinoTimerPicker` is the iOS countdown-duration wheel picker. Create it with `CupertinoTimerPicker::new(mode, initial_duration_secs)`, where `CupertinoTimerPickerMode` selects hours and minutes (`Hm`), minutes and seconds (`Ms`), or hours, minutes, and seconds (`Hms`, the default). The initial duration is in seconds and clamps to `MAX_TIMER_DURATION_SECS` (86,399, or 23:59:59). Builders include `width(dp)`, `height(dp)` (default 216 dp), `fill_parent(bool)`, `alignment(Alignment)` (default `Center`), `background_color`, `item_extent(dp)` (default 32 dp), `change_reporting_behavior(...)`, `minute_interval(n)`, `second_interval(n)`, `enabled(bool)`, and the `state()` getter, followed by `spawn(commands, parent, theme)`. The default width is 342 dp for `Hms` and 320 dp for the two-column modes, with 114 dp column weights and a magnified centered-row type treatment.

Each visible unit is its own snapping wheel—hours range 0–23, minutes and seconds range 0–59—and shows its unit label (`hour`/`hours`, `min.`, `sec.`). Minute and second intervals must be positive divisors of 60; debug builds assert this and release builds fall back to 1. Dragging, flinging, tapping a row, and keyboard stepping all settle on a valid item, and the duration state clamps to the 24-hour ceiling. The picker emits `CupertinoTimerChanged { entity, duration_secs }` on each reportable change and exposes `CupertinoTimerPickerState` for programmatic reads and writes such as `set_duration_secs`, `set_column_index`, `adjust_column`, and `set_enabled`. Every column is an adjustable spin button with unit-specific semantic labels, selection stays synchronized across columns, and reduced-motion settings disable spring overshoot.

The demo shows an `Hms` picker initialized to zero with a `Timer: 0:00:00 (0 s)` readout, plus an `Hm` picker starting at 1 h 1 min (3660 s) with a `Timer: 1:01 (3660 s)` readout and an `Ms` picker starting at 305 s with five-minute and five-second intervals and a `Timer: 5:05 (305 s)` readout (305 s sits on the five-minute/five-second wheel raster, so the displayed wheels and the reported duration agree). The status pill reports `CupertinoTimerChanged` with the formatted duration and raw seconds.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinotimerpicker" title="CupertinoTimerPicker interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinotimerpicker)

## Try it

Drag the `Hms` hour, minute, and second wheels and release to let each settle onto a valid row, then watch the `Timer:` readout and status pill update. Flick a wheel to test momentum, tap a row, or focus a column with Tab and use the keyboard to step selection. Compare the two-column `Hm` picker with the `Ms` picker whose minute and second wheels advance in five-unit steps, and confirm the `Hms` total duration clamps at 23:59:59.

## Minimal example

```rust
use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy_ui_cupertino::components::pickers::{
    CupertinoTimerChanged, CupertinoTimerPicker, CupertinoTimerPickerMode,
};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

fn spawn_timer_picker(commands: &mut Commands, parent: Entity, theme: &CupertinoThemeData) {
    let picker = CupertinoTimerPicker::new(CupertinoTimerPickerMode::Hms, 0)
        .spawn(commands, parent, theme);
    commands.entity(picker).observe(
        |changed: On<CupertinoTimerChanged>| info!("duration {} s", changed.duration_secs),
    );
}
```
