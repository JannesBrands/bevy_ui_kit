//! Date picker tests, split from `pickers`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use std::sync::{Arc, Mutex};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::input::keyboard::KeyCode;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::math::Vec2;
use bevy::ui::widget::Text;
use bevy::ui::{Node, Val};
use bevy_a11y::AccessibilityNode;

use bevy_ui_cupertino::components::pickers::{
    CupertinoDateColumn, CupertinoDatePicker, CupertinoDatePickerMode, CupertinoDatePickerState,
    CupertinoDateTime, CupertinoDateTimeChanged, CupertinoWheelItemText, CupertinoWheelKind,
    CupertinoWheelLayout, CupertinoWheelState, CupertinoWheelTarget, DATE_PICKER_HEIGHT,
    DEFAULT_ITEM_EXTENT, civil_from_days, days_from_civil, days_in_month, is_leap_year,
    medium_date_label,
};
use bevy_ui_cupertino::foundation::date::Locale;
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

use super::common::{children_of, descendants, pickers_test_app, root, theme, wheel};
use super::{drag, press_key, settle};

/// Spawns a date picker and settles the command queue.
pub(super) fn spawn_date_picker(app: &mut App, picker: &CupertinoDatePicker) -> Entity {
    let parent = root(app);
    let theme = theme(app);
    let entity = {
        let mut commands = app.world_mut().commands();
        picker.spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();
    entity
}

/// Returns the column wheel of a date picker that renders `column`.
pub(super) fn date_column_wheel(app: &App, picker: Entity, column: CupertinoDateColumn) -> Entity {
    children_of(app, picker)
        .into_iter()
        .find(|child| {
            app.world()
                .entity(*child)
                .get::<CupertinoWheelTarget>()
                .is_some_and(|target| target.kind == CupertinoWheelKind::DateColumn(column))
        })
        .expect("date column wheel")
}

/// Observes `CupertinoDateTimeChanged` on `entity`.
fn observe_date_time_changes(app: &mut App, entity: Entity) -> Arc<Mutex<Vec<(Entity, i64)>>> {
    let log = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&log);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |event: On<CupertinoDateTimeChanged>| {
            sink.lock()
                .expect("date time change log")
                .push((event.entity, event.timestamp_secs));
        });
    log
}

// ── Date math ───────────────────────────────────────────────────────────

#[test]
fn date_math_round_trips() {
    assert_eq!(days_from_civil(1970, 1, 1), 0);
    assert_eq!(civil_from_days(0), (1970, 1, 1));
    assert_eq!(civil_from_days(days_from_civil(2024, 2, 29)), (2024, 2, 29));
    assert_eq!(
        civil_from_days(days_from_civil(1600, 12, 31)),
        (1600, 12, 31)
    );

    for year in [1, 1969, 2000, 2024, 2100, 9999] {
        for month in 1..=12 {
            for day in [1, 15, 28] {
                let days = days_from_civil(year, month, day);
                assert_eq!(civil_from_days(days), (year, month, day));
            }
        }
    }

    assert!(is_leap_year(2024));
    assert!(!is_leap_year(2023));
    assert!(is_leap_year(2000));
    assert!(!is_leap_year(1900));
    assert_eq!(days_in_month(2024, 2), 29);
    assert_eq!(days_in_month(2023, 2), 28);
    assert_eq!(days_in_month(2024, 4), 30);
    assert_eq!(days_in_month(2024, 13), 0);
}

#[test]
fn date_time_normalizes_and_converts_to_unix_seconds() {
    assert_eq!(
        CupertinoDateTime::new(2024, 2, 31, 0, 0, 0),
        CupertinoDateTime::new(2024, 3, 2, 0, 0, 0)
    );
    assert_eq!(
        CupertinoDateTime::new(2024, 0, 1, 0, 0, 0),
        CupertinoDateTime::new(2023, 12, 1, 0, 0, 0)
    );
    assert_eq!(
        CupertinoDateTime::new(1970, 1, 1, 0, 0, 0).timestamp_secs(),
        0
    );
    assert_eq!(
        CupertinoDateTime::from_unix_secs(0),
        CupertinoDateTime::new(1970, 1, 1, 0, 0, 0)
    );

    let value = CupertinoDateTime::new(2024, 6, 15, 13, 45, 30);
    assert_eq!(
        CupertinoDateTime::from_unix_secs(value.timestamp_secs()),
        value
    );
    assert_eq!(value.date_only().hour, 0);
    assert_eq!(value.with_time(1, 2, 3).timestamp_secs() % 86_400, 3_723);

    // 2024-06-15 is a Saturday.
    assert_eq!(value.weekday(), 6);
    assert!(value.is_between(None, None));
    assert!(value.is_between(
        Some(CupertinoDateTime::new(2024, 1, 1, 0, 0, 0)),
        Some(CupertinoDateTime::new(2024, 12, 31, 0, 0, 0))
    ));
    assert!(!value.is_between(None, Some(CupertinoDateTime::new(2024, 1, 1, 0, 0, 0))));

    assert!(medium_date_label(value).contains("Jun"));
    assert!(medium_date_label(value).contains("15"));
}

#[test]
fn medium_date_label_preserves_legacy_english_shape() {
    // 2024-08-31 is a Saturday; the legacy label is weekday, month, day
    // with no year, byte-identical to the pre-ICU hardcoded tables.
    let value = CupertinoDateTime::new(2024, 8, 31, 0, 0, 0);
    assert_eq!(medium_date_label(value), "Sat, Aug 31");
    assert_eq!(value.medium_date_label(), "Sat, Aug 31");

    let june = CupertinoDateTime::new(2024, 6, 15, 13, 45, 30);
    assert_eq!(medium_date_label(june), "Sat, Jun 15");
}

#[test]
fn medium_date_label_with_locale_uses_icu_medium_pattern() {
    let value = CupertinoDateTime::new(2024, 8, 31, 0, 0, 0);

    // The foundation's ICU medium pattern: `Aug 31, 2024` for en (includes
    // the year, no weekday) and `31.08.2024` for de-DE.
    let en = Locale::parse("en").expect("en locale");
    assert_eq!(value.medium_date_label_with_locale(&en), "Aug 31, 2024");

    let de = Locale::parse("de-DE").expect("de-DE locale");
    assert_eq!(de.language(), "de");
    assert_eq!(value.medium_date_label_with_locale(&de), "31.08.2024");
}

#[test]
fn date_picker_month_column_localizes_month_names() {
    let initial = CupertinoDateTime::new(2024, 6, 15, 0, 0, 0);

    // Default-constructed states are English and keep the legacy names.
    let en = CupertinoDatePickerState::new(CupertinoDatePickerMode::Date, initial);
    assert_eq!(en.locale().as_str(), "en");
    assert_eq!(
        en.column_labels(CupertinoDateColumn::Month),
        vec![
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December"
        ]
    );

    let de = en.with_locale(Locale::parse("de-DE").expect("de-DE locale"));
    assert_eq!(de.locale().as_str(), "de-DE");
    assert_eq!(
        de.column_labels(CupertinoDateColumn::Month),
        vec![
            "Januar",
            "Februar",
            "März",
            "April",
            "Mai",
            "Juni",
            "Juli",
            "August",
            "September",
            "Oktober",
            "November",
            "Dezember"
        ]
    );
    // Numeric columns stay numeric ASCII digits under a non-English locale.
    assert_eq!(de.column_labels(CupertinoDateColumn::Day)[0], "1");
    assert_eq!(de.column_labels(CupertinoDateColumn::Day)[14], "15");

    // The unbounded medium date column follows the locale snapshot too,
    // using Flutter's `datePickerMediumDate` MMMEd token (no comma,
    // abbreviated weekday + month, day padded right to two columns).
    let day = CupertinoDateTime::new(2024, 8, 31, 0, 0, 0);
    let bounded = CupertinoDatePickerState::new(CupertinoDatePickerMode::DateAndTime, day)
        .with_locale(Locale::parse("de-DE").expect("de-DE locale"))
        .with_minimum(day)
        .with_maximum(day);
    assert_eq!(
        bounded.column_labels(CupertinoDateColumn::Date),
        vec!["Sa Aug 31"]
    );
}

#[test]
fn date_picker_spawn_snapshots_theme_locale() {
    let initial = CupertinoDateTime::new(2024, 6, 15, 0, 0, 0);

    // A theme locale set before spawn is snapshotted into the spawned state
    // and drives the spawned column labels.
    let mut app = pickers_test_app();
    app.world_mut().resource_mut::<CupertinoThemeData>().locale =
        Locale::parse("de-DE").expect("de-DE locale");
    let picker = spawn_date_picker(
        &mut app,
        &CupertinoDatePicker::new(CupertinoDatePickerMode::Date, initial),
    );
    let state = app
        .world()
        .entity(picker)
        .get::<CupertinoDatePickerState>()
        .expect("date picker state");
    assert_eq!(state.locale().as_str(), "de-DE");
    assert_eq!(state.column_labels(CupertinoDateColumn::Month)[0], "Januar");
    assert_eq!(state.column_labels(CupertinoDateColumn::Month)[2], "März");

    // With the default theme the snapshot is English.
    let mut app = pickers_test_app();
    let picker = spawn_date_picker(
        &mut app,
        &CupertinoDatePicker::new(CupertinoDatePickerMode::Date, initial),
    );
    let state = app
        .world()
        .entity(picker)
        .get::<CupertinoDatePickerState>()
        .expect("date picker state");
    assert_eq!(state.locale().as_str(), "en");
    assert_eq!(
        state.column_labels(CupertinoDateColumn::Month)[0],
        "January"
    );

    // At spawn time the theme snapshot wins over a builder-configured locale.
    let mut app = pickers_test_app();
    let picker = spawn_date_picker(
        &mut app,
        &CupertinoDatePicker::new(CupertinoDatePickerMode::Date, initial)
            .locale(Locale::parse("de-DE").expect("de-DE locale")),
    );
    let state = app
        .world()
        .entity(picker)
        .get::<CupertinoDatePickerState>()
        .expect("date picker state");
    assert_eq!(state.locale().as_str(), "en");
}

// ── Date picker ────────────────────────────────────────────────────────

#[test]
fn date_picker_modes_expose_the_expected_columns() {
    let initial = CupertinoDateTime::new(2024, 6, 15, 13, 30, 0);

    let date = CupertinoDatePickerState::new(CupertinoDatePickerMode::Date, initial);
    assert_eq!(
        date.columns(),
        vec![
            CupertinoDateColumn::Month,
            CupertinoDateColumn::Day,
            CupertinoDateColumn::Year
        ]
    );
    assert_eq!(date.column_item_count(CupertinoDateColumn::Month), 12);
    assert_eq!(date.column_item_count(CupertinoDateColumn::Day), 31);

    let month_year = CupertinoDatePickerState::new(CupertinoDatePickerMode::MonthYear, initial);
    assert_eq!(
        month_year.columns(),
        vec![CupertinoDateColumn::Month, CupertinoDateColumn::Year]
    );

    let time_12h = CupertinoDatePickerState::new(CupertinoDatePickerMode::Time, initial);
    assert_eq!(
        time_12h.columns(),
        vec![
            CupertinoDateColumn::Hour,
            CupertinoDateColumn::Minute,
            CupertinoDateColumn::DayPeriod
        ]
    );
    // WP-11 C27: the hour wheel loops over 24 positions in both formats.
    assert_eq!(time_12h.column_item_count(CupertinoDateColumn::Hour), 24);
    assert_eq!(time_12h.column_item_count(CupertinoDateColumn::Minute), 60);
    assert_eq!(
        time_12h.column_item_count(CupertinoDateColumn::DayPeriod),
        2
    );

    let time_24h =
        CupertinoDatePickerState::new(CupertinoDatePickerMode::Time, initial).with_24h_format(true);
    assert_eq!(
        time_24h.columns(),
        vec![CupertinoDateColumn::Hour, CupertinoDateColumn::Minute]
    );
    assert_eq!(time_24h.column_item_count(CupertinoDateColumn::Hour), 24);

    let date_time = CupertinoDatePickerState::new(CupertinoDatePickerMode::DateAndTime, initial);
    assert_eq!(
        date_time.columns(),
        vec![
            CupertinoDateColumn::Date,
            CupertinoDateColumn::Hour,
            CupertinoDateColumn::Minute,
            CupertinoDateColumn::DayPeriod
        ]
    );

    let separated = CupertinoDatePickerState::new(CupertinoDatePickerMode::Time, initial)
        .with_time_separator(true);
    assert_eq!(
        separated.columns(),
        vec![
            CupertinoDateColumn::Hour,
            CupertinoDateColumn::TimeSeparator,
            CupertinoDateColumn::Minute,
            CupertinoDateColumn::DayPeriod
        ]
    );

    let granular = CupertinoDatePickerState::new(CupertinoDatePickerMode::Time, initial)
        .with_minute_interval(15);
    assert_eq!(granular.column_item_count(CupertinoDateColumn::Minute), 4);
    assert_eq!(
        granular.column_labels(CupertinoDateColumn::Minute),
        vec!["00", "15", "30", "45"]
    );
}

#[test]
fn date_picker_12h_maps_hours_and_meridiem() {
    // WP-11 C27: the hour wheel is a 24-position loop in 12 h mode;
    // labels map positions onto display hours (0->12, 13->1) and the
    // meridiem derives from the position region (Flutter
    // `date_picker.dart:960-1000`).
    let afternoon = CupertinoDateTime::new(2024, 6, 15, 13, 30, 0);
    let mut state = CupertinoDatePickerState::new(CupertinoDatePickerMode::Time, afternoon);
    // 13:30 sits at loop position 13, displaying "1", PM selected.
    assert_eq!(state.selected_index(CupertinoDateColumn::Hour), Some(13));
    assert_eq!(
        state.selected_index(CupertinoDateColumn::DayPeriod),
        Some(1)
    );
    assert_eq!(
        state.column_labels(CupertinoDateColumn::Hour)[13],
        "1".to_owned()
    );
    assert_eq!(
        state.column_labels(CupertinoDateColumn::Hour)[0],
        "12".to_owned()
    );

    // Flipping to AM keeps the displayed hour — and, per the
    // Flutter flip model (WP-4/C30, `date_picker.dart:960-1000`), the
    // hour wheel does not travel: it stays on physical index 13
    // while `selectedAmPm` alone flips.
    assert_eq!(
        state.set_column_index(CupertinoDateColumn::DayPeriod, 0),
        Some(CupertinoDateTime::new(2024, 6, 15, 1, 30, 0))
    );
    assert_eq!(
        state.selected_index(CupertinoDateColumn::Hour),
        Some(13),
        "meridiem flip must not move the hour wheel to index 1"
    );
    assert_eq!(
        state.selected_index(CupertinoDateColumn::DayPeriod),
        Some(0)
    );
    assert!(state.is_hour_region_flipped());

    // Scrolling the hour wheel on from physical 13: index 12 is
    // 12 AM under the flipped mapping, crossing into region 0 flips
    // the meridiem selection, and index 0 lands on 12 PM.
    assert_eq!(
        state.set_column_index(CupertinoDateColumn::Hour, 12),
        Some(CupertinoDateTime::new(2024, 6, 15, 0, 30, 0))
    );
    assert_eq!(
        state.set_column_index(CupertinoDateColumn::Hour, 11),
        Some(CupertinoDateTime::new(2024, 6, 15, 23, 30, 0))
    );
    assert_eq!(
        state.set_column_index(CupertinoDateColumn::Hour, 0),
        Some(CupertinoDateTime::new(2024, 6, 15, 12, 30, 0))
    );
    // Choosing AM at physical 0 maps back to 12 AM (hour 0).
    assert_eq!(
        state.set_column_index(CupertinoDateColumn::DayPeriod, 0),
        Some(CupertinoDateTime::new(2024, 6, 15, 0, 30, 0))
    );
    assert!(!state.is_hour_region_flipped());
}

#[test]
fn scrolling_the_hour_loop_flips_the_meridiem() {
    // Scrolling 11 -> 12 -> 23 -> 0 crosses meridiem regions without
    // touching the AM/PM column (Flutter region-change flip,
    // `date_picker.dart:960-976`); the DayPeriod wheel then animates
    // 300 ms easeOut via the programmatic sync (asserted in
    // `date_picker_meridiem_column_animates_with_ease_out`).
    let morning = CupertinoDateTime::new(2024, 6, 15, 11, 30, 0);
    let mut state = CupertinoDatePickerState::new(CupertinoDatePickerMode::Time, morning);
    assert_eq!(
        state.selected_index(CupertinoDateColumn::DayPeriod),
        Some(0)
    );
    assert_eq!(
        state.set_column_index(CupertinoDateColumn::Hour, 12),
        Some(CupertinoDateTime::new(2024, 6, 15, 12, 30, 0))
    );
    assert_eq!(
        state.selected_index(CupertinoDateColumn::DayPeriod),
        Some(1),
        "crossing into position 12 flipped AM -> PM"
    );
    assert_eq!(
        state.set_column_index(CupertinoDateColumn::Hour, 23),
        Some(CupertinoDateTime::new(2024, 6, 15, 23, 30, 0))
    );
    assert_eq!(
        state.set_column_index(CupertinoDateColumn::Hour, 0),
        Some(CupertinoDateTime::new(2024, 6, 15, 0, 30, 0))
    );
    assert_eq!(
        state.selected_index(CupertinoDateColumn::DayPeriod),
        Some(0),
        "wrapping 23 -> 0 flipped PM -> AM"
    );
}

#[test]
fn date_picker_min_max_clamps_column_selection() {
    let initial = CupertinoDateTime::new(2024, 6, 15, 13, 30, 0);
    let minimum = CupertinoDateTime::new(2024, 6, 10, 0, 0, 0);
    let maximum = CupertinoDateTime::new(2024, 6, 20, 0, 0, 0);
    let mut state = CupertinoDatePickerState::new(CupertinoDatePickerMode::DateAndTime, initial)
        .with_minimum(minimum)
        .with_maximum(maximum)
        .with_minimum_year(2000);

    // WP-12 C28: an out-of-range candidate is stored raw mid-scroll
    // but NOT reported (Flutter's `_onSelectedItemChange` gate)…
    assert_eq!(state.set_column_index(CupertinoDateColumn::Year, 0), None);
    assert_eq!(
        state.date_time(),
        CupertinoDateTime::new(2000, 6, 15, 13, 30, 0)
    );
    // …and normalize_at_settle clamps + reports it at the boundary.
    assert_eq!(state.normalize_at_settle(), Some(minimum));
    assert_eq!(state.date_time(), minimum);
    // Idempotent once valid.
    assert_eq!(state.normalize_at_settle(), None);

    // A day above the maximum behaves the same way.
    assert_eq!(state.set_column_index(CupertinoDateColumn::Day, 25), None);
    assert_eq!(state.normalize_at_settle(), Some(maximum));
    assert_eq!(state.date_time(), maximum);

    // Selecting a value inside the range is accepted unchanged.
    let inside = CupertinoDateTime::new(2024, 6, 18, 0, 0, 0);
    assert_eq!(
        state.set_column_index(CupertinoDateColumn::Day, 17),
        Some(inside)
    );
    assert_eq!(state.date_time(), inside);

    // Values outside the range are clamped by `clamped` directly as well.
    assert_eq!(
        state.clamped(CupertinoDateTime::new(1999, 1, 1, 0, 0, 0)),
        minimum
    );
    assert_eq!(
        state.clamped(CupertinoDateTime::new(2030, 1, 1, 0, 0, 0)),
        maximum
    );
}

#[test]
fn date_picker_clamps_days_to_the_selected_month() {
    let mut state = CupertinoDatePickerState::new(
        CupertinoDatePickerMode::Date,
        CupertinoDateTime::new(2024, 4, 15, 0, 0, 0),
    );
    // The day wheel always has 31 rows; mid-scroll the raw candidate
    // preserves the 31st even in April…
    assert_eq!(state.column_item_count(CupertinoDateColumn::Day), 31);
    // …but WP-4/C31: the unreal Apr 31 is NOT reported mid-scroll
    // (Flutter's `_isCurrentDateValid` carry check,
    // `date_picker.dart:1615` — no more "Feb 31" change events whose
    // timestamp silently carries to Mar 2). The raw day stays in
    // the state until settle.
    assert_eq!(state.set_column_index(CupertinoDateColumn::Day, 30), None);
    assert_eq!(
        state.date_time(),
        CupertinoDateTime {
            year: 2024,
            month: 4,
            day: 31,
            hour: 0,
            minute: 0,
            second: 0,
        }
    );
    // …and settle normalization animates it to the month's last day.
    assert_eq!(
        state.normalize_at_settle(),
        Some(CupertinoDateTime::new(2024, 4, 30, 0, 0, 0))
    );
    assert!(
        !state.row_is_valid(CupertinoDateColumn::Day, 30),
        "Apr 31 row"
    );

    // Switching to February past the month end settles on Feb 29
    // (leap year), also unreported mid-scroll.
    assert_eq!(state.set_column_index(CupertinoDateColumn::Month, 1), None);
    assert_eq!(
        state.date_time(),
        CupertinoDateTime {
            year: 2024,
            month: 2,
            day: 30,
            hour: 0,
            minute: 0,
            second: 0,
        }
    );
    assert_eq!(
        state.normalize_at_settle(),
        Some(CupertinoDateTime::new(2024, 2, 29, 0, 0, 0))
    );
}

#[test]
fn date_picker_spawns_one_wheel_per_column() {
    let mut app = pickers_test_app();
    let picker = spawn_date_picker(
        &mut app,
        &CupertinoDatePicker::new(
            CupertinoDatePickerMode::DateAndTime,
            CupertinoDateTime::new(2024, 6, 15, 13, 30, 0),
        )
        .minimum_year(2000)
        .maximum_year(2030),
    );

    let state = app
        .world()
        .entity(picker)
        .get::<CupertinoDatePickerState>()
        .expect("date picker state");
    let columns = state.columns();
    assert_eq!(columns.len(), 4);
    let wheels = children_of(&app, picker);
    assert_eq!(wheels.len(), columns.len());
    for wheel_entity in wheels {
        assert!(
            app.world()
                .entity(wheel_entity)
                .contains::<CupertinoWheelState>()
        );
        assert!(
            app.world()
                .entity(wheel_entity)
                .contains::<CupertinoWheelLayout>()
        );
    }
    assert!(
        app.world()
            .entity(date_column_wheel(&app, picker, CupertinoDateColumn::Hour))
            .contains::<CupertinoWheelState>()
    );
}

#[test]
fn date_picker_height_override_centres_the_wheels() {
    let mut app = pickers_test_app();
    let initial = CupertinoDateTime::new(2026, 6, 15, 0, 0, 0);
    let picker = spawn_date_picker(
        &mut app,
        &CupertinoDatePicker::new(CupertinoDatePickerMode::Date, initial).height(150.0),
    );

    let node = app.world().entity(picker).get::<Node>().unwrap();
    assert_eq!(node.height, Val::Px(150.0));
    for wheel_entity in children_of(&app, picker) {
        let state = wheel(&app, wheel_entity);
        assert_eq!(state.drum_height(), 150.0);
        // The selection bar stays centred: (150 - 32) / 2.
        assert_eq!(state.selection_overlay_top(), 59.0);
    }

    // Invalid overrides keep the parent-filled default (CUP-03);
    // the 216 dp reference remains only the drum-height fallback
    // until layout measures the parent.
    let picker = spawn_date_picker(
        &mut app,
        &CupertinoDatePicker::new(CupertinoDatePickerMode::Date, initial).height(-1.0),
    );
    assert_eq!(
        app.world().entity(picker).get::<Node>().unwrap().height,
        Val::Percent(100.0)
    );
    for wheel_entity in children_of(&app, picker) {
        let state = wheel(&app, wheel_entity);
        assert_eq!(state.drum_height(), DATE_PICKER_HEIGHT);
    }
}

#[test]
fn date_picker_column_drag_emits_the_timestamp_payload() {
    let mut app = pickers_test_app();
    let initial = CupertinoDateTime::new(2024, 6, 15, 13, 30, 0);
    let picker = spawn_date_picker(
        &mut app,
        &CupertinoDatePicker::new(CupertinoDatePickerMode::Time, initial)
            .use_24h_format(true)
            .minimum_year(2000)
            .maximum_year(2030),
    );
    let log = observe_date_time_changes(&mut app, picker);
    let hour_wheel = date_column_wheel(&app, picker, CupertinoDateColumn::Hour);

    drag(&mut app, hour_wheel, Vec2::new(0.0, -DEFAULT_ITEM_EXTENT));
    app.update();

    let expected = CupertinoDateTime::new(2024, 6, 15, 14, 30, 0).timestamp_secs();
    assert_eq!(
        *log.lock().expect("date time change log"),
        vec![(picker, expected)]
    );
}

#[test]
fn date_column_programmatic_scroll_timings_match_flutter() {
    use bevy_ui_cupertino::components::pickers::{
        CupertinoWheelMotionPhase, DATE_COLUMN_SCROLL_DURATION_SECS, MERIDIEM_SCROLL_DURATION_SECS,
    };
    use bevy_ui_cupertino::foundation::EasingCurve;

    let state = CupertinoDatePickerState::new(
        CupertinoDatePickerMode::Time,
        CupertinoDateTime::new(2024, 6, 15, 13, 30, 0),
    );
    assert_eq!(
        state.column_scroll_animation(CupertinoDateColumn::DayPeriod),
        (MERIDIEM_SCROLL_DURATION_SECS, EasingCurve::EaseOut)
    );
    assert_eq!(
        state.column_scroll_animation(CupertinoDateColumn::Hour),
        (DATE_COLUMN_SCROLL_DURATION_SECS, EasingCurve::EaseInOut)
    );
    assert!((DATE_COLUMN_SCROLL_DURATION_SECS - 0.2).abs() < f32::EPSILON);
    assert!((MERIDIEM_SCROLL_DURATION_SECS - 0.3).abs() < f32::EPSILON);

    // A programmatic state change starts the timed column scroll.
    let mut app = pickers_test_app();
    let picker = spawn_date_picker(
        &mut app,
        &CupertinoDatePicker::new(
            CupertinoDatePickerMode::Time,
            CupertinoDateTime::new(2024, 6, 15, 13, 30, 0),
        )
        .use_24h_format(true)
        .minimum_year(2000)
        .maximum_year(2030),
    );
    let hour_wheel_entity = date_column_wheel(&app, picker, CupertinoDateColumn::Hour);
    app.world_mut()
        .entity_mut(picker)
        .get_mut::<CupertinoDatePickerState>()
        .expect("date state")
        .set_date_time(CupertinoDateTime::new(2024, 6, 15, 16, 30, 0));
    app.update();

    let hour_wheel = wheel(&app, hour_wheel_entity);
    assert_eq!(
        hour_wheel.motion_phase(),
        CupertinoWheelMotionPhase::TimedScroll
    );
    assert_eq!(hour_wheel.offset(), 13.0, "scroll starts from the old hour");
}

#[test]
fn date_column_keyboard_moves_the_focused_column() {
    let mut app = pickers_test_app();
    let initial = CupertinoDateTime::new(2024, 6, 15, 13, 30, 0);
    let picker = spawn_date_picker(
        &mut app,
        &CupertinoDatePicker::new(CupertinoDatePickerMode::Time, initial)
            .use_24h_format(true)
            .minimum_year(2000)
            .maximum_year(2030),
    );
    let log = observe_date_time_changes(&mut app, picker);
    let hour_wheel = date_column_wheel(&app, picker, CupertinoDateColumn::Hour);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(hour_wheel, FocusCause::Navigated);

    // ArrowDown on the focused hour column advances the hour by one and
    // reports the new timestamp.
    press_key(&mut app, hour_wheel, KeyCode::ArrowDown);
    settle(&mut app);
    let expected = CupertinoDateTime::new(2024, 6, 15, 14, 30, 0).timestamp_secs();
    assert_eq!(
        *log.lock().expect("date time change log"),
        vec![(picker, expected)]
    );
    assert_eq!(wheel(&app, hour_wheel).selected_index(), 14);
    assert_eq!(
        app.world()
            .entity(picker)
            .get::<CupertinoDatePickerState>()
            .expect("date picker state")
            .date_time(),
        CupertinoDateTime::new(2024, 6, 15, 14, 30, 0)
    );

    // End on the same column jumps to the last hour row (23).
    press_key(&mut app, hour_wheel, KeyCode::End);
    settle(&mut app);
    assert_eq!(wheel(&app, hour_wheel).selected_index(), 23);
    assert_eq!(
        app.world()
            .entity(picker)
            .get::<CupertinoDatePickerState>()
            .expect("date picker state")
            .date_time(),
        CupertinoDateTime::new(2024, 6, 15, 23, 30, 0)
    );
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive spawn/paint/jump scenario over the unbounded medium column"
)]
fn unbounded_date_column_virtualizes_to_a_slot_pool() {
    let mut app = pickers_test_app();
    let picker = spawn_date_picker(
        &mut app,
        &CupertinoDatePicker::new(
            CupertinoDatePickerMode::DateAndTime,
            CupertinoDateTime::new(2024, 6, 15, 13, 30, 0),
        ),
    );

    let (centred_index, labels, centred_label, target_index, target_labels, target_label) = {
        let state = app
            .world()
            .entity(picker)
            .get::<CupertinoDatePickerState>()
            .expect("date picker state");
        // CUP-14: unbounded range spans the full representable
        // range (`-9999-01-01..=9999-12-31`, 7,304,484 days),
        // bounded only by explicit min/max — never the legacy
        // anchor ±3660 days window. Labels are read per pool slot
        // through `column_label_at`, not materialized wholesale.
        let expected_count =
            usize::try_from(days_from_civil(9999, 12, 31) - days_from_civil(-9999, 1, 1) + 1)
                .expect("representable day count fits usize");
        assert_eq!(
            state.column_item_count(CupertinoDateColumn::Date),
            expected_count
        );
        assert_eq!(expected_count, 7_304_484);
        // The initial date is the centred row.
        let centred_index = state
            .selected_index(CupertinoDateColumn::Date)
            .expect("selected date row");
        let window = |state: &CupertinoDatePickerState, centre: usize| -> Vec<String> {
            (centre - 5..=centre + 5)
                .map(|index| state.column_label_at(CupertinoDateColumn::Date, index))
                .collect()
        };
        let labels = window(state, centred_index);
        let centred_label = labels[5].clone();
        // Sixteen days past the initial date — beyond where any
        // anchor-relative drift could hide, still one window.
        let target_index = centred_index + 16;
        let target_labels = window(state, target_index);
        let target_label = target_labels[5].clone();
        (
            centred_index,
            labels,
            centred_label,
            target_index,
            target_labels,
            target_label,
        )
    };

    // The whole four-column picker (7.3M date rows plus hour/minute/
    // meridiem wheels) materializes only its slot pools.
    let subtree = descendants(&app, picker).len();
    assert!(subtree < 100, "picker subtree has {subtree} entities");

    let date_wheel = date_column_wheel(&app, picker, CupertinoDateColumn::Date);
    let column = app
        .world()
        .entity(date_wheel)
        .get::<CupertinoWheelLayout>()
        .expect("date wheel layout")
        .column;
    let slots = children_of(&app, column);
    assert_eq!(slots.len(), 11, "7 visible slots + 2 buffer on each side");
    assert!(
        slots.iter().all(|slot| app
            .world()
            .entity(*slot)
            .contains::<CupertinoWheelItemText>()),
        "every column child is a pool slot"
    );
    let slot_texts = |app: &App| -> Vec<String> {
        slots
            .iter()
            .map(|slot| app.world().entity(*slot).get::<Text>().unwrap().0.clone())
            .collect()
    };
    // Centred on the initial date: the pool window starts 5 rows above it.
    assert_eq!(slot_texts(&app), labels);
    assert_eq!(
        app.world()
            .entity(date_wheel)
            .get::<AccessibilityNode>()
            .expect("date wheel a11y")
            .label(),
        Some(centred_label.as_str())
    );

    // Scroll the date wheel sixteen days forward: the same eleven
    // slots recycle onto the new window, and the accessibility
    // label follows.
    super::jump_wheel_to(
        &mut app,
        date_wheel,
        i64::try_from(target_index).expect("date row index fits i64"),
    );
    app.update();
    app.update();

    assert_eq!(wheel(&app, date_wheel).selected_index(), target_index);
    assert_eq!(slot_texts(&app), target_labels);
    let centred = slots
        .iter()
        .copied()
        .find(|slot| {
            app.world()
                .entity(*slot)
                .get::<CupertinoWheelItemText>()
                .is_some_and(|item| item.logical_index == Some(target_index))
        })
        .expect("centred pool slot");
    // Centred original hides behind its band copy at full opacity.
    assert_eq!(
        app.world()
            .entity(centred)
            .get::<CupertinoWheelItemText>()
            .unwrap()
            .opacity,
        0.0
    );
    let band_colour = super::helpers::band_copy_color(
        &mut app,
        date_wheel,
        bevy_ui_cupertino::components::pickers::BandContainerKind::Band,
        &target_label,
    )
    .expect("centred band copy");
    assert_eq!(band_colour.to_srgba().alpha, 1.0);
    assert_eq!(
        app.world()
            .entity(date_wheel)
            .get::<AccessibilityNode>()
            .expect("date wheel a11y")
            .label(),
        Some(target_label.as_str())
    );

    // CUP-14 scroll proof beyond the legacy window: jump 4000 days
    // past the initial date (the old ±3660 cap) and confirm the
    // owner state reports that calendar day at the initial time.
    let far_index = centred_index + 4000;
    super::jump_wheel_to(
        &mut app,
        date_wheel,
        i64::try_from(far_index).expect("date row index fits i64"),
    );
    app.update();
    app.update();
    app.update();
    assert_eq!(wheel(&app, date_wheel).selected_index(), far_index);
    let (far_year, far_month, far_day) = civil_from_days(days_from_civil(2024, 6, 15) + 4000);
    let far_state = app
        .world()
        .entity(picker)
        .get::<CupertinoDatePickerState>()
        .expect("date picker state");
    assert_eq!(
        far_state.date_time(),
        CupertinoDateTime::new(far_year, far_month, far_day, 13, 30, 0)
    );
    assert_eq!(
        slot_texts(&app),
        (far_index - 5..=far_index + 5)
            .map(|index| far_state.column_label_at(CupertinoDateColumn::Date, index))
            .collect::<Vec<String>>()
    );
}

#[test]
fn semantics_labels_match_flutters_column_formatters() {
    // WP-12 C33: hour "3 o'clock", minute "1 minute"/"5 minutes",
    // month by localized wide name (Flutter `localizations.dart:446-456`).
    let initial = CupertinoDateTime::new(2024, 6, 15, 15, 5, 30);
    let state = CupertinoDatePickerState::new(CupertinoDatePickerMode::DateAndTime, initial);
    let hours = state.column_semantics_labels(CupertinoDateColumn::Hour);
    assert_eq!(hours.len(), 24);
    assert_eq!(hours[15], "3 o'clock");
    assert_eq!(hours[0], "12 o'clock");
    let minutes = state.column_semantics_labels(CupertinoDateColumn::Minute);
    assert_eq!(minutes[1], "1 minute");
    assert_eq!(minutes[5], "5 minutes");
    let months = state.column_semantics_labels(CupertinoDateColumn::Month);
    assert_eq!(months[5], "June");
    let periods = state.column_semantics_labels(CupertinoDateColumn::DayPeriod);
    assert_eq!(periods, ["AM", "PM"]);
}

#[test]
fn wheel_semantics_value_actions_and_loop_max() {
    // Spawned wheel roots announce the column semantics label as
    // their AccessKit value, advertise Increment/Decrement, and a
    // looping hour wheel carries no numeric maximum (C33).
    let mut app = pickers_test_app();
    let picker = spawn_date_picker(
        &mut app,
        &CupertinoDatePicker::new(
            CupertinoDatePickerMode::Time,
            CupertinoDateTime::new(2024, 6, 15, 15, 5, 0),
        ),
    );
    let hour_wheel = date_column_wheel(&app, picker, CupertinoDateColumn::Hour);
    let node = app
        .world()
        .entity(hour_wheel)
        .get::<AccessibilityNode>()
        .expect("hour wheel a11y")
        .clone();
    assert_eq!(node.value(), Some("3 o'clock"));
    assert_eq!(node.max_numeric_value(), None, "looping wheel: no maximum");
    assert!(node.supports_action(accesskit::Action::Increment));
    assert!(node.supports_action(accesskit::Action::Decrement));

    // Semantics Increment jumps +1 (to 16:00, "4 o'clock") and reports.
    let events: Arc<Mutex<Vec<i64>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    app.world_mut()
        .entity_mut(picker)
        .observe(move |event: On<CupertinoDateTimeChanged>| {
            sink.lock().expect("event sink").push(event.timestamp_secs);
        });
    app.world_mut()
        .trigger(bevy_ui_cupertino::foundation::SemanticsIncrement {
            entity: hour_wheel,
            value: None,
        });
    app.update();
    let state = app
        .world()
        .entity(picker)
        .get::<CupertinoDatePickerState>()
        .expect("date state");
    assert_eq!(state.date_time().hour, 16);
    assert_eq!(events.lock().expect("event sink").len(), 1);
    let node = app
        .world()
        .entity(hour_wheel)
        .get::<AccessibilityNode>()
        .expect("hour wheel a11y");
    assert_eq!(node.value(), Some("4 o'clock"));
}

#[test]
fn maximum_year_is_honoured_without_the_current_year_override() {
    // WP-12 C29: an explicit maximumYear below the initial year is
    // no longer silently raised to the current year.
    let state = CupertinoDatePickerState::new(
        CupertinoDatePickerMode::Date,
        CupertinoDateTime::new(2024, 6, 15, 0, 0, 0),
    )
    .with_maximum_year(2020);
    let labels = state.column_labels(CupertinoDateColumn::Year);
    assert_eq!(labels.last().map(String::as_str), Some("2020"));
}

#[test]
fn date_mode_drops_seconds_and_lands_at_midnight() {
    // WP-12 C28: reported values never carry seconds; date mode
    // normalizes to midnight even with a 15:00 input.
    let mut state = CupertinoDatePickerState::new(
        CupertinoDatePickerMode::Date,
        CupertinoDateTime::new(2024, 6, 15, 15, 30, 45),
    );
    assert_eq!(
        state.set_date_time(CupertinoDateTime::new(2024, 6, 16, 15, 30, 45)),
        Some(CupertinoDateTime::new(2024, 6, 16, 0, 0, 0))
    );
    // Time mode drops seconds but keeps the time of day.
    let mut time_state = CupertinoDatePickerState::new(
        CupertinoDatePickerMode::Time,
        CupertinoDateTime::new(2024, 6, 15, 15, 30, 45),
    );
    assert_eq!(
        time_state.set_column_index(CupertinoDateColumn::Minute, 6),
        Some(CupertinoDateTime::new(2024, 6, 15, 15, 6, 0))
    );
}

#[test]
fn date_columns_read_the_date_time_picker_text_style() {
    // WP-12 C34: date-picker rows size from `date_time_picker`, not
    // the plain-picker style.
    use bevy_ui_cupertino::components::pickers::CupertinoWheelItemText as ItemText;
    use bevy_ui_cupertino::foundations::theme::{CupertinoTextStyle, CupertinoTextThemeData};

    let mut app = pickers_test_app();
    let theme = CupertinoThemeData::default().with_text_theme(
        CupertinoTextThemeData::default()
            .with_date_time_picker(CupertinoTextStyle::new(30.0, 600, 0.0)),
    );
    // The resource theme is the one the live font sync re-derives
    // from (WP-16), so install the same value the spawn reads.
    app.insert_resource(theme.clone());
    let parent = root(&mut app);
    let picker = {
        let mut commands = app.world_mut().commands();
        CupertinoDatePicker::new(
            CupertinoDatePickerMode::Date,
            CupertinoDateTime::new(2024, 6, 15, 0, 0, 0),
        )
        .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let month_wheel = date_column_wheel(&app, picker, CupertinoDateColumn::Month);
    let column = app
        .world()
        .entity(month_wheel)
        .get::<CupertinoWheelLayout>()
        .expect("month wheel layout")
        .column;
    let slot = children_of(&app, column)
        .into_iter()
        .find(|child| app.world().entity(*child).contains::<ItemText>())
        .expect("month pool slot");
    let font = app
        .world()
        .entity(slot)
        .get::<bevy::text::TextFont>()
        .expect("row font");
    assert_eq!(font.font_size, bevy::text::FontSize::Px(30.0));
    assert_eq!(font.weight, bevy::text::FontWeight(600));
}

#[test]
fn time_separator_is_a_plain_node_without_focus_or_semantics() {
    // C33: the `:` separator is a static centred text node — no wheel
    // state, no tab stop, no spin-button accessibility node.
    let mut app = pickers_test_app();
    let picker = spawn_date_picker(
        &mut app,
        &CupertinoDatePicker::new(
            CupertinoDatePickerMode::Time,
            CupertinoDateTime::new(2024, 6, 15, 13, 30, 0),
        )
        .use_24h_format(true)
        .time_separator(true)
        .minimum_year(2000)
        .maximum_year(2030),
    );

    let separator = descendants(&app, picker)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<Text>()
                .is_some_and(|text| text.0 == ":")
        })
        .expect("time separator node");
    let entity = app.world().entity(separator);
    assert!(entity.get::<CupertinoWheelState>().is_none());
    assert!(entity.get::<AccessibilityNode>().is_none());
    assert!(
        entity
            .get::<bevy::input_focus::tab_navigation::TabIndex>()
            .is_none()
    );
}
