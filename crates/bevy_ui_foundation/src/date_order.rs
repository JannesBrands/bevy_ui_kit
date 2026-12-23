//! Date/time column-order types for date-picker widgets.
//!
//! These are the system-agnostic counterparts of Flutter's
//! `DatePickerDateOrder` and `DatePickerDateTimeOrder`
//! (`cupertino/localizations.dart:22-65`).
//!
//! They describe the left-to-right order of a date picker's columns,
//! so both design crates (and any host locale) can speak about the
//! same orders without either design crate depending on the other.
//!
//! The types are pure data — no locale derivation lives here. A host
//! or a localizations resource picks the order explicitly, exactly
//! like Flutter's `CupertinoLocalizations.datePickerDateOrder`
//! getter.

/// Order of the columns inside a date picker in date mode
/// (Flutter `DatePickerDateOrder`, `cupertino/localizations.dart:45-65`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum DatePickerDateOrder {
    /// Order of the columns, from left to right: day, month, year.
    ///
    /// Example: 12 | March | 1996.
    Dmy,
    /// Order of the columns, from left to right: month, day, year
    /// (the US-English default, `localizations.dart:467`).
    ///
    /// Example: March | 12 | 1996.
    #[default]
    Mdy,
    /// Order of the columns, from left to right: year, month, day.
    ///
    /// Example: 1996 | March | 12.
    Ymd,
    /// Order of the columns, from left to right: year, day, month.
    ///
    /// Example: 1996 | 12 | March.
    Ydm,
}

impl DatePickerDateOrder {
    /// Every date-column order in Flutter declaration order
    /// (`localizations.dart:49-64`).
    pub const ALL: [Self; 4] = [Self::Dmy, Self::Mdy, Self::Ymd, Self::Ydm];
}

/// Order of the columns inside a date-time picker
/// (Flutter `DatePickerDateTimeOrder`, `cupertino/localizations.dart:22-42`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum DatePickerDateTimeOrder {
    /// Order of the columns, from left to right: date, hour, minute,
    /// AM/PM (the US-English default, `localizations.dart:470-471`).
    ///
    /// Example: Fri Aug 31 | 02 | 08 | PM.
    #[default]
    DateTimeDayPeriod,
    /// Order of the columns, from left to right: date, AM/PM, hour,
    /// minute.
    ///
    /// Example: Fri Aug 31 | PM | 02 | 08.
    DateDayPeriodTime,
    /// Order of the columns, from left to right: hour, minute, AM/PM,
    /// date.
    ///
    /// Example: 02 | 08 | PM | Fri Aug 31.
    TimeDayPeriodDate,
    /// Order of the columns, from left to right: AM/PM, hour, minute,
    /// date.
    ///
    /// Example: PM | 02 | 08 | Fri Aug 31.
    DayPeriodTimeDate,
}

impl DatePickerDateTimeOrder {
    /// Every date-time-column order in Flutter declaration order
    /// (`localizations.dart:26-41`).
    pub const ALL: [Self; 4] = [
        Self::DateTimeDayPeriod,
        Self::DateDayPeriodTime,
        Self::TimeDayPeriodDate,
        Self::DayPeriodTimeDate,
    ];
}

#[cfg(test)]
mod tests {
    use super::{DatePickerDateOrder, DatePickerDateTimeOrder};

    #[test]
    fn defaults_match_flutter_us_english() {
        // `DefaultCupertinoLocalizations` (`localizations.dart:467,470-471`):
        // `datePickerDateOrder => mdy`,
        // `datePickerDateTimeOrder => date_time_dayPeriod`.
        assert_eq!(DatePickerDateOrder::default(), DatePickerDateOrder::Mdy);
        assert_eq!(
            DatePickerDateTimeOrder::default(),
            DatePickerDateTimeOrder::DateTimeDayPeriod
        );
    }

    #[test]
    fn all_lists_every_variant_exactly_once() {
        assert_eq!(
            DatePickerDateOrder::ALL,
            [
                DatePickerDateOrder::Dmy,
                DatePickerDateOrder::Mdy,
                DatePickerDateOrder::Ymd,
                DatePickerDateOrder::Ydm,
            ]
        );
        assert_eq!(
            DatePickerDateTimeOrder::ALL,
            [
                DatePickerDateTimeOrder::DateTimeDayPeriod,
                DatePickerDateTimeOrder::DateDayPeriodTime,
                DatePickerDateTimeOrder::TimeDayPeriodDate,
                DatePickerDateTimeOrder::DayPeriodTimeDate,
            ]
        );
    }
}
