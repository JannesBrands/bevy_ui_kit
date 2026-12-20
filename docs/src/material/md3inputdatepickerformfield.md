# Md3InputDatePickerFormField

`Md3InputDatePickerFormField` is the standalone compact date-entry field behind Flutter's `InputDatePickerFormField`. Construct it with `Md3InputDatePickerFormField::new(label)`, optionally seed it with `.value(Md3Date)`, allow an empty submission with `.accept_empty_date(true)`, and override failure messages using `.error_format_text(...)` or `.error_invalid_text(...)`. Calling `.spawn(commands, parent, theme)` creates a wrapper node containing a real `Md3TextFormField`; the inner field carries `Md3InputDateFormFieldState` with the last parsed `value`, `accept_empty`, and error overrides. The demo shows a prefilled Start date field that rejects empty input, an empty optional End date field that accepts an empty date, and a prefilled Review date field with custom format and invalid-date error copy; a status pill reports submitted text.

Typing and submitting (Enter) parses compact-first, then locale numeric and month-name formats and ISO, ignoring surrounding whitespace. Valid input canonicalizes to the locale's compact date text, clears the error state, and updates the marker's `value`; invalid input ignores the edit, keeps the last valid value, and latches the error decoration using `error_format_text` or the localized invalid-date message. An empty submission succeeds only when `accept_empty_date(true)` was set, in which case `value` becomes `None`. Validation errors flow through the same `Md3TextFormField` sync path, including assertive announcements when a new error appears.

Internally the wrapper autovalidates with `AutovalidateMode::OnUserInteraction`, so typing invalid text shows the localized error before submission as well. Dates are formatted and parsed against `Md3Theme::locale`, and the field follows standard text-field theming, focus, caret, and reduced-motion behavior. There are no min/max bounds, calendar popup, or range selection on this standalone field — use `Md3DatePicker` for constraint-aware or range picking — and the parsed result lives in the marker component rather than being passed to a callback.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3inputdatepickerformfield" title="Md3InputDatePickerFormField interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3inputdatepickerformfield)

## Try it

Click a field, type a valid date such as 2026-06-15, and press Enter; the value normalizes to the locale's compact format, the stored date updates, and the status pill reports `Submitted date text: "..."`. Type unparsable text to see the field error immediately (or the custom copy on Review date), then correct it. Clear and submit Start date to see the empty date rejected, and clear End date to see it accepted.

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
