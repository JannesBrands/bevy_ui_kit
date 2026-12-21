# Md3DatePicker

`Md3DatePicker` renders the Material 3 calendar for selecting a single date or a date range, either docked inline or inside a modal dialog. Construct it with `Md3DatePicker::new(Md3DatePickerState::new_single(mode, date))` or `new_range(mode, start, end)`, using `Md3Date::new(year, month, day)` values. `Md3DatePickerMode::Docked` is the inline calendar default, while `Modal`, `ModalInput`, `CalendarOnly`, and `InputOnly` compose the picker into a sibling `Md3Dialog` under the parent. Configure through `.mode(...)`, `.initial_entry_mode(Md3DatePickerEntryMode)`, `.bounds(first, last)`, `.min_date(...)`, `.max_date(...)`, `.today(...)`, `.help_text(...)`, `.show_years(bool)`, `.error_format_text(...)`, `.error_invalid_text(...)`, `.accept_empty_date(bool)`, `.dialog_orientation(...)`, `.selectable_day(...)`, `.selectable_range(...)`, and `.theme_data(Md3DatePickerThemeData)`.

Day cells are focusable buttons; month arrows page the grid, the year button switches to a year grid, and toggleable modal modes expose a header action that switches between calendar and typed input. Typed dates parse compact-first, locale formats, month names, or ISO, with distinct format and invalid-date errors. Choosing a day emits the pending `Md3DateChanged`; confirming with OK emits `Md3DatePicked` with `start` and optional `end`, while Cancel, Escape, or a barrier dismissal restores the last confirmed selection and emits `Md3PickerCancelled`. The demo includes a docked single-date calendar (June 2026 bounds, today 2026-06-17, disabled 2026-06-20), a docked range calendar (June 10 – June 18), and a permanently open modal picker in a preview stage; a status pill reports `Docked single: <date>`, `Docked range: <span>`, `Modal pending: <date>`, `Modal confirmed: <date>` and `Modal cancelled; restored the last confirmed date`, and the `show_date_picker` / `show_date_range_picker` helpers mirror Flutter's modal routes with completion callbacks.

Selection and range fills use semantic primary and container roles, with weekday and month labels and built-in action text driven by the active locale and writing direction. The calendar is clock-free: `.today(...)` is an explicit caller-supplied outline rather than a system date, and bounds are debug-checked at spawn. `selectable_day` and `selectable_range` use plain function pointers without captured state, and range predicates must remain pure.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3datepicker" title="Md3DatePicker interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3datepicker)

## Try it

In the docked single-date calendar, click an enabled day (2026-06-20 is disabled) to see `Docked single: YYYY-MM-DD`, and use the month arrows or header to navigate. In the docked range calendar, pick a start and end day to see `Docked range: ...` and watch the highlighted interval update. In the modal picker (always open in its stage), day taps report `Modal pending: <date>` until you confirm with OK (`Modal confirmed: <date>`) or cancel with Cancel or Escape (`Modal cancelled; restored the last confirmed date`).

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
