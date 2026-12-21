# Md3TimePicker

`Md3TimePicker` is the Material 3 time selector with dial and text-input presentations. Create it with `Md3TimePicker::new(hour, minute, use_24h)`, storing the hour in 24-hour form even when displaying a 12-hour clock. Configure it through `.mode(Md3TimePickerMode)` — `Dial` (default), `Input`, `DialOnly`, `InputOnly`, or the deprecated `Scroll` alias — `.hour_format(Option<Md3HourFormat>)`, `.orientation(Md3TimePickerOrientation)`, `.empty_initial_time(...)`, `.modal(bool)`, `.landscape_dial()`, `.help_text(...)`, `.cancel_text(...)`, `.confirm_text(...)`, `.disabled()`, and `.theme_data(Md3TimePickerThemeData)`. `.spawn(commands, parent, theme)` returns the picker entity carrying `Md3TimePickerState`; `.modal(true)` wraps the surface in an `Md3Dialog` under the parent.

In dial mode, clicking or dragging on the clock face picks the hour and advances to the minute ring, clicking the `HH` or `MM` headline switches rings, and clicking the AM/PM badge flips the day period; minute markers step in five-minute increments. Toggleable `Dial` and `Input` modes offer a header switch between the clock face and editable hour/minute fields. Confirming emits `Md3TimePicked` with 24-hour `hour` and `minute`, while Cancel, Escape, or a barrier dismissal restores the confirmed values and emits `Md3PickerCancelled`. The demo shows a 12-hour dial picker (Alarm, 10:30), a 24-hour dial picker (Departure, 14:45), an input-mode picker (9:15 AM), and a disabled input-mode picker (07:00, 24-hour); confirming reports `<picker> picked HH:MM` in the status pill and cancelling reports `<picker> cancelled; restored the last confirmed time`.

Colours and surface shape follow the picker theme and semantic roles, labels are localized from `Md3Theme::locale`, and dial hand and container animations snap under `Md3Theme::reduced_motion`. When `.hour_format(None)` is passed, the hour cycle is derived from a documented language/region heuristic rather than full ICU data, while `.new(..., use_24h)` sets an explicit preference. The landscape layout is content-only by design: combine `.landscape_dial()` with `.modal(true)` or host it in your own dialog surface.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3timepicker" title="Md3TimePicker interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3timepicker)

## Try it

In the 12-hour dial picker (Alarm, 10:30 AM), click or drag around the clock face to pick an hour and minute, use the headline to switch between the hour and minute rings, and toggle the AM/PM badge; press OK to report `12-hour dial picked HH:MM` or Cancel to report the cancellation. In the 24-hour dial picker (Departure, 14:45), pick a time the same way. In the input-mode picker (9:15 AM), type hour and minute values and submit, or cancel; the disabled 07:00 picker ignores all input.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::selection::{Md3TimePicker, Md3TimePickerMode};
use bevy_ui_material::Md3Theme;

fn spawn_time_picker(mut commands: Commands, theme: Res<Md3Theme>, parent: Entity) {
    Md3TimePicker::new(10, 30, false)
        .mode(Md3TimePickerMode::Dial)
        .help_text("Start time")
        .spawn(&mut commands, parent, &theme);

    Md3TimePicker::new(14, 45, true)
        .mode(Md3TimePickerMode::Input)
        .spawn(&mut commands, parent, &theme);
}
```
