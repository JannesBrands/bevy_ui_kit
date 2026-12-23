# Md3DatePicker

`Md3DatePicker` renders the Material 3 calendar for selecting a single date or a date range. Use it docked inline, or inside a modal dialog.

## Usage

For a single date, construct the picker with `Md3DatePicker::new(Md3DatePickerState::new_single(mode, date))`. For a range, use `Md3DatePicker::new(Md3DatePickerState::new_range(mode, start, end))`.

Date values use `Md3Date::new(year, month, day)`. `Md3DatePickerMode::Docked` is the inline calendar default.

The modes `Modal`, `ModalInput`, `CalendarOnly`, and `InputOnly` compose the picker into a sibling `Md3Dialog`. The dialog sits under the parent.

## Options

| Method | Effect |
| --- | --- |
| `.mode(...)` | Sets the picker mode. `Md3DatePickerMode::Docked` is the inline default. |
| `.initial_entry_mode(Md3DatePickerEntryMode)` | Sets the initial entry mode. |
| `.bounds(first, last)` | Sets the first and last bounds. |
| `.min_date(...)` | Sets the minimum date. |
| `.max_date(...)` | Sets the maximum date. |
| `.today(...)` | Sets the caller-supplied today outline. |
| `.help_text(...)` | Sets the help text. |
| `.show_years(bool)` | Sets whether years show. |
| `.error_format_text(...)` | Sets the format error text. |
| `.error_invalid_text(...)` | Sets the invalid-date error text. |
| `.accept_empty_date(bool)` | Sets whether an empty date is accepted. |
| `.dialog_orientation(...)` | Sets the dialog orientation. |
| `.selectable_day(...)` | Sets the selectable-day function pointer. |
| `.selectable_range(...)` | Sets the selectable-range function pointer. |
| `.theme_data(Md3DatePickerThemeData)` | Overrides the picker theme. |

## Behaviour

### Navigation and input

- Day cells are focusable buttons.
- Month arrows page the grid.
- The year button switches to a year grid.
- Toggleable modal modes expose a header action. It switches between calendar and typed input.
- Typed dates parse as compact-first, locale formats, month names, or ISO.
- Format errors and invalid-date errors are distinct.

### Events and confirmation

- Choosing a day emits the pending `Md3DateChanged`.
- Confirming with `OK` emits `Md3DatePicked` with `start` and optional `end`.
- `Cancel`, `Escape`, or a barrier dismissal restores the last confirmed selection. It emits `Md3PickerCancelled`.

### Appearance and locale

- Selection and range fills use semantic `primary` and container roles.
- Weekday and month labels are driven by the active locale and writing direction. Built-in action text uses the same inputs.
- The calendar is clock-free. `.today(...)` is an explicit caller-supplied outline, not a system date.
- The demo has a docked single-date calendar. Bounds are June 2026, today is `2026-06-17`, and `2026-06-20` is disabled.
- The demo has a docked range calendar from June 10 to June 18.
- The demo has a permanently open modal picker in a preview stage.
- The demo status pill reports `Docked single: <date>`, `Docked range: <span>`, `Modal pending: <date>`, `Modal confirmed: <date>`, and `Modal cancelled; restored the last confirmed date`.
- The `show_date_picker` and `show_date_range_picker` helpers mirror the modal routes in Flutter. They take completion callbacks.

## Limitations

- Bounds are debug-checked at spawn.
- `.selectable_day(...)` and `.selectable_range(...)` use plain function pointers without captured state.
- Range predicates must remain pure.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3datepicker" title="Md3DatePicker interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3datepicker)

## Try it

- In the docked single-date calendar, click an enabled day. The date `2026-06-20` is disabled. See `Docked single: YYYY-MM-DD`. Use the month arrows or header to navigate.
- In the docked range calendar, pick a start and end day. See `Docked range: ...`. Watch the highlighted interval update.
- In the modal picker, which is always open in its stage, day taps report `Modal pending: <date>`. Confirm with `OK` for `Modal confirmed: <date>`. Or cancel with `Cancel` or `Escape` for `Modal cancelled; restored the last confirmed date`.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::selection::{
    Md3DatePicker, Md3DatePickerMode, Md3DatePickerState,
};
use bevy_ui_material::core::events::Md3Date;
use bevy_ui_material::Md3Theme;

fn spawn_date_picker(mut commands: Commands, theme: Res<Md3Theme>, parent: Entity) {
    let state = Md3DatePickerState::new_single(
        Md3DatePickerMode::Docked,
        Md3Date::new(2026, 6, 15),
    )
    .with_bounds(Md3Date::new(2026, 1, 1), Md3Date::new(2026, 12, 31));

    Md3DatePicker::new(state)
        .today(Md3Date::new(2026, 6, 17))
        .spawn(&mut commands, parent, &theme);
}
```
