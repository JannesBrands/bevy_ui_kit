# CupertinoDatePicker

`CupertinoDatePicker` is a multi-column iOS date and time wheel picker. Use it to let the user pick a date, a time, or both by scrolling wheel columns.

## Usage

Construct a picker with `CupertinoDatePicker::new(mode, initial)`. `mode` is a `CupertinoDatePickerMode`: `Time`, `Date`, `DateAndTime`, or `MonthYear`. `DateAndTime` is the default mode. `initial` is a `CupertinoDateTime`. Chain options, then call `spawn(commands, parent, theme)`.

Sizes default to 320×216 dp with 32 dp rows. The format defaults to 12-hour with an AM/PM column, `Mdy` date order, and one-minute granularity.

## Options

| Method | Effect |
| --- | --- |
| `min_date` | Set the minimum date |
| `max_date` | Set the maximum date |
| `use_24h_format(bool)` | Use 24-hour format |
| `minute_interval(n)` | Set the minute interval |
| `minimum_year` | Set the minimum year |
| `maximum_year` | Set the maximum year |
| `time_separator(bool)` | Show the time separator |
| `enabled(bool)` | Enable or disable the picker |
| `locale(...)` | Set the locale |
| `date_order(CupertinoDateOrder)` | Set the date order |
| `show_day_of_week(bool)` | Show the day of week |
| `selectable_day_predicate(closure)` | Predicate for selectable days; rejected days paint gray and are skipped |
| `localizations(...)` | Set the localizations |
| `selection_overlay_builder(...)` | Set the selection overlay builder |
| `today_label(...)` | Set the today label |
| `item_extent(dp)` | Set the item extent |
| `change_reporting_behavior(...)` | Set the change reporting behaviour |
| `height(dp)` | Set the height |
| `width(dp)` | Set the width |
| `fill_parent(bool)` | Fill the parent |
| `background_color(...)` | Set the background colour |

## Behaviour

- The picker mounts one wheel column per part. Each column is a `CupertinoDateColumn`: month, day, year, medium date, hour, minute, AM/PM, or separator. Each column uses the same snapping scroll stack as `CupertinoPicker`.
- Selection is clamped to the optional minimum and maximum. Invalid month-end days are repaired when a wheel settles.
- Scrolling across the hour wheel's meridiem boundary flips the AM/PM state. The AM/PM wheel animates its mapping over 300 ms.
- Locale month and weekday names come from the foundation date formatting. RTL themes mirror column order. Reduced motion snaps settles.
- Changes emit `CupertinoDateTimeChanged { entity, timestamp_secs }`. `CupertinoDatePickerState` exposes `set_column_index`, `set_date_time`, `normalize_at_settle`, and `changed_event`.

## Limitations

- The default date order is `Mdy` rather than locale-derived.
- Numeric columns always use ASCII digits. There is no locale digit substitution.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinodatepicker" title="CupertinoDatePicker interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinodatepicker)

## Try it

- Drag the month, day, and year wheels of the `Date` picker (initialised to 2026-06-15, with weekday labels, `Mdy` order, a 150 dp frame, and 2020–2030 bounds) and release to let each settle.
- Change to a shorter month after scrolling the day high. Watch the day clamp and the readout update.
- Try the `Time` picker's hour, minute, and AM/PM columns (12-hour, five-minute steps, initialised to 2:30 PM) to see its formatting.
- Scroll the `MonthYear` wheels (initialised to 2026-06, years 2020–2030). Watch the `Month & year:` readout.
- Each update refreshes the status pill with `CupertinoDateTimeChanged`.

## Minimal example

```rust
use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy_ui_cupertino::components::pickers::{
    CupertinoDatePicker, CupertinoDatePickerMode, CupertinoDateTime,
    CupertinoDateTimeChanged,
};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

fn spawn_date_picker(commands: &mut Commands, parent: Entity, theme: &CupertinoThemeData) {
    let picker = CupertinoDatePicker::new(
        CupertinoDatePickerMode::Date,
        CupertinoDateTime::new(2026, 6, 15, 0, 0, 0),
    )
    .height(150.0)
    .spawn(commands, parent, theme);
    commands.entity(picker).observe(
        |changed: On<CupertinoDateTimeChanged>| info!("timestamp {}", changed.timestamp_secs),
    );
}
```
