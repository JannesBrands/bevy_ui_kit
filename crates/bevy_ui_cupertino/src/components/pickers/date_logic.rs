//! Pure date-validity arithmetic of the date picker (WP-4, C31/C32).
//!
//! Flutter never reports a calendar day whose *interval*
//! `[day, day + 1)` does not overlap `[minimumDate, maximumDate]`, nor a
//! day that does not exist in its month (`date_picker.dart:1607-1616`,
//! `_isCurrentDateValid`; the hour analogue is `_isValidHour` at
//! `date_picker.dart:919-932`).
//!
//! These helpers are the timestamp-level core of that rule, shared by
//! the reporting gate, the settle normalization, and the per-row
//! greying in `date_picker.rs`, so the three paths can never drift
//! apart.

use bevy_ui_foundation::date::{
    MonthWidth, WeekdayWidth, civil_date, format_month_name, format_weekday,
};

use crate::foundations::localization::{CupertinoLocalizations, default_localizations};

use super::DATE_COLUMN_UNBOUNDED_DAYS;
use super::date_picker::{CupertinoDateColumn, CupertinoDatePickerMode, CupertinoDatePickerState};
use super::date_time::{CupertinoDateTime, civil_from_days, days_from_civil, days_in_month};

/// Forward settle-scan bound for predicate-rejected days, in days
/// (the legacy `±3660` days constant from `metrics.rs`; CUP-14
/// removed it as a column bound, the scan bound stays).
const PREDICATE_SETTLE_SCAN_LIMIT: i64 = DATE_COLUMN_UNBOUNDED_DAYS;

/// Linear month index (`year * 12 + month - 1`) for month scans.
pub(super) fn month_key(year: i32, month: u32) -> i64 {
    i64::from(year) * 12 + i64::from(month) - 1
}

/// Inverse of [`month_key`]: `(year, month)` with month in `1..=12`.
fn month_from_key(key: i64) -> (i32, u32) {
    let year = key.div_euclid(12);
    let month = u32::try_from(key.rem_euclid(12) + 1).unwrap_or(1);
    (i32::try_from(year).unwrap_or_default(), month)
}

/// `true` when `(year, month, day)` is a real calendar date (month in
/// `1..=12`, day within the month) — `2024-02-29` passes, `2023-02-29`
/// and `2024-02-31` do not (Flutter's `minSelectedDate.day ==
/// selectedDay` carry check, `date_picker.dart:1615`).
#[must_use]
pub(super) fn is_real_calendar_date(year: i32, month: u32, day: u32) -> bool {
    let month_days = days_in_month(year, month);
    month_days > 0 && day >= 1 && day <= month_days
}

/// Epoch day of a (possibly unreal) calendar date, with the same
/// carry-over as [`super::days_from_civil`] (`2024-02-31` is the epoch
/// day of `2024-03-02`).
#[must_use]
pub(super) fn epoch_day(date: CupertinoDateTime) -> i64 {
    days_from_civil(date.year, date.month, date.day)
}

/// Unix-seconds start of an epoch day.
#[must_use]
const fn day_start_secs(epoch: i64) -> i64 {
    epoch.saturating_mul(86_400)
}

/// `true` when the half-open day interval `[epoch, epoch + 1)` overlaps
/// the closed instant range `[minimum, maximum]` (either bound may be
/// absent): a day is selectable while some instant inside it is in
/// range, e.g. `minimum = Jan 15 12:00` still admits Jan 15
/// (`date_picker.dart:1609-1615`).
#[must_use]
pub(super) fn day_interval_overlaps(
    epoch: i64,
    minimum: Option<CupertinoDateTime>,
    maximum: Option<CupertinoDateTime>,
) -> bool {
    interval_overlaps(
        day_start_secs(epoch),
        day_start_secs(epoch.saturating_add(1)),
        minimum,
        maximum,
    )
}

/// `true` when the half-open month interval `[first, next month)`
/// overlaps `[minimum, maximum]`.
#[must_use]
pub(super) fn month_interval_overlaps(
    year: i32,
    month: u32,
    minimum: Option<CupertinoDateTime>,
    maximum: Option<CupertinoDateTime>,
) -> bool {
    let first = days_from_civil(year, month, 1);
    // Not `days_from_civil(year + 1, 1, 1)`: at the top of the
    // representable range that clamps back to `9999-01-01`, before
    // `first`. `first + days_in_month` is the exact half-open end for
    // every valid `(year, month)`, December 9999 and leap Februaries
    // included.
    let next = first.saturating_add(i64::from(days_in_month(year, month)));
    interval_overlaps(
        day_start_secs(first),
        day_start_secs(next),
        minimum,
        maximum,
    )
}

/// `true` when the instant `value` lies inside `[minimum, maximum]`
/// (inclusive both ends; `date_picker.dart:830-833`).
#[must_use]
pub(super) fn instant_in_range(
    value: CupertinoDateTime,
    minimum: Option<CupertinoDateTime>,
    maximum: Option<CupertinoDateTime>,
) -> bool {
    let value = value.timestamp_secs();
    minimum.is_none_or(|minimum| value >= minimum.timestamp_secs())
        && maximum.is_none_or(|maximum| value <= maximum.timestamp_secs())
}

/// `true` when the hour starting at `hour_start` (a full timestamp)
/// overlaps `[minimum, maximum]` (half-open `[start, start + 1h)`,
/// `date_picker.dart:919-932`).
#[must_use]
pub(super) fn hour_interval_overlaps(
    hour_start: CupertinoDateTime,
    minimum: Option<CupertinoDateTime>,
    maximum: Option<CupertinoDateTime>,
) -> bool {
    let start = hour_start.timestamp_secs();
    interval_overlaps(start, start.saturating_add(3_600), minimum, maximum)
}

/// Shared half-open `[start, end)` vs closed `[minimum, maximum]`
/// overlap test on Unix seconds.
fn interval_overlaps(
    start: i64,
    end: i64,
    minimum: Option<CupertinoDateTime>,
    maximum: Option<CupertinoDateTime>,
) -> bool {
    minimum.is_none_or(|minimum| minimum.timestamp_secs() < end)
        && maximum.is_none_or(|maximum| maximum.timestamp_secs() >= start)
}

/// Copies `value` into `slot` only when they differ, returning whether
/// a write happened (used by the live date-picker localization pass).
fn update_localized<T: PartialEq + Clone>(slot: &mut T, value: &T) -> bool {
    if slot == value {
        false
    } else {
        slot.clone_from(value);
        true
    }
}

impl CupertinoDatePickerState {
    /// Applies the runtime localization strings from `localizations`
    /// (AM/PM labels, today label, and hour/minute semantics formats)
    /// and reports whether any field changed. `date_order` is left
    /// untouched (spawn-shaped column layout).
    pub(super) fn apply_localization_strings(
        &mut self,
        localizations: &CupertinoLocalizations,
    ) -> bool {
        let mut changed = false;
        changed |= update_localized(&mut self.am_label, &localizations.am_label);
        changed |= update_localized(&mut self.pm_label, &localizations.pm_label);
        changed |= update_localized(&mut self.today_label, &localizations.today_label);
        changed |= update_localized(
            &mut self.hour_semantics_format,
            &localizations.date_picker_hour_semantics_format,
        );
        changed |= update_localized(
            &mut self.minute_singular_semantics_format,
            &localizations.date_picker_minute_singular_semantics_format,
        );
        changed |= update_localized(
            &mut self.minute_semantics_format,
            &localizations.date_picker_minute_semantics_format,
        );
        changed
    }

    /// Whether `candidate` may be reported to the host right now
    /// (WP-4 C31/C32): a real calendar day whose interval overlaps
    /// `[minimum, maximum]` (date/month-year modes) or an instant
    /// inside the range (time modes), and accepted by the installed
    /// predicate. Mirrors Flutter's `_onSelectedItemChange` gate
    /// (`date_picker.dart:830-841`) and `_isCurrentDateValid`
    /// (`date_picker.dart:1607-1616`).
    #[must_use]
    pub fn is_reportable(&self, candidate: CupertinoDateTime) -> bool {
        match self.mode {
            CupertinoDatePickerMode::Date => {
                is_real_calendar_date(candidate.year, candidate.month, candidate.day)
                    && day_interval_overlaps(epoch_day(candidate), self.minimum, self.maximum)
                    && self.predicate_accepts_day(candidate)
            }
            CupertinoDatePickerMode::MonthYear => {
                month_interval_overlaps(candidate.year, candidate.month, self.minimum, self.maximum)
                    && self.month_has_selectable_day(candidate.year, candidate.month)
            }
            CupertinoDatePickerMode::Time | CupertinoDatePickerMode::DateAndTime => {
                instant_in_range(candidate, self.minimum, self.maximum)
                    && self.predicate_accepts_day(candidate)
            }
        }
    }

    /// Whether row `index` of `column` is selectable (WP-4 C32):
    /// unreal or out-of-range rows are invalid (painted
    /// `inactiveGray` and excluded from semantics by the paint sync,
    /// Flutter `_themeTextStyle(isValid:)` + `ExcludeSemantics`,
    /// `date_picker.dart:56-61,1476-1491`); hour/minute rows follow
    /// `_isValidHour`/instant rules (`date_picker.dart:919-932,1045-1057`).
    #[must_use]
    pub fn row_is_valid(&self, column: CupertinoDateColumn, index: usize) -> bool {
        let selected = self.date_time;
        match column {
            CupertinoDateColumn::Month => {
                let month = u32::try_from(index).unwrap_or_default() + 1;
                month_interval_overlaps(selected.year, month, self.minimum, self.maximum)
                    && self.month_has_selectable_day(selected.year, month)
            }
            CupertinoDateColumn::Day => {
                let day = u32::try_from(index).unwrap_or_default() + 1;
                is_real_calendar_date(selected.year, selected.month, day)
                    && day_interval_overlaps(
                        days_from_civil(selected.year, selected.month, day),
                        self.minimum,
                        self.maximum,
                    )
                    && self.predicate_accepts_day(CupertinoDateTime {
                        day,
                        ..selected.date_only()
                    })
            }
            CupertinoDateColumn::Year => {
                let year = self
                    .minimum_year
                    .saturating_add(i32::try_from(index).unwrap_or(i32::MAX));
                let within_bounds = self.minimum.is_none_or(|minimum| minimum.year <= year)
                    && self.maximum.is_none_or(|maximum| maximum.year >= year);
                within_bounds
                    && (!self.has_selectable_day_predicate() || self.year_has_selectable_day(year))
            }
            CupertinoDateColumn::Date => {
                let epoch = self
                    .range_start_day
                    .saturating_add(i64::try_from(index).unwrap_or(i64::MAX));
                let (year, month, day) = civil_from_days(epoch);
                day_interval_overlaps(epoch, self.minimum, self.maximum)
                    && self.predicate_accepts_day(CupertinoDateTime::new(year, month, day, 0, 0, 0))
            }
            CupertinoDateColumn::Hour => {
                let hour = self.hour_value_for_index(u32::try_from(index).unwrap_or_default());
                hour_interval_overlaps(self.selected_date_with(hour, 0), self.minimum, self.maximum)
            }
            CupertinoDateColumn::Minute => instant_in_range(
                self.selected_date_with(
                    selected.hour,
                    u32::try_from(index).unwrap_or_default() * self.minute_interval,
                ),
                self.minimum,
                self.maximum,
            ),
            CupertinoDateColumn::DayPeriod => {
                let meridiem = u32::try_from(index).unwrap_or_default().min(1);
                let hour = Self::hour_value_for(
                    self.physical_hour_index(),
                    meridiem,
                    self.meridiem_region,
                );
                hour_interval_overlaps(self.selected_date_with(hour, 0), self.minimum, self.maximum)
            }
            CupertinoDateColumn::TimeSeparator => true,
        }
    }

    /// The selected calendar date (carry-normalized) at `hour:minute`.
    fn selected_date_with(&self, hour: u32, minute: u32) -> CupertinoDateTime {
        let (year, month, day) = civil_from_days(epoch_day(self.date_time));
        CupertinoDateTime {
            year,
            month,
            day,
            hour,
            minute,
            second: 0,
        }
    }

    /// Whether the mode's predicate acceptance holds for `value`
    /// (month granularity in month-year mode).
    pub(super) fn mode_predicate_accepts(&self, value: CupertinoDateTime) -> bool {
        match self.mode {
            CupertinoDatePickerMode::MonthYear => {
                self.month_has_selectable_day(value.year, value.month)
            }
            CupertinoDatePickerMode::Date
            | CupertinoDatePickerMode::Time
            | CupertinoDatePickerMode::DateAndTime => self.predicate_accepts_day(value),
        }
    }

    /// Whether any real day of `(year, month)` both overlaps
    /// `[minimum, maximum]` and passes the predicate.
    fn month_has_selectable_day(&self, year: i32, month: u32) -> bool {
        let month_days = days_in_month(year, month);
        (1..=month_days).any(|day| {
            let epoch = days_from_civil(year, month, day);
            day_interval_overlaps(epoch, self.minimum, self.maximum)
                && self.predicate_accepts_day(CupertinoDateTime::new(year, month, day, 0, 0, 0))
        })
    }

    /// Whether any month of `year` has a selectable day.
    fn year_has_selectable_day(&self, year: i32) -> bool {
        (1..=12_u32).any(|month| self.month_has_selectable_day(year, month))
    }

    /// First selectable day strictly after `value` (settle scan,
    /// C31/C32): bounded by `maximum`'s day when set, else by the
    /// legacy ±[`DATE_COLUMN_UNBOUNDED_DAYS`] scan bound (not a
    /// column bound since CUP-14). `None` in time mode (its
    /// calendar day is the fixed initial date).
    pub(super) fn scan_forward_selectable(
        &self,
        value: CupertinoDateTime,
    ) -> Option<CupertinoDateTime> {
        match self.mode {
            CupertinoDatePickerMode::Time => None,
            CupertinoDatePickerMode::MonthYear => {
                let start_key = month_key(value.year, value.month);
                let limit_key = self.maximum.map_or(start_key + 120, |maximum| {
                    month_key(maximum.year, maximum.month)
                });
                let mut key = start_key + 1;
                while key <= limit_key {
                    let (year, month) = month_from_key(key);
                    if self.month_has_selectable_day(year, month) {
                        return Some(CupertinoDateTime::new(year, month, 1, 0, 0, 0));
                    }
                    key += 1;
                }
                None
            }
            CupertinoDatePickerMode::Date | CupertinoDatePickerMode::DateAndTime => {
                let start_epoch = epoch_day(value);
                let ceiling = start_epoch.saturating_add(PREDICATE_SETTLE_SCAN_LIMIT);
                let limit = self
                    .maximum
                    .map_or(ceiling, |maximum| ceiling.min(epoch_day(maximum)));
                let mut epoch = start_epoch + 1;
                while epoch <= limit {
                    let (year, month, day) = civil_from_days(epoch);
                    let candidate = CupertinoDateTime {
                        hour: value.hour,
                        minute: value.minute,
                        ..CupertinoDateTime::new(year, month, day, 0, 0, 0)
                    };
                    let candidate = if self.mode == CupertinoDatePickerMode::Date {
                        candidate.date_only()
                    } else {
                        candidate
                    };
                    if day_interval_overlaps(epoch, self.minimum, self.maximum)
                        && self.predicate_accepts_day(candidate)
                        && (self.mode == CupertinoDatePickerMode::Date
                            || instant_in_range(candidate, self.minimum, self.maximum))
                    {
                        return Some(candidate);
                    }
                    epoch += 1;
                }
                None
            }
        }
    }

    /// Single-row label of `column` at `index` against an explicit
    /// `today` (the medium column's today marker): the per-index
    /// body of `column_labels`, shared so the lazily generated pool
    /// labels (CUP-14) and a host-requested whole-column
    /// materialization can never drift apart. Indices clamp into
    /// the column range; an empty column yields `""`.
    pub(super) fn column_label_at_with_today(
        &self,
        column: CupertinoDateColumn,
        index: usize,
        today: CupertinoDateTime,
    ) -> String {
        let count = self.column_item_count(column);
        if count == 0 {
            return String::new();
        }
        let index = index.min(count - 1);
        match column {
            CupertinoDateColumn::Month => {
                let month = u8::try_from(index + 1).unwrap_or_default();
                format_month_name(self.date_time.year, month, &self.locale, MonthWidth::Wide)
            }
            CupertinoDateColumn::Day
                if self.show_day_of_week && self.mode == CupertinoDatePickerMode::Date =>
            {
                // Flutter `datePickerDayOfMonth(day, dayOfWeek)`:
                // "Mon 1" in US English (`localizations.dart:434-440`),
                // the weekday of the currently selected year/month.
                let day = u32::try_from(index).unwrap_or(u32::MAX) + 1;
                let epoch = days_from_civil(self.date_time.year, self.date_time.month, day);
                let (year, month, weekday_day) = civil_from_days(epoch);
                let weekday = civil_date(
                    year,
                    u8::try_from(month).unwrap_or(1),
                    u8::try_from(weekday_day).unwrap_or(1),
                )
                .map(|date| format_weekday(date, &self.locale, WeekdayWidth::Abbreviated));
                weekday.map_or_else(|| day.to_string(), |weekday| format!("{weekday} {day}"))
            }
            CupertinoDateColumn::Day => (index + 1).to_string(),
            CupertinoDateColumn::Year => self
                .minimum_year
                .saturating_add(i32::try_from(index).unwrap_or(i32::MAX))
                .to_string(),
            CupertinoDateColumn::Date => {
                let (year, month, day) = civil_from_days(
                    self.range_start_day
                        .saturating_add(i64::try_from(index).unwrap_or(i64::MAX)),
                );
                // Flutter `date_picker.dart:900-902`: today's row
                // reads `todayLabel` instead of the medium date, and
                // every other row calls `datePickerMediumDate`
                // (`localizations.dart:460-464` MMMEd, e.g.
                // "Sat Aug 31", day padded right to two columns —
                // CUP-F09).
                if (year, month, day) == (today.year, today.month, today.day) {
                    return self.today_label.clone();
                }
                let date = CupertinoDateTime {
                    year,
                    month,
                    day,
                    hour: 0,
                    minute: 0,
                    second: 0,
                };
                civil_date(
                    year,
                    u8::try_from(month).unwrap_or(1),
                    u8::try_from(day).unwrap_or(1),
                )
                .map_or_else(
                    || date.medium_date_label_with_locale(&self.locale),
                    |civil| {
                        default_localizations()
                            .date_picker_medium_date_with_locale(&civil, &self.locale)
                    },
                )
            }
            CupertinoDateColumn::Hour if self.use_24h => index.to_string(),
            CupertinoDateColumn::Hour => {
                // Display hour under the current flip mapping
                // (Flutter `_buildHourPicker` children,
                // `date_picker.dart:985-1000`).
                let hour = self.hour_value_for_index(u32::try_from(index).unwrap_or_default());
                ((hour + 11) % 12 + 1).to_string()
            }
            CupertinoDateColumn::Minute => format!(
                "{:02}",
                u32::try_from(index).unwrap_or_default() * self.minute_interval
            ),
            // Foundation `Locale` exposes no meridiem formatter, so
            // AM/PM come from the state's snapshot (WP-13).
            CupertinoDateColumn::DayPeriod => {
                if index == 0 {
                    self.am_label.clone()
                } else {
                    self.pm_label.clone()
                }
            }
            CupertinoDateColumn::TimeSeparator => ":".to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn month_interval_overlaps_december_9999_with_minimum_in_9999() {
        // `first + days_in_month` is the exact half-open month end:
        // cross-check it against the next month's first epoch day for
        // a common year, a leap year (February), and the top year
        // (December 9999 has no representable next month to compare).
        for year in [2023_i32, 2024, 9999] {
            for month in 1..=12_u32 {
                if year == 9999 && month == 12 {
                    continue;
                }
                let expected_next = if month == 12 {
                    days_from_civil(year.saturating_add(1), 1, 1)
                } else {
                    days_from_civil(year, month.saturating_add(1), 1)
                };
                assert_eq!(
                    days_from_civil(year, month, 1)
                        .saturating_add(i64::from(days_in_month(year, month))),
                    expected_next,
                    "half-open end of {year}-{month:02}"
                );
            }
        }

        let minimum = CupertinoDateTime::new(9999, 6, 1, 0, 0, 0);
        assert!(
            month_interval_overlaps(9999, 12, Some(minimum), None),
            "December 9999 overlaps a June 9999 minimum"
        );

        let state = CupertinoDatePickerState::new(
            CupertinoDatePickerMode::MonthYear,
            CupertinoDateTime::new(9999, 12, 1, 0, 0, 0),
        )
        .with_minimum(minimum);
        assert!(
            state.row_is_valid(CupertinoDateColumn::Month, 11),
            "month index 11 (December) of 9999 is valid"
        );
        assert!(
            state.is_reportable(CupertinoDateTime::new(9999, 12, 1, 0, 0, 0)),
            "December 9999 is reportable with a June 9999 minimum"
        );
    }
}
