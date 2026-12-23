//! `CUP-P03`: CupertinoTimerPicker (`cupertino-cupertinotimerpicker`).

use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoColors, CupertinoTimerChanged, CupertinoTimerPicker, CupertinoTimerPickerMode,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    spawn_caption, spawn_card, spawn_node, spawn_row, spawn_stage, spawn_text, spawn_text_weighted,
    status_pill, update_status,
};

/// Selects which time fields a readout line shows for a timer value.
#[derive(Clone, Copy)]
enum TimerDisplay {
    Hms,
    Hm,
    Ms,
}

/// Links a timer picker to the readout and status texts updated on each change.
#[derive(Component)]
struct TimerReadout {
    display: TimerDisplay,
    readout: Entity,
    status: Entity,
}

/// Formats a duration in seconds as a readout line for the chosen display kind.
fn format_duration(display: TimerDisplay, total_secs: u32) -> String {
    let hours = total_secs / 3_600;
    let minutes = (total_secs / 60) % 60;
    let seconds = total_secs % 60;
    match display {
        TimerDisplay::Hms => format!("Timer: {hours}:{minutes:02}:{seconds:02}"),
        TimerDisplay::Hm => format!("Timer: {hours}:{minutes:02}"),
        TimerDisplay::Ms => format!("Timer: {minutes}:{seconds:02}"),
    }
}

/// Updates the readout and status texts when a timer picker reports a new duration.
fn on_timer_changed(
    changed: On<CupertinoTimerChanged>,
    infos: Query<&TimerReadout>,
    mut texts: Query<&mut Text>,
) {
    let Ok(info) = infos.get(changed.entity) else {
        return;
    };
    let display = format_duration(info.display, changed.duration_secs);
    update_status(
        &mut texts,
        info.readout,
        format!("{display} ({} s)", changed.duration_secs),
    );
    update_status(
        &mut texts,
        info.status,
        format!(
            "CupertinoTimerChanged: {display} ({} s)",
            changed.duration_secs
        ),
    );
}

/// Builds the sample page with hours-minutes-seconds and two-column timer variants.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoTimerPicker",
        "iOS countdown wheels in Hms, Hm, and Ms modes with interval steps, snapping columns, and live CupertinoTimerChanged events.",
    );
    let theme = cx.cupertino_theme;
    let status = status_pill(
        cx,
        page,
        "Scroll an hour, minute, or second wheel; CupertinoTimerChanged reports duration_secs.",
    );

    let main_card = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        main_card,
        "Hours · minutes · seconds (initial 0 s)",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let stage = spawn_stage(cx, main_card, Val::Percent(100.0), 150.0);
    let picker = CupertinoTimerPicker::new(CupertinoTimerPickerMode::Hms, 0)
        .height(150.0)
        .spawn(cx.commands, stage, theme);
    let readout = spawn_text(
        cx,
        main_card,
        "Timer: 0:00:00 (0 s)",
        13.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    cx.commands
        .entity(picker)
        .insert(TimerReadout {
            display: TimerDisplay::Hms,
            readout,
            status,
        })
        .observe(on_timer_changed);
    spawn_caption(
        cx,
        main_card,
        "Each column has a unit label (hour/hours, min., sec.) and is an adjustable spin button for assistive technology; drag, flick, row tap, or keyboard steps settle on a valid row and clamp the total to 23:59:59.",
    );

    let variants = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        variants,
        "Two-column modes and interval steps",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let row = spawn_row(cx, variants, 24.0);

    let hm_cell = spawn_node(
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
    spawn_caption(cx, hm_cell, "Hm · initial 1 h 1 min (3660 s)");
    let stage = spawn_stage(cx, hm_cell, Val::Percent(100.0), 120.0);
    let hm_picker = CupertinoTimerPicker::new(CupertinoTimerPickerMode::Hm, 3_660)
        .height(120.0)
        .spawn(cx.commands, stage, theme);
    let readout = spawn_text(
        cx,
        hm_cell,
        "Timer: 1:01 (3660 s)",
        13.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    cx.commands
        .entity(hm_picker)
        .insert(TimerReadout {
            display: TimerDisplay::Hm,
            readout,
            status,
        })
        .observe(on_timer_changed);

    let ms_cell = spawn_node(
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
    spawn_caption(cx, ms_cell, "Ms · 5-minute and 5-second steps");
    let stage = spawn_stage(cx, ms_cell, Val::Percent(100.0), 120.0);
    let ms_picker = CupertinoTimerPicker::new(CupertinoTimerPickerMode::Ms, 305)
        .height(120.0)
        .minute_interval(5)
        .second_interval(5)
        .spawn(cx.commands, stage, theme);
    let readout = spawn_text(
        cx,
        ms_cell,
        "Timer: 5:05 (305 s)",
        13.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    cx.commands
        .entity(ms_picker)
        .insert(TimerReadout {
            display: TimerDisplay::Ms,
            readout,
            status,
        })
        .observe(on_timer_changed);

    spawn_caption(
        cx,
        variants,
        "Hm shows hours + minutes, Ms shows minutes + seconds, and Hms shows all three. minute_interval and second_interval must be positive divisors of 60; CupertinoTimerPickerState exposes set_duration_secs, set_column_index, and adjust_column for programmatic moves.",
    );
}
