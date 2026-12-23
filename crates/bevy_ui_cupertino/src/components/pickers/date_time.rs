//! Date/time value type and proleptic-Gregorian date arithmetic used by the
//! pickers.

use bevy_ui_foundation::date::{self as foundation_date, Date, Locale, MonthWidth, WeekdayWidth};

// ── Date math ─────────────────────────────────────────────────────────────

/// Three-letter month abbreviations in `1..=12` order.
///
/// Legacy English table kept for public API compatibility (and as the
/// unreachable out-of-range fallback of [`medium_date_label`]); picker labels
/// are now formatted through `bevy_ui_foundation::date` for the active locale.
/// Kept undeprecated because `medium_date_label`'s internal fallback uses it.
pub const MONTH_ABBREVIATIONS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Three-letter weekday abbreviations, Sunday first.
///
/// Legacy English table kept for public API compatibility (and as the
/// unreachable out-of-range fallback of [`medium_date_label`]); picker labels
/// are now formatted through `bevy_ui_foundation::date` for the active locale.
/// Kept undeprecated because `medium_date_label`'s internal fallback uses it.
pub const WEEKDAY_ABBREVIATIONS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

/// Smallest year the underlying jiff `Date` type can represent
/// (`-9999-01-01`).
pub const MIN_DATE_YEAR: i32 = -9999;

/// Largest year the underlying jiff `Date` type can represent.
///
/// The year column is bounded by this value (CUP-15): Flutter's
/// builder leaves `maximumYear` open above, but a
/// [`CupertinoDateTime`] cannot represent years past 9999, so
/// labels and timestamps stay consistent only inside `1..=9999`.
pub const MAX_DATE_YEAR: i32 = 9999;

/// Smallest date the underlying jiff `Date` type can represent.
const MIN_JIFF_YMD: (i32, u32, u32) = (MIN_DATE_YEAR, 1, 1);
/// Largest date the underlying jiff `Date` type can represent.
const MAX_JIFF_YMD: (i32, u32, u32) = (MAX_DATE_YEAR, 12, 31);

/// Epoch-day bounds of the representable jiff range (`-9999-01-01`
/// through `9999-12-31`), derived from the foundation civil date.
fn representable_epoch_bounds() -> (i64, i64) {
    let epoch_day = |year: i32, month: u8, day: u8| {
        foundation_date::civil_date(year, month, day)
            .map_or_default(foundation_date::to_unix_epoch_day)
    };
    (
        i64::from(epoch_day(MIN_DATE_YEAR, 1, 1)),
        i64::from(epoch_day(MAX_DATE_YEAR, 12, 31)),
    )
}

/// Normalizes `(year, month)` with a 1-based, possibly out-of-range month
/// into `(year, month)` with `month` in `1..=12`, clamping the year to the
/// range a jiff [`Date`] can represent.
fn normalized_year_month(year: i32, month: u32) -> (i32, u8) {
    let total_months = i64::from(year) * 12 + i64::from(month) - 1;
    let normalized_year = total_months
        .div_euclid(12)
        .clamp(i64::from(MIN_JIFF_YMD.0), i64::from(MAX_JIFF_YMD.0));
    let year = i32::try_from(normalized_year).unwrap_or_default();
    let month = u8::try_from(total_months.rem_euclid(12) + 1).unwrap_or(1);
    (year, month)
}

/// Epoch day (days since `1970-01-01`) for `(year, month, day)` with carry-over:
/// the day is an offset from the first of the (normalized) month, so
/// `2024-02-31` is the epoch day of `2024-03-02` and day `0` is the last day
/// of the previous month.
fn carried_epoch_day(year: i32, month: u32, day: u32) -> i64 {
    let (year, month) = normalized_year_month(year, month);
    let first_epoch = foundation_date::civil_date(year, month, 1)
        .map_or_default(foundation_date::to_unix_epoch_day);
    let days = i64::from(first_epoch).saturating_add(i64::from(day).saturating_sub(1));
    // CUP-15: clamp to the representable range so a timestamp derived
    // from carried-over fields can never disagree with the clamped
    // `(year, month, day)` triple [`ymd_from_epoch_day`] reports for
    // the same epoch day (label vs. timestamp consistency).
    let (min_epoch, max_epoch) = representable_epoch_bounds();
    days.clamp(min_epoch, max_epoch)
}

/// Converts an epoch day back to a jiff [`Date`], when it lies in range.
fn date_from_epoch_day(days: i64) -> Option<Date> {
    i32::try_from(days)
        .ok()
        .and_then(foundation_date::from_unix_epoch_day)
}

/// Converts an epoch day to a `(year, month, day)` triple, clamping days
/// outside the representable jiff range to its bounds.
fn ymd_from_epoch_day(days: i64) -> (i32, u32, u32) {
    match date_from_epoch_day(days) {
        Some(date) => (
            i32::from(date.year()),
            u32::from(u8::try_from(date.month()).unwrap_or_default()),
            u32::from(u8::try_from(date.day()).unwrap_or_default()),
        ),
        None if days < 0 => MIN_JIFF_YMD,
        None => MAX_JIFF_YMD,
    }
}

/// Returns `true` for a Gregorian leap year.
#[must_use]
pub const fn is_leap_year(year: i32) -> bool {
    foundation_date::is_leap_year(year)
}

/// Returns the number of days in `month` of `year`, or `0` for an invalid
/// month.
#[must_use]
pub fn days_in_month(year: i32, month: u32) -> u32 {
    let month = u8::try_from(month).unwrap_or_default();
    foundation_date::days_in_month(year, month).map_or_default(u32::from)
}

/// Converts a proleptic Gregorian date to days since `1970-01-01`.
///
/// Out-of-range months and days are carried into neighbouring units, so
/// `2024-02-31` is `2024-03-02`; use [`CupertinoDateTime::new`] for the
/// normalized value type.
#[must_use]
pub fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
    carried_epoch_day(year, month, day)
}

/// Converts days since `1970-01-01` back to a proleptic Gregorian
/// `(year, month, day)`, the inverse of [`days_from_civil`]. Days outside
/// the representable jiff range clamp to its bounds.
#[must_use]
pub fn civil_from_days(days: i64) -> (i32, u32, u32) {
    ymd_from_epoch_day(days)
}

/// Returns the weekday of a day count, `0` = Sunday through `6` = Saturday.
#[must_use]
pub fn weekday_from_days(days: i64) -> u32 {
    date_from_epoch_day(days).map_or_else(
        || u32::try_from(days.saturating_add(4).rem_euclid(7)).unwrap_or_default(),
        |date| u32::from(foundation_date::weekday_sunday0(date)),
    )
}

/// Normalized civil date of `date` after Dart-style carry-over, clamped to
/// the range a jiff [`Date`] can represent by [`civil_from_days`].
fn normalized_civil_date(date: CupertinoDateTime) -> Option<Date> {
    let days = carried_epoch_day(date.year, date.month, date.day);
    let (year, month, day) = civil_from_days(days);
    foundation_date::civil_date(
        year,
        u8::try_from(month).unwrap_or(1),
        u8::try_from(day).unwrap_or(1),
    )
}

/// Formats the medium date label used by the date-and-time wheel, e.g.
/// `"Fri, Aug 31"`.
///
/// This is the legacy English label: the foundation's medium pattern for
/// `en` is `"Aug 31, 2024"` (abbreviated month, day, year; no weekday), which
/// differs in shape, so the legacy output is composed from the abbreviated
/// weekday and month names plus the day of month to stay byte-identical.
#[must_use]
pub fn medium_date_label(date: CupertinoDateTime) -> String {
    let locale = Locale::default();
    normalized_civil_date(date).map_or_else(
        || {
            let days = carried_epoch_day(date.year, date.month, date.day);
            let (_, month, day) = civil_from_days(days);
            let weekday = WEEKDAY_ABBREVIATIONS[(weekday_from_days(days) as usize).min(6)];
            let month = MONTH_ABBREVIATIONS[(month.saturating_sub(1) as usize).min(11)];
            format!("{weekday}, {month} {day}")
        },
        |civil| {
            let weekday =
                foundation_date::format_weekday(civil, &locale, WeekdayWidth::Abbreviated);
            let month = foundation_date::format_month_name(
                i32::from(civil.year()),
                u8::try_from(civil.month()).unwrap_or(1),
                &locale,
                MonthWidth::Abbreviated,
            );
            format!("{weekday}, {month} {}", civil.day())
        },
    )
}

/// Formats the medium date label for `locale` through the foundation's ICU
/// medium pattern (`bevy_ui_foundation::date::format_date_medium`).
///
/// Unlike [`medium_date_label`], which preserves its legacy English shape
/// byte-identically, this compatibility helper follows the locale's own ICU
/// medium pattern, field order, and punctuation (for example `de-DE` renders
/// `2024-08-31` as `"31.08.2024"`). The date picker's visible medium column
/// uses [`CupertinoLocalizations::date_picker_medium_date_with_locale`]
/// instead — Flutter's `MMMEd` `datePickerMediumDate` token
/// (`localizations.dart:460-464`, e.g. `"Sat Aug 31"`, no comma with the
/// day padded right to two columns).
///
/// [`CupertinoLocalizations::date_picker_medium_date_with_locale`]:
/// crate::foundations::localization::CupertinoLocalizations::date_picker_medium_date_with_locale
#[must_use]
pub(super) fn medium_date_label_with_locale(date: CupertinoDateTime, locale: &Locale) -> String {
    normalized_civil_date(date).map_or_else(
        || medium_date_label(date),
        |civil| foundation_date::format_date_medium(civil, locale),
    )
}

/// Today's wall-clock date at UTC midnight.
///
/// There is no timezone source in the headless core (mirroring the
/// foundation date module's UTC civil arithmetic), so "today" for the
/// medium column's today label is the UTC calendar day of the system
/// clock.
#[must_use]
pub fn today_utc() -> CupertinoDateTime {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| i64::try_from(duration.as_secs()).unwrap_or(0));
    CupertinoDateTime::from_unix_secs(secs).date_only()
}

/// Screen-reader label of a displayed hour (Flutter
/// `datePickerHourSemanticsLabel`: `"$hour o'clock"`).
#[must_use]
pub fn hour_semantics_label(display_hour: u32) -> String {
    format!("{display_hour} o'clock")
}

/// Screen-reader label of a minute value (Flutter
/// `datePickerMinuteSemanticsLabel`: `"1 minute"` / `"$minute minutes"`).
#[must_use]
pub fn minute_semantics_label(minute: u32) -> String {
    if minute == 1 {
        "1 minute".to_owned()
    } else {
        format!("{minute} minutes")
    }
}

// ── Date/time value ───────────────────────────────────────────────────────

/// A calendar date and wall-clock time without a time zone.
///
/// Field values are normalized on construction (like Dart's `DateTime`):
/// `CupertinoDateTime::new(2024, 2, 31, 0, 0, 0)` is `2024-03-02`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CupertinoDateTime {
    /// Proleptic Gregorian year.
    pub year: i32,
    /// Month in `1..=12`.
    pub month: u32,
    /// Day of month in `1..=31`.
    pub day: u32,
    /// Hour in `0..=23`.
    pub hour: u32,
    /// Minute in `0..=59`.
    pub minute: u32,
    /// Second in `0..=59`.
    pub second: u32,
}

impl Default for CupertinoDateTime {
    fn default() -> Self {
        Self::from_unix_secs(0)
    }
}

impl CupertinoDateTime {
    /// Creates a normalized date/time value.
    ///
    /// Months, days, and time fields may overflow or underflow and are carried
    /// into the neighbouring unit, mirroring Dart's `DateTime` constructor
    /// (`month` is 1-based, `month = 0` means December of the previous year).
    #[must_use]
    pub fn new(year: i32, month: u32, day: u32, hour: u32, minute: u32, second: u32) -> Self {
        let (year, month) = normalized_year_month(year, month);
        let days = carried_epoch_day(year, u32::from(month), day);
        let secs = days
            .saturating_mul(86_400)
            .saturating_add(i64::from(hour).saturating_mul(3_600))
            .saturating_add(i64::from(minute).saturating_mul(60))
            .saturating_add(i64::from(second));
        Self::from_unix_secs(secs)
    }

    /// Creates a value from Unix seconds (UTC wall clock, no time zone).
    #[must_use]
    pub fn from_unix_secs(secs: i64) -> Self {
        let days = secs.div_euclid(86_400);
        let secs_of_day = secs.rem_euclid(86_400);
        let (year, month, day) = civil_from_days(days);
        Self {
            year,
            month,
            day,
            hour: u32::try_from(secs_of_day / 3_600).unwrap_or_default(),
            minute: u32::try_from((secs_of_day % 3_600) / 60).unwrap_or_default(),
            second: u32::try_from(secs_of_day % 60).unwrap_or_default(),
        }
    }

    /// Returns the Unix timestamp of this wall-clock value, in seconds.
    #[must_use]
    pub fn timestamp_secs(self) -> i64 {
        carried_epoch_day(self.year, self.month, self.day)
            .saturating_mul(86_400)
            .saturating_add(i64::from(self.hour).saturating_mul(3_600))
            .saturating_add(i64::from(self.minute).saturating_mul(60))
            .saturating_add(i64::from(self.second))
    }

    /// Returns the value with the time-of-day reset to midnight.
    #[must_use]
    pub const fn date_only(self) -> Self {
        Self {
            hour: 0,
            minute: 0,
            second: 0,
            ..self
        }
    }

    /// Returns the value with a replaced time of day.
    #[must_use]
    pub const fn with_time(self, hour: u32, minute: u32, second: u32) -> Self {
        Self {
            hour,
            minute,
            second,
            ..self
        }
    }

    /// Returns the weekday, `0` = Sunday through `6` = Saturday.
    #[must_use]
    pub fn weekday(self) -> u32 {
        weekday_from_days(carried_epoch_day(self.year, self.month, self.day))
    }

    /// Legacy English medium date label, e.g. `"Fri, Aug 31"`.
    ///
    /// Equivalent to the free [`medium_date_label`] function.
    #[must_use]
    pub fn medium_date_label(self) -> String {
        medium_date_label(self)
    }

    /// Medium date label for `locale`, formatted through the foundation's
    /// ICU medium pattern.
    #[must_use]
    pub fn medium_date_label_with_locale(self, locale: &Locale) -> String {
        medium_date_label_with_locale(self, locale)
    }

    /// Returns `true` when this value lies within `minimum..=maximum`.
    #[must_use]
    pub fn is_between(self, minimum: Option<Self>, maximum: Option<Self>) -> bool {
        minimum.is_none_or(|minimum| self >= minimum)
            && maximum.is_none_or(|maximum| self <= maximum)
    }
}
