//! WP-4 date-picker tests (C30 meridiem flip, C31 validity gate,
//! C32 predicate/dateOrder/showDayOfWeek), split from `date_picker`
//! to keep both files under the LOC limit.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use bevy::app::App;
use bevy_a11y::AccessibilityNode;

use bevy_ui_cupertino::components::pickers::{
    CupertinoDateColumn, CupertinoDateOrder, CupertinoDatePicker, CupertinoDatePickerMode,
    CupertinoDatePickerState, CupertinoDateTime, CupertinoWheelItemText, CupertinoWheelKind,
    CupertinoWheelLayout, CupertinoWheelMotionPhase, CupertinoWheelTarget,
    TIMER_PICKER_FONT_MAGNIFICATION, is_leap_year,
};
use bevy_ui_cupertino::foundations::colors::{CupertinoColors, CupertinoDynamicColor};
use bevy_ui_cupertino::foundations::theme::{CupertinoTextColor, CupertinoThemeData};

use super::common::{children_of, descendants_with, pickers_test_app, theme, wheel};
use super::date_picker::{date_column_wheel, spawn_date_picker};
use super::settle;

// ── WP-4: validity gate, predicate, order, meridiem ECS ────────────────

#[test]
fn february_validity_table_leap_and_common_years() {
    // WP-4/C31 table (Flutter `date_picker.dart:1607-1616`): Feb 29
    // exists only in leap years, Feb 30/31 never; unreal days are
    // never reported and settle on the month's last real day.
    for (year, last_day) in [(2024, 29_u32), (2023, 28), (2000, 29), (1900, 28)] {
        assert_eq!(is_leap_year(year), last_day == 29, "{year} leap");
        let mut state = CupertinoDatePickerState::new(
            CupertinoDatePickerMode::Date,
            CupertinoDateTime::new(year, 1, 31, 0, 0, 0),
        );
        // Feb 31 (raw day preserved from January).
        assert_eq!(state.set_column_index(CupertinoDateColumn::Month, 1), None);
        assert!(!state.is_reportable(state.date_time()));
        assert_eq!(
            state.normalize_at_settle(),
            Some(CupertinoDateTime::new(year, 2, last_day, 0, 0, 0))
        );
        // Feb 30 reports nothing either (index 29 = day 30).
        assert_eq!(state.set_column_index(CupertinoDateColumn::Day, 29), None);
        assert_eq!(
            state.normalize_at_settle(),
            Some(CupertinoDateTime::new(year, 2, last_day, 0, 0, 0))
        );
        // Feb 29 is reportable exactly in leap years.
        let feb29 = CupertinoDateTime {
            year,
            month: 2,
            day: 29,
            hour: 0,
            minute: 0,
            second: 0,
        };
        assert_eq!(state.is_reportable(feb29), last_day == 29, "{year} Feb 29");
        assert_eq!(
            state.row_is_valid(CupertinoDateColumn::Day, 28),
            last_day == 29,
            "{year} Feb 29 row"
        );
        assert!(
            !state.row_is_valid(CupertinoDateColumn::Day, 29),
            "{year} Feb 30 row"
        );
        assert!(
            !state.row_is_valid(CupertinoDateColumn::Day, 30),
            "{year} Feb 31 row"
        );
    }
}

#[test]
fn date_mode_reports_overlapping_day_and_settles_on_bound_calendar_day() {
    // WP-4/C31 (Flutter `date_picker.dart:1609-1615`): with
    // minimum = Jan 15 12:00 the Jan 15 *day interval* still overlaps
    // the range, so date mode reports Jan 15 midnight; Jan 14 is
    // entirely before the minimum and settles on the minimum's
    // calendar day (no instant clamp to 12:00 in date mode).
    let minimum = CupertinoDateTime::new(2024, 1, 15, 12, 0, 0);
    let maximum = CupertinoDateTime::new(2024, 1, 20, 12, 0, 0);
    let mut state = CupertinoDatePickerState::new(
        CupertinoDatePickerMode::Date,
        CupertinoDateTime::new(2024, 1, 17, 0, 0, 0),
    )
    .with_minimum(minimum)
    .with_maximum(maximum);

    assert!(
        state.row_is_valid(CupertinoDateColumn::Day, 14),
        "Jan 15 overlaps"
    );
    assert!(
        !state.row_is_valid(CupertinoDateColumn::Day, 13),
        "Jan 14 before min"
    );
    assert!(
        !state.row_is_valid(CupertinoDateColumn::Day, 20),
        "Jan 21 after max"
    );

    assert_eq!(
        state.set_column_index(CupertinoDateColumn::Day, 14),
        Some(CupertinoDateTime::new(2024, 1, 15, 0, 0, 0))
    );
    assert_eq!(state.set_column_index(CupertinoDateColumn::Day, 13), None);
    assert_eq!(
        state.normalize_at_settle(),
        Some(CupertinoDateTime::new(2024, 1, 15, 0, 0, 0)),
        "settle target is the minimum's calendar day"
    );
    assert_eq!(state.set_column_index(CupertinoDateColumn::Day, 25), None);
    assert_eq!(
        state.normalize_at_settle(),
        Some(CupertinoDateTime::new(2024, 1, 20, 0, 0, 0)),
        "settle target is the maximum's calendar day"
    );
}

#[test]
fn date_and_time_settle_clamps_to_bound_instant_not_midnight() {
    // WP-4/C31 (Flutter `date_picker.dart:1151-1177`): in
    // date-and-time mode the settle target is the bound instant
    // itself — Jan 15 00:00 under a Jan 15 12:00 minimum settles to
    // 12:00, never reporting the midnight below the minimum.
    let minimum = CupertinoDateTime::new(2024, 1, 15, 12, 0, 0);
    let maximum = CupertinoDateTime::new(2024, 1, 20, 12, 0, 0);
    let mut state = CupertinoDatePickerState::new(
        CupertinoDatePickerMode::DateAndTime,
        CupertinoDateTime::new(2024, 1, 17, 10, 0, 0),
    )
    .with_minimum(minimum)
    .with_maximum(maximum);

    // Jan 10 < minimum: unreported mid-scroll, settles on minimum.
    assert_eq!(state.set_column_index(CupertinoDateColumn::Day, 9), None);
    assert_eq!(state.normalize_at_settle(), Some(minimum));
    assert_eq!(state.date_time(), minimum);

    // Jan 26 > maximum: settles on the maximum instant (noon).
    assert_eq!(state.set_column_index(CupertinoDateColumn::Day, 25), None);
    assert_eq!(state.normalize_at_settle(), Some(maximum));
    assert_eq!(state.date_time(), maximum);
}

#[test]
fn predicate_gates_reporting_greys_rows_and_settles_forward() {
    // WP-4/C32: weekends are unselectable. 2024-01-13 is a Saturday,
    // 2024-01-15 a Monday (Flutter `selectableDayPredicate`,
    // `date_picker.dart:461-471,904-911`).
    let mut state = CupertinoDatePickerState::new(
        CupertinoDatePickerMode::Date,
        CupertinoDateTime::new(2024, 1, 15, 0, 0, 0),
    )
    .with_selectable_day_predicate(|day| !matches!(day.weekday(), 0 | 6));
    assert!(state.has_selectable_day_predicate());
    assert!(!state.predicate_accepts_day(CupertinoDateTime::new(2024, 1, 13, 0, 0, 0)));
    assert!(state.predicate_accepts_day(CupertinoDateTime::new(2024, 1, 15, 0, 0, 0)));

    assert!(
        !state.row_is_valid(CupertinoDateColumn::Day, 12),
        "Sat Jan 13 row"
    );
    assert!(
        !state.row_is_valid(CupertinoDateColumn::Day, 13),
        "Sun Jan 14 row"
    );
    assert!(
        state.row_is_valid(CupertinoDateColumn::Day, 14),
        "Mon Jan 15 row"
    );

    // Saturday is stored mid-scroll but never reported; settle
    // scans forward to Monday.
    assert_eq!(state.set_column_index(CupertinoDateColumn::Day, 12), None);
    assert_eq!(
        state.normalize_at_settle(),
        Some(CupertinoDateTime::new(2024, 1, 15, 0, 0, 0))
    );
}

#[test]
fn predicate_invalid_rows_paint_inactive_gray_without_a11y_node() {
    // WP-4/C32 ECS paint (Flutter `_themeTextStyle(isValid:)` +
    // `ExcludeSemantics`, `date_picker.dart:56-61,1491`).
    let mut app = pickers_test_app();
    let picker = spawn_date_picker(
        &mut app,
        &CupertinoDatePicker::new(
            CupertinoDatePickerMode::Date,
            CupertinoDateTime::new(2024, 1, 15, 0, 0, 0),
        )
        .selectable_day_predicate(|day| !matches!(day.weekday(), 0 | 6)),
    );
    let day_wheel = date_column_wheel(&app, picker, CupertinoDateColumn::Day);
    let column = app
        .world()
        .entity(day_wheel)
        .get::<CupertinoWheelLayout>()
        .expect("day wheel layout")
        .column;
    let slot_for_day = |app: &App, day_index: usize| {
        children_of(app, column)
            .into_iter()
            .find(|slot| {
                app.world()
                    .entity(*slot)
                    .get::<CupertinoWheelItemText>()
                    .is_some_and(|item| item.logical_index == Some(day_index))
            })
            .expect("pool slot for day")
    };

    // Saturday Jan 13 (day index 12) is inside the centred pool window.
    let saturday = slot_for_day(&app, 12);
    let item = app
        .world()
        .entity(saturday)
        .get::<CupertinoWheelItemText>()
        .expect("saturday slot marker");
    assert!(!item.valid, "Saturday row must be invalid");
    let bound = app
        .world()
        .entity(saturday)
        .get::<CupertinoTextColor>()
        .expect("saturday slot colour binding");
    // Off-centre rows paint inactiveGray through Flutter's sRGB
    // opacity layer; the binding carries the colour re-solved for
    // Bevy's linear blend over the scaffold backdrop.
    let theme = theme(&app);
    let expected = bevy_ui_foundation::color_blend::srgb_matched_color(
        theme.resolved_color(&CupertinoColors::INACTIVE_GRAY),
        theme.resolved_scaffold_background_color(),
        item.opacity,
    );
    assert_eq!(
        bound.0,
        CupertinoDynamicColor::new(expected),
        "invalid rows bind the backdrop-solved inactiveGray"
    );
    assert!(
        app.world()
            .entity(saturday)
            .get::<AccessibilityNode>()
            .is_none(),
        "invalid rows carry no accessibility node"
    );

    let monday = slot_for_day(&app, 14);
    let item = app
        .world()
        .entity(monday)
        .get::<CupertinoWheelItemText>()
        .expect("monday slot marker");
    assert!(item.valid, "Monday row stays valid");
    let expected = bevy_ui_foundation::color_blend::srgb_matched_color(
        theme.resolved_color(&item.base),
        theme.resolved_scaffold_background_color(),
        item.opacity,
    );
    assert_eq!(
        app.world()
            .entity(monday)
            .get::<CupertinoTextColor>()
            .expect("monday slot colour binding")
            .0,
        CupertinoDynamicColor::new(expected),
        "valid rows keep the backdrop-solved style colour"
    );
}

#[test]
fn date_order_and_day_of_week_drive_columns_and_labels() {
    // WP-4/C32 (Flutter `date_picker.dart:1672-1702,2028-2044`,
    // `localizations.dart:45-62`).
    let initial = CupertinoDateTime::new(2024, 6, 15, 0, 0, 0);
    let expect_date = |order: CupertinoDateOrder, expected: Vec<CupertinoDateColumn>| {
        let state = CupertinoDatePickerState::new(CupertinoDatePickerMode::Date, initial)
            .with_date_order(order);
        assert_eq!(state.columns(), expected, "{order:?}");
    };
    expect_date(
        CupertinoDateOrder::Mdy,
        vec![
            CupertinoDateColumn::Month,
            CupertinoDateColumn::Day,
            CupertinoDateColumn::Year,
        ],
    );
    expect_date(
        CupertinoDateOrder::Dmy,
        vec![
            CupertinoDateColumn::Day,
            CupertinoDateColumn::Month,
            CupertinoDateColumn::Year,
        ],
    );
    expect_date(
        CupertinoDateOrder::Ymd,
        vec![
            CupertinoDateColumn::Year,
            CupertinoDateColumn::Month,
            CupertinoDateColumn::Day,
        ],
    );
    expect_date(
        CupertinoDateOrder::Ydm,
        vec![
            CupertinoDateColumn::Year,
            CupertinoDateColumn::Day,
            CupertinoDateColumn::Month,
        ],
    );

    // Month-year collapses the middle column per Flutter.
    let month_year = CupertinoDatePickerState::new(CupertinoDatePickerMode::MonthYear, initial)
        .with_date_order(CupertinoDateOrder::Dmy);
    assert_eq!(
        month_year.columns(),
        vec![CupertinoDateColumn::Month, CupertinoDateColumn::Year]
    );
    let month_year = CupertinoDatePickerState::new(CupertinoDatePickerMode::MonthYear, initial)
        .with_date_order(CupertinoDateOrder::Ydm);
    assert_eq!(
        month_year.columns(),
        vec![CupertinoDateColumn::Year, CupertinoDateColumn::Month]
    );

    // showDayOfWeek (date mode only): 2024-06-15 is a Saturday.
    let plain = CupertinoDatePickerState::new(CupertinoDatePickerMode::Date, initial);
    assert_eq!(plain.column_labels(CupertinoDateColumn::Day)[14], "15");
    let with_weekday = plain.with_show_day_of_week(true);
    assert!(with_weekday.show_day_of_week());
    assert_eq!(
        with_weekday.column_labels(CupertinoDateColumn::Day)[14],
        "Sat 15"
    );

    // Spawned wheels follow the logical order (RTL mirroring is the
    // root's RowReverse flex, asserted in haptics_rtl).
    let mut app = pickers_test_app();
    let picker = spawn_date_picker(
        &mut app,
        &CupertinoDatePicker::new(CupertinoDatePickerMode::Date, initial)
            .date_order(CupertinoDateOrder::Dmy),
    );
    let kinds: Vec<CupertinoWheelKind> = children_of(&app, picker)
        .iter()
        .filter_map(|child| {
            app.world()
                .entity(*child)
                .get::<CupertinoWheelTarget>()
                .map(|target| target.kind)
        })
        .collect();
    assert_eq!(
        kinds,
        vec![
            CupertinoWheelKind::DateColumn(CupertinoDateColumn::Day),
            CupertinoWheelKind::DateColumn(CupertinoDateColumn::Month),
            CupertinoWheelKind::DateColumn(CupertinoDateColumn::Year),
        ]
    );
}

#[test]
fn meridiem_flip_only_animates_meridiem_wheel() {
    // WP-4/C30 ECS (Flutter `date_picker.dart:969-978`): flipping
    // PM -> AM programmatically reports 1:30 while the hour wheel
    // stays parked on physical index 13; only the meridiem wheel
    // starts its 300 ms easeOut flight.
    let mut app = pickers_test_app();
    let picker = spawn_date_picker(
        &mut app,
        &CupertinoDatePicker::new(
            CupertinoDatePickerMode::Time,
            CupertinoDateTime::new(2024, 6, 15, 13, 30, 0),
        ),
    );
    let hour_wheel = date_column_wheel(&app, picker, CupertinoDateColumn::Hour);
    let meridiem_wheel = date_column_wheel(&app, picker, CupertinoDateColumn::DayPeriod);

    app.world_mut()
        .entity_mut(picker)
        .get_mut::<CupertinoDatePickerState>()
        .expect("date state")
        .set_column_index(CupertinoDateColumn::DayPeriod, 0);
    app.update();
    app.update();

    let state = app
        .world()
        .entity(picker)
        .get::<CupertinoDatePickerState>()
        .expect("date state");
    assert_eq!(
        state.date_time(),
        CupertinoDateTime::new(2024, 6, 15, 1, 30, 0)
    );
    assert_eq!(state.selected_index(CupertinoDateColumn::Hour), Some(13));

    let hour = wheel(&app, hour_wheel);
    assert_eq!(hour.selected_index(), 13, "hour wheel did not travel");
    assert_eq!(hour.motion_phase(), CupertinoWheelMotionPhase::Idle);
    let meridiem = wheel(&app, meridiem_wheel);
    assert_eq!(
        meridiem.motion_phase(),
        CupertinoWheelMotionPhase::TimedScroll,
        "meridiem wheel animates to the flipped selection"
    );
}

#[test]
fn programmatic_meridiem_jump_keeps_physical_hour_index() {
    // WP-4/C30 pure state: set_date_time from 1:30 PM to 1:30 AM
    // picks the flipped representation (physical 13), so the sync
    // animates only the meridiem wheel.
    let mut state = CupertinoDatePickerState::new(
        CupertinoDatePickerMode::Time,
        CupertinoDateTime::new(2024, 6, 15, 13, 30, 0),
    );
    assert_eq!(
        state.set_date_time(CupertinoDateTime::new(2024, 6, 15, 1, 30, 0)),
        Some(CupertinoDateTime::new(2024, 6, 15, 1, 30, 0))
    );
    assert_eq!(state.selected_index(CupertinoDateColumn::Hour), Some(13));
    assert_eq!(state.selected_am_pm(), 0);
    assert_eq!(state.meridiem_region(), 1);
    assert!(state.is_hour_region_flipped());
    // Timer magnification constant sanity (re-audit C-05):
    // default 21 pt picker style paints timer rows at 22.31 pt.
    assert!((TIMER_PICKER_FONT_MAGNIFICATION - 34.0 / 32.0).abs() < f32::EPSILON);
}

#[test]
fn hour_minute_semantics_formats_come_from_localizations() {
    // WP-7: Flutter defaults `"$hour o'clock"` / `"1 minute"` /
    // `"$minute minutes"` (`localizations.dart:446,452-457`), and a
    // `CupertinoLocalizations` snapshot replaces the formats (plus
    // the date-column order) on the picker state.
    use bevy_ui_cupertino::DatePickerDateOrder;
    use bevy_ui_cupertino::foundations::CupertinoLocalizations;

    let initial = CupertinoDateTime::new(2024, 6, 15, 0, 0, 0);
    let state = CupertinoDatePickerState::new(CupertinoDatePickerMode::Time, initial);
    let hours = state.column_semantics_labels(CupertinoDateColumn::Hour);
    assert_eq!(hours[0], "12 o'clock");
    let minutes = state.column_semantics_labels(CupertinoDateColumn::Minute);
    assert_eq!(minutes[1], "1 minute");
    assert_eq!(minutes[2], "2 minutes");

    let custom = state.with_hour_minute_semantics_formats("{hour}h", "{minute}m1", "{minute}mN");
    assert_eq!(
        custom.column_semantics_labels(CupertinoDateColumn::Hour)[0],
        "12h"
    );
    let custom_minutes = custom.column_semantics_labels(CupertinoDateColumn::Minute);
    assert_eq!(custom_minutes[1], "1m1");
    assert_eq!(custom_minutes[2], "2mN");

    let loc = CupertinoLocalizations::default()
        .with_date_picker_hour_semantics_format("{hour} Uhr")
        .with_date_picker_minute_semantics_formats("{minute} Min. sing.", "{minute} Min.")
        .with_date_picker_date_order(DatePickerDateOrder::Dmy);
    let picker =
        CupertinoDatePicker::new(CupertinoDatePickerMode::Date, initial).localizations(&loc);
    let snapshotted = picker.state();
    assert_eq!(snapshotted.date_order(), CupertinoDateOrder::Dmy);
    assert_eq!(
        snapshotted.column_semantics_labels(CupertinoDateColumn::Hour)[0],
        "12 Uhr"
    );

    // Foundation order <-> picker order conversion is variant-exact.
    for order in DatePickerDateOrder::ALL {
        let picker_order = CupertinoDateOrder::from(order);
        assert_eq!(DatePickerDateOrder::from(picker_order), order);
    }
}

#[test]
fn date_picker_rows_repaint_when_the_text_style_colour_changes() {
    let mut app = pickers_test_app();
    let picker = spawn_date_picker(
        &mut app,
        &CupertinoDatePicker::new(
            CupertinoDatePickerMode::Date,
            CupertinoDateTime::new(2024, 6, 15, 0, 0, 0),
        ),
    );
    settle(&mut app);
    let day_wheel = date_column_wheel(&app, picker, CupertinoDateColumn::Day);
    let centred_text_colour = |app: &mut App| {
        let selected = app
            .world()
            .entity(day_wheel)
            .get::<bevy_ui_cupertino::components::pickers::CupertinoWheelState>()
            .expect("day wheel state")
            .selected_index();
        let label = descendants_with::<CupertinoWheelItemText>(&*app, picker)
            .into_iter()
            .find_map(|row| {
                let item = app
                    .world()
                    .entity(row)
                    .get::<CupertinoWheelItemText>()
                    .unwrap();
                (item.wheel == day_wheel && item.logical_index == Some(selected))
                    .then(|| item.label.clone())
            })
            .expect("centred day row label");
        // The centred original hides behind its band copy; the copy
        // carries the visible paint.
        super::helpers::band_copy_color(
            app,
            day_wheel,
            bevy_ui_cupertino::components::pickers::BandContainerKind::Band,
            &label,
        )
        .expect("centred day row band copy colour")
    };
    let before = centred_text_colour(&mut app);
    assert_ne!(
        before,
        CupertinoColors::SYSTEM_RED.color,
        "spawn defaults do not use the red being introduced"
    );

    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .text_theme
        .date_time_picker
        .color = Some(CupertinoColors::SYSTEM_RED);
    settle(&mut app);

    let theme = app.world().resource::<CupertinoThemeData>().clone();
    assert_eq!(
        centred_text_colour(&mut app),
        theme.resolved_color(&CupertinoColors::SYSTEM_RED),
        "parked day rows repaint with the new text style colour"
    );
}

/// Band copies mirror the source row's text justification:
/// date columns justify per-column (never plain centred), so a
/// centred copy left at the spawn default would paint the centred
/// day row shifted horizontally.
#[test]
fn band_copies_mirror_date_column_justification() {
    use bevy::prelude::TextLayout;
    use bevy::text::Justify;
    use bevy_ui_cupertino::components::pickers::BandContainerKind;

    let mut app = pickers_test_app();
    let picker = spawn_date_picker(
        &mut app,
        &CupertinoDatePicker::new(
            CupertinoDatePickerMode::Date,
            CupertinoDateTime::new(2024, 6, 15, 0, 0, 0),
        ),
    );
    settle(&mut app);
    let day_wheel = date_column_wheel(&app, picker, CupertinoDateColumn::Day);
    let selected = app
        .world()
        .entity(day_wheel)
        .get::<bevy_ui_cupertino::components::pickers::CupertinoWheelState>()
        .expect("day wheel state")
        .selected_index();
    let (label, original_justify) = descendants_with::<CupertinoWheelItemText>(&app, picker)
        .into_iter()
        .find_map(|row| {
            let item = app
                .world()
                .entity(row)
                .get::<CupertinoWheelItemText>()
                .unwrap();
            (item.wheel == day_wheel && item.logical_index == Some(selected)).then(|| {
                (
                    item.label.clone(),
                    app.world()
                        .entity(row)
                        .get::<TextLayout>()
                        .map_or(Justify::Center, |layout| layout.justify),
                )
            })
        })
        .expect("centred day row");
    assert_ne!(
        original_justify,
        Justify::Center,
        "day column justifies per-column, not centred"
    );
    let mut query = app.world_mut().query::<(
        &bevy_ui_cupertino::components::pickers::CupertinoWheelBandCopy,
        &bevy::prelude::Text,
        &TextLayout,
    )>();
    let copy_justify = query
        .iter(app.world_mut())
        .find(|(copy, text, _)| {
            copy.wheel == day_wheel && copy.kind == BandContainerKind::Band && text.0 == label
        })
        .map(|(_, _, layout)| layout.justify)
        .expect("centred day band copy");
    assert_eq!(copy_justify, original_justify);
}

#[test]
fn day_weekday_labels_follow_the_selected_month_and_year() {
    let mut app = pickers_test_app();
    let picker = spawn_date_picker(
        &mut app,
        &CupertinoDatePicker::new(
            CupertinoDatePickerMode::Date,
            CupertinoDateTime::new(2024, 6, 15, 0, 0, 0),
        )
        .show_day_of_week(true),
    );
    settle(&mut app);
    let day_wheel = date_column_wheel(&app, picker, CupertinoDateColumn::Day);
    let day15_label = |app: &App| {
        descendants_with::<CupertinoWheelItemText>(app, picker)
            .into_iter()
            .find_map(|row| {
                let item = app.world().entity(row).get::<CupertinoWheelItemText>()?;
                (item.wheel == day_wheel && item.logical_index == Some(14))
                    .then(|| item.label.clone())
            })
            .expect("day 15 pool row")
    };
    assert_eq!(day15_label(&app), "Sat 15", "15 June 2024 was a Saturday");

    app.world_mut()
        .get_mut::<CupertinoDatePickerState>(picker)
        .expect("date picker state")
        .set_date_time(CupertinoDateTime::new(2024, 7, 15, 0, 0, 0));
    settle(&mut app);

    assert_eq!(
        day15_label(&app),
        "Mon 15",
        "15 July 2024 is a Monday; weekday labels regenerate with the month"
    );
    let wheel = wheel(&app, day_wheel);
    assert_eq!(
        wheel.labels()[14],
        "Mon 15",
        "wheel label vector regenerated"
    );
    assert_eq!(
        wheel.semantics_label_at(14),
        Some("Mon 15"),
        "semantics labels regenerate with the month"
    );
}
