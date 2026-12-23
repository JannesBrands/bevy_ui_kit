# Md3TimePicker

`Md3TimePicker` is the Material 3 time selector. It offers dial and text-input presentations. Use it to pick an hour and minute.

## Usage

Create it with `Md3TimePicker::new(hour, minute, use_24h)`. The hour is stored in 24-hour form, even on a 12-hour clock.

Call `.spawn(commands, parent, theme)`. It returns the picker entity, which carries `Md3TimePickerState`. With `.modal(true)`, the surface is wrapped in an `Md3Dialog` under the parent.

## Options

| Method | Effect |
| --- | --- |
| `.mode(Md3TimePickerMode::Dial)` | Pick the presentation. `Dial` is the default. |
| `.hour_format(Option<Md3HourFormat>)` | Set the hour cycle, or derive it. See limitations. |
| `.orientation(Md3TimePickerOrientation)` | Set the layout orientation. |
| `.empty_initial_time(...)` | Start with no time selected. |
| `.modal(bool)` | Wrap the picker in a dialog. |
| `.landscape_dial()` | Use the landscape dial layout. See limitations. |
| `.help_text(...)` | Set the help text. |
| `.cancel_text(...)` | Set the cancel button text. |
| `.confirm_text(...)` | Set the confirm button text. |
| `.disabled()` | Disable the picker. |
| `.theme_data(Md3TimePickerThemeData)` | Apply picker theme data. |

Modes are `Dial`, `Input`, `DialOnly`, `InputOnly`, and the deprecated `Scroll` alias. `Dial` and `Input` are toggleable. `DialOnly` has no input toggle. `InputOnly` has no dial toggle.

## Behaviour

### Dial

Clicking or dragging on the clock face picks the hour. It then advances to the minute ring. Clicking the `HH` or `MM` headline switches rings. Clicking the AM/PM badge flips the day period. Minute markers step in five-minute increments.

In toggleable `Dial` and `Input` modes, a header switch swaps between the clock face and editable hour/minute fields.

### Events

Confirming emits `Md3TimePicked` with 24-hour `hour` and `minute`. Cancel, `Escape`, or a barrier dismissal restores the confirmed values. It emits `Md3PickerCancelled`.

Colours and surface shape follow the picker theme and semantic roles. Labels are localized from `Md3Theme::locale`. Dial hand and container animations snap under `Md3Theme::reduced_motion`.

The demo shows a 12-hour dial picker (**Alarm**, `10:30`), a 24-hour dial picker (**Departure**, `14:45`), an input-mode picker (`9:15 AM`), and a disabled input-mode picker (`07:00`, 24-hour). Confirming reports `<picker> picked HH:MM` in the status pill. Cancelling reports `<picker> cancelled; restored the last confirmed time`.

## Limitations

- `.hour_format(None)` derives the hour cycle from a documented language/region heuristic. It does not use full ICU data. `.new(..., use_24h)` sets an explicit preference instead.
- The landscape layout is content-only by design. Combine `.landscape_dial()` with `.modal(true)`, or host it in your own dialog surface.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3timepicker" title="Md3TimePicker interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3timepicker)

## Try it

1. In the 12-hour dial picker (**Alarm**, `10:30 AM`), click or drag around the clock face to pick an hour and minute.
2. Use the headline to switch between the hour and minute rings. Toggle the AM/PM badge.
3. Press **OK** to report `12-hour dial picked HH:MM`, or **Cancel** to report the cancellation.
4. In the 24-hour dial picker (**Departure**, `14:45`), pick a time the same way.
5. In the input-mode picker (`9:15 AM`), type hour and minute values and submit, or cancel.
6. Check that the disabled `07:00` picker ignores all input.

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
