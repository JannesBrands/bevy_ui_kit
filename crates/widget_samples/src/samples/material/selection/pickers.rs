//! Material Design 3 date and time picker samples (MD3-S17 through MD3-S19).

use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::prelude::*;
use bevy_ui_material::components::selection::{
    Md3DateChanged, Md3DatePicker, Md3DatePickerMode, Md3DatePickerState,
    Md3InputDateFormFieldState, Md3InputDatePickerFormField, Md3PickerCancelled, Md3TimePicker,
    Md3TimePickerMode,
};
use bevy_ui_material::components::text_inputs::Md3TextFieldState;
use bevy_ui_material::core::events::{
    Activate, Md3Date, Md3DatePicked, Md3TextSubmitted, Md3TimePicked,
};

use super::helpers;
use crate::runtime::SampleContext;

/// Formats a date as a zero-padded `YYYY-MM-DD` string.
fn date_text(date: Md3Date) -> String {
    format!("{:04}-{:02}-{:02}", date.year, date.month, date.day)
}

/// Formats a start date, or a start–end span when an end date is present.
fn date_span(start: Md3Date, end: Option<Md3Date>) -> String {
    end.map_or_else(
        || date_text(start),
        |end| format!("{} – {}", date_text(start), date_text(end)),
    )
}

/// Reports date changes from a picker, marking them as pending when `pending` is true.
fn observe_date_changes(
    cx: &mut SampleContext<'_, '_, '_>,
    picker: Entity,
    status: Entity,
    label: &'static str,
    pending: bool,
) {
    cx.commands.entity(picker).observe(
        move |event: On<Md3DateChanged>, mut texts: Query<&mut Text>| {
            let detail = date_span(event.start, event.end);
            let message = if pending {
                format!("{label} pending: {detail}")
            } else {
                format!("{label}: {detail}")
            };
            helpers::update_status(&mut texts, status, message);
        },
    );
}

/// MD3-S17: docked single and range calendars plus a modal date picker
/// in a clipping preview stage, with pending/confirmed/cancelled events.
pub(super) fn spawn_date_picker(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3DatePicker",
        "Inline docked single and range calendars with bounds, disabled days, and today outline, plus a modal picker with OK/Cancel.",
    );
    let status = helpers::status(
        cx,
        page,
        "Tap a day in a docked calendar, or use OK and Cancel in the modal picker.",
    );
    let theme = cx.md3_theme;

    let docked = helpers::section(cx, page, "Docked pickers");
    let row = helpers::row(cx, docked);

    let cell = helpers::cell(cx, row, 47.0);
    helpers::caption(cx, cell, "Single date (June 20 disabled, today June 17)");
    let single = Md3DatePicker::new(
        Md3DatePickerState::new_single(Md3DatePickerMode::Docked, Md3Date::new(2026, 6, 15))
            .with_bounds(Md3Date::new(2026, 6, 1), Md3Date::new(2026, 6, 30))
            .with_disabled_date(Md3Date::new(2026, 6, 20))
            .with_today(Md3Date::new(2026, 6, 17)),
    )
    .spawn(cx.commands, cell, theme);
    observe_date_changes(cx, single, status, "Docked single", false);

    let cell = helpers::cell(cx, row, 47.0);
    helpers::caption(cx, cell, "Range (June 10 – June 18)");
    let range = Md3DatePicker::new(
        Md3DatePickerState::new_range(
            Md3DatePickerMode::Docked,
            Md3Date::new(2026, 6, 10),
            Some(Md3Date::new(2026, 6, 18)),
        )
        .with_today(Md3Date::new(2026, 6, 17)),
    )
    .spawn(cx.commands, cell, theme);
    observe_date_changes(cx, range, status, "Docked range", false);

    let modal_section = helpers::section(cx, page, "Modal picker");
    helpers::caption(
        cx,
        modal_section,
        "Calendar with OK and Cancel: day taps are pending until confirmed; Cancel restores the previous date.",
    );
    // 520 dp: the 440 dp calendar presentation plus the dialog offset
    // and its OK/Cancel row; a 440 dp stage clipped the actions (B17).
    let stage = helpers::stage(cx, modal_section, 520.0);
    let modal = Md3DatePicker::new(Md3DatePickerState::new_single(
        Md3DatePickerMode::Modal,
        Md3Date::new(2026, 6, 15),
    ))
    .help_text("Select travel date")
    .bounds(Md3Date::new(2026, 6, 1), Md3Date::new(2026, 6, 30))
    .today(Md3Date::new(2026, 6, 17))
    .spawn(cx.commands, stage, theme);
    observe_date_changes(cx, modal, status, "Modal", true);
    cx.commands.entity(modal).observe(
        move |event: On<Md3DatePicked>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!("Modal confirmed: {}", date_span(event.start, event.end)),
            );
        },
    );
    cx.commands.entity(modal).observe(
        move |_: On<Md3PickerCancelled>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                "Modal cancelled; restored the last confirmed date",
            );
        },
    );
}

/// MD3-S18: editable input-date form fields with initial values, optional
/// empty dates, custom error text, and parsed-value inspection.
pub(super) fn spawn_input_date_picker_form_field(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3InputDatePickerFormField",
        "Validated date input form fields with initial dates, optional empty values, custom messages, and Enter-to-submit parsing.",
    );
    let status = helpers::status(
        cx,
        page,
        "Edit a date field and press Enter to submit; invalid text shows the field error.",
    );
    let _ = cx.commands.add_observer(
        move |event: On<Md3TextSubmitted>,
              fields: Query<&Md3InputDateFormFieldState>,
              mut texts: Query<&mut Text>| {
            if fields.get(event.entity).is_err() {
                return;
            }
            helpers::update_status(&mut texts, status, format!("Submitted \"{}\"", event.value));
        },
    );
    let theme = cx.md3_theme;

    let section = helpers::section(cx, page, "Date input fields");
    let row = helpers::row(cx, section);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Initial date with custom messages");
    let _ = Md3InputDatePickerFormField::new("Event date")
        .value(Md3Date::new(2026, 6, 15))
        .error_format_text("Use a valid date, for example 2026-06-15.")
        .error_invalid_text("That date cannot be selected.")
        .spawn(cx.commands, cell, theme);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Optional date (empty accepted)");
    let _ = Md3InputDatePickerFormField::new("Deadline")
        .accept_empty_date(true)
        .error_format_text("Expected a date such as 2026-06-15.")
        .spawn(cx.commands, cell, theme);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Default validation");
    let _ = Md3InputDatePickerFormField::new("Birthday")
        .value(Md3Date::new(1990, 12, 25))
        .spawn(cx.commands, cell, theme);

    let controls = helpers::row(cx, section);
    let inspect = helpers::action_button(cx, controls, "Inspect parsed dates");
    cx.commands.entity(inspect).observe(
        move |_: On<Activate>,
              forms: Query<(&Md3InputDateFormFieldState, &Md3TextFieldState)>,
              mut texts: Query<&mut Text>| {
            let mut entries = Vec::new();
            for (marker, field) in &forms {
                let value = marker.value.map_or_else(|| "none".to_owned(), date_text);
                if field.error_text.is_empty() {
                    entries.push(format!("{value} (valid)"));
                } else {
                    entries.push(format!("{value} (error: {})", field.error_text));
                }
            }
            entries.sort();
            helpers::update_status(
                &mut texts,
                status,
                format!("Parsed dates: {}", entries.join(", ")),
            );
        },
    );
}

/// Pins an input-mode time picker card to its content height. The
/// widget surface keeps a 360 dp minimum height, but the settled input
/// presentation is 256 dp, so inline input cards would show a large
/// empty block under Cancel/OK (audit B24).
fn hug_input_card(cx: &mut SampleContext<'_, '_, '_>, picker: Entity) {
    cx.commands
        .entity(picker)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.min_height = Val::Auto;
        });
}

/// Formats a time as 24-hour or 12-hour text according to `use_24h`.
fn time_text(hour: u8, minute: u8, use_24h: bool) -> String {
    if use_24h {
        format!("{hour:02}:{minute:02}")
    } else {
        let period = if hour >= 12 { "PM" } else { "AM" };
        let hour12 = match hour % 12 {
            0 => 12,
            value => value,
        };
        format!("{hour12:02}:{minute:02} {period}")
    }
}

/// Reports confirmed and cancelled times from a time picker in the status pill.
fn observe_time_picker(
    cx: &mut SampleContext<'_, '_, '_>,
    picker: Entity,
    status: Entity,
    label: &'static str,
    use_24h: bool,
) {
    cx.commands.entity(picker).observe(
        move |event: On<Md3TimePicked>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "{label} picked {}",
                    time_text(event.hour, event.minute, use_24h)
                ),
            );
        },
    );
    cx.commands.entity(picker).observe(
        move |_: On<Md3PickerCancelled>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!("{label} cancelled; restored the last confirmed time"),
            );
        },
    );
}

/// MD3-S19: inline dial, 24-hour dial, and input time pickers plus a
/// disabled state, with dial and field input and OK/Cancel events.
pub(super) fn spawn_time_picker(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3TimePicker",
        "Inline 12-hour and 24-hour dial pickers, an input-mode picker, and a disabled picker with OK and Cancel actions.",
    );
    let status = helpers::status(
        cx,
        page,
        "Pick a time on a dial or in the input fields, then press OK; Cancel restores the last confirmed time.",
    );
    let theme = cx.md3_theme;

    let dials = helpers::section(cx, page, "Dial pickers");
    let row = helpers::row(cx, dials);

    let cell = helpers::cell(cx, row, 47.0);
    helpers::caption(cx, cell, "12-hour dial (10:30 AM)");
    let dial = Md3TimePicker::new(10, 30, false)
        .mode(Md3TimePickerMode::Dial)
        .help_text("Select alarm time")
        .spawn(cx.commands, cell, theme);
    observe_time_picker(cx, dial, status, "12-hour dial", false);

    let cell = helpers::cell(cx, row, 47.0);
    helpers::caption(cx, cell, "24-hour dial (14:45)");
    let dial24 = Md3TimePicker::new(14, 45, true)
        .mode(Md3TimePickerMode::Dial)
        .help_text("Select departure time")
        .spawn(cx.commands, cell, theme);
    observe_time_picker(cx, dial24, status, "24-hour dial", true);

    let inputs = helpers::section(cx, page, "Input and states");
    let row = helpers::row(cx, inputs);

    let cell = helpers::cell(cx, row, 47.0);
    helpers::caption(cx, cell, "Input mode (9:15 AM)");
    let input = Md3TimePicker::new(9, 15, false)
        .mode(Md3TimePickerMode::Input)
        .help_text("Type a time or adjust with arrow keys")
        .spawn(cx.commands, cell, theme);
    hug_input_card(cx, input);
    observe_time_picker(cx, input, status, "Input picker", false);

    let cell = helpers::cell(cx, row, 47.0);
    helpers::caption(cx, cell, "Disabled (07:00, 24-hour)");
    let disabled_input = Md3TimePicker::new(7, 0, true)
        .mode(Md3TimePickerMode::Input)
        .disabled()
        .spawn(cx.commands, cell, theme);
    hug_input_card(cx, disabled_input);

    helpers::caption(
        cx,
        inputs,
        "Dial pickers toggle to text entry from the header; disabled controls ignore all input.",
    );
}
