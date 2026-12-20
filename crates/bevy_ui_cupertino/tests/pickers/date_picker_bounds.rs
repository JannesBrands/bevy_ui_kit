//! Date picker column-bounds tests (CUP-14/CUP-15), split out of
//! `date_picker.rs` to keep that file under the 1,000-line limit.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use bevy_ui_cupertino::components::pickers::{
    CupertinoDateColumn, CupertinoDatePickerMode, CupertinoDatePickerState, CupertinoDateTime,
    civil_from_days, days_from_civil,
};

/// The Flutter `datePickerMediumDate` `MMMEd` token the visible medium
/// column paints (CUP-F09).
fn expected_medium_label(state: &CupertinoDatePickerState, date: CupertinoDateTime) -> String {
    let date = date.date_only();
    let civil = bevy_ui_cupertino::foundation::date::civil_date(
        date.year,
        u8::try_from(date.month).expect("month fits u8"),
        u8::try_from(date.day).expect("day fits u8"),
    )
    .expect("valid representable civil date");
    bevy_ui_cupertino::foundations::localization::CupertinoLocalizations::default()
        .date_picker_medium_date_with_locale(&civil, state.locale())
}

#[test]
fn unbounded_medium_column_reaches_beyond_the_legacy_3660_day_window() {
    // CUP-14 (Flutter `date_picker.dart:877-898`): the medium
    // builder computes any index, bounded only by min/max; the old
    // anchor ±3660 days cap (~10 years) must not stop the column.
    let initial = CupertinoDateTime::new(2024, 6, 15, 13, 30, 0);
    let mut state = CupertinoDatePickerState::new(CupertinoDatePickerMode::DateAndTime, initial);
    let centred = state
        .selected_index(CupertinoDateColumn::Date)
        .expect("selected date row");
    assert!(
        centred > 4000,
        "centred row sits far past the legacy window"
    );
    let anchor_epoch = days_from_civil(2024, 6, 15);
    for offset in [3661_i64, 4000, -3661, -4000] {
        let index = usize::try_from(i64::try_from(centred).expect("centred fits i64") + offset)
            .expect("offset row fits usize");
        let (year, month, day) = civil_from_days(anchor_epoch + offset);
        let expected = CupertinoDateTime::new(year, month, day, 13, 30, 0);
        assert_eq!(
            state.set_column_index(CupertinoDateColumn::Date, index),
            Some(expected),
            "offset {offset} days from the initial date"
        );
        assert_eq!(
            state.column_label_at(CupertinoDateColumn::Date, index),
            expected_medium_label(&state, expected),
            "label at offset {offset}"
        );
        // Back to the initial date for the next probe.
        assert_eq!(
            state.set_column_index(CupertinoDateColumn::Date, centred),
            Some(initial)
        );
    }
    // The unbounded column ends are the representable range ends.
    let last = state.column_item_count(CupertinoDateColumn::Date) - 1;
    assert_eq!(
        state.column_label_at(CupertinoDateColumn::Date, 0),
        expected_medium_label(&state, CupertinoDateTime::new(-9999, 1, 1, 0, 0, 0))
    );
    assert_eq!(
        state.column_label_at(CupertinoDateColumn::Date, last),
        expected_medium_label(&state, CupertinoDateTime::new(9999, 12, 31, 0, 0, 0))
    );
}

#[test]
fn bounded_medium_column_spans_only_minimum_through_maximum() {
    // CUP-14: with both bounds set, the medium column is exactly
    // the inclusive day span between them (Flutter's builder
    // returns `null` outside, `date_picker.dart:893-898`).
    let minimum = CupertinoDateTime::new(2024, 6, 10, 0, 0, 0);
    let maximum = CupertinoDateTime::new(2024, 6, 20, 23, 59, 0);
    let mut state = CupertinoDatePickerState::new(CupertinoDatePickerMode::DateAndTime, minimum)
        .with_minimum(minimum)
        .with_maximum(maximum)
        .with_time_separator(false);
    // set_date_time clamps the initial midnight into range; move to
    // the 15th at 13:30 as the centred row instead.
    assert_eq!(
        state.set_date_time(CupertinoDateTime::new(2024, 6, 15, 13, 30, 0)),
        Some(CupertinoDateTime::new(2024, 6, 15, 13, 30, 0))
    );
    assert_eq!(state.column_item_count(CupertinoDateColumn::Date), 11);
    assert_eq!(state.selected_index(CupertinoDateColumn::Date), Some(5));
    assert_eq!(
        state.column_label_at(CupertinoDateColumn::Date, 0),
        expected_medium_label(&state, minimum)
    );
    assert_eq!(
        state.column_label_at(CupertinoDateColumn::Date, 10),
        expected_medium_label(&state, maximum)
    );
    assert_eq!(
        state.set_column_index(CupertinoDateColumn::Date, 10),
        Some(CupertinoDateTime::new(2024, 6, 20, 13, 30, 0))
    );
}

#[test]
fn year_column_bounds_clamp_to_1_through_9999() {
    // CUP-15 (Flutter `date_picker.dart:304-305,1580-1587`): the
    // year column is `minimumYear..=maximumYear` with the top open
    // — here capped at the representable 9999 instead of a
    // materialized `initial_year + 100` fallback, and the bottom
    // clamped at 1. Labels and timestamps agree at both ends.
    let capped = CupertinoDatePickerState::new(
        CupertinoDatePickerMode::Date,
        CupertinoDateTime::new(2024, 6, 15, 0, 0, 0),
    )
    .with_maximum_year(12345);
    assert_eq!(capped.maximum_year(), Some(9999));
    assert_eq!(capped.column_item_count(CupertinoDateColumn::Year), 9999);
    assert_eq!(
        capped.column_label_at(CupertinoDateColumn::Year, 9998),
        "9999"
    );
    assert_eq!(capped.column_label_at(CupertinoDateColumn::Year, 0), "1");

    let mut state = CupertinoDatePickerState::new(
        CupertinoDatePickerMode::Date,
        CupertinoDateTime::new(2024, 6, 15, 0, 0, 0),
    );
    assert_eq!(
        state.set_column_index(CupertinoDateColumn::Year, 9998),
        Some(CupertinoDateTime::new(9999, 6, 15, 0, 0, 0))
    );
    assert_eq!(
        state.timestamp_secs(),
        days_from_civil(9999, 6, 15) * 86_400
    );

    // The < 1 clamp is reachable without Flutter's assert in modes
    // the assert does not cover (dateAndTime has no year column).
    let floored = CupertinoDatePickerState::new(
        CupertinoDatePickerMode::DateAndTime,
        CupertinoDateTime::new(2024, 6, 15, 0, 0, 0),
    )
    .with_minimum_year(0)
    .with_maximum_year(0);
    assert_eq!(floored.minimum_year(), 1);
    assert_eq!(floored.maximum_year(), Some(1));

    let single = CupertinoDatePickerState::new(
        CupertinoDatePickerMode::Date,
        CupertinoDateTime::new(2024, 6, 15, 0, 0, 0),
    )
    .with_minimum_year(20_000);
    assert_eq!(single.minimum_year(), 9999);
    assert_eq!(
        single.column_labels(CupertinoDateColumn::Year),
        vec!["9999"]
    );
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "minimumYear must be >= 1")]
fn minimum_year_below_one_asserts_in_date_mode_like_flutter() {
    // Flutter `date_picker.dart:334-338`: `minimumYear >= 1` is an
    // assert in date/monthYear modes (release builds clamp to 1,
    // covered by `year_column_bounds_clamp_to_1_through_9999`).
    let _ = CupertinoDatePickerState::new(
        CupertinoDatePickerMode::Date,
        CupertinoDateTime::new(2024, 6, 15, 0, 0, 0),
    )
    .with_minimum_year(0);
}

#[test]
fn date_time_out_of_range_values_clamp_consistently() {
    // CUP-15: a year past the representable range clamps the same
    // way in the fields, the epoch day, and the timestamp, so the
    // medium label and the reported timestamp cannot diverge.
    let raw = CupertinoDateTime {
        year: 12_000,
        month: 6,
        day: 15,
        hour: 0,
        minute: 0,
        second: 0,
    };
    assert_eq!(
        civil_from_days(days_from_civil(raw.year, raw.month, raw.day)),
        (9999, 6, 15)
    );
    assert_eq!(raw.timestamp_secs(), days_from_civil(9999, 6, 15) * 86_400);
    // Day carry-over past the representable end saturates at the
    // last representable day instead of overflowing the range.
    assert_eq!(
        civil_from_days(days_from_civil(9999, 12, 1000)),
        (9999, 12, 31)
    );
    assert_eq!(
        days_from_civil(9999, 12, 1000),
        days_from_civil(9999, 12, 31)
    );
    let normalized = CupertinoDateTime::new(10_000, 1, 1, 0, 0, 0);
    assert_eq!(
        (normalized.year, normalized.month, normalized.day),
        (9999, 1, 1)
    );
}
