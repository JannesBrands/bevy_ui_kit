# CupertinoDatePicker

`CupertinoDatePicker` is the multi-column iOS date and time wheel picker. Construct it with `CupertinoDatePicker::new(mode, initial)` using a `CupertinoDatePickerMode` (`Time`, `Date`, `DateAndTime`—the default—or `MonthYear`) and a `CupertinoDateTime`. Chain `.min_date`, `.max_date`, `.use_24h_format(bool)`, `.minute_interval(n)`, `.minimum_year`, `.maximum_year`, `.time_separator(bool)`, `.enabled(bool)`, `.locale(...)`, `.date_order(CupertinoDateOrder)`, `.show_day_of_week(bool)`, `.selectable_day_predicate(closure)`, `.localizations(...)`, `.selection_overlay_builder(...)`, `.today_label(...)`, `.item_extent(dp)`, `.change_reporting_behavior(...)`, `.height(dp)`, `.width(dp)`, `.fill_parent(bool)`, and `.background_color(...)`, then `spawn(commands, parent, theme)`. Sizes default to 320×216 dp with 32 dp rows, 12-hour format with an AM/PM column, `Mdy` date order, and one-minute granularity.

The picker mounts one wheel column per part (`CupertinoDateColumn`: month, day, year, medium date, hour, minute, AM/PM, or separator), each on the same snapping scroll stack as `CupertinoPicker`. Selection is clamped to the optional minimum and maximum; invalid month-end days are repaired when a wheel settles, and predicate-rejected days paint gray and are skipped. Scrolling across the hour wheel's meridiem boundary flips the AM/PM state, while the AM/PM wheel animates its mapping over 300 ms. Locale month and weekday names come from the foundation date formatting, RTL themes mirror column order, and reduced motion snaps settles. Changes emit `CupertinoDateTimeChanged { entity, timestamp_secs }`, and `CupertinoDatePickerState` exposes `set_column_index`, `set_date_time`, `normalize_at_settle`, and `changed_event`. Two documented simplifications apply: the default date order is `Mdy` rather than locale-derived, and numeric columns always use ASCII digits without locale digit substitution.

The demo shows a `Date` mode picker initialized to 2026-06-15 with weekday labels, `Mdy` order, a 150 dp frame, and 2020–2030 bounds, plus a 12-hour `Time` picker with five-minute steps initialized to 2:30 PM and a `MonthYear` picker with years 2020–2030 initialized to 2026-06. Each picker has a formatted readout and the status pill reports `CupertinoDateTimeChanged`.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinodatepicker" title="CupertinoDatePicker interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinodatepicker)

## Try it

Drag the month, day, and year wheels of the `Date` picker and release to let each settle; try changing to a shorter month after scrolling the day high to watch the day clamp and readout update. Try the `Time` picker's hour, minute, and AM/PM columns to see 12-hour formatting and five-minute steps, then scroll the `MonthYear` wheels within 2020–2030 and watch the `Month & year:` readout. Each update refreshes the status pill with `CupertinoDateTimeChanged`.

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
