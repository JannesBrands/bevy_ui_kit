//! Civil (proleptic Gregorian) calendar helpers built on `jiff`.
//!
//! This whole module is gated behind the crate's default-on `date`
//! Cargo feature (see `lib.rs`): `--no-default-features` builds remove
//! it together with its ICU4X dependencies.
//!
//! Dates are [`jiff::civil::Date`] values, which support years in
//! `-9999..=9999`.
//!
//! Construction and arithmetic are delegated to `jiff`. Failures
//! (invalid month or day, out-of-range years, arithmetic overflow past
//! either end of the supported range) are reported as `None` instead
//! of panicking.
//!
//! The standalone leap-year and days-in-month helpers follow the same
//! proleptic Gregorian rules as `jiff` and accept any `i32` year.
//!
//! On top of the civil helpers, this module provides ICU4X-backed
//! localized formatting ([`format_date_medium`], [`format_weekday`],
//! [`format_month_name`], [`first_weekday_of_locale`]) for a
//! canonicalized BCP 47 [`Locale`].
//!
//! ICU is always the primary path. The documented fallbacks (ISO text
//! for full dates, English name tables for names-only output, Monday
//! for unknown week data) only apply when ICU formatting fails.
//!
//! Such failures are logged once per locale/formatter/error
//! combination instead of being discarded silently. Constructed
//! formatters are held in a small bounded thread-local cache keyed by
//! locale tag and formatter kind.

pub use jiff::civil::{Date, Weekday};

use icu_calendar::Date as IcuDate;
use icu_calendar::Gregorian;
use icu_calendar::types::Weekday as IcuWeekday;
use icu_calendar::week::WeekInformation;
use icu_datetime::DateTimeFormatterPreferences;
use icu_datetime::FixedCalendarDateTimeFormatter;
use icu_datetime::fieldsets::{E, M, YMD};
use icu_locale_core::Locale as IcuLocale;
use jiff::Span;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

/// Creates a civil date from its `year`, `month`, and `day` components.
///
/// Returns `None` when the components do not form a valid date: month
/// outside `1..=12`, day outside the month (so `2023-02-29` fails but
/// `2024-02-29` succeeds), or year outside the `jiff` civil range
/// `-9999..=9999`.
#[must_use]
pub fn civil_date(year: i32, month: u8, day: u8) -> Option<Date> {
    let year = i16::try_from(year).ok()?;
    let month = i8::try_from(month).ok()?;
    let day = i8::try_from(day).ok()?;
    Date::new(year, month, day).ok()
}

/// Returns the weekday of `date` numbered from Sunday: `0` is Sunday,
/// through `6` for Saturday.
#[must_use]
pub fn weekday_sunday0(date: Date) -> u8 {
    u8::try_from(date.weekday().to_sunday_zero_offset()).unwrap_or_default()
}

/// Returns the number of days in `month` of `year`.
///
/// Returns `None` when `month` is not in `1..=12`. February respects
/// [`is_leap_year`]; other months follow the usual 31/30 pattern. Unlike
/// [`civil_date`], any `i32` year is accepted.
#[must_use]
pub const fn days_in_month(year: i32, month: u8) -> Option<u8> {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => Some(31),
        4 | 6 | 9 | 11 => Some(30),
        2 => {
            if is_leap_year(year) {
                Some(29)
            } else {
                Some(28)
            }
        }
        _ => None,
    }
}

/// Returns `true` when `year` is a leap year in the proleptic Gregorian
/// calendar: divisible by 4, except century years not divisible by 400.
///
/// Applies to any `i32` year (including negative years and year 0, which
/// is a leap year), matching `jiff`'s civil calendar within its
/// supported range.
#[must_use]
pub const fn is_leap_year(year: i32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

/// Returns `date` shifted by `days` days (negative values move backwards).
///
/// Returns `None` when the result would fall outside the supported civil
/// range `-9999-01-01..=9999-12-31`, or when `days` itself is too large
/// to represent.
#[must_use]
pub(crate) fn add_days(date: Date, days: i64) -> Option<Date> {
    let span = Span::new().try_days(days).ok()?;
    date.checked_add(span).ok()
}

/// Returns a sortable integer key `year * 10000 + month * 100 + day` for
/// `date` (for example `20240229`).
///
/// The computation uses an `i64` intermediate and saturates into the
/// `i32` range; every date `jiff` can represent fits comfortably, so
/// saturation never triggers in practice.
#[must_use]
pub fn date_key(date: Date) -> i32 {
    let key =
        i64::from(date.year()) * 10_000 + i64::from(date.month()) * 100 + i64::from(date.day());
    i32::try_from(key).unwrap_or(if key < 0 { i32::MIN } else { i32::MAX })
}

/// Returns the number of days from the Unix epoch (`1970-01-01`) to
/// `date`: `0` for the epoch itself, negative for earlier dates.
#[must_use]
pub fn to_unix_epoch_day(date: Date) -> i32 {
    epoch_date()
        .and_then(|epoch| epoch.until(date).ok())
        .map_or_default(|span| span.get_days())
}

/// Returns the civil date `days` days after the Unix epoch
/// (`1970-01-01`), or `None` when it falls outside the supported civil
/// range.
#[must_use]
pub fn from_unix_epoch_day(days: i32) -> Option<Date> {
    epoch_date().and_then(|epoch| add_days(epoch, i64::from(days)))
}

/// The Unix epoch as a civil date.
fn epoch_date() -> Option<Date> {
    civil_date(1970, 1, 1)
}

/// A locale tag, stored in the canonical (normalized) form produced by
/// `icu_locale_core` (for example `en-US`, `de-DE`, `zh-Hant-TW`).
///
/// Construction is only possible through [`Locale::parse`] (which validates
/// and canonicalizes the tag) or [`Default::default`] (`"en"`), so every
/// `Locale` value holds a well-formed BCP 47 tag.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Locale(String);

/// Script subtags written right-to-left, used by the
/// [`Locale::direction`] heuristic. CLDR's RTL script set, kept to the
/// scripts with living usage.
const RTL_SCRIPTS: [&str; 11] = [
    "Adlm", "Arab", "Avst", "Hebr", "Mand", "Mend", "Nkoo", "Rohg", "Samr", "Syrc", "Thaa",
];

/// Languages whose default script is right-to-left, used by the
/// [`Locale::direction`] heuristic when the tag carries no script
/// subtag. Deliberately small: only primary languages whose CLDR
/// default script is an RTL script (`ku` is excluded — its default is
/// Latin; `ckb` is the Arabic-script Central Kurdish).
const RTL_LANGUAGES: [&str; 11] = [
    "ar", "ckb", "dv", "fa", "he", "ks", "ps", "sd", "ug", "ur", "yi",
];

impl Default for Locale {
    /// The default locale is `"en"`.
    fn default() -> Self {
        Self(String::from("en"))
    }
}

impl Locale {
    /// Parses and canonicalizes a BCP 47 locale `tag`.
    ///
    /// Leading and trailing whitespace is trimmed first; an empty (or
    /// all-whitespace) tag returns `None`. The stored tag is the form
    /// produced by `icu_locale_core::Locale::normalize`: language subtags
    /// lower-cased, script subtags title-cased and region subtags
    /// upper-cased (for example `"EN_latn_us"` is rejected — underscores
    /// are not valid separators — while `"EN-us"` becomes `"en-US"`).
    ///
    /// Returns `None` for any tag `icu_locale_core` cannot parse.
    #[must_use]
    pub fn parse(tag: &str) -> Option<Self> {
        let trimmed = tag.trim();
        if trimmed.is_empty() {
            return None;
        }
        let normalized = IcuLocale::normalize(trimmed).ok()?;
        Some(Self(normalized.into_owned()))
    }

    /// The canonical BCP 47 tag (for example `"de-DE"`).
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The primary language subtag of the canonical tag: `"en"` for
    /// `"en-US"`, `"de"` for `"de-DE"`, `"zh"` for `"zh-Hant-TW"`.
    ///
    /// The canonical tag is ASCII with `-` separators, so the language is
    /// exactly the text before the first `-` (or the whole tag when there
    /// is no separator).
    #[must_use]
    pub fn language(&self) -> &str {
        match self.0.split_once('-') {
            Some((language, _rest)) => language,
            None => &self.0,
        }
    }

    /// Derives the horizontal text direction for this locale.
    ///
    /// `icu_locale_core` 2.x exposes no script-direction API, so this is
    /// a documented BCP 47 derivation heuristic rather than CLDR data:
    ///
    /// 1. An explicit script subtag wins: right-to-left iff the script
    ///    is one of the RTL scripts in `RTL_SCRIPTS` (`Arab`, `Hebr`,
    ///    `Thaa`, `Nkoo`, `Adlm`, `Rohg`, `Syrc`, `Mand`, `Samr`, …);
    ///    any other explicit script (e.g. `ur-Latn`, `az-Latn`) is LTR.
    /// 2. Without a script subtag, the language decides: the small
    ///    `RTL_LANGUAGES` list (`ar`, `he`, `fa`, `ur`, `ps`, `ug`,
    ///    `yi`, `dv`, `ks`, `sd`, `ckb` — languages whose *default*
    ///    script is right-to-left) yields RTL, everything else LTR.
    ///
    /// Limits: this cannot see CLDR likely-subtag maximization.
    ///
    /// Exotic combinations (e.g. a language whose default script
    /// differs from the listed one, like `sd-Deva` without a script
    /// subtag) follow the language list, and unlisted RTL languages
    /// default to LTR.
    ///
    /// Hosts that need exact CLDR behaviour should resolve the script
    /// with their own locale data.
    ///
    /// This is a pure derivation helper: it is deliberately *not*
    /// wired into any theme/directionality logic. Whether a locale's
    /// direction flips a widget tree is a host decision (mirroring
    /// Flutter's explicit `Directionality`).
    #[must_use]
    pub fn direction(&self) -> crate::layout::TextDirection {
        use crate::layout::TextDirection;
        // Script subtag: a four-letter alphabetic subtag directly
        // after the language (`az-Arab`, `zh-Hant-TW`). The stored tag
        // is canonical, so at most one such subtag can appear there;
        // region subtags are two letters/digits and variants are
        // longer (or digit-led), so the shape check is unambiguous.
        if let Some((_, rest)) = self.0.split_once('-')
            && let Some(script) = rest.split('-').next()
            && script.len() == 4
            && script.bytes().all(|byte| byte.is_ascii_alphabetic())
        {
            return if RTL_SCRIPTS
                .iter()
                .any(|rtl| rtl.eq_ignore_ascii_case(script))
            {
                TextDirection::Rtl
            } else {
                TextDirection::Ltr
            };
        }
        if RTL_LANGUAGES
            .iter()
            .any(|rtl| rtl.eq_ignore_ascii_case(self.language()))
        {
            TextDirection::Rtl
        } else {
            TextDirection::Ltr
        }
    }

    /// Parses the stored canonical tag back into an `icu_locale_core`
    /// locale. Always succeeds for tags stored by [`Locale::parse`] or
    /// [`Default::default`]; the `Option` keeps callers panic-free if that
    /// invariant is ever broken internally.
    fn icu_locale(&self) -> Option<IcuLocale> {
        IcuLocale::try_from_str(&self.0).ok()
    }

    /// Formatter preferences derived from this locale.
    fn formatter_prefs(&self) -> Option<DateTimeFormatterPreferences> {
        Some(self.icu_locale()?.into())
    }
}

/// Width of a formatted weekday name.
///
/// `Wide` and `Abbreviated` map onto the ICU4X `E` field set lengths
/// (`E::long` and `E::medium`); see [`format_weekday`] for what each
/// width produces.
///
/// `Narrow` is the single initial letter (`S` for Sunday in English,
/// `M` for Monday in German).
///
/// ICU4X field sets expose no true narrow (`EEEEE`) length. `E::short`
/// collapses to the abbreviated form (verified for `en` → `Mon` and
/// `de` → `Mo`, identical to `E::medium`), so the narrow form is
/// derived as the first character of the abbreviated name. That
/// matches the CLDR narrow initial for the common locales.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WeekdayWidth {
    /// Abbreviated name, e.g. `Mon` / `Mo` depending on locale data.
    Abbreviated,
    /// Full name, e.g. `Monday`.
    Wide,
    /// Single initial letter, e.g. `M` for Monday in `en` and `de`
    /// (first character of the abbreviated name; see the enum docs for
    /// why this is derived rather than an ICU length).
    Narrow,
}

/// Width of a formatted month name.
///
/// Maps onto the ICU4X `M` field set lengths (`M::long` / `M::medium`);
/// see [`format_month_name`] for details.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MonthWidth {
    /// Full name, e.g. `August`.
    Wide,
    /// Abbreviated name, e.g. `Aug`.
    Abbreviated,
}

/// Converts a `jiff` civil date to an ICU4X Gregorian date.
///
/// Both calendars accept arithmetic years in `-9999..=9999`, so this only
/// fails if the invariant is broken; callers fall back gracefully.
fn to_icu_date(date: Date) -> Option<IcuDate<Gregorian>> {
    let month = u8::try_from(date.month()).ok()?;
    let day = u8::try_from(date.day()).ok()?;
    IcuDate::try_new_gregorian(i32::from(date.year()), month, day).ok()
}

/// Converts `(year, month, day)` components to an ICU4X Gregorian date.
fn icu_date_from_parts(year: i32, month: u8, day: u8) -> Option<IcuDate<Gregorian>> {
    IcuDate::try_new_gregorian(year, month, day).ok()
}

/// The ISO 8601 rendering of `date` (`yyyy-mm-dd`), used as the
/// locale-independent fallback when ICU formatting is unavailable.
fn iso_fallback(date: Date) -> String {
    format!("{date}")
}

/// Converts a `jiff` weekday to the matching ICU4X weekday.
const fn to_icu_weekday(weekday: Weekday) -> IcuWeekday {
    match weekday {
        Weekday::Monday => IcuWeekday::Monday,
        Weekday::Tuesday => IcuWeekday::Tuesday,
        Weekday::Wednesday => IcuWeekday::Wednesday,
        Weekday::Thursday => IcuWeekday::Thursday,
        Weekday::Friday => IcuWeekday::Friday,
        Weekday::Saturday => IcuWeekday::Saturday,
        Weekday::Sunday => IcuWeekday::Sunday,
    }
}

/// Converts an ICU4X weekday to the matching `jiff` weekday.
const fn to_jiff_weekday(weekday: IcuWeekday) -> Weekday {
    match weekday {
        IcuWeekday::Monday => Weekday::Monday,
        IcuWeekday::Tuesday => Weekday::Tuesday,
        IcuWeekday::Wednesday => Weekday::Wednesday,
        IcuWeekday::Thursday => Weekday::Thursday,
        IcuWeekday::Friday => Weekday::Friday,
        IcuWeekday::Saturday => Weekday::Saturday,
        IcuWeekday::Sunday => Weekday::Sunday,
    }
}

/// English weekday names (Monday-first) used only as a last-resort
/// fallback when ICU formatting fails. Returning English names for a
/// non-English locale is a documented compromise for names-only output;
/// full dates never silently fall back to English (see
/// [`format_date_medium`]).
const EN_WEEKDAY_WIDE: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

/// English abbreviated weekday names (Monday-first); see
/// [`EN_WEEKDAY_WIDE`] for when this table is used.
const EN_WEEKDAY_ABBREVIATED: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// English weekday fallback for `width` and `weekday`.
fn english_weekday(weekday: Weekday, width: WeekdayWidth) -> &'static str {
    let index = usize::try_from(weekday.to_monday_zero_offset()).unwrap_or_default();
    let table = match width {
        WeekdayWidth::Wide => &EN_WEEKDAY_WIDE,
        WeekdayWidth::Abbreviated | WeekdayWidth::Narrow => &EN_WEEKDAY_ABBREVIATED,
    };
    let name = table.get(index).copied().unwrap_or_default();
    if width == WeekdayWidth::Narrow {
        // English table entries are ASCII, so the first byte is the
        // narrow initial.
        name.get(..1).unwrap_or_default()
    } else {
        name
    }
}

/// English month names used only as a last-resort fallback when ICU
/// formatting fails; see [`format_month_name`].
const EN_MONTH_WIDE: [&str; 12] = [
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
    "December",
];

/// English abbreviated month names; see [`EN_MONTH_WIDE`] for when this
/// table is used.
const EN_MONTH_ABBREVIATED: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// English month-name fallback for a validated `month` in `1..=12`.
fn english_month(month: u8, width: MonthWidth) -> &'static str {
    let index = usize::from(month.wrapping_sub(1));
    let table = match width {
        MonthWidth::Wide => &EN_MONTH_WIDE,
        MonthWidth::Abbreviated => &EN_MONTH_ABBREVIATED,
    };
    table.get(index).copied().unwrap_or_default()
}

/// Which ICU formatter (or week-data lookup) a cache/warn key refers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum FormatterKind {
    DateMedium,
    DateShort,
    WeekdayWide,
    WeekdayAbbreviated,
    MonthWide,
    MonthAbbreviated,
    WeekInformation,
}

/// Hard upper bound of the thread-local formatter cache below.
///
/// Calendar rendering uses a handful of locales; 32 entries is ample
/// headroom, and the bound keeps pathological locale churn from growing
/// memory without limit. When full, the cache is cleared wholesale
/// (deterministic, no LRU bookkeeping) and refills from misses.
const FORMATTER_CACHE_CAPACITY: usize = 32;

/// A constructed ICU formatter, tagged by field set so one cache map
/// can hold all three formatter shapes this module builds.
#[derive(Clone)]
enum CachedFormatter {
    DateMedium(FixedCalendarDateTimeFormatter<Gregorian, YMD>),
    DateShort(FixedCalendarDateTimeFormatter<Gregorian, YMD>),
    Weekday(FixedCalendarDateTimeFormatter<Gregorian, E>),
    Month(FixedCalendarDateTimeFormatter<Gregorian, M>),
}

thread_local! {
    /// Formatters constructed for `(locale tag, kind)` on this thread.
    ///
    /// `FixedCalendarDateTimeFormatter` construction re-runs ICU
    /// pattern selection and provider lookups per call; calendar labels
    /// repeat the same few locales every frame, so cloning a cached
    /// formatter is far cheaper than reconstructing it. Thread-local
    /// because ICU formatters are not documented `Sync`, and confined
    /// to the threads that format (typically the render thread).
    static FORMATTER_CACHE: RefCell<HashMap<(String, FormatterKind), CachedFormatter>> =
        RefCell::new(HashMap::new());
}

/// Keys of ICU failures already reported via `bevy::log::warn!`.
///
/// Process-wide (unlike the thread-local formatter cache): a repeated
/// failure should be reported once per application, not once per
/// formatting thread.
static WARNED_ICU_FAILURES: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();

/// Logs an ICU failure once per `(kind, locale, error)` combination.
///
/// The documented fallbacks in this module are deliberate, but a
/// silently discarded construction error would hide a broken locale or
/// missing compiled data forever; warning exactly once keeps the
/// fallback behaviour while making the cause visible. A poisoned mutex
/// simply skips the warning (rendering continues on the fallback).
fn warn_icu_failure_once<E: core::fmt::Display>(kind: FormatterKind, locale_tag: &str, error: &E) {
    let key = format!("{kind:?}:{locale_tag}:{error}");
    let warned = WARNED_ICU_FAILURES.get_or_init(|| Mutex::new(HashSet::new()));
    let Ok(mut set) = warned.lock() else {
        return;
    };
    if set.insert(key) {
        bevy::log::warn!(
            "bevy_ui_foundation: ICU date lookup failed for locale {locale_tag:?} \
             ({kind:?}: {error}); using the documented fallback"
        );
    }
}

/// Inserts `formatter` under `key`, clearing the cache first when it is
/// at capacity and the key is new (see [`FORMATTER_CACHE_CAPACITY`]).
fn cache_formatter(key: (String, FormatterKind), formatter: CachedFormatter) {
    FORMATTER_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() >= FORMATTER_CACHE_CAPACITY && !cache.contains_key(&key) {
            cache.clear();
        }
        cache.insert(key, formatter);
    });
}

/// Shared lookup/build/cache path of the four `cached_*_formatter`
/// wrappers below: returns the cached `kind` formatter for `locale`
/// when present, otherwise builds via `build`, caches the result
/// under `wrap`, and reports construction failures once (returning
/// `None` without caching the failure, so callers fall back).
fn cached_formatter<F, D>(
    locale: &Locale,
    kind: FormatterKind,
    wrap: fn(F) -> CachedFormatter,
    extract: fn(&CachedFormatter) -> Option<F>,
    build: impl FnOnce() -> Result<F, D>,
) -> Option<F>
where
    F: Clone,
    D: core::fmt::Display,
{
    let key = (locale.as_str().to_owned(), kind);
    if let Some(Some(formatter)) =
        FORMATTER_CACHE.with(|cache| cache.borrow().get(&key).map(extract))
    {
        return Some(formatter);
    }
    match build() {
        Ok(formatter) => {
            cache_formatter(key, wrap(formatter.clone()));
            Some(formatter)
        }
        Err(error) => {
            warn_icu_failure_once(kind, locale.as_str(), &error);
            None
        }
    }
}

/// Returns the medium date formatter for `locale`, from the thread-local
/// cache when available; reports construction failures once and returns
/// `None` (caller falls back) without caching the failure.
fn cached_date_formatter(
    locale: &Locale,
    prefs: DateTimeFormatterPreferences,
) -> Option<FixedCalendarDateTimeFormatter<Gregorian, YMD>> {
    cached_formatter(
        locale,
        FormatterKind::DateMedium,
        CachedFormatter::DateMedium,
        |cached| match cached {
            CachedFormatter::DateMedium(formatter) => Some(formatter.clone()),
            CachedFormatter::DateShort(_)
            | CachedFormatter::Weekday(_)
            | CachedFormatter::Month(_) => None,
        },
        || FixedCalendarDateTimeFormatter::<Gregorian, YMD>::try_new(prefs, YMD::medium()),
    )
}

/// Short-date formatter for `locale`; see [`cached_date_formatter`].
fn cached_short_formatter(
    locale: &Locale,
    prefs: DateTimeFormatterPreferences,
) -> Option<FixedCalendarDateTimeFormatter<Gregorian, YMD>> {
    cached_formatter(
        locale,
        FormatterKind::DateShort,
        CachedFormatter::DateShort,
        |cached| match cached {
            CachedFormatter::DateShort(formatter) => Some(formatter.clone()),
            CachedFormatter::DateMedium(_)
            | CachedFormatter::Weekday(_)
            | CachedFormatter::Month(_) => None,
        },
        || FixedCalendarDateTimeFormatter::<Gregorian, YMD>::try_new(prefs, YMD::short()),
    )
}

/// Weekday-name formatter for `locale`/`width`; see [`cached_date_formatter`].
fn cached_weekday_formatter(
    locale: &Locale,
    prefs: DateTimeFormatterPreferences,
    width: WeekdayWidth,
) -> Option<FixedCalendarDateTimeFormatter<Gregorian, E>> {
    let kind = match width {
        WeekdayWidth::Wide => FormatterKind::WeekdayWide,
        // Narrow reuses the abbreviated formatter; the single initial
        // letter is derived in `format_weekday` (see `WeekdayWidth`).
        WeekdayWidth::Abbreviated | WeekdayWidth::Narrow => FormatterKind::WeekdayAbbreviated,
    };
    let field_set = match width {
        WeekdayWidth::Wide => E::long(),
        WeekdayWidth::Abbreviated | WeekdayWidth::Narrow => E::medium(),
    };
    cached_formatter(
        locale,
        kind,
        CachedFormatter::Weekday,
        |cached| match cached {
            CachedFormatter::Weekday(formatter) => Some(formatter.clone()),
            CachedFormatter::DateMedium(_)
            | CachedFormatter::DateShort(_)
            | CachedFormatter::Month(_) => None,
        },
        || FixedCalendarDateTimeFormatter::<Gregorian, E>::try_new(prefs, field_set),
    )
}

/// Month-name formatter for `locale`/`width`; see [`cached_date_formatter`].
fn cached_month_formatter(
    locale: &Locale,
    prefs: DateTimeFormatterPreferences,
    width: MonthWidth,
) -> Option<FixedCalendarDateTimeFormatter<Gregorian, M>> {
    let kind = match width {
        MonthWidth::Wide => FormatterKind::MonthWide,
        MonthWidth::Abbreviated => FormatterKind::MonthAbbreviated,
    };
    let field_set = match width {
        MonthWidth::Wide => M::long(),
        MonthWidth::Abbreviated => M::medium(),
    };
    cached_formatter(
        locale,
        kind,
        CachedFormatter::Month,
        |cached| match cached {
            CachedFormatter::Month(formatter) => Some(formatter.clone()),
            CachedFormatter::DateMedium(_)
            | CachedFormatter::DateShort(_)
            | CachedFormatter::Weekday(_) => None,
        },
        || FixedCalendarDateTimeFormatter::<Gregorian, M>::try_new(prefs, field_set),
    )
}

/// Formats `date` with the locale's medium-length Gregorian date pattern
/// (the ICU4X `YMD::medium` field set: e.g. `Aug 31, 2026` for `en`,
/// `31.08.2026` for `de-DE` — the German medium pattern is numeric).
///
/// Constructed formatters are cached in a bounded (32-entry)
/// thread-local cache keyed by locale tag, so repeated calendar
/// rendering does not rebuild ICU pattern selections per label; the
/// cache simply clears when full. ICU construction failures are
/// reported once per locale/formatter/error combination (see the
/// module docs) instead of being discarded silently.
///
/// Fallback: on any ICU failure (unparsable stored locale, missing
/// compiled data, date out of the Gregorian range) the ISO 8601
/// rendering `yyyy-mm-dd` is returned instead. A wrong-locale sentence
/// is worse than a neutral ISO date, so this function never falls back
/// to English month names.
#[must_use]
pub fn format_date_medium(date: Date, locale: &Locale) -> String {
    let Some(icu_date) = to_icu_date(date) else {
        return iso_fallback(date);
    };
    let Some(prefs) = locale.formatter_prefs() else {
        return iso_fallback(date);
    };
    let Some(formatter) = cached_date_formatter(locale, prefs) else {
        return iso_fallback(date);
    };
    formatter.format(&icu_date).to_string()
}

/// Formats `date` with the locale's short-length Gregorian date
/// pattern (the ICU4X `YMD::short` field set: e.g. `8/31/26` for
/// `en-US`, `31.08.26` for `de-DE` — two-digit years where the locale
/// data uses them).
///
/// This is the compact counterpart of [`format_date_medium`] and the
/// text the date picker's compact input reads back through
/// [`parse_date_compact`]. Same fallback contract as the medium
/// formatter: on any ICU failure the ISO 8601 rendering is returned.
#[must_use]
pub fn format_date_compact(date: Date, locale: &Locale) -> String {
    let Some(icu_date) = to_icu_date(date) else {
        return iso_fallback(date);
    };
    let Some(prefs) = locale.formatter_prefs() else {
        return iso_fallback(date);
    };
    let Some(formatter) = cached_short_formatter(locale, prefs) else {
        return iso_fallback(date);
    };
    formatter.format(&icu_date).to_string()
}

/// Parses compact short-date text (`8/31/26`, `31.08.26`, …) in
/// `locale`, returning the civil date or `None`.
///
/// ICU4X 2.x ships formatters without a matching parser, so the field
/// order and separators are derived from formatted probe dates.
///
/// Three probes with distinct year/month/day components identify
/// which numeric run carries which field (and whether the year run
/// is two or four digits), then the input's runs are mapped through
/// that layout.
///
/// Two-digit years use the pivot 00–49 → 2000s, 50–99 → 1900s.
///
/// The literal separators must match the locale pattern exactly
/// (surrounding whitespace is trimmed). Validation goes through
/// [`civil_date`], so impossible dates (`2/30/26`) fail.
///
/// Callers layer this first, then their locale-numeric, month-name,
/// and ISO fallbacks (the md3 date picker does exactly that).
#[must_use]
pub fn parse_date_compact(text: &str, locale: &Locale) -> Option<Date> {
    let layout = cached_compact_layout(locale)?;
    let runs = numeric_runs(text.trim());
    if runs.len() != layout.runs.len() {
        return None;
    }
    // Separators must match the probe pattern exactly.
    let literals_match = runs
        .iter()
        .zip(&layout.runs)
        .all(|(input, probe)| input.literal_before == probe.literal_before)
        && runs
            .last()
            .zip(layout.runs.last())
            .is_some_and(|(input, probe)| input.trailing == probe.trailing);
    if !literals_match {
        return None;
    }
    let field_value = |field: CompactField| {
        let index = layout.runs.iter().position(|run| run.field == field)?;
        runs.get(index)?.digits.parse::<i64>().ok()
    };
    let year_index = layout
        .runs
        .iter()
        .position(|run| run.field == CompactField::Year)?;
    let year_digits = runs.get(year_index)?.digits.len();
    let year = field_value(CompactField::Year)?;
    // A four-digit year run is read literally even when the locale
    // pattern displays two digits; a two-digit run uses the pivot.
    let year = if year_digits == 4 || layout.year_run_len != 2 {
        year
    } else if year_digits == 2 {
        if (0..=49).contains(&year) {
            year + 2000
        } else {
            year + 1900
        }
    } else {
        return None;
    };
    let year = i32::try_from(year).ok()?;
    let month = u8::try_from(field_value(CompactField::Month)?).ok()?;
    let day = u8::try_from(field_value(CompactField::Day)?).ok()?;
    civil_date(year, month, day)
}

/// Field a numeric run of a compact pattern carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CompactField {
    Year,
    Month,
    Day,
}

/// One numeric run of a compact date pattern with its preceding
/// literal text.
#[derive(Debug, Clone, PartialEq, Eq)]
struct CompactRun {
    field: CompactField,
    literal_before: String,
    trailing: String,
    digits: String,
}

/// Splits `text` into numeric runs, recording the literal text before
/// the first run, between runs, and after the last run.
fn numeric_runs(text: &str) -> Vec<CompactRun> {
    let mut runs = Vec::new();
    let mut literal = String::new();
    let mut digits = String::new();
    let mut pending_literal = String::new();
    for ch in text.chars() {
        if ch.is_ascii_digit() {
            if !digits.is_empty() && !literal.is_empty() {
                runs.push(CompactRun {
                    field: CompactField::Day,
                    literal_before: core::mem::take(&mut pending_literal),
                    trailing: String::new(),
                    digits: core::mem::take(&mut digits),
                });
                pending_literal = core::mem::take(&mut literal);
            }
            digits.push(ch);
        } else {
            literal.push(ch);
        }
    }
    if !digits.is_empty() {
        runs.push(CompactRun {
            field: CompactField::Day,
            literal_before: pending_literal,
            trailing: literal,
            digits,
        });
    }
    runs
}

/// Compact pattern layout derived from probe formatting: runs in
/// pattern order with identified fields, literal separators, and the
/// year run width.
#[derive(Clone)]
struct CompactLayout {
    runs: Vec<CompactRun>,
    year_run_len: usize,
}

thread_local! {
    /// Derived compact layouts by locale tag (including `None`
    /// derivations, which are deterministic per locale: the probe
    /// patterns come from the same fallback text every time).
    /// Bounded like [`FORMATTER_CACHE`]: cleared wholesale at
    /// [`FORMATTER_CACHE_CAPACITY`] entries.
    static COMPACT_LAYOUT_CACHE: RefCell<HashMap<String, Option<CompactLayout>>> =
        RefCell::new(HashMap::new());
}

/// Returns the compact layout for `locale` from the thread-local
/// cache, deriving it via [`compact_layout`] on first use. Parsing
/// is a per-keystroke path beside the formatter cache, so the
/// three-probe derivation runs at most once per locale per thread.
fn cached_compact_layout(locale: &Locale) -> Option<CompactLayout> {
    let key = locale.as_str();
    if let Some(layout) = COMPACT_LAYOUT_CACHE.with(|cache| cache.borrow().get(key).cloned()) {
        return layout;
    }
    let layout = compact_layout(locale);
    COMPACT_LAYOUT_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() >= FORMATTER_CACHE_CAPACITY && !cache.contains_key(key) {
            cache.clear();
        }
        cache.insert(key.to_owned(), layout.clone());
    });
    layout
}

/// Derives the compact layout for `locale` from three probe dates.
///
/// Probes use components that never collide across fields
/// (year 2026/2000/1999, month 8/1/12, day 31/2/25), so each run's
/// field is identified by matching its digit value across probes
/// (year runs compare modulo their displayed width).
fn compact_layout(locale: &Locale) -> Option<CompactLayout> {
    let probes: [(i32, u8, u8); 3] = [(2026, 8, 31), (2000, 1, 2), (1999, 12, 25)];
    let mut patterns: Vec<Vec<(String, String, String)>> = Vec::new();
    for (year, month, day) in probes {
        let date = civil_date(year, month, day)?;
        let text = format_date_compact(date, locale);
        let runs = numeric_runs(&text);
        if runs.len() != 3 {
            return None;
        }
        patterns.push(
            runs.into_iter()
                .map(|run| (run.literal_before, run.digits, run.trailing))
                .collect(),
        );
    }
    let first = patterns.first()?;
    let mut runs = Vec::with_capacity(3);
    let mut year_run_len = 0;
    for (index, (literal_before, digits, trailing)) in first.iter().enumerate() {
        let values: Vec<&String> = patterns
            .iter()
            .map(|pattern| pattern.get(index).map(|run| &run.1))
            .collect::<Option<Vec<_>>>()?;
        // Identify the field by which probe component the run tracks.
        let tracks = |component: usize| -> bool {
            probes
                .iter()
                .zip(&values)
                .all(|(probe, value)| match component {
                    0 => {
                        let year_digits = value.len();
                        let year_text = probe.0.to_string();
                        if year_digits >= year_text.len() {
                            year_text == **value
                        } else {
                            year_text.ends_with(value.as_str())
                        }
                    }
                    1 => value.parse::<u8>().is_ok_and(|parsed| parsed == probe.1),
                    _ => value.parse::<u8>().is_ok_and(|parsed| parsed == probe.2),
                })
        };
        let field = if tracks(0) {
            CompactField::Year
        } else if tracks(1) {
            CompactField::Month
        } else if tracks(2) {
            CompactField::Day
        } else {
            return None;
        };
        if field == CompactField::Year {
            year_run_len = digits.len();
        }
        runs.push(CompactRun {
            field,
            literal_before: literal_before.clone(),
            trailing: trailing.clone(),
            digits: digits.clone(),
        });
    }
    // All three fields must be present exactly once.
    let has = |field: CompactField| runs.iter().filter(|run| run.field == field).count() == 1;
    if !has(CompactField::Year) || !has(CompactField::Month) || !has(CompactField::Day) {
        return None;
    }
    // Literal separators must be consistent across probes (they carry
    // no field data), otherwise the pattern is not a plain numeric one.
    let literals_stable = (0..3).all(|index| {
        patterns.iter().all(|pattern| {
            pattern
                .get(index)
                .is_some_and(|run| run.0 == first[index].0)
        })
    });
    if !literals_stable {
        return None;
    }
    Some(CompactLayout { runs, year_run_len })
}

/// Formats the weekday of `date` in `locale` at `width`.
///
/// Uses the ICU4X `E` field set (`Wide` = `E::long`, `Abbreviated` =
/// `E::medium`).
///
/// `E::short` collapses to the abbreviated form in the compiled data
/// and ICU4X exposes no true narrow length, so `Narrow` formats
/// abbreviated and keeps the first character (the single initial
/// letter, e.g. `S` for Sunday in English).
///
/// Fallback: when ICU formatting fails, an English name at the same
/// width is returned.
///
/// That is a deliberate, documented last resort for this names-only
/// API (unlike [`format_date_medium`], which falls back to neutral
/// ISO text). A month/weekday *name* slot with no text at all breaks
/// calendar headers, while an English name at least preserves the
/// weekday identity.
#[must_use]
pub fn format_weekday(date: Date, locale: &Locale, width: WeekdayWidth) -> String {
    let weekday = date.weekday();
    let formatted = if let Some(prefs) = locale.formatter_prefs()
        && let Some(formatter) = cached_weekday_formatter(locale, prefs, width)
    {
        formatter.format(&to_icu_weekday(weekday)).to_string()
    } else {
        english_weekday(weekday, width).to_owned()
    };
    if width == WeekdayWidth::Narrow {
        formatted
            .chars()
            .next()
            .map_or_else(String::new, |initial| initial.to_string())
    } else {
        formatted
    }
}

/// Formats the name of `month` (1–12) of Gregorian `year` in `locale`.
///
/// Uses the ICU4X `M` standalone-month field set at the requested
/// `width` (`Wide` = `M::long`, `Abbreviated` = `M::medium`).
///
/// Gregorian month names do not depend on the year; the supplied `year`
/// is used to build the ICU date when it is in range, and a fixed
/// in-range year is substituted when it is not (month names are
/// identical either way).
///
/// Fallbacks, both documented compromises:
/// - an invalid `month` (outside `1..=12`) returns an empty string;
/// - when ICU formatting fails, an English name at the same width is
///   returned (see [`format_weekday`] for the rationale).
#[must_use]
pub fn format_month_name(year: i32, month: u8, locale: &Locale, width: MonthWidth) -> String {
    if !(1..=12).contains(&month) {
        return String::new();
    }
    let Some(prefs) = locale.formatter_prefs() else {
        return english_month(month, width).to_owned();
    };
    let Some(icu_date) =
        icu_date_from_parts(year, month, 1).or_else(|| icu_date_from_parts(2000, month, 1))
    else {
        return english_month(month, width).to_owned();
    };
    let Some(formatter) = cached_month_formatter(locale, prefs, width) else {
        return english_month(month, width).to_owned();
    };
    formatter.format(&icu_date).to_string()
}

/// Returns the first weekday of the week for `locale`, as a `jiff`
/// [`Weekday`].
///
/// This reads real CLDR week data via ICU4X
/// (`icu_calendar::week::WeekInformation`, backed by
/// `icu_calendar_data`) rather than a hand-maintained subset table.
///
/// For example, `en-US` and `ja-JP` start on Sunday, `en-GB`/`de-DE`/
/// `fr-FR` on Monday, and `ar-EG` on Saturday. Any `-u-fw-…`
/// first-day override present in the tag is included.
///
/// When the ICU lookup fails, the ISO 8601 default (Monday) is
/// returned.
#[must_use]
pub fn first_weekday_of_locale(locale: &Locale) -> Weekday {
    let Some(icu_locale) = locale.icu_locale() else {
        return Weekday::Monday;
    };
    match WeekInformation::try_new(icu_locale.into()) {
        Ok(info) => to_jiff_weekday(info.first_weekday),
        Err(error) => {
            warn_icu_failure_once(FormatterKind::WeekInformation, locale.as_str(), &error);
            Weekday::Monday
        }
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::{
        Date, FORMATTER_CACHE, FORMATTER_CACHE_CAPACITY, FormatterKind, Locale, MonthWidth,
        WARNED_ICU_FAILURES, Weekday, WeekdayWidth, add_days, civil_date, date_key, days_in_month,
        english_month, english_weekday, first_weekday_of_locale, format_date_compact,
        format_date_medium, format_month_name, format_weekday, from_unix_epoch_day, is_leap_year,
        iso_fallback, parse_date_compact, to_unix_epoch_day, warn_icu_failure_once,
        weekday_sunday0,
    };

    /// Parses a test locale tag, falling back to the default (`en`) so
    /// tests stay free of `unwrap`; validity is asserted separately in
    /// the locale parsing tests.
    fn test_locale(tag: &str) -> Locale {
        Locale::parse(tag).unwrap_or_default()
    }

    #[test]
    fn civil_date_validates_components() {
        assert_eq!(civil_date(2024, 2, 29), Some(date(2024, 2, 29)));
        assert_eq!(civil_date(1970, 1, 1), Some(date(1970, 1, 1)));
        assert_eq!(civil_date(-9999, 1, 1), Some(date(-9999, 1, 1)));
        assert_eq!(civil_date(9999, 12, 31), Some(date(9999, 12, 31)));
        assert_eq!(civil_date(2023, 2, 29), None);
        assert_eq!(civil_date(2024, 4, 31), None);
        assert_eq!(civil_date(2024, 0, 1), None);
        assert_eq!(civil_date(2024, 13, 1), None);
        assert_eq!(civil_date(2024, 1, 0), None);
        assert_eq!(civil_date(2024, 1, 32), None);
        assert_eq!(civil_date(10_000, 1, 1), None);
        assert_eq!(civil_date(-10_000, 1, 1), None);
        assert_eq!(civil_date(i32::MAX, 1, 1), None);
        assert_eq!(civil_date(i32::MIN, 1, 1), None);
        assert_eq!(civil_date(2024, 200, 1), None);
    }

    #[test]
    fn weekday_sunday0_numbers_from_sunday() {
        assert_eq!(weekday_sunday0(date(2023, 1, 1)), 0);
        assert_eq!(date(2023, 1, 1).weekday(), Weekday::Sunday);
        assert_eq!(weekday_sunday0(date(2024, 1, 1)), 1);
        assert_eq!(weekday_sunday0(date(1970, 1, 1)), 4);
        assert_eq!(weekday_sunday0(date(2024, 2, 29)), 4);
        assert_eq!(weekday_sunday0(date(2000, 1, 1)), 6);
        assert_eq!(weekday_sunday0(date(2024, 6, 15)), 6);
    }

    #[test]
    fn leap_years_follow_gregorian_century_rule() {
        assert!(is_leap_year(2024));
        assert!(!is_leap_year(2023));
        assert!(is_leap_year(2000));
        assert!(!is_leap_year(1900));
        assert!(!is_leap_year(2100));
        assert!(is_leap_year(2400));
        assert!(is_leap_year(0));
        assert!(is_leap_year(-4));
        assert!(!is_leap_year(-100));
        assert!(is_leap_year(-400));
        assert!(!is_leap_year(1));
    }

    #[test]
    fn days_in_month_covers_all_months_and_rejects_bad_months() {
        let expected = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
        for (index, days) in expected.iter().enumerate() {
            let month = u8::try_from(index + 1).unwrap_or_default();
            assert_eq!(days_in_month(2024, month), Some(*days));
        }
        assert_eq!(days_in_month(2023, 2), Some(28));
        assert_eq!(days_in_month(1900, 2), Some(28));
        assert_eq!(days_in_month(2000, 2), Some(29));
        assert_eq!(days_in_month(2024, 0), None);
        assert_eq!(days_in_month(2024, 13), None);
        assert_eq!(days_in_month(2024, 255), None);
    }

    #[test]
    fn add_days_crosses_months_years_and_leap_day() {
        assert_eq!(add_days(date(2024, 2, 28), 1), Some(date(2024, 2, 29)));
        assert_eq!(add_days(date(2024, 2, 29), 1), Some(date(2024, 3, 1)));
        assert_eq!(add_days(date(2023, 2, 28), 1), Some(date(2023, 3, 1)));
        assert_eq!(add_days(date(2024, 1, 1), -1), Some(date(2023, 12, 31)));
        assert_eq!(add_days(date(2024, 1, 1), 0), Some(date(2024, 1, 1)));
        assert_eq!(add_days(date(2024, 1, 1), 366), Some(date(2025, 1, 1)));
        assert_eq!(add_days(date(2024, 3, 1), -1), Some(date(2024, 2, 29)));
        assert_eq!(add_days(date(9999, 12, 31), 1), None);
        assert_eq!(add_days(date(-9999, 1, 1), -1), None);
        assert_eq!(add_days(date(2024, 1, 1), i64::MAX), None);
        assert_eq!(add_days(date(2024, 1, 1), i64::MIN), None);
    }

    #[test]
    fn date_key_is_year_month_day_packed() {
        assert_eq!(date_key(date(2024, 2, 29)), 20_240_229);
        assert_eq!(date_key(date(1970, 1, 1)), 19_700_101);
        assert_eq!(date_key(date(999, 12, 31)), 9_991_231);
        assert_eq!(date_key(date(0, 1, 1)), 101);
        assert_eq!(date_key(date(-9999, 1, 1)), -99_989_899);
        assert!(date_key(date(2024, 1, 1)) < date_key(date(2024, 1, 2)));
        assert!(date_key(date(2023, 12, 31)) < date_key(date(2024, 1, 1)));
    }

    #[test]
    fn unix_epoch_day_round_trips() {
        assert_eq!(to_unix_epoch_day(date(1970, 1, 1)), 0);
        assert_eq!(to_unix_epoch_day(date(1970, 1, 2)), 1);
        assert_eq!(to_unix_epoch_day(date(1969, 12, 31)), -1);
        assert_eq!(to_unix_epoch_day(date(2024, 1, 1)), 19_723);
        assert_eq!(to_unix_epoch_day(date(2024, 2, 29)), 19_782);
        assert_eq!(to_unix_epoch_day(date(2000, 1, 1)), 10_957);

        assert_eq!(from_unix_epoch_day(0), Some(date(1970, 1, 1)));
        assert_eq!(from_unix_epoch_day(1), Some(date(1970, 1, 2)));
        assert_eq!(from_unix_epoch_day(-1), Some(date(1969, 12, 31)));
        assert_eq!(from_unix_epoch_day(19_723), Some(date(2024, 1, 1)));
        assert_eq!(from_unix_epoch_day(2_932_896), Some(date(9999, 12, 31)));
        assert_eq!(from_unix_epoch_day(2_932_897), None);
        assert_eq!(from_unix_epoch_day(i32::MAX), None);
        assert_eq!(from_unix_epoch_day(i32::MIN), None);

        for sample in [
            date(-9999, 1, 1),
            date(-1, 2, 28),
            date(0, 2, 29),
            date(1900, 3, 1),
            date(9999, 12, 31),
        ] {
            let days = to_unix_epoch_day(sample);
            assert_eq!(from_unix_epoch_day(days), Some(sample));
        }
        let min_day = to_unix_epoch_day(date(-9999, 1, 1));
        assert_eq!(from_unix_epoch_day(min_day - 1), None);
    }

    #[test]
    fn re_exported_weekday_matches_jiff() {
        let sample: Date = date(2024, 6, 15);
        assert_eq!(sample.weekday(), Weekday::Saturday);
        assert_eq!(weekday_sunday0(sample), 6);
    }

    #[test]
    fn locale_default_is_en() {
        let locale = Locale::default();
        assert_eq!(locale.as_str(), "en");
        assert_eq!(locale.language(), "en");
    }

    #[test]
    fn locale_parse_normalizes_and_rejects_invalid_tags() {
        assert_eq!(
            Locale::parse("EN-us").as_ref().map(Locale::as_str),
            Some("en-US")
        );
        assert_eq!(
            Locale::parse("  de-DE  ").as_ref().map(Locale::as_str),
            Some("de-DE")
        );
        assert_eq!(
            Locale::parse("zh-hant-tw").as_ref().map(Locale::as_str),
            Some("zh-Hant-TW")
        );
        assert_eq!(Locale::parse(""), None);
        assert_eq!(Locale::parse("   "), None);
        assert_eq!(Locale::parse("en_US"), None);
        assert_eq!(Locale::parse("not a locale"), None);
        assert_eq!(Locale::parse("e"), None);
        assert_eq!(Locale::parse("en-"), None);
    }

    #[test]
    fn locale_direction_derives_from_language_or_script() {
        use crate::layout::TextDirection;
        // Language-list path (no script subtag in the tag).
        assert_eq!(test_locale("ar-EG").direction(), TextDirection::Rtl);
        assert_eq!(test_locale("he-IL").direction(), TextDirection::Rtl);
        assert_eq!(test_locale("fa").direction(), TextDirection::Rtl);
        assert_eq!(test_locale("ur").direction(), TextDirection::Rtl);
        assert_eq!(test_locale("ckb").direction(), TextDirection::Rtl);
        assert_eq!(test_locale("en-US").direction(), TextDirection::Ltr);
        assert_eq!(test_locale("de-DE").direction(), TextDirection::Ltr);
        assert_eq!(test_locale("ja-JP").direction(), TextDirection::Ltr);
        assert_eq!(Locale::default().direction(), TextDirection::Ltr);
        // Script subtag wins over the language default.
        assert_eq!(test_locale("az-Arab").direction(), TextDirection::Rtl);
        assert_eq!(test_locale("ur-Latn").direction(), TextDirection::Ltr);
        assert_eq!(test_locale("ar-Latn").direction(), TextDirection::Ltr);
        assert_eq!(test_locale("uz-Hebr").direction(), TextDirection::Rtl);
        // An LTR script on an unlisted language stays LTR; a region
        // subtag must not be mistaken for a script.
        assert_eq!(test_locale("zh-Hant-TW").direction(), TextDirection::Ltr);
        assert_eq!(test_locale("az").direction(), TextDirection::Ltr);
    }

    #[test]
    fn locale_language_extracts_primary_subtag() {
        assert_eq!(test_locale("de-DE").language(), "de");
        assert_eq!(test_locale("en").language(), "en");
        assert_eq!(test_locale("en-US").language(), "en");
        assert_eq!(test_locale("zh-Hant-TW").language(), "zh");
        assert_eq!(test_locale("ja-JP").language(), "ja");
    }

    #[test]
    fn format_date_medium_uses_locale_pattern() {
        let sample = date(2026, 8, 31);
        assert_eq!(
            format_date_medium(sample, &Locale::default()),
            "Aug 31, 2026"
        );
        assert_eq!(
            format_date_medium(sample, &test_locale("en-US")),
            "Aug 31, 2026"
        );
        // The German medium pattern is numeric in CLDR.
        assert_eq!(
            format_date_medium(sample, &test_locale("de-DE")),
            "31.08.2026"
        );
        // The extreme jiff year still formats through ICU.
        assert_eq!(
            format_date_medium(date(9999, 12, 31), &Locale::default()),
            "Dec 31, 9999"
        );
    }

    #[test]
    fn format_weekday_widths_localized() {
        let monday = date(2026, 8, 31);
        assert_eq!(monday.weekday(), Weekday::Monday);
        let en = Locale::default();
        assert_eq!(format_weekday(monday, &en, WeekdayWidth::Wide), "Monday");
        assert_eq!(
            format_weekday(monday, &en, WeekdayWidth::Abbreviated),
            "Mon"
        );
        let de = test_locale("de-DE");
        assert_eq!(format_weekday(monday, &de, WeekdayWidth::Wide), "Montag");
        assert_eq!(format_weekday(monday, &de, WeekdayWidth::Abbreviated), "Mo");
        let sunday = date(2026, 8, 30);
        assert_eq!(format_weekday(sunday, &en, WeekdayWidth::Wide), "Sunday");
        // Narrow is the single initial of the abbreviated name: en
        // Sunday → `S`, Monday → `M`; de `Mo` → `M` (md-inputs WP-9).
        assert_eq!(format_weekday(sunday, &en, WeekdayWidth::Narrow), "S");
        assert_eq!(format_weekday(monday, &en, WeekdayWidth::Narrow), "M");
        assert_eq!(format_weekday(monday, &de, WeekdayWidth::Narrow), "M");
    }

    #[test]
    fn compact_format_and_parse_roundtrip_locales() {
        let target = date(2026, 8, 31);
        let en_us = test_locale("en-US");
        assert_eq!(format_date_compact(target, &en_us), "8/31/26");
        assert_eq!(parse_date_compact("8/31/26", &en_us), Some(target));
        assert_eq!(
            parse_date_compact("02/29/24", &en_us),
            Some(date(2024, 2, 29))
        );
        assert_eq!(parse_date_compact("2/30/26", &en_us), None);

        let de = test_locale("de-DE");
        assert_eq!(format_date_compact(target, &de), "31.08.26");
        assert_eq!(parse_date_compact("31.08.26", &de), Some(target));
        // A four-digit year run is read literally.
        assert_eq!(
            parse_date_compact("29.02.2024", &de),
            Some(date(2024, 2, 29))
        );
        // Wrong separator for the locale pattern is rejected.
        assert_eq!(parse_date_compact("31/08/26", &de), None);
        // ISO text is not compact input (callers layer it separately).
        assert_eq!(parse_date_compact("2026-08-31", &en_us), None);
    }

    #[test]
    fn format_month_name_widths_localized() {
        let en = Locale::default();
        assert_eq!(format_month_name(2026, 8, &en, MonthWidth::Wide), "August");
        assert_eq!(
            format_month_name(2026, 8, &en, MonthWidth::Abbreviated),
            "Aug"
        );
        let de = test_locale("de-DE");
        assert_eq!(format_month_name(2026, 3, &de, MonthWidth::Wide), "März");
        assert_eq!(
            format_month_name(2026, 3, &de, MonthWidth::Abbreviated),
            "Mär"
        );
        // Invalid months have no name.
        assert_eq!(format_month_name(2026, 0, &en, MonthWidth::Wide), "");
        assert_eq!(format_month_name(2026, 13, &en, MonthWidth::Wide), "");
    }

    #[test]
    fn first_weekday_of_locale_matches_cldr_week_data() {
        assert_eq!(
            first_weekday_of_locale(&test_locale("en-US")),
            Weekday::Sunday
        );
        assert_eq!(
            first_weekday_of_locale(&test_locale("en-GB")),
            Weekday::Monday
        );
        assert_eq!(
            first_weekday_of_locale(&test_locale("de-DE")),
            Weekday::Monday
        );
        assert_eq!(
            first_weekday_of_locale(&test_locale("fr-FR")),
            Weekday::Monday
        );
        // CLDR starts Japanese weeks on Sunday.
        assert_eq!(
            first_weekday_of_locale(&test_locale("ja-JP")),
            Weekday::Sunday
        );
        assert_eq!(
            first_weekday_of_locale(&test_locale("ar-EG")),
            Weekday::Saturday
        );
        assert_eq!(first_weekday_of_locale(&Locale::default()), Weekday::Sunday);
    }

    #[test]
    fn formatter_cache_reuses_entries_and_stays_bounded() {
        let sample = date(2026, 8, 31);
        let en = Locale::default();
        assert_eq!(format_date_medium(sample, &en), "Aug 31, 2026");
        assert_eq!(format_date_medium(sample, &en), "Aug 31, 2026");
        let cached = FORMATTER_CACHE.with(|cache| {
            cache
                .borrow()
                .contains_key(&(String::from("en"), FormatterKind::DateMedium))
        });
        assert!(cached, "the second call must hit the cached formatter");

        // Drive more distinct locales than the capacity through the
        // weekday formatter; the cache must never exceed its bound (it
        // clears wholesale when full, then refills).
        for index in 0..(FORMATTER_CACHE_CAPACITY + 8) {
            let first = char::from(b'a' + u8::try_from(index / 26).unwrap_or_default());
            let second = char::from(b'a' + u8::try_from(index % 26).unwrap_or_default());
            if let Some(locale) = Locale::parse(&format!("{first}{second}")) {
                let _ = format_weekday(sample, &locale, WeekdayWidth::Wide);
            }
        }
        let len = FORMATTER_CACHE.with(|cache| cache.borrow().len());
        assert!(
            len <= FORMATTER_CACHE_CAPACITY,
            "cache len {len} exceeds its bound"
        );
    }

    #[test]
    fn icu_failure_warning_is_deduplicated_per_key() {
        warn_icu_failure_once(
            FormatterKind::WeekInformation,
            "xx-warn-once",
            &"synthetic error",
        );
        warn_icu_failure_once(
            FormatterKind::WeekInformation,
            "xx-warn-once",
            &"synthetic error",
        );
        let key = format!(
            "{:?}:xx-warn-once:synthetic error",
            FormatterKind::WeekInformation
        );
        let warned = WARNED_ICU_FAILURES
            .get()
            .is_some_and(|set| set.lock().is_ok_and(|set| set.contains(&key)));
        assert!(warned, "the failure key must be recorded");
    }

    #[test]
    fn english_fallback_tables_cover_every_name() {
        assert_eq!(
            english_weekday(Weekday::Monday, WeekdayWidth::Wide),
            "Monday"
        );
        assert_eq!(
            english_weekday(Weekday::Sunday, WeekdayWidth::Abbreviated),
            "Sun"
        );
        assert_eq!(english_month(1, MonthWidth::Wide), "January");
        assert_eq!(english_month(8, MonthWidth::Abbreviated), "Aug");
        assert_eq!(english_month(12, MonthWidth::Wide), "December");
        assert_eq!(english_month(13, MonthWidth::Wide), "");
        assert_eq!(iso_fallback(date(2026, 8, 31)), "2026-08-31");
    }
}
