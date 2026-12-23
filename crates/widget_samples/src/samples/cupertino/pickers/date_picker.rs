//! `CUP-P02`: CupertinoDatePicker (`cupertino-cupertinodatepicker`).

use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoColors, CupertinoDatePicker, CupertinoDatePickerMode, CupertinoDateTime,
    CupertinoDateTimeChanged,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    spawn_caption, spawn_card, spawn_node, spawn_row, spawn_stage, spawn_text, spawn_text_weighted,
    status_pill, update_status,
};

/// Selects which fields of the current value a readout line shows.
#[derive(Clone, Copy)]
enum DateDisplay {
    Date,
    Time12,
    MonthYear,
}

/// Links a date picker to the readout and status texts updated on each change.
#[derive(Component)]
struct DateReadout {
    display: DateDisplay,
    readout: Entity,
    status: Entity,
}

/// Formats `date` as a readout line according to the chosen display kind.
fn format_display(display: DateDisplay, date: CupertinoDateTime) -> String {
    match display {
        DateDisplay::Date => format!(
            "Date: {:04}-{:02}-{:02} · {}",
            date.year,
            date.month,
            date.day,
            date.medium_date_label()
        ),
        DateDisplay::Time12 => {
            let period = if date.hour >= 12 { "PM" } else { "AM" };
            let hour12 = match date.hour % 12 {
                0 => 12,
                value => value,
            };
            format!("Time: {hour12}:{:02} {period}", date.minute)
        }
        DateDisplay::MonthYear => format!("Month & year: {:04}-{:02}", date.year, date.month),
    }
}

/// Updates the readout and status texts when a date picker reports a new value.
fn on_date_changed(
    changed: On<CupertinoDateTimeChanged>,
    infos: Query<&DateReadout>,
    mut texts: Query<&mut Text>,
) {
    let Ok(info) = infos.get(changed.entity) else {
        return;
    };
    let date = CupertinoDateTime::from_unix_secs(changed.timestamp_secs);
    let message = format_display(info.display, date);
    update_status(&mut texts, info.readout, message.clone());
    update_status(
        &mut texts,
        info.status,
        format!("CupertinoDateTimeChanged: {message}"),
    );
}

/// Builds the sample page with date, time, and month-year picker variants.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoDatePicker",
        "iOS date and time wheels across Date, Time, and MonthYear modes with bounds, 12-hour formatting, intervals, and live events.",
    );
    let theme = cx.cupertino_theme;
    let status = status_pill(
        cx,
        page,
        "Scroll any date or time column; CupertinoDateTimeChanged reports timestamp_secs.",
    );

    let date_card = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        date_card,
        "Date mode · 2026-06-15",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        date_card,
        "Mdy order, weekday labels, bounds 2020-2030; day clamps to the month's last day.",
    );
    let stage = spawn_stage(cx, date_card, Val::Percent(100.0), 150.0);
    let date_picker = CupertinoDatePicker::new(
        CupertinoDatePickerMode::Date,
        CupertinoDateTime::new(2026, 6, 15, 0, 0, 0),
    )
    .height(150.0)
    .show_day_of_week(true)
    .min_date(CupertinoDateTime::new(2020, 1, 1, 0, 0, 0))
    .max_date(CupertinoDateTime::new(2030, 12, 31, 23, 59, 0))
    .spawn(cx.commands, stage, theme);
    let readout = spawn_text(
        cx,
        date_card,
        "Date: 2026-06-15 · Mon, Jun 15",
        13.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    cx.commands
        .entity(date_picker)
        .insert(DateReadout {
            display: DateDisplay::Date,
            readout,
            status,
        })
        .observe(on_date_changed);

    let variants = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        variants,
        "Time and MonthYear modes",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let row = spawn_row(cx, variants, 24.0);

    let time_cell = spawn_node(
        cx,
        row,
        Node {
            width: Val::Percent(47.0),
            min_width: Val::Px(180.0),
            max_width: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(4.0),
            ..default()
        },
    );
    spawn_caption(cx, time_cell, "Time · 12-hour · 5-minute steps");
    let stage = spawn_stage(cx, time_cell, Val::Percent(100.0), 140.0);
    let time_picker = CupertinoDatePicker::new(
        CupertinoDatePickerMode::Time,
        CupertinoDateTime::new(2026, 6, 15, 14, 30, 0),
    )
    .height(140.0)
    .use_24h_format(false)
    .minute_interval(5)
    .time_separator(true)
    .spawn(cx.commands, stage, theme);
    let readout = spawn_text(
        cx,
        time_cell,
        "Time: 2:30 PM",
        13.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    cx.commands
        .entity(time_picker)
        .insert(DateReadout {
            display: DateDisplay::Time12,
            readout,
            status,
        })
        .observe(on_date_changed);

    let month_cell = spawn_node(
        cx,
        row,
        Node {
            width: Val::Percent(47.0),
            min_width: Val::Px(160.0),
            max_width: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(4.0),
            ..default()
        },
    );
    spawn_caption(cx, month_cell, "MonthYear · years 2020-2030");
    let stage = spawn_stage(cx, month_cell, Val::Percent(100.0), 140.0);
    let month_picker = CupertinoDatePicker::new(
        CupertinoDatePickerMode::MonthYear,
        CupertinoDateTime::new(2026, 6, 1, 0, 0, 0),
    )
    .height(140.0)
    .minimum_year(2020)
    .maximum_year(2030)
    .spawn(cx.commands, stage, theme);
    let readout = spawn_text(
        cx,
        month_cell,
        "Month & year: 2026-06",
        13.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    cx.commands
        .entity(month_picker)
        .insert(DateReadout {
            display: DateDisplay::MonthYear,
            readout,
            status,
        })
        .observe(on_date_changed);

    spawn_caption(
        cx,
        variants,
        "Each column is an independently snapping wheel; CupertinoDateTimeChanged carries the normalized timestamp_secs. DateAndTime mode combines the medium date column with time columns, and builder options cover date order, locale, 12/24-hour format, intervals, predicates, and enabled state.",
    );
}
