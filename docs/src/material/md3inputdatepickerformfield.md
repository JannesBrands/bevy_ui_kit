# Md3InputDatePickerFormField

`Md3InputDatePickerFormField` is the standalone compact date-entry field behind Flutter's `InputDatePickerFormField`. Use it to type and submit one date as text.

## Usage

Construct it with `Md3InputDatePickerFormField::new(label)`. Call `.spawn(commands, parent, theme)` to spawn it.

Spawning creates a wrapper node. The wrapper contains a real `Md3TextFormField`. The inner field carries `Md3InputDateFormFieldState`. That state holds the last parsed `value`, `accept_empty`, and the error overrides.

## Options

| Method | Effect |
| --- | --- |
| `.value(Md3Date)` | Seeds the field with a date. |
| `.accept_empty_date(true)` | Allows an empty submission. |
| `.error_format_text(...)` | Overrides the format failure message. |
| `.error_invalid_text(...)` | Overrides the invalid-date failure message. |

## Behaviour

### Parsing

- Typing and submitting with `Enter` parses the text. It tries compact first. Then it tries locale numeric and month-name formats, and `ISO`.
- Surrounding whitespace is ignored.
- Valid input canonicalizes to the locale's compact date text. It clears the error state. It updates the marker's `value`.
- An empty submission succeeds only when `accept_empty_date(true)` was set. In that case `value` becomes `None`.
- Dates are formatted and parsed against `Md3Theme::locale`.
- The field follows standard text-field theming, focus, caret, and reduced-motion behaviour.

### Validation

- Invalid input ignores the edit. It keeps the last valid value. It latches the error decoration.
- The error uses `error_format_text`, or the localized invalid-date message.
- Validation errors flow through the same `Md3TextFormField` sync path.
- The wrapper autovalidates with `AutovalidateMode::OnUserInteraction`. Typing invalid text shows the localized error before submission as well.

### In the demo

- The `Event date` field is prefilled with `2026-06-15`. It uses custom messages: `Use a valid date, for example 2026-06-15.` and `That date cannot be selected.`
- The empty `Deadline` field accepts an empty date.
- The `Birthday` field is prefilled with `1990-12-25`. It uses the default validation messages.
- Submitting reports `Submitted "<text>"` in the status pill. `Inspect parsed dates` lists the stored values.

## Accessibility

- Validation errors flow through the same `Md3TextFormField` sync path. A new error gets an assertive announcement.

## Limitations

- There are no min/max bounds, calendar popup, or range selection on this standalone field. Use `Md3DatePicker` for constraint-aware or range picking.
- The parsed result lives in the marker component. It is not passed to a callback.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3inputdatepickerformfield" title="Md3InputDatePickerFormField interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3inputdatepickerformfield)

## Try it

- Click a field. Type a valid date such as `2026-06-15`, and press `Enter`. The value normalizes to the locale's compact format. The stored date updates. The status pill reports `Submitted "<text>"`.
- Type unparsable text on `Event date`. See its custom error copy immediately, then correct it.
- Clear and submit `Event date`. See the empty date rejected.
- Clear `Deadline`. See the empty date accepted.
- Use `Inspect parsed dates` to list the stored values.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::selection::Md3InputDatePickerFormField;
use bevy_ui_material::core::events::Md3Date;
use bevy_ui_material::Md3Theme;

fn spawn_date_field(mut commands: Commands, theme: Res<Md3Theme>, parent: Entity) {
    Md3InputDatePickerFormField::new("Start date")
        .value(Md3Date::new(2026, 6, 15))
        .accept_empty_date(false)
        .error_format_text("Use a valid date")
        .spawn(&mut commands, parent, &theme);
}
```
