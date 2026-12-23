# CupertinoTimerPicker

`CupertinoTimerPicker` is the iOS countdown-duration wheel picker. Use it when the user sets a length of time as hours, minutes, and seconds.

## Usage

Create the picker with `CupertinoTimerPicker::new(mode, initial_duration_secs)`. Then call `spawn(commands, parent, theme)`.

`CupertinoTimerPickerMode` selects the wheels. `Hm` shows hours and minutes. `Ms` shows minutes and seconds. `Hms` shows hours, minutes, and seconds. `Hms` is the default mode.

The initial duration is in seconds. It clamps to `MAX_TIMER_DURATION_SECS`, which is `86,399` (`23:59:59`).

## Options

| Method | Effect |
|---|---|
| `width(dp)` | Sets the width. Default `342` dp for `Hms`, `320` dp for two-column modes. |
| `height(dp)` | Sets the height. Default `216` dp. |
| `fill_parent(bool)` | Controls filling the parent. |
| `alignment(Alignment)` | Sets the alignment. Default `Center`. |
| `background_color` | Sets the background colour. |
| `item_extent(dp)` | Sets the item extent. Default `32` dp. |
| `change_reporting_behavior(...)` | Sets when changes are reported. |
| `minute_interval(n)` | Sets the minute step. Must be a positive divisor of `60`. |
| `second_interval(n)` | Sets the second step. Must be a positive divisor of `60`. |
| `enabled(bool)` | Enables or disables the picker. |
| `state()` | Getter for the picker state. |

Columns have `114` dp weights. The centered row uses a magnified type treatment.

## Behaviour

### Wheels and intervals

Each visible unit is its own snapping wheel. Hours range `0`–`23`. Minutes and seconds range `0`–`59`. Each wheel shows its unit label: `hour`/`hours`, `min.`, or `sec.`.

Minute and second intervals must be positive divisors of `60`. Debug builds assert this. Release builds fall back to `1`.

### Interaction and events

Dragging, flinging, tapping a row, and keyboard stepping all settle on a valid item. The duration state clamps to the `24`-hour ceiling.

The picker emits `CupertinoTimerChanged { entity, duration_secs }` on each reportable change. Selection stays synchronized across columns. Reduced-motion settings disable spring overshoot.

### State

`CupertinoTimerPickerState` supports programmatic reads and writes. Use `set_duration_secs`, `set_column_index`, `adjust_column`, and `set_enabled`.

### Demo

The demo shows an `Hms` picker at zero, with a `Timer: 0:00:00 (0 s)` readout. An `Hm` picker starts at `1` h `1` min (`3660` s), with a `Timer: 1:01 (3660 s)` readout. An `Ms` picker starts at `305` s, with a `Timer: 5:05 (305 s)` readout.

The `Ms` picker uses five-minute and five-second intervals. `305` s sits on that wheel raster. The displayed wheels and the reported duration agree. The status pill reports `CupertinoTimerChanged` with the formatted duration and raw seconds.

## Accessibility

Every column is an adjustable spin button. Each column has unit-specific semantic labels. Keyboard stepping settles on a valid item.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinotimerpicker" title="CupertinoTimerPicker interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinotimerpicker)

## Try it

- Drag the `Hms` hour, minute, and second wheels. Release to let each settle onto a valid row. Watch the `Timer:` readout and status pill update.
- Flick a wheel to test momentum.
- Tap a row.
- Focus a column with `Tab`. Use the keyboard to step the selection.
- Compare the two-column `Hm` picker with the `Ms` picker. The `Ms` minute and second wheels advance in five-unit steps.
- Confirm the `Hms` total duration clamps at `23:59:59`.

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
