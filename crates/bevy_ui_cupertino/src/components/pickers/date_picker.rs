//! Date-picker selection state: column layout, labels, clamping, and the
//! meridiem mapping between the hour wheel and the AM/PM wheel.

use std::sync::Arc;

use bevy_ui_foundation::DatePickerDateOrder;
use bevy_ui_foundation::date::Locale;

use crate::foundations::localization::CupertinoLocalizations;

use super::date_logic::{epoch_day, month_interval_overlaps, month_key};
use super::{
    Component, CupertinoChangeReportingBehavior, CupertinoDateTime, CupertinoDateTimeChanged,
    DATE_COLUMN_SCROLL_DURATION_SECS, DEFAULT_ITEM_EXTENT, EasingCurve, Entity, MAX_DATE_YEAR,
    MERIDIEM_SCROLL_DURATION_SECS, MIN_DATE_YEAR, civil_from_days, days_from_civil, days_in_month,
};

// ── Date picker ─────────────────────────────────────────────────────────

/// Lowest year the year column can show (CUP-15): Flutter's
/// `minimumYear` default (`date_picker.dart:304`, asserted `>= 1` for
/// the date/month-year modes at `:334-338`).
const YEAR_COLUMN_MIN: i32 = 1;

/// Highest year the year column can show (CUP-15).
///
/// Flutter leaves `maximumYear` open above
/// (`date_picker.dart:1591-1593`, builder returns `null` only past an
/// explicit maximum), but a [`CupertinoDateTime`] tops out at the
/// representable year 9999, so the open-ended column ends there instead
/// of at a materialized `initial_year + 100` fallback.
const YEAR_COLUMN_MAX: i32 = MAX_DATE_YEAR;

/// Display mode of a [`super::CupertinoDatePicker`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum CupertinoDatePickerMode {
    /// Hour, minute, and (in 12 h format) AM/PM.
    Time,
    /// Month, day, and year.
    Date,
    /// Medium date column plus time columns (the default).
    #[default]
    DateAndTime,
    /// Month and year.
    MonthYear,
}

/// One wheel column of a [`super::CupertinoDatePicker`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoDateColumn {
    /// Month name column (`1..=12`).
    Month,
    /// Day-of-month column (`1..=31`, clamped on selection).
    Day,
    /// Year column.
    Year,
    /// Medium date column used by the date-and-time mode.
    Date,
    /// Hour column.
    Hour,
    /// Minute column.
    Minute,
    /// AM/PM column.
    DayPeriod,
    /// `:` separator column.
    TimeSeparator,
}

/// Column order of the date columns in [`CupertinoDatePickerMode::Date`]
/// and [`CupertinoDatePickerMode::MonthYear`] modes (Flutter
/// `DatePickerDateOrder`, `localizations.dart:45-62`).
///
/// Flutter defaults to the locale's order
/// (`CupertinoLocalizations.datePickerDateOrder`, US English `mdy`);
/// this crate defaults to [`Self::Mdy`] and treats a locale-derived
/// default as a later refinement (WP-4/C32 simplification).
///
/// In month-year mode `mdy`/`dmy` both yield month|year and
/// `ymd`/`ydm` both yield year|month (`date_picker.dart:2028-2044`).
///
/// RTL themes mirror the logical order through the root's `RowReverse`
/// flex direction at spawn, exactly like Flutter's layout delegate
/// (`date_picker.dart:84-129`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum CupertinoDateOrder {
    /// Month, day, year (US English default).
    #[default]
    Mdy,
    /// Day, month, year.
    Dmy,
    /// Year, month, day.
    Ymd,
    /// Year, day, month.
    Ydm,
}

impl From<DatePickerDateOrder> for CupertinoDateOrder {
    /// Maps the foundation order (the form
    /// [`CupertinoLocalizations`](crate::foundations::localization::CupertinoLocalizations)
    /// carries) onto the picker's column order, variant for variant.
    fn from(order: DatePickerDateOrder) -> Self {
        match order {
            DatePickerDateOrder::Dmy => Self::Dmy,
            DatePickerDateOrder::Mdy => Self::Mdy,
            DatePickerDateOrder::Ymd => Self::Ymd,
            DatePickerDateOrder::Ydm => Self::Ydm,
        }
    }
}

impl From<CupertinoDateOrder> for DatePickerDateOrder {
    /// Maps the picker's column order back onto the foundation order.
    fn from(order: CupertinoDateOrder) -> Self {
        match order {
            CupertinoDateOrder::Dmy => Self::Dmy,
            CupertinoDateOrder::Mdy => Self::Mdy,
            CupertinoDateOrder::Ymd => Self::Ymd,
            CupertinoDateOrder::Ydm => Self::Ydm,
        }
    }
}

/// Day-selectability predicate of a [`super::CupertinoDatePicker`].
///
/// Flutter `SelectableDayPredicate` (`date_picker.dart:471`): receives
/// the candidate calendar day at midnight and returns whether that
/// day may be reported. Stored as an `Arc` so the state stays `Clone`
/// without a closure type parameter (foundation `VirtualItemBuildFn`
/// precedent).
pub type CupertinoSelectableDayPredicate =
    dyn Fn(CupertinoDateTime) -> bool + Send + Sync + 'static;

/// Selection state of a [`super::CupertinoDatePicker`].
#[derive(Component, Clone)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "format/enabled/weekday flags are independent Flutter picker parameters"
)]
pub struct CupertinoDatePickerState {
    pub(super) mode: CupertinoDatePickerMode,
    pub(super) date_time: CupertinoDateTime,
    pub(super) minimum: Option<CupertinoDateTime>,
    pub(super) maximum: Option<CupertinoDateTime>,
    pub(super) use_24h: bool,
    pub(super) minute_interval: u32,
    pub(super) minimum_year: i32,
    maximum_year: Option<i32>,
    show_time_separator: bool,
    pub(super) enabled: bool,
    pub(super) item_extent: f32,
    pub(super) change_reporting_behavior: CupertinoChangeReportingBehavior,
    pub(super) locale: Locale,
    pub(super) am_label: String,
    pub(super) pm_label: String,
    pub(super) today_label: String,
    // Nullable semantics formats (WP-28-1/CUP-F09; Flutter's
    // `String?` labels): `None` announces the bare painted value
    // instead of a formatted semantics string.
    pub(super) hour_semantics_format: Option<String>,
    pub(super) minute_singular_semantics_format: Option<String>,
    pub(super) minute_semantics_format: Option<String>,
    pub(super) range_start_day: i64,
    range_len: usize,
    date_order: CupertinoDateOrder,
    pub(super) show_day_of_week: bool,
    selectable_day_predicate: Option<Arc<CupertinoSelectableDayPredicate>>,
    /// Physical 12-hour region (`0` or `1`) the hour wheel index sits
    /// in (`hour_index / 12`), invariant under meridiem flips
    /// (Flutter `meridiemRegion`, `date_picker.dart:714`).
    pub(super) meridiem_region: u32,
    /// Meridiem the user selected (`0` = AM, `1` = PM), authoritative
    /// immediately when a flip starts, before the meridiem wheel's
    /// 300 ms animation finishes (Flutter `selectedAmPm`,
    /// `date_picker.dart:701`).
    pub(super) selected_am_pm: u32,
    /// Widest laid-out row width per column (width per unit font
    /// size), measured from pooled rows by the paint sync and
    /// indexed by [`CupertinoDateColumn`] declaration order: the
    /// monotonic cache behind
    /// [`Self::measured_column_content_width`]'s refinement over
    /// the character-class estimate (Flutter measures every label
    /// with `TextPainter` at build time; Bevy can only measure
    /// rows that have pooled).
    pub(super) measured_content_ratios: [f32; 8],
}

/// Manual `Debug`: the predicate field is a closure trait object and
/// has no `Debug` representation.
impl std::fmt::Debug for CupertinoDatePickerState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CupertinoDatePickerState")
            .field("mode", &self.mode)
            .field("date_time", &self.date_time)
            .field("minimum", &self.minimum)
            .field("maximum", &self.maximum)
            .field("use_24h", &self.use_24h)
            .field("minute_interval", &self.minute_interval)
            .field("minimum_year", &self.minimum_year)
            .field("maximum_year", &self.maximum_year)
            .field("show_time_separator", &self.show_time_separator)
            .field("enabled", &self.enabled)
            .field("item_extent", &self.item_extent)
            .field("change_reporting_behavior", &self.change_reporting_behavior)
            .field("locale", &self.locale)
            .field("range_start_day", &self.range_start_day)
            .field("range_len", &self.range_len)
            .field("date_order", &self.date_order)
            .field("show_day_of_week", &self.show_day_of_week)
            .field(
                "selectable_day_predicate",
                &self.selectable_day_predicate.is_some(),
            )
            .field("meridiem_region", &self.meridiem_region)
            .field("selected_am_pm", &self.selected_am_pm)
            .finish_non_exhaustive()
    }
}

/// Manual `PartialEq`: two states differing only in the predicate
/// closure compare equal (closures have no equality), so a host that
/// swaps only the predicate re-spawns instead of relying on change
/// detection.
impl PartialEq for CupertinoDatePickerState {
    fn eq(&self, other: &Self) -> bool {
        self.mode == other.mode
            && self.date_time == other.date_time
            && self.minimum == other.minimum
            && self.maximum == other.maximum
            && self.use_24h == other.use_24h
            && self.minute_interval == other.minute_interval
            && self.minimum_year == other.minimum_year
            && self.maximum_year == other.maximum_year
            && self.show_time_separator == other.show_time_separator
            && self.enabled == other.enabled
            && self.item_extent == other.item_extent
            && self.change_reporting_behavior == other.change_reporting_behavior
            && self.locale == other.locale
            && self.am_label == other.am_label
            && self.pm_label == other.pm_label
            && self.today_label == other.today_label
            && self.hour_semantics_format == other.hour_semantics_format
            && self.minute_singular_semantics_format == other.minute_singular_semantics_format
            && self.minute_semantics_format == other.minute_semantics_format
            && self.range_start_day == other.range_start_day
            && self.range_len == other.range_len
            && self.date_order == other.date_order
            && self.show_day_of_week == other.show_day_of_week
            && self.meridiem_region == other.meridiem_region
            && self.selected_am_pm == other.selected_am_pm
    }
}

impl CupertinoDatePickerState {
    /// Creates a date picker state for `mode` at `initial`.
    #[must_use]
    pub fn new(mode: CupertinoDatePickerMode, initial: CupertinoDateTime) -> Self {
        let mut state = Self {
            mode,
            date_time: initial,
            minimum: None,
            maximum: None,
            use_24h: false,
            minute_interval: 1,
            minimum_year: 1,
            maximum_year: None,
            show_time_separator: false,
            enabled: true,
            item_extent: DEFAULT_ITEM_EXTENT,
            change_reporting_behavior: CupertinoChangeReportingBehavior::OnScrollUpdate,
            locale: Locale::default(),
            am_label: "AM".to_owned(),
            pm_label: "PM".to_owned(),
            today_label: "Today".to_owned(),
            // Flutter `DefaultCupertinoLocalizations` semantics
            // formats (`localizations.dart:446,452-457`).
            hour_semantics_format: Some("{hour} o'clock".to_owned()),
            minute_singular_semantics_format: Some("{minute} minute".to_owned()),
            minute_semantics_format: Some("{minute} minutes".to_owned()),
            range_start_day: 0,
            range_len: 1,
            date_order: CupertinoDateOrder::default(),
            show_day_of_week: false,
            selectable_day_predicate: None,
            // Initially each physical region maps to the meridiem of
            // the same number (Flutter `date_picker.dart:741-746`).
            meridiem_region: (initial.hour % 24) / 12,
            selected_am_pm: (initial.hour % 24) / 12,
            measured_content_ratios: [0.0; 8],
        };
        state.refresh_range();
        state
    }

    /// Sets the minimum selectable date/time.
    #[must_use]
    pub fn with_minimum(mut self, minimum: CupertinoDateTime) -> Self {
        let physical = self.physical_hour_index();
        self.minimum = Some(minimum);
        self.date_time = self.clamped(self.date_time);
        self.sync_meridiem_to_hour(self.date_time.hour, physical);
        self.refresh_range();
        self
    }

    /// Sets the maximum selectable date/time.
    #[must_use]
    pub fn with_maximum(mut self, maximum: CupertinoDateTime) -> Self {
        let physical = self.physical_hour_index();
        self.maximum = Some(maximum);
        self.date_time = self.clamped(self.date_time);
        self.sync_meridiem_to_hour(self.date_time.hour, physical);
        self.refresh_range();
        self
    }

    /// Switches between 12 h (AM/PM column) and 24 h formats.
    #[must_use]
    pub const fn with_24h_format(mut self, use_24h: bool) -> Self {
        self.use_24h = use_24h;
        if use_24h {
            // The 24 h wheel has no meridiem mapping: the physical
            // index is the hour itself, so the region always matches
            // the selected meridiem (never flipped).
            let meridian = (self.date_time.hour % 24) / 12;
            self.meridiem_region = meridian;
            self.selected_am_pm = meridian;
        }
        self
    }

    /// Sets the minute granularity. Non-factors of 60 are ignored
    /// (asserted in debug builds, mirroring Flutter's assert,
    /// `date_picker.dart:317-321` — C35).
    #[must_use]
    pub const fn with_minute_interval(mut self, minute_interval: u32) -> Self {
        debug_assert!(
            minute_interval > 0 && 60 % minute_interval == 0,
            "minuteInterval must be a positive divisor of 60"
        );
        if minute_interval > 0 && 60 % minute_interval == 0 {
            self.minute_interval = minute_interval;
        }
        self
    }

    /// Sets the lowest year the year column can show.
    ///
    /// CUP-15 bounds the year column to `1..=9999`: Flutter asserts
    /// `minimumYear >= 1` in the date/month-year modes
    /// (`date_picker.dart:334-338`); out-of-range values clamp into
    /// the representable range so the year labels can never diverge
    /// from the clamped [`CupertinoDateTime`] timestamps.
    #[must_use]
    pub fn with_minimum_year(mut self, minimum_year: i32) -> Self {
        debug_assert!(
            !matches!(
                self.mode,
                CupertinoDatePickerMode::Date | CupertinoDatePickerMode::MonthYear
            ) || minimum_year >= YEAR_COLUMN_MIN,
            "minimumYear must be >= 1 in date/monthYear mode (date_picker.dart:334-338)"
        );
        self.minimum_year = minimum_year.clamp(YEAR_COLUMN_MIN, YEAR_COLUMN_MAX);
        self
    }

    /// Sets the highest year the year column can show.
    ///
    /// CUP-15: an explicit maximum is honoured as-is within the
    /// representable range (WP-12 C29 — no silent raise to the
    /// current or initial year), and clamped to `1..=9999` outside
    /// it, mirroring the timestamp clamp in `date_time.rs`.
    #[must_use]
    pub fn with_maximum_year(mut self, maximum_year: i32) -> Self {
        self.maximum_year = Some(maximum_year.clamp(YEAR_COLUMN_MIN, YEAR_COLUMN_MAX));
        self
    }

    /// Inserts a `:` column between the hour and minute columns.
    #[must_use]
    pub const fn with_time_separator(mut self, show: bool) -> Self {
        self.show_time_separator = show;
        self
    }

    /// Enables or disables the picker.
    #[must_use]
    pub const fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Sets the locale used for month names and medium date labels.
    ///
    /// Numeric columns (day, year, hour, minute) stay numeric ASCII digits;
    /// locale digit substitution is out of scope. Spawning snapshots the
    /// theme's locale over this value (see `CupertinoDatePicker::spawn`).
    #[must_use]
    pub fn with_locale(mut self, locale: Locale) -> Self {
        self.locale = locale;
        self
    }

    /// Sets the uniform row extent threaded to every column wheel
    /// (Flutter `itemExtent`, default 32). Non-positive or non-finite
    /// values are ignored.
    #[must_use]
    pub fn with_item_extent(mut self, item_extent: f32) -> Self {
        debug_assert!(
            item_extent > 0.0 && item_extent.is_finite(),
            "itemExtent must be > 0 (picker.dart:98-101)"
        );
        if item_extent.is_finite() && item_extent > 0.0 {
            self.item_extent = item_extent;
        }
        self
    }

    /// Uniform row extent of the column wheels.
    #[must_use]
    pub const fn item_extent(&self) -> f32 {
        self.item_extent
    }

    /// Sets when column changes are reported (Flutter
    /// `changeReportingBehavior`).
    #[must_use]
    pub const fn with_change_reporting_behavior(
        mut self,
        behavior: CupertinoChangeReportingBehavior,
    ) -> Self {
        self.change_reporting_behavior = behavior;
        self
    }

    /// When column changes are reported.
    #[must_use]
    pub const fn change_reporting_behavior(&self) -> CupertinoChangeReportingBehavior {
        self.change_reporting_behavior
    }

    /// Snapshots the localization strings read by the picker's labels
    /// and semantics — AM/PM labels, today label, and hour/minute
    /// semantics formats — from `localizations` (WP-28-1/CUP-F09).
    ///
    /// `date_order` stays a separate builder/spawn snapshot because it
    /// fixes the spawned column layout; use [`Self::with_date_order`]
    /// for it.
    #[must_use]
    pub fn with_localizations(mut self, localizations: &CupertinoLocalizations) -> Self {
        self.apply_localization_strings(localizations);
        self
    }

    /// Snapshots the AM/PM day-period labels (WP-13; the foundation
    /// `Locale` has no meridiem formatter, so these UI strings live on
    /// [`CupertinoLocalizations`](crate::foundations::localization::CupertinoLocalizations)).
    #[must_use]
    pub fn with_day_period_labels(
        mut self,
        am_label: impl Into<String>,
        pm_label: impl Into<String>,
    ) -> Self {
        self.am_label = am_label.into();
        self.pm_label = pm_label.into();
        self
    }

    /// AM day-period label snapshot.
    #[must_use]
    pub fn am_label(&self) -> &str {
        &self.am_label
    }

    /// PM day-period label snapshot.
    #[must_use]
    pub fn pm_label(&self) -> &str {
        &self.pm_label
    }

    /// Sets the label marking today's row in the medium date column
    /// (Flutter `todayLabel`, WP-12 C29).
    #[must_use]
    pub fn with_today_label(mut self, today_label: impl Into<String>) -> Self {
        self.today_label = today_label.into();
        self
    }

    /// Today label snapshot.
    #[must_use]
    pub fn today_label(&self) -> &str {
        &self.today_label
    }

    /// Snapshots the hour/minute semantics-label formats (Flutter
    /// `datePickerHourSemanticsLabel` /
    /// `datePickerMinuteSemanticsLabel`): the hour format carries a
    /// `{hour}` token, the minute formats a `{minute}` token (the
    /// singular one applies to exactly one minute). Defaults are
    /// Flutter's `"{hour} o'clock"` / `"{minute} minute"` /
    /// `"{minute} minutes"`.
    #[must_use]
    pub fn with_hour_minute_semantics_formats(
        mut self,
        hour_format: impl Into<String>,
        minute_singular_format: impl Into<String>,
        minute_format: impl Into<String>,
    ) -> Self {
        self.hour_semantics_format = Some(hour_format.into());
        self.minute_singular_semantics_format = Some(minute_singular_format.into());
        self.minute_semantics_format = Some(minute_format.into());
        self
    }

    /// Snapshots the hour/minute semantics formats verbatim
    /// (WP-28-1/CUP-F09): a `None` branch announces that wheel's
    /// bare painted value instead of a formatted label.
    #[must_use]
    pub fn with_hour_minute_semantics_formats_option(
        mut self,
        hour_format: Option<String>,
        minute_singular_format: Option<String>,
        minute_format: Option<String>,
    ) -> Self {
        self.hour_semantics_format = hour_format;
        self.minute_singular_semantics_format = minute_singular_format;
        self.minute_semantics_format = minute_format;
        self
    }

    /// Sets the date column order (Flutter `dateOrder`,
    /// `date_picker.dart:292-308`); the default is
    /// [`CupertinoDateOrder::Mdy`] until a locale-derived default is
    /// wired (WP-4/C32 simplification).
    #[must_use]
    pub const fn with_date_order(mut self, date_order: CupertinoDateOrder) -> Self {
        self.date_order = date_order;
        self
    }

    /// Configured date column order.
    #[must_use]
    pub const fn date_order(&self) -> CupertinoDateOrder {
        self.date_order
    }

    /// Shows the weekday abbreviation beside the day number in
    /// [`CupertinoDatePickerMode::Date`] mode (Flutter
    /// `showDayOfWeek`, `date_picker.dart:310,1473-1475`); asserted in
    /// debug builds to be date mode only, like Flutter.
    #[must_use]
    pub fn with_show_day_of_week(mut self, show: bool) -> Self {
        debug_assert!(
            self.mode == CupertinoDatePickerMode::Date || !show,
            "showDayOfWeek is only supported in date mode"
        );
        self.show_day_of_week = show;
        self
    }

    /// Whether weekday abbreviations ride beside the day numbers.
    #[must_use]
    pub const fn show_day_of_week(&self) -> bool {
        self.show_day_of_week
    }

    /// Installs the day-selectability predicate (Flutter
    /// `selectableDayPredicate`, `date_picker.dart:314,461-471`):
    /// days it rejects are painted `inactiveGray`, excluded from
    /// reporting, and skipped by the settle-time forward scan.
    /// The predicate receives the candidate day at midnight.
    #[must_use]
    pub fn with_selectable_day_predicate(
        mut self,
        predicate: impl Fn(CupertinoDateTime) -> bool + Send + Sync + 'static,
    ) -> Self {
        self.selectable_day_predicate = Some(Arc::new(predicate));
        self
    }

    /// Whether a day-selectability predicate is installed.
    #[must_use]
    pub fn has_selectable_day_predicate(&self) -> bool {
        self.selectable_day_predicate.is_some()
    }

    /// Whether the installed predicate accepts `date` (always `true`
    /// without one). The predicate is day-granular: it is evaluated
    /// on `date` at midnight, whatever time-of-day the host passes.
    #[must_use]
    pub fn predicate_accepts_day(&self, date: CupertinoDateTime) -> bool {
        self.selectable_day_predicate
            .as_ref()
            .is_none_or(|predicate| predicate(date.date_only()))
    }

    /// Currently selected meridiem: `0` = AM, `1` = PM (Flutter
    /// `selectedAmPm`). Authoritative the moment a flip starts.
    #[must_use]
    pub const fn selected_am_pm(&self) -> u32 {
        self.selected_am_pm
    }

    /// Physical 12-hour region of the hour wheel (`0` or `1`;
    /// Flutter `meridiemRegion`).
    #[must_use]
    pub const fn meridiem_region(&self) -> u32 {
        self.meridiem_region
    }

    /// Whether the physical-region-to-meridiem mapping is flipped
    /// (the hour wheel's labels map onto the opposite meridiem;
    /// Flutter `isHourRegionFlipped`, `date_picker.dart:703`).
    #[must_use]
    pub const fn is_hour_region_flipped(&self) -> bool {
        self.selected_am_pm != self.meridiem_region
    }

    /// Display mode.
    #[must_use]
    pub const fn mode(&self) -> CupertinoDatePickerMode {
        self.mode
    }

    /// Currently selected date/time.
    #[must_use]
    pub const fn date_time(&self) -> CupertinoDateTime {
        self.date_time
    }

    /// Inclusive minimum, if any.
    #[must_use]
    pub const fn minimum(&self) -> Option<CupertinoDateTime> {
        self.minimum
    }

    /// Inclusive maximum, if any.
    #[must_use]
    pub const fn maximum(&self) -> Option<CupertinoDateTime> {
        self.maximum
    }

    /// Whether the picker uses the 24 h format.
    #[must_use]
    pub const fn use_24h_format(&self) -> bool {
        self.use_24h
    }

    /// Minute granularity.
    #[must_use]
    pub const fn minute_interval(&self) -> u32 {
        self.minute_interval
    }

    /// Lowest year of the year column.
    #[must_use]
    pub const fn minimum_year(&self) -> i32 {
        self.minimum_year
    }

    /// Highest year of the year column, if explicitly bounded.
    #[must_use]
    pub const fn maximum_year(&self) -> Option<i32> {
        self.maximum_year
    }

    /// Whether the picker accepts input.
    #[must_use]
    pub const fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Whether a `:` separator column is inserted between hour and
    /// minute.
    #[must_use]
    pub const fn show_time_separator(&self) -> bool {
        self.show_time_separator
    }

    /// Locale snapshot used for month names and medium date labels.
    ///
    /// Defaults to English; `CupertinoDatePicker::spawn` snapshots the
    /// theme's locale into the spawned state.
    #[must_use]
    pub const fn locale(&self) -> &Locale {
        &self.locale
    }

    /// Selected wall-clock value as Unix seconds.
    #[must_use]
    pub fn timestamp_secs(&self) -> i64 {
        self.date_time.timestamp_secs()
    }

    /// Builds the semantic change event for `entity`.
    #[must_use]
    pub fn changed_event(&self, entity: Entity) -> CupertinoDateTimeChanged {
        CupertinoDateTimeChanged {
            entity,
            timestamp_secs: self.timestamp_secs(),
        }
    }

    /// Clamps `date_time` into the configured `minimum..=maximum` range.
    #[must_use]
    pub fn clamped(&self, date_time: CupertinoDateTime) -> CupertinoDateTime {
        if let Some(minimum) = self.minimum
            && date_time < minimum
        {
            return minimum;
        }
        if let Some(maximum) = self.maximum
            && date_time > maximum
        {
            return maximum;
        }
        date_time
    }

    /// Wheel columns shown by the current mode and format.
    #[must_use]
    pub fn columns(&self) -> Vec<CupertinoDateColumn> {
        match self.mode {
            // Logical order from `date_order` (Flutter
            // `_CupertinoDatePickerDateState.build`,
            // `date_picker.dart:1672-1702`); RTL mirroring happens at
            // spawn through the root's `RowReverse` flex direction.
            CupertinoDatePickerMode::Date => {
                use CupertinoDateColumn::{Day, Month, Year};
                match self.date_order {
                    CupertinoDateOrder::Mdy => vec![Month, Day, Year],
                    CupertinoDateOrder::Dmy => vec![Day, Month, Year],
                    CupertinoDateOrder::Ymd => vec![Year, Month, Day],
                    CupertinoDateOrder::Ydm => vec![Year, Day, Month],
                }
            }
            // `mdy`/`dmy` both render month|year, `ymd`/`ydm`
            // year|month (`date_picker.dart:2028-2044`).
            CupertinoDatePickerMode::MonthYear => match self.date_order {
                CupertinoDateOrder::Mdy | CupertinoDateOrder::Dmy => {
                    vec![CupertinoDateColumn::Month, CupertinoDateColumn::Year]
                }
                CupertinoDateOrder::Ymd | CupertinoDateOrder::Ydm => {
                    vec![CupertinoDateColumn::Year, CupertinoDateColumn::Month]
                }
            },
            CupertinoDatePickerMode::Time => {
                let mut columns = Vec::new();
                self.push_time_columns(&mut columns);
                columns
            }
            CupertinoDatePickerMode::DateAndTime => {
                let mut columns = vec![CupertinoDateColumn::Date];
                self.push_time_columns(&mut columns);
                columns
            }
        }
    }

    /// Appends hour, optional separator, minute, and optional AM/PM columns.
    fn push_time_columns(&self, columns: &mut Vec<CupertinoDateColumn>) {
        columns.push(CupertinoDateColumn::Hour);
        if self.show_time_separator {
            columns.push(CupertinoDateColumn::TimeSeparator);
        }
        columns.push(CupertinoDateColumn::Minute);
        if !self.use_24h {
            columns.push(CupertinoDateColumn::DayPeriod);
        }
    }

    /// Number of rows of `column`.
    #[must_use]
    pub fn column_item_count(&self, column: CupertinoDateColumn) -> usize {
        match column {
            CupertinoDateColumn::Day => 31,
            CupertinoDateColumn::Year => self.year_range_len(),
            CupertinoDateColumn::Date => self.range_len,
            // The hour wheel always loops over 24 physical positions;
            // in 12 h format the selected hour is derived from the
            // position plus the meridiem flip state (Flutter
            // `date_picker.dart:673-679,960-1000`, C30).
            CupertinoDateColumn::Hour => 24,
            CupertinoDateColumn::Month => 12,
            CupertinoDateColumn::Minute => (60 / self.minute_interval.max(1)) as usize,
            CupertinoDateColumn::DayPeriod => 2,
            CupertinoDateColumn::TimeSeparator => 1,
        }
    }

    /// Labels of every row of `column`.
    ///
    /// Month names and the medium date column are localized through the
    /// state's locale snapshot; day, year, hour, and minute columns stay
    /// numeric ASCII digits (locale digit substitution is out of scope).
    ///
    /// For the (potentially millions of rows) unbounded medium and year
    /// columns prefer [`Self::column_label_at`], which computes a single
    /// row on demand like Flutter's builder. This method materializes the
    /// whole column when a host asks for it.
    #[must_use]
    pub fn column_labels(&self, column: CupertinoDateColumn) -> Vec<String> {
        let count = self.column_item_count(column);
        let today = if column == CupertinoDateColumn::Date {
            super::today_utc()
        } else {
            CupertinoDateTime::default()
        };
        Vec::from_fn(count, |index| {
            self.column_label_at_with_today(column, index, today)
        })
    }

    /// Label of the single row `index` of `column`, computed on demand.
    ///
    /// CUP-14: the medium/year wheels generate only their pool-window
    /// labels, mirroring Flutter's `itemBuilder`
    /// (`date_picker.dart:877-898,1580-1601`) instead of materializing
    /// every row at spawn. Out-of-range indices clamp to the nearest row;
    /// an empty column yields `""`.
    #[must_use]
    pub fn column_label_at(&self, column: CupertinoDateColumn, index: usize) -> String {
        let today = if column == CupertinoDateColumn::Date {
            super::today_utc()
        } else {
            CupertinoDateTime::default()
        };
        self.column_label_at_with_today(column, index, today)
    }

    /// Row index currently selected in `column`.
    #[must_use]
    pub fn selected_index(&self, column: CupertinoDateColumn) -> Option<usize> {
        let count = self.column_item_count(column);
        if count == 0 {
            return None;
        }
        let index = match column {
            CupertinoDateColumn::Month => self.date_time.month.saturating_sub(1) as usize,
            CupertinoDateColumn::Day => self.date_time.day.saturating_sub(1) as usize,
            CupertinoDateColumn::Year => {
                usize::try_from((self.date_time.year - self.minimum_year).max(0))
                    .unwrap_or_default()
            }
            CupertinoDateColumn::Date => usize::try_from(
                (days_from_civil(
                    self.date_time.year,
                    self.date_time.month,
                    self.date_time.day,
                ) - self.range_start_day)
                    .max(0),
            )
            .unwrap_or(usize::MAX),
            // The hour wheel sits on the *physical* index; the
            // selected hour derives from it via the flip mapping
            // (Flutter `hourController.selectedItem % 24`,
            // `date_picker.dart:675-679`).
            CupertinoDateColumn::Hour => {
                usize::try_from(self.physical_hour_index()).unwrap_or_default()
            }
            CupertinoDateColumn::Minute => {
                (self.date_time.minute / self.minute_interval.max(1)) as usize
            }
            // The meridiem wheel sits on `selectedAmPm`, which flips
            // immediately — before its 300 ms animation lands
            // (`date_picker.dart:695-701`).
            CupertinoDateColumn::DayPeriod => {
                usize::try_from(self.selected_am_pm).unwrap_or_default()
            }
            CupertinoDateColumn::TimeSeparator => 0,
        };
        Some(index.min(count - 1))
    }

    /// Physical hour-wheel index (`0..24`) the selected hour sits on
    /// under the current flip mapping (Flutter
    /// `hourController.selectedItem % 24`, `date_picker.dart:675`).
    #[must_use]
    pub const fn physical_hour_index(&self) -> u32 {
        let hour = self.date_time.hour % 24;
        if self.selected_am_pm == self.meridiem_region {
            hour
        } else {
            (hour + 12) % 24
        }
    }

    /// Selected hour (0..24) a physical hour-wheel `index` maps to
    /// under the passed meridiem mapping (Flutter `_selectedHour`,
    /// `date_picker.dart:678-680`).
    pub(super) const fn hour_value_for(physical: u32, meridiem: u32, region: u32) -> u32 {
        let physical = physical % 24;
        if meridiem == region {
            physical
        } else {
            (physical + 12) % 24
        }
    }

    /// Selected hour a physical hour-wheel `index` maps to under the
    /// current flip state.
    pub(super) const fn hour_value_for_index(&self, index: u32) -> u32 {
        Self::hour_value_for(index, self.selected_am_pm, self.meridiem_region)
    }

    /// Re-derives the meridiem mapping for a programmatically settled `hour`.
    ///
    /// The representation whose physical index is nearest the wheel's
    /// current position is preferred, so a pure meridiem flip animates
    /// only the AM/PM column, mirroring Flutter's `_scrollToDate` meridiem
    /// handling (`date_picker.dart:1194-1210`). In 24 h format the mapping
    /// is always unflipped.
    fn sync_meridiem_to_hour(&mut self, hour: u32, current_physical: u32) {
        let hour = hour % 24;
        if self.use_24h {
            self.meridiem_region = hour / 12;
            self.selected_am_pm = hour / 12;
            return;
        }
        let shifted = (hour + 12) % 24;
        let circular = |a: u32, b: u32| {
            let straight = a.abs_diff(b);
            straight.min(24 - straight)
        };
        let physical = if circular(shifted, current_physical) < circular(hour, current_physical) {
            shifted
        } else {
            hour
        };
        self.meridiem_region = physical / 12;
        self.selected_am_pm = hour / 12;
    }

    /// Selects row `index` of `column` mid-scroll, returning the new value
    /// only when it is reportable right now (WP-12 C28, WP-4 C30/C31).
    ///
    /// The raw candidate is stored unclamped (seconds dropped, date mode
    /// at midnight — Flutter's `selectedDateTime` construction). The
    /// change is *not* reported while the candidate is not
    /// [`Self::is_reportable`] (unreal calendar day, outside the
    /// `[minimum, maximum]` interval overlap, or predicate-rejected), and
    /// `None` is returned even though the state moved.
    ///
    /// [`Self::normalize_at_settle`] repairs and reports once the wheel
    /// stops.
    ///
    /// Meridiem model (C30, Flutter `date_picker.dart:960-1000`):
    /// scrolling the hour wheel across the 12/24 region boundary
    /// flips `selected_am_pm` in place (the AM/PM wheel animates
    /// 300 ms `easeOut`), while scrolling the AM/PM wheel flips the
    /// mapping without moving the hour wheel at all.
    pub fn set_column_index(
        &mut self,
        column: CupertinoDateColumn,
        index: usize,
    ) -> Option<CupertinoDateTime> {
        if !self.enabled {
            return None;
        }
        // No meridiem column exists in 24 h format (Flutter builds it
        // only when `!use24hFormat`, `date_picker.dart:1231-1239`).
        if column == CupertinoDateColumn::DayPeriod && self.use_24h {
            return None;
        }
        let count = self.column_item_count(column);
        if count == 0 {
            return None;
        }
        let index = index.min(count - 1);
        let current = self.date_time;
        let mut meridiem_region = self.meridiem_region;
        let mut selected_am_pm = self.selected_am_pm;
        let candidate = match column {
            CupertinoDateColumn::Month => Self::with_raw_day(
                current,
                current.year,
                u32::try_from(index).unwrap_or_default() + 1,
                current.day,
            ),
            CupertinoDateColumn::Day => Self::with_raw_day(
                current,
                current.year,
                current.month,
                u32::try_from(index).unwrap_or_default() + 1,
            ),
            CupertinoDateColumn::Year => Self::with_raw_day(
                current,
                self.minimum_year
                    .saturating_add(i32::try_from(index).unwrap_or(i32::MAX)),
                current.month,
                current.day,
            ),
            CupertinoDateColumn::Date => {
                let (year, month, day) = civil_from_days(
                    self.range_start_day + i64::try_from(index).unwrap_or(i64::MAX),
                );
                Self::with_raw_day(current, year, month, day)
            }
            CupertinoDateColumn::Hour => {
                let physical = u32::try_from(index).unwrap_or_default() % 24;
                let region = physical / 12;
                if region != meridiem_region {
                    meridiem_region = region;
                    selected_am_pm = 1 - selected_am_pm;
                }
                CupertinoDateTime {
                    hour: Self::hour_value_for(physical, selected_am_pm, meridiem_region),
                    ..current
                }
            }
            CupertinoDateColumn::Minute => CupertinoDateTime {
                minute: u32::try_from(index).unwrap_or_default() * self.minute_interval,
                ..current
            },
            CupertinoDateColumn::DayPeriod => {
                selected_am_pm = u32::try_from(index).unwrap_or_default().min(1);
                CupertinoDateTime {
                    hour: Self::hour_value_for(
                        self.physical_hour_index(),
                        selected_am_pm,
                        meridiem_region,
                    ),
                    ..current
                }
            }
            CupertinoDateColumn::TimeSeparator => return None,
        };
        let candidate = self.normalize_candidate(candidate);
        if candidate == current {
            return None;
        }
        self.date_time = candidate;
        self.meridiem_region = meridiem_region;
        self.selected_am_pm = selected_am_pm;
        if self.is_reportable(candidate) {
            Some(candidate)
        } else {
            None
        }
    }

    /// Normalizes the selection at settle time (WP-12 C28, WP-4 C31).
    ///
    /// An unreal month-end day clamps to the month's last day (Flutter
    /// `_pickerDidStopScrolling`, `date_picker.dart:1649-1653`). A
    /// day/month whose interval lies entirely outside `[minimum, maximum]`
    /// settles on the clamped bound's calendar day/month (never a midnight
    /// before `minimum`'s day, never a carried-over Feb 30); time-bearing
    /// modes clamp the instant itself.
    ///
    /// Predicate-rejected days scan forward to the first selectable day
    /// (Flutter `_scrollToFirstSelectableDate`,
    /// `date_picker.dart:1134-1146`, widened from +1 day to the first
    /// actually selectable day).
    ///
    /// Returns the normalized value when it changed (the state write
    /// animates the wheels there via the programmatic sync); idempotent
    /// once valid.
    pub fn normalize_at_settle(&mut self) -> Option<CupertinoDateTime> {
        if !self.enabled {
            return None;
        }
        let physical = self.physical_hour_index();
        let mut value = self.date_time;
        let month_days = days_in_month(value.year, value.month);
        if month_days > 0 && value.day > month_days {
            value.day = month_days;
        }
        value = match self.mode {
            CupertinoDatePickerMode::Date => {
                let epoch = epoch_day(value);
                let start = epoch.saturating_mul(86_400);
                let end = start.saturating_add(86_400);
                if let Some(minimum) = self.minimum
                    && minimum.timestamp_secs() >= end
                {
                    minimum.date_only()
                } else if let Some(maximum) = self.maximum
                    && maximum.timestamp_secs() < start
                {
                    maximum.date_only()
                } else {
                    value
                }
            }
            CupertinoDatePickerMode::MonthYear => {
                if month_interval_overlaps(value.year, value.month, self.minimum, self.maximum) {
                    value
                } else if let Some(minimum) = self.minimum
                    && month_key(minimum.year, minimum.month) > month_key(value.year, value.month)
                {
                    CupertinoDateTime {
                        day: 1,
                        ..minimum.date_only()
                    }
                } else if let Some(maximum) = self.maximum {
                    CupertinoDateTime {
                        day: 1,
                        ..maximum.date_only()
                    }
                } else {
                    value
                }
            }
            CupertinoDatePickerMode::Time | CupertinoDatePickerMode::DateAndTime => {
                self.clamped(value)
            }
        };
        value = self.normalize_candidate(value);
        if !self.mode_predicate_accepts(value)
            && let Some(target) = self.scan_forward_selectable(value)
        {
            value = self.normalize_candidate(target);
        }
        let previous = self.date_time;
        let previous_region = self.meridiem_region;
        let previous_pm = self.selected_am_pm;
        self.date_time = value;
        if matches!(
            self.mode,
            CupertinoDatePickerMode::Time | CupertinoDatePickerMode::DateAndTime
        ) {
            self.sync_meridiem_to_hour(value.hour, physical);
        }
        if value == previous
            && self.meridiem_region == previous_region
            && self.selected_am_pm == previous_pm
        {
            None
        } else {
            Some(value)
        }
    }

    /// Drops seconds and applies the mode's time normalization (date
    /// mode at midnight, month-year at the first of the month).
    const fn normalize_candidate(&self, value: CupertinoDateTime) -> CupertinoDateTime {
        let value = CupertinoDateTime { second: 0, ..value };
        match self.mode {
            CupertinoDatePickerMode::Date => value.date_only(),
            CupertinoDatePickerMode::MonthYear => CupertinoDateTime {
                day: 1,
                ..value.date_only()
            },
            CupertinoDatePickerMode::Time | CupertinoDatePickerMode::DateAndTime => value,
        }
    }

    /// Screen-reader labels of every row of `column` (WP-12 C33).
    ///
    /// Hours go through the hour semantics format (default
    /// `"$h o'clock"`), minutes through the singular/plural minute
    /// formats, months use the localized wide names, and the rest use
    /// their painted labels.
    #[must_use]
    #[allow(
        clippy::literal_string_with_formatting_args,
        reason = "{hour}/{minute} are template tokens in the snapshot formats, not formatting args"
    )]
    pub fn column_semantics_labels(&self, column: CupertinoDateColumn) -> Vec<String> {
        match column {
            CupertinoDateColumn::Hour => (0..24_u32)
                .map(|index| {
                    let hour = self.hour_value_for_index(index);
                    let display = if self.use_24h {
                        hour
                    } else {
                        (hour + 11) % 12 + 1
                    };
                    // Null format (CUP-F09): the bare display value
                    // stands in for the missing semantics label.
                    self.hour_semantics_format.as_deref().map_or_else(
                        || display.to_string(),
                        |format| format.replace("{hour}", &display.to_string()),
                    )
                })
                .collect(),
            CupertinoDateColumn::Minute => (0..self.column_item_count(column))
                .map(|index| {
                    let minute = u32::try_from(index).unwrap_or_default() * self.minute_interval;
                    let format = if minute == 1 {
                        &self.minute_singular_semantics_format
                    } else {
                        &self.minute_semantics_format
                    };
                    format.as_deref().map_or_else(
                        || format!("{minute:02}"),
                        |format| format.replace("{minute}", &minute.to_string()),
                    )
                })
                .collect(),
            CupertinoDateColumn::DayPeriod => {
                vec![self.am_label.clone(), self.pm_label.clone()]
            }
            CupertinoDateColumn::Month
            | CupertinoDateColumn::Day
            | CupertinoDateColumn::Year
            | CupertinoDateColumn::Date
            | CupertinoDateColumn::TimeSeparator => self.column_labels(column),
        }
    }

    /// Moves `column` by `delta` rows (wrapping looping columns, clamping the
    /// rest) and returns the new value when it changed.
    pub fn adjust_column(
        &mut self,
        column: CupertinoDateColumn,
        delta: i32,
    ) -> Option<CupertinoDateTime> {
        let count = self.column_item_count(column);
        if count == 0 {
            return None;
        }
        let current = i64::try_from(self.selected_index(column).unwrap_or(0)).unwrap_or(i64::MAX);
        let count = i64::try_from(count).unwrap_or(i64::MAX);
        let next = if self.column_loops(column) {
            (current + i64::from(delta)).rem_euclid(count)
        } else {
            (current + i64::from(delta)).clamp(0, count - 1)
        };
        self.set_column_index(column, usize::try_from(next).unwrap_or_default())
    }

    /// Sets the whole value, clamped into range (programmatic set;
    /// seconds drop and date/mode midnight normalization apply, as
    /// for any reported value).
    pub fn set_date_time(&mut self, date_time: CupertinoDateTime) -> Option<CupertinoDateTime> {
        if !self.enabled {
            return None;
        }
        let physical = self.physical_hour_index();
        let clamped = self.normalize_candidate(self.clamped(date_time));
        if clamped == self.date_time {
            return None;
        }
        self.date_time = clamped;
        if matches!(
            self.mode,
            CupertinoDatePickerMode::Time | CupertinoDatePickerMode::DateAndTime
        ) {
            self.sync_meridiem_to_hour(clamped.hour, physical);
        }
        Some(clamped)
    }

    /// Enables or disables the picker.
    pub const fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Programmatic scroll timing for `column` (Flutter `date_picker.dart`):
    /// the meridiem column animates over 300 ms with `easeOut`, every other
    /// column over 200 ms with `easeInOut`. Returns `(duration_secs, curve)`.
    #[must_use]
    pub const fn column_scroll_animation(&self, column: CupertinoDateColumn) -> (f32, EasingCurve) {
        match column {
            CupertinoDateColumn::DayPeriod => (MERIDIEM_SCROLL_DURATION_SECS, EasingCurve::EaseOut),
            _ => (DATE_COLUMN_SCROLL_DURATION_SECS, EasingCurve::EaseInOut),
        }
    }

    /// Content-width weight of `column` (WP-11 C26): column shares of
    /// the picker width are proportional to these weights instead of
    /// equal splits, approximating Flutter's measured column widths.
    #[must_use]
    pub const fn column_width_weight(&self, column: CupertinoDateColumn) -> f32 {
        match column {
            CupertinoDateColumn::Month => super::DATE_COLUMN_MONTH_WIDTH_DP,
            CupertinoDateColumn::Day => super::DATE_COLUMN_DAY_WIDTH_DP,
            CupertinoDateColumn::Year => super::DATE_COLUMN_YEAR_WIDTH_DP,
            CupertinoDateColumn::Date => super::DATE_COLUMN_DATE_WIDTH_DP,
            CupertinoDateColumn::Hour => super::DATE_COLUMN_HOUR_WIDTH_DP,
            CupertinoDateColumn::Minute => super::DATE_COLUMN_MINUTE_WIDTH_DP,
            CupertinoDateColumn::DayPeriod => super::DATE_COLUMN_DAY_PERIOD_WIDTH_DP,
            CupertinoDateColumn::TimeSeparator => super::DATE_COLUMN_SEPARATOR_WIDTH_DP,
        }
    }

    /// Returns `true` when `column` is an endless wheel.
    #[must_use]
    pub const fn column_loops(&self, column: CupertinoDateColumn) -> bool {
        matches!(
            column,
            CupertinoDateColumn::Month
                | CupertinoDateColumn::Day
                | CupertinoDateColumn::Hour
                | CupertinoDateColumn::Minute
        )
    }

    /// Recomputes the day window of the medium date column.
    ///
    /// CUP-14: Flutter's medium builder computes any index, bounded only
    /// by `minimumDate`/`maximumDate` returning `null` outside
    /// (`date_picker.dart:877-898`); the wheel is an unbounded builder
    /// delegate (`list_wheel_viewport.dart:520-535`).
    ///
    /// The column here spans exactly `[minimum, maximum]` when bounded and
    /// the full representable range (`-9999-01-01` through `9999-12-31`,
    /// the jiff-backed [`CupertinoDateTime`] limits) when not — never an
    /// anchor-relative `±3660` days window.
    ///
    /// Labels are generated per pool slot through [`Self::column_label_at`],
    /// so the window size materializes nothing.
    fn refresh_range(&mut self) {
        let (min_epoch, max_epoch) = (
            days_from_civil(MIN_DATE_YEAR, 1, 1),
            days_from_civil(MAX_DATE_YEAR, 12, 31),
        );
        let start = self
            .minimum
            .map_or(min_epoch, |minimum| {
                days_from_civil(minimum.year, minimum.month, minimum.day)
            })
            .clamp(min_epoch, max_epoch);
        let end = self
            .maximum
            .map_or(max_epoch, |maximum| {
                days_from_civil(maximum.year, maximum.month, maximum.day)
            })
            .clamp(min_epoch, max_epoch)
            .max(start);
        self.range_start_day = start;
        self.range_len = usize::try_from(end - start + 1).unwrap_or(1).max(1);
    }

    /// Last year shown by the year column.
    fn year_range_end(&self) -> i32 {
        // WP-12 C29 + CUP-15: an explicit maximumYear is honoured
        // as-is (no silent `.max(current_year)` override); when
        // unset the column runs to the representable top year 9999
        // (Flutter's year builder is open-ended above,
        // `date_picker.dart:1585-1587`), not a materialized
        // `initial_year + 100` fallback.
        self.maximum_year
            .unwrap_or(YEAR_COLUMN_MAX)
            .clamp(YEAR_COLUMN_MIN, YEAR_COLUMN_MAX)
            .max(self.minimum_year)
    }

    /// Number of years shown by the year column.
    fn year_range_len(&self) -> usize {
        usize::try_from(i64::from(self.year_range_end()) - i64::from(self.minimum_year) + 1)
            .unwrap_or(1)
            .max(1)
    }

    /// Builds a raw mid-scroll candidate preserving the requested day
    /// (1..=31) even past the month end; settle normalization clamps
    /// it to the month's last day (WP-12 C28).
    fn with_raw_day(
        date_time: CupertinoDateTime,
        year: i32,
        month: u32,
        day: u32,
    ) -> CupertinoDateTime {
        CupertinoDateTime {
            // CUP-15: the raw candidate stays inside the
            // representable range, so its timestamp (epoch-clamped
            // in `date_time.rs`) and its fields never diverge.
            year: year.clamp(MIN_DATE_YEAR, MAX_DATE_YEAR),
            month: month.clamp(1, 12),
            day: day.clamp(1, 31),
            ..date_time
        }
    }
}
