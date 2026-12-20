//! UI-string localization resource.
//!
//! Mirrors Flutter's `CupertinoLocalizations`
//! (`cupertino/localizations.dart`): the fixed English UI strings the
//! Cupertino widgets paint or announce (clear-button label, search
//! placeholder, tab semantics hint, text-selection toolbar actions,
//! AM/PM day-period labels, the today label) live in one place instead
//! of scattered constants.
//!
//! The default value reproduces the strings the widgets previously
//! hardcoded, byte for byte (`"Clear"`, `"Search"`, `"Tab {index} of
//! {count}"`, `"Cut"`/`"Copy"`/`"Paste"`/`"Select All"`/`"Undo"`/
//! `"Redo"`, `"AM"`/`"PM"`, `"Today"`), so hosts that never insert the
//! resource keep today's English UI exactly. Hosts insert a customised
//! resource (`insert_resource(CupertinoLocalizations::default()
//! .with_clear_button_label("…"))`); widget sync systems read it through
//! `Option<Res<CupertinoLocalizations>>` and fall back to these defaults
//! when it is absent.
//!
//! Date *formatting* (month names, medium dates) is not this type's job:
//! it stays with the foundation `Locale` on the theme
//! (`bevy_ui_foundation::date`), exactly as Flutter splits
//! `CupertinoLocalizations` date tokens from ICU date formatting. The
//! column *orders* are this resource's job, though: they are pure data
//! ([`DatePickerDateOrder`] / [`DatePickerDateTimeOrder`] from
//! `bevy_ui_foundation`) with Flutter's US-English defaults, set
//! explicitly by the host or locale — no ICU probe derives them here.
//!
//! The numeric spinner tokens are this type's job (WP-28-1, CUP-F09):
//! `datePickerYear`/`Month`/`StandaloneMonth`/`DayOfMonth`/
//! `MediumDate`/`Hour`/`Minute` and the `timerPicker*` family
//! (`cupertino/localizations.dart:73-356`), composed over the
//! foundation date tables for the default English values and over
//! `bevy_ui_foundation::date` formatting for the `*_with_locale`
//! variants. Locale *selection* (supported-locale resolution and
//! per-subtree scopes) lives in [`super::localization_scope`].
//!
//! Modal containers announce through [`CupertinoLocalizationLabel`]
//! markers: [`sync_cupertino_localization_labels_system`] writes the
//! matching resource string as the [`SemanticsProperties`] label of
//! every marked entity (the foundation semantics sync remains the
//! single `AccessibilityNode` writer).

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::With;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Query, Res};
use bevy_ui_foundation::date::{
    Date, Locale, MonthWidth, Weekday, WeekdayWidth, civil_date, format_month_name, format_weekday,
    from_unix_epoch_day, to_unix_epoch_day,
};
use bevy_ui_foundation::{DatePickerDateOrder, DatePickerDateTimeOrder, SemanticsProperties};

use std::sync::OnceLock;

use super::localization_scope::{
    CupertinoLocalizationOverrides, CupertinoLocalizationScope, scope_localizations,
};
use super::theme::CupertinoThemeData;

/// Shared read-only English defaults for hot per-frame helpers (for
/// example the date picker's medium-date labels) that need a
/// [`CupertinoLocalizations`] receiver without cloning the string
/// tables on every call.
static DEFAULT_LOCALIZATIONS: OnceLock<CupertinoLocalizations> = OnceLock::new();

/// Borrows the shared read-only English default localizations.
pub(crate) fn default_localizations() -> &'static CupertinoLocalizations {
    DEFAULT_LOCALIZATIONS.get_or_init(CupertinoLocalizations::default)
}

/// English wide month names, `1..=12` (Flutter's `_months`,
/// `cupertino/localizations.dart:405-418`).
const MONTHS_WIDE: [&str; 12] = [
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

/// English abbreviated month names, `1..=12` (`_shortMonths`,
/// `localizations.dart:392-405`).
const MONTHS_SHORT: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// English abbreviated weekday names, Monday first (`_shortWeekdays`,
/// `localizations.dart:380-391`).
const WEEKDAYS_SHORT: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// The Monday-first index (`0..=6`) of a jiff weekday.
const fn weekday_monday_index(weekday: Weekday) -> usize {
    match weekday {
        Weekday::Monday => 0,
        Weekday::Tuesday => 1,
        Weekday::Wednesday => 2,
        Weekday::Thursday => 3,
        Weekday::Friday => 4,
        Weekday::Saturday => 5,
        Weekday::Sunday => 6,
    }
}

/// A date carrying `weekday` (Dart numbering: `1` = Monday through
/// `7` = Sunday) for weekday-name formatting: the week of
/// 2024-01-01 (a Monday) by epoch-day offset.
fn weekday_name_date(weekday: u32) -> Option<Date> {
    let monday = civil_date(2024, 1, 1)?;
    let offset = i32::try_from(weekday.saturating_sub(1)).ok()?;
    from_unix_epoch_day(to_unix_epoch_day(monday).saturating_add(offset))
}

/// Localized Cupertino UI strings (Flutter `CupertinoLocalizations`).
///
/// Plain resource struct with English defaults; customise through the
/// `with_*` builders. Every field is public so a host can also assign
/// fields in place on an existing resource.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct CupertinoLocalizations {
    /// Accessibility label of the text/search field clear button
    /// (Flutter `clearButtonLabel`, default `"Clear"`).
    pub clear_button_label: String,
    /// Default placeholder of the search field (Flutter's default
    /// `CupertinoLocalizations` search-field placeholder, `"Search"`).
    pub search_placeholder: String,
    /// Format of the tab-bar semantics hint (Flutter
    /// `tabSemanticsLabel`, default `"Tab {index} of {count}"` with
    /// 1-based positions). `{index}` and `{count}` are substituted by
    /// [`Self::tab_semantics_label`].
    pub tab_semantics_format: String,
    /// Text-selection toolbar label for Cut (default `"Cut"`).
    pub toolbar_cut_label: String,
    /// Text-selection toolbar label for Copy (default `"Copy"`).
    pub toolbar_copy_label: String,
    /// Text-selection toolbar label for Paste (default `"Paste"`).
    pub toolbar_paste_label: String,
    /// Text-selection toolbar label for Select All (default
    /// `"Select All"`).
    pub toolbar_select_all_label: String,
    /// Text-selection toolbar label for Undo (default `"Undo"`).
    pub toolbar_undo_label: String,
    /// Text-selection toolbar label for Redo (default `"Redo"`).
    pub toolbar_redo_label: String,
    /// AM day-period label (default `"AM"`).
    pub am_label: String,
    /// PM day-period label (default `"PM"`).
    pub pm_label: String,
    /// Label marking the current day in the date-and-time picker's
    /// medium column (Flutter `todayLabel`, default `"Today"`).
    pub today_label: String,
    /// Timer-picker unit word for exactly one hour (Flutter
    /// `timerPickerHourLabel(1)`, default `"hour"`).
    pub timer_hour_label_singular: String,
    /// Timer-picker unit word for zero or several hours (default
    /// `"hours"`).
    pub timer_hour_label_plural: String,
    /// Timer-picker unit word for minutes (default `"min."`).
    pub timer_minute_label: String,
    /// Timer-picker unit word for seconds (default `"sec."`).
    pub timer_second_label: String,
    /// Label of the fullscreen-dialog leading button (Flutter
    /// `cancelButtonLabel`, `cupertino/localizations.dart:556`,
    /// default `"Cancel"`).
    pub cancel_button_label: String,
    /// Fallback label of the back button when the previous page title is
    /// longer than 12 characters (Flutter `backButtonLabel`,
    /// `cupertino/localizations.dart:559`, default `"Back"`).
    pub back_button_label: String,
    /// Term announced for dialog alerts (Flutter `alertDialogLabel`,
    /// `localizations.dart:483`, default `"Alert"`).
    pub alert_dialog_label: String,
    /// Accessibility label of a modal barrier whose tap dismisses it
    /// (Flutter `modalBarrierDismissLabel`, `localizations.dart:550`,
    /// default `"Dismiss"`).
    pub modal_barrier_dismiss_label: String,
    /// Accessibility label of a context-menu/menu scrim whose tap
    /// dismisses the menu (Flutter `menuDismissLabel`,
    /// `localizations.dart:553`, default `"Dismiss menu"`).
    pub menu_dismiss_label: String,
    /// Text-selection toolbar label for Look Up (Flutter
    /// `lookUpButtonLabel`, `localizations.dart:538`, default
    /// `"Look Up"`).
    pub look_up_button_label: String,
    /// Text-selection toolbar label for Search Web (Flutter
    /// `searchWebButtonLabel`, `localizations.dart:541`, default
    /// `"Search Web"`).
    pub search_web_button_label: String,
    /// Text-selection toolbar label for Share (Flutter
    /// `shareButtonLabel`, `localizations.dart:544`, default
    /// `"Share..."` — three dots, byte-identical to Flutter).
    pub share_button_label: String,
    /// Label shown when the spell checker found no replacements for
    /// the current word (Flutter `noSpellCheckReplacementsLabel`,
    /// `localizations.dart:532`, default `"No Replacements Found"`).
    pub no_spell_check_replacements_label: String,
    /// Semantics hint appended for an expanded expansion tile on
    /// iOS/macOS (Flutter `expansionTileExpandedHint`,
    /// `localizations.dart:562`, default `"double tap to collapse"`).
    pub expansion_tile_expanded_hint: String,
    /// Semantics hint appended for a collapsed expansion tile on
    /// iOS/macOS (Flutter `expansionTileCollapsedHint`,
    /// `localizations.dart:565`, default `"double tap to expand"`).
    pub expansion_tile_collapsed_hint: String,
    /// Tap hint of an expanded expansion tile (Flutter
    /// `expansionTileExpandedTapHint`, `localizations.dart:568`,
    /// default `"Collapse"`).
    pub expansion_tile_expanded_tap_hint: String,
    /// Tap hint of a collapsed expansion tile (Flutter
    /// `expansionTileCollapsedTapHint`, `localizations.dart:571`,
    /// default `"Expand for more details"`).
    pub expansion_tile_collapsed_tap_hint: String,
    /// Semantics hint naming the collapsed state (Flutter
    /// `expandedHint`, `localizations.dart:574`, default
    /// `"Collapsed"` — Flutter's naming is swapped relative to the
    /// state it describes; the byte value is kept identical).
    pub expanded_hint: String,
    /// Semantics hint naming the expanded state (Flutter
    /// `collapsedHint`, `localizations.dart:577`, default
    /// `"Expanded"` — see [`Self::expanded_hint`] on the swap).
    pub collapsed_hint: String,
    /// Format of the date-picker hour semantics label (Flutter
    /// `datePickerHourSemanticsLabel`, `localizations.dart:446`,
    /// default `Some("{hour} o'clock")`); `{hour}` is substituted by
    /// [`Self::date_picker_hour_semantics_label`]. Nullable like
    /// Flutter's `String?` return (WP-28-1, CUP-F09): `None` means
    /// no hour semantics label is produced for the wheel.
    pub date_picker_hour_semantics_format: Option<String>,
    /// Format of the singular date-picker minute semantics label
    /// (Flutter `datePickerMinuteSemanticsLabel` for `minute == 1`,
    /// `localizations.dart:454`, default `Some("{minute} minute")`);
    /// `{minute}` is substituted by
    /// [`Self::date_picker_minute_semantics_label`]. `None` yields
    /// no label for exactly one minute.
    pub date_picker_minute_singular_semantics_format: Option<String>,
    /// Format of the plural date-picker minute semantics label
    /// (Flutter `datePickerMinuteSemanticsLabel` otherwise,
    /// `localizations.dart:456`, default `Some("{minute} minutes")`).
    /// `None` yields no label for any other minute.
    pub date_picker_minute_semantics_format: Option<String>,
    /// Order of the date picker's date columns (Flutter
    /// `datePickerDateOrder`, US-English default `mdy`,
    /// `localizations.dart:467`).
    pub date_picker_date_order: DatePickerDateOrder,
    /// Order of the date-time picker's columns (Flutter
    /// `datePickerDateTimeOrder`, US-English default
    /// `date_time_dayPeriod`, `localizations.dart:470-471`).
    pub date_picker_date_time_order: DatePickerDateTimeOrder,
}

impl Default for CupertinoLocalizations {
    /// English defaults, byte-identical to the strings the widgets
    /// hardcoded before this resource existed.
    fn default() -> Self {
        Self {
            clear_button_label: "Clear".to_owned(),
            search_placeholder: "Search".to_owned(),
            tab_semantics_format: "Tab {index} of {count}".to_owned(),
            toolbar_cut_label: "Cut".to_owned(),
            toolbar_copy_label: "Copy".to_owned(),
            toolbar_paste_label: "Paste".to_owned(),
            toolbar_select_all_label: "Select All".to_owned(),
            toolbar_undo_label: "Undo".to_owned(),
            toolbar_redo_label: "Redo".to_owned(),
            am_label: "AM".to_owned(),
            pm_label: "PM".to_owned(),
            today_label: "Today".to_owned(),
            timer_hour_label_singular: "hour".to_owned(),
            timer_hour_label_plural: "hours".to_owned(),
            timer_minute_label: "min.".to_owned(),
            timer_second_label: "sec.".to_owned(),
            cancel_button_label: "Cancel".to_owned(),
            back_button_label: "Back".to_owned(),
            alert_dialog_label: "Alert".to_owned(),
            modal_barrier_dismiss_label: "Dismiss".to_owned(),
            menu_dismiss_label: "Dismiss menu".to_owned(),
            look_up_button_label: "Look Up".to_owned(),
            search_web_button_label: "Search Web".to_owned(),
            share_button_label: "Share...".to_owned(),
            no_spell_check_replacements_label: "No Replacements Found".to_owned(),
            expansion_tile_expanded_hint: "double tap to collapse".to_owned(),
            expansion_tile_collapsed_hint: "double tap to expand".to_owned(),
            expansion_tile_expanded_tap_hint: "Collapse".to_owned(),
            expansion_tile_collapsed_tap_hint: "Expand for more details".to_owned(),
            expanded_hint: "Collapsed".to_owned(),
            collapsed_hint: "Expanded".to_owned(),
            date_picker_hour_semantics_format: Some("{hour} o'clock".to_owned()),
            date_picker_minute_singular_semantics_format: Some("{minute} minute".to_owned()),
            date_picker_minute_semantics_format: Some("{minute} minutes".to_owned()),
            date_picker_date_order: DatePickerDateOrder::default(),
            date_picker_date_time_order: DatePickerDateTimeOrder::default(),
        }
    }
}

impl CupertinoLocalizations {
    /// Renders the tab semantics hint for the 1-based `index` of
    /// `count` tabs (Flutter `tabSemanticsLabel`).
    #[must_use]
    #[allow(
        clippy::literal_string_with_formatting_args,
        reason = "{index}/{count} are template tokens in the format string, not formatting args"
    )]
    pub fn tab_semantics_label(&self, index: usize, count: usize) -> String {
        debug_assert!(
            index >= 1,
            "tabIndex must be >= 1 (localizations.dart:486-489)"
        );
        debug_assert!(
            count >= 1,
            "tabCount must be >= 1 (localizations.dart:486-489)"
        );
        self.tab_semantics_format
            .replace("{index}", &index.to_string())
            .replace("{count}", &count.to_string())
    }

    /// Renders the date-picker hour semantics label for the displayed
    /// `hour` (Flutter `datePickerHourSemanticsLabel`:
    /// `"$hour o'clock"`, `localizations.dart:446`), or `None` when
    /// no hour format is set — Flutter's label is nullable
    /// (`String?`, `localizations.dart:125`), WP-28-1/CUP-F09.
    #[must_use]
    #[allow(
        clippy::literal_string_with_formatting_args,
        reason = "{hour} is a template token in the format string, not a formatting arg"
    )]
    pub fn date_picker_hour_semantics_label(&self, hour: u32) -> Option<String> {
        self.date_picker_hour_semantics_format
            .as_ref()
            .map(|format| format.replace("{hour}", &hour.to_string()))
    }

    /// Renders the date-picker minute semantics label for `minute`:
    /// the singular format for exactly one minute, the plural format
    /// otherwise (Flutter `datePickerMinuteSemanticsLabel`,
    /// `localizations.dart:452-457`), or `None` when the applicable
    /// format is unset.
    #[must_use]
    #[allow(
        clippy::literal_string_with_formatting_args,
        reason = "{minute} is a template token in the format string, not a formatting arg"
    )]
    pub fn date_picker_minute_semantics_label(&self, minute: u32) -> Option<String> {
        let format = if minute == 1 {
            &self.date_picker_minute_singular_semantics_format
        } else {
            &self.date_picker_minute_semantics_format
        };
        format
            .as_ref()
            .map(|format| format.replace("{minute}", &minute.to_string()))
    }

    /// Composes the expansion-tile semantics hint for the tile state
    /// (Flutter `cupertino/expansion_tile.dart:179-181`): an expanded
    /// tile reads `"{collapsedHint}\n {expansionTileExpandedHint}"`,
    /// a collapsed one
    /// `"{expandedHint}\n {expansionTileCollapsedHint}"` — with
    /// Flutter's swapped hint naming kept byte-identical.
    #[must_use]
    pub fn expansion_tile_semantics_hint(&self, expanded: bool) -> String {
        if expanded {
            format!(
                "{}\n {}",
                self.collapsed_hint, self.expansion_tile_expanded_hint
            )
        } else {
            format!(
                "{}\n {}",
                self.expanded_hint, self.expansion_tile_collapsed_hint
            )
        }
    }

    /// Loads the localizations for `locale` through the default
    /// delegate (Flutter's `DefaultCupertinoLocalizations.load`):
    /// `Some` defaults for supported (`en*`) locales, `None`
    /// otherwise (`localizations.dart:359-362,578-586`).
    ///
    /// This static form cannot see ECS resources; hosts keeping a
    /// locale catalogue use [`Self::for_locale_with`] (CUPF-05),
    /// which resolves the nearest catalogue entry before falling
    /// back to this delegate.
    #[must_use]
    pub fn for_locale(locale: &Locale) -> Option<Self> {
        super::localization_scope::CupertinoLocalizationsDelegate::load(locale)
    }

    /// Loads the localizations for `locale` through a host-supplied
    /// [`CupertinoLocalizationOverrides`] catalogue (CUPF-05): the
    /// nearest catalogue entry (exact tag, then language-only, then
    /// same language) wins, else the default delegate's result —
    /// `Some` English defaults for `en*` locales, `None` otherwise.
    #[must_use]
    pub fn for_locale_with(
        locale: &Locale,
        overrides: Option<&CupertinoLocalizationOverrides>,
    ) -> Option<Self> {
        super::localization_scope::CupertinoLocalizationsDelegate::load_with(locale, overrides)
    }

    /// The spinner year token for `year_index` (Flutter
    /// `datePickerYear`: plain decimal, `localizations.dart:82,425`).
    #[must_use]
    pub fn date_picker_year(&self, year_index: i32) -> String {
        year_index.to_string()
    }

    /// The spinner month name for `month_index` (`1..=12`), English
    /// wide table (Flutter's default `datePickerMonth`,
    /// `localizations.dart:91,428`); an out-of-range index yields
    /// an empty string (the foundation names-only policy).
    #[must_use]
    pub fn date_picker_month(&self, month_index: u32) -> String {
        MONTHS_WIDE
            .get(month_index.saturating_sub(1) as usize)
            .filter(|_| (1..=12).contains(&month_index))
            .map_or_else(String::new, |name| (*name).to_owned())
    }

    /// The spinner month name for `locale` (Flutter's intl-backed
    /// `datePickerMonth`): wide month via the foundation formatter.
    #[must_use]
    pub fn date_picker_month_with_locale(&self, month_index: u32, locale: &Locale) -> String {
        format_month_name(
            2000,
            u8::try_from(month_index).unwrap_or_default(),
            locale,
            MonthWidth::Wide,
        )
    }

    /// The standalone spinner month name (Flutter
    /// `datePickerStandaloneMonth`, `localizations.dart:100-108`):
    /// identical to [`Self::date_picker_month`] in English.
    #[must_use]
    pub fn date_picker_standalone_month(&self, month_index: u32) -> String {
        self.date_picker_month(month_index)
    }

    /// The standalone spinner month name for `locale` (Flutter's
    /// intl standalone form — Russian `"Январь"` vs. genitive
    /// `"января"`): the foundation wide formatter reads the ICU
    /// standalone month field set.
    #[must_use]
    pub fn date_picker_standalone_month_with_locale(
        &self,
        month_index: u32,
        locale: &Locale,
    ) -> String {
        self.date_picker_month_with_locale(month_index, locale)
    }

    /// The spinner day-of-month token (Flutter
    /// `datePickerDayOfMonth`, `localizations.dart:110-118,434-440`):
    /// with `weekday` (`1` = Monday … `7` = Sunday, Dart numbering)
    /// the token is `" {Weekday} {day} "` — surrounding spaces
    /// included, byte-identical to the default implementation; an
    /// out-of-range weekday renders the bare day, like `None`.
    #[must_use]
    pub fn date_picker_day_of_month(&self, day_index: u32, weekday: Option<u32>) -> String {
        weekday.filter(|day| (1..=7).contains(day)).map_or_else(
            || day_index.to_string(),
            |day| format!(" {} {} ", WEEKDAYS_SHORT[(day - 1) as usize], day_index),
        )
    }

    /// The spinner day-of-month token for `locale`: weekday prefix
    /// from the foundation formatter (weekday names are
    /// date-independent, so any week anchors the lookup), else the
    /// bare day like the English form.
    #[must_use]
    pub fn date_picker_day_of_month_with_locale(
        &self,
        day_index: u32,
        weekday: Option<u32>,
        locale: &Locale,
    ) -> String {
        weekday
            .filter(|day| (1..=7).contains(day))
            .and_then(weekday_name_date)
            .map_or_else(
                || day_index.to_string(),
                |date| {
                    format!(
                        " {} {} ",
                        format_weekday(date, locale, WeekdayWidth::Abbreviated),
                        day_index
                    )
                },
            )
    }

    /// The medium-width date token (Flutter
    /// `datePickerMediumDate`, `localizations.dart:120-126,460-464`):
    /// `"{Weekday} {Month} {day}"` with the day padded right to two
    /// columns by a trailing space (`padRight(2)` — `"Wed Sep 27"`,
    /// `"Wed Sep 7 "`), English abbreviations, no comma. This is the
    /// visible date picker medium-column token (CUP-F09).
    #[must_use]
    pub fn date_picker_medium_date(&self, date: &Date) -> String {
        let weekday = WEEKDAYS_SHORT[weekday_monday_index(date.weekday())];
        let month_number = u32::from(u8::try_from(date.month()).unwrap_or_default());
        let month = MONTHS_SHORT[(month_number.saturating_sub(1)) as usize];
        format!("{weekday} {month} {:<width$}", date.day(), width = 2)
    }

    /// The medium-width date token for `locale`: abbreviated
    /// weekday and month from the foundation formatter, same
    /// `padRight(2)` day shape as the English token.
    #[must_use]
    pub fn date_picker_medium_date_with_locale(&self, date: &Date, locale: &Locale) -> String {
        let weekday = format_weekday(*date, locale, WeekdayWidth::Abbreviated);
        let month = format_month_name(
            i32::from(date.year()),
            u8::try_from(date.month()).unwrap_or_default(),
            locale,
            MonthWidth::Abbreviated,
        );
        format!("{weekday} {month} {:<width$}", date.day(), width = 2)
    }

    /// The spinner hour token (Flutter `datePickerHour`: plain
    /// decimal, no padding, `localizations.dart:128,443`).
    #[must_use]
    pub fn date_picker_hour(&self, hour: u32) -> String {
        hour.to_string()
    }

    /// The spinner minute token (Flutter `datePickerMinute`:
    /// zero-padded to two (`"01"`), `localizations.dart:137,449`).
    #[must_use]
    pub fn date_picker_minute(&self, minute: u32) -> String {
        format!("{minute:02}")
    }

    /// The timer spinner hour token (Flutter `timerPickerHour`:
    /// plain decimal, `localizations.dart:185,492`).
    #[must_use]
    pub fn timer_picker_hour(&self, hour: u32) -> String {
        hour.to_string()
    }

    /// The timer spinner minute token (Flutter
    /// `timerPickerMinute`: plain decimal, `localizations.dart:194,495`).
    #[must_use]
    pub fn timer_picker_minute(&self, minute: u32) -> String {
        minute.to_string()
    }

    /// The timer spinner second token (Flutter
    /// `timerPickerSecond`: plain decimal, `localizations.dart:203,498`).
    #[must_use]
    pub fn timer_picker_second(&self, second: u32) -> String {
        second.to_string()
    }

    /// The timer hour unit label for `hour` (Flutter
    /// `timerPickerHourLabel`: singular exactly at 1,
    /// `localizations.dart:210-213,501`); nullable as in Flutter,
    /// `Some` for every value this resource can name.
    #[must_use]
    pub fn timer_picker_hour_label(&self, hour: u32) -> Option<String> {
        Some(if hour == 1 {
            self.timer_hour_label_singular.clone()
        } else {
            self.timer_hour_label_plural.clone()
        })
    }

    /// All timer hour unit labels (`["hour", "hours"]` in English,
    /// `timerPickerHourLabels`, `localizations.dart:215-218,503`).
    #[must_use]
    pub fn timer_picker_hour_labels(&self) -> Vec<String> {
        vec![
            self.timer_hour_label_singular.clone(),
            self.timer_hour_label_plural.clone(),
        ]
    }

    /// The timer minute unit label (Flutter
    /// `timerPickerMinuteLabel`: `"min."`, `localizations.dart:220-223,505`).
    #[must_use]
    pub fn timer_picker_minute_label(&self, _minute: u32) -> Option<String> {
        Some(self.timer_minute_label.clone())
    }

    /// All timer minute unit labels (`["min."]`, `localizations.dart:505-507`).
    #[must_use]
    pub fn timer_picker_minute_labels(&self) -> Vec<String> {
        vec![self.timer_minute_label.clone()]
    }

    /// The timer second unit label (Flutter
    /// `timerPickerSecondLabel`: `"sec."`, `localizations.dart:225-228,509`).
    #[must_use]
    pub fn timer_picker_second_label(&self, _second: u32) -> Option<String> {
        Some(self.timer_second_label.clone())
    }

    /// All timer second unit labels (`["sec."]`, `localizations.dart:509-511`).
    #[must_use]
    pub fn timer_picker_second_labels(&self) -> Vec<String> {
        vec![self.timer_second_label.clone()]
    }

    /// Returns the localizations with the clear-button label replaced.
    #[must_use]
    pub fn with_clear_button_label(mut self, label: impl Into<String>) -> Self {
        self.clear_button_label = label.into();
        self
    }

    /// Returns the localizations with the search placeholder replaced.
    #[must_use]
    pub fn with_search_placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.search_placeholder = placeholder.into();
        self
    }

    /// Returns the localizations with the tab semantics format replaced
    /// (`{index}` / `{count}` placeholders, see
    /// [`Self::tab_semantics_format`]).
    #[must_use]
    pub fn with_tab_semantics_format(mut self, format: impl Into<String>) -> Self {
        self.tab_semantics_format = format.into();
        self
    }

    /// Returns the localizations with the Cut toolbar label replaced.
    #[must_use]
    pub fn with_toolbar_cut_label(mut self, label: impl Into<String>) -> Self {
        self.toolbar_cut_label = label.into();
        self
    }

    /// Returns the localizations with the Copy toolbar label replaced.
    #[must_use]
    pub fn with_toolbar_copy_label(mut self, label: impl Into<String>) -> Self {
        self.toolbar_copy_label = label.into();
        self
    }

    /// Returns the localizations with the Paste toolbar label replaced.
    #[must_use]
    pub fn with_toolbar_paste_label(mut self, label: impl Into<String>) -> Self {
        self.toolbar_paste_label = label.into();
        self
    }

    /// Returns the localizations with the Select All toolbar label
    /// replaced.
    #[must_use]
    pub fn with_toolbar_select_all_label(mut self, label: impl Into<String>) -> Self {
        self.toolbar_select_all_label = label.into();
        self
    }

    /// Returns the localizations with the Undo toolbar label replaced.
    #[must_use]
    pub fn with_toolbar_undo_label(mut self, label: impl Into<String>) -> Self {
        self.toolbar_undo_label = label.into();
        self
    }

    /// Returns the localizations with the Redo toolbar label replaced.
    #[must_use]
    pub fn with_toolbar_redo_label(mut self, label: impl Into<String>) -> Self {
        self.toolbar_redo_label = label.into();
        self
    }

    /// Returns the localizations with both day-period labels replaced.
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

    /// Returns the localizations with the today label replaced.
    #[must_use]
    pub fn with_today_label(mut self, label: impl Into<String>) -> Self {
        self.today_label = label.into();
        self
    }

    /// Returns the localizations with the timer unit words replaced
    /// (singular hour, plural hours, minutes, seconds).
    #[must_use]
    pub fn with_timer_unit_labels(
        mut self,
        hour_singular: impl Into<String>,
        hour_plural: impl Into<String>,
        minute: impl Into<String>,
        second: impl Into<String>,
    ) -> Self {
        self.timer_hour_label_singular = hour_singular.into();
        self.timer_hour_label_plural = hour_plural.into();
        self.timer_minute_label = minute.into();
        self.timer_second_label = second.into();
        self
    }

    /// Returns the localizations with the cancel button label replaced
    /// (Flutter `cancelButtonLabel`).
    #[must_use]
    pub fn with_cancel_button_label(mut self, label: impl Into<String>) -> Self {
        self.cancel_button_label = label.into();
        self
    }

    /// Returns the localizations with the back button fallback label
    /// replaced (Flutter `backButtonLabel`).
    #[must_use]
    pub fn with_back_button_label(mut self, label: impl Into<String>) -> Self {
        self.back_button_label = label.into();
        self
    }

    /// Returns the localizations with the alert-dialog label replaced
    /// (Flutter `alertDialogLabel`).
    #[must_use]
    pub fn with_alert_dialog_label(mut self, label: impl Into<String>) -> Self {
        self.alert_dialog_label = label.into();
        self
    }

    /// Returns the localizations with the modal-barrier dismiss label
    /// replaced (Flutter `modalBarrierDismissLabel`).
    #[must_use]
    pub fn with_modal_barrier_dismiss_label(mut self, label: impl Into<String>) -> Self {
        self.modal_barrier_dismiss_label = label.into();
        self
    }

    /// Returns the localizations with the menu dismiss label replaced
    /// (Flutter `menuDismissLabel`).
    #[must_use]
    pub fn with_menu_dismiss_label(mut self, label: impl Into<String>) -> Self {
        self.menu_dismiss_label = label.into();
        self
    }

    /// Returns the localizations with the Look Up toolbar label
    /// replaced (Flutter `lookUpButtonLabel`).
    #[must_use]
    pub fn with_look_up_button_label(mut self, label: impl Into<String>) -> Self {
        self.look_up_button_label = label.into();
        self
    }

    /// Returns the localizations with the Search Web toolbar label
    /// replaced (Flutter `searchWebButtonLabel`).
    #[must_use]
    pub fn with_search_web_button_label(mut self, label: impl Into<String>) -> Self {
        self.search_web_button_label = label.into();
        self
    }

    /// Returns the localizations with the Share toolbar label
    /// replaced (Flutter `shareButtonLabel`).
    #[must_use]
    pub fn with_share_button_label(mut self, label: impl Into<String>) -> Self {
        self.share_button_label = label.into();
        self
    }

    /// Returns the localizations with the no-replacements spell-check
    /// label replaced (Flutter `noSpellCheckReplacementsLabel`).
    #[must_use]
    pub fn with_no_spell_check_replacements_label(mut self, label: impl Into<String>) -> Self {
        self.no_spell_check_replacements_label = label.into();
        self
    }

    /// Returns the localizations with all six expansion-tile hint
    /// strings replaced, in Flutter getter order
    /// (`localizations.dart:562-577`): expanded hint, collapsed hint,
    /// expanded tap hint, collapsed tap hint, expanded hint
    /// (the `"Collapsed"` state hint), collapsed hint (the
    /// `"Expanded"` state hint).
    #[must_use]
    #[allow(
        clippy::too_many_arguments,
        reason = "the six Flutter expansion-hint getters map one-to-one onto builder parameters"
    )]
    pub fn with_expansion_tile_hints(
        mut self,
        expansion_tile_expanded_hint: impl Into<String>,
        expansion_tile_collapsed_hint: impl Into<String>,
        expansion_tile_expanded_tap_hint: impl Into<String>,
        expansion_tile_collapsed_tap_hint: impl Into<String>,
        expanded_hint: impl Into<String>,
        collapsed_hint: impl Into<String>,
    ) -> Self {
        self.expansion_tile_expanded_hint = expansion_tile_expanded_hint.into();
        self.expansion_tile_collapsed_hint = expansion_tile_collapsed_hint.into();
        self.expansion_tile_expanded_tap_hint = expansion_tile_expanded_tap_hint.into();
        self.expansion_tile_collapsed_tap_hint = expansion_tile_collapsed_tap_hint.into();
        self.expanded_hint = expanded_hint.into();
        self.collapsed_hint = collapsed_hint.into();
        self
    }

    /// Returns the localizations with the date-picker hour semantics
    /// format replaced (`{hour}` placeholder, see
    /// [`Self::date_picker_hour_semantics_format`]).
    #[must_use]
    pub fn with_date_picker_hour_semantics_format(mut self, format: impl Into<String>) -> Self {
        self.date_picker_hour_semantics_format = Some(format.into());
        self
    }

    /// Returns the localizations with the date-picker hour semantics
    /// format replaced verbatim (`None` clears the label — Flutter's
    /// nullable `datePickerHourSemanticsLabel`).
    #[must_use]
    pub fn with_date_picker_hour_semantics_format_option(mut self, format: Option<String>) -> Self {
        self.date_picker_hour_semantics_format = format;
        self
    }

    /// Returns the localizations with the singular and plural
    /// date-picker minute semantics formats replaced (`{minute}`
    /// placeholder, see [`Self::date_picker_minute_semantics_label`]).
    #[must_use]
    pub fn with_date_picker_minute_semantics_formats(
        mut self,
        singular_format: impl Into<String>,
        plural_format: impl Into<String>,
    ) -> Self {
        self.date_picker_minute_singular_semantics_format = Some(singular_format.into());
        self.date_picker_minute_semantics_format = Some(plural_format.into());
        self
    }

    /// Returns the localizations with the singular and plural
    /// minute semantics formats replaced verbatim (`None` clears
    /// that branch's label).
    #[must_use]
    pub fn with_date_picker_minute_semantics_formats_option(
        mut self,
        singular_format: Option<String>,
        plural_format: Option<String>,
    ) -> Self {
        self.date_picker_minute_singular_semantics_format = singular_format;
        self.date_picker_minute_semantics_format = plural_format;
        self
    }

    /// Returns the localizations with the date-picker date-column
    /// order replaced (Flutter `datePickerDateOrder`).
    #[must_use]
    pub const fn with_date_picker_date_order(mut self, order: DatePickerDateOrder) -> Self {
        self.date_picker_date_order = order;
        self
    }

    /// Returns the localizations with the date-time picker column
    /// order replaced (Flutter `datePickerDateTimeOrder`).
    #[must_use]
    pub const fn with_date_picker_date_time_order(
        mut self,
        order: DatePickerDateTimeOrder,
    ) -> Self {
        self.date_picker_date_time_order = order;
        self
    }
}

/// Which localized string announces a modal container (see
/// [`CupertinoLocalizationLabel`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CupertinoLocalizationLabelKind {
    /// A modal barrier (dialog/sheet scrim): announces
    /// `modalBarrierDismissLabel` only when a tap may dismiss it
    /// (`dismissible`), mirroring Flutter's barrier semantics.
    ModalBarrier {
        /// Whether a barrier tap dismisses the modal.
        dismissible: bool,
    },
    /// A menu/context-menu scrim: announces `menuDismissLabel`.
    MenuDismiss,
    /// An alert-dialog root: announces `alertDialogLabel`.
    AlertDialog,
}

/// Marks a modal container whose accessibility label is read from
/// [`CupertinoLocalizations`] every frame by
/// [`sync_cupertino_localization_labels_system`].
///
/// The marker is the spawn-time wiring half of WP-7: presented
/// dialogs, action sheets, and sheets stamp it (with their
/// `barrier_dismissible` at spawn) on the barrier entity, alert
/// dialogs stamp [`Self::alert_dialog`] on their root, and menus stamp
/// [`Self::menu_dismiss`] on their scrim portal. The sync writes only
/// the `label` of the entity's [`SemanticsProperties`] (inserting the
/// component when absent), so the foundation semantics sync stays the
/// single `AccessibilityNode` writer.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoLocalizationLabel {
    /// Which localized string announces this container.
    pub kind: CupertinoLocalizationLabelKind,
}

impl CupertinoLocalizationLabel {
    /// Marks a modal barrier that announces the dismiss label only
    /// when `dismissible` (Flutter `modalBarrierDismissLabel`).
    #[must_use]
    pub const fn modal_barrier(dismissible: bool) -> Self {
        Self {
            kind: CupertinoLocalizationLabelKind::ModalBarrier { dismissible },
        }
    }

    /// Marks a menu scrim announcing `menuDismissLabel`.
    #[must_use]
    pub const fn menu_dismiss() -> Self {
        Self {
            kind: CupertinoLocalizationLabelKind::MenuDismiss,
        }
    }

    /// Marks an alert-dialog root announcing `alertDialogLabel`.
    #[must_use]
    pub const fn alert_dialog() -> Self {
        Self {
            kind: CupertinoLocalizationLabelKind::AlertDialog,
        }
    }

    /// The localized announcement for this container, or `None` for a
    /// non-dismissible modal barrier (which announces nothing).
    #[must_use]
    pub fn desired_label(&self, localizations: &CupertinoLocalizations) -> Option<String> {
        match self.kind {
            CupertinoLocalizationLabelKind::ModalBarrier { dismissible: true } => {
                Some(localizations.modal_barrier_dismiss_label.clone())
            }
            CupertinoLocalizationLabelKind::ModalBarrier { dismissible: false } => None,
            CupertinoLocalizationLabelKind::MenuDismiss => {
                Some(localizations.menu_dismiss_label.clone())
            }
            CupertinoLocalizationLabelKind::AlertDialog => {
                Some(localizations.alert_dialog_label.clone())
            }
        }
    }

    /// AccessKit role for a freshly inserted [`SemanticsProperties`]:
    /// barriers and menu scrims are tap targets (`Button`), the alert
    /// root is the `Dialog` itself.
    const fn inserted_role(self) -> accesskit::Role {
        match self.kind {
            CupertinoLocalizationLabelKind::AlertDialog => accesskit::Role::Dialog,
            CupertinoLocalizationLabelKind::ModalBarrier { .. }
            | CupertinoLocalizationLabelKind::MenuDismiss => accesskit::Role::Button,
        }
    }
}

/// Writes the [`CupertinoLocalizationLabel`] announcements from the
/// [`CupertinoLocalizations`] resource onto each marked entity's
/// [`SemanticsProperties`] label.
///
/// Only the label is owned here: an existing properties component
/// keeps its role and every other field, and a missing one is inserted
/// with the marker's role. Writes land only on divergence, so runtime
/// edits of the resource (or of a barrier's `dismissible`) announce on
/// the next frame and a settled tree stays untouched. Without the
/// resource the English defaults apply, byte-identical to Flutter's
/// `DefaultCupertinoLocalizations`. A nearest
/// [`CupertinoLocalizationScope`]
/// ancestor governs its subtree's markers over the global resource
/// (WP-28-1, CUP-F09 — Flutter's enclosing `Localizations`); between
/// the scope and the global resource, a
/// [`CupertinoLocalizationOverrides`] catalogue entry nearest the
/// theme locale governs (CUPF-05).
pub fn sync_cupertino_localization_labels_system(
    localizations: Option<Res<CupertinoLocalizations>>,
    overrides: Option<Res<CupertinoLocalizationOverrides>>,
    theme: Option<Res<CupertinoThemeData>>,
    mut marked: Query<
        (
            Entity,
            &CupertinoLocalizationLabel,
            Option<&mut SemanticsProperties>,
        ),
        With<CupertinoLocalizationLabel>,
    >,
    scopes: Query<&CupertinoLocalizationScope>,
    parents: Query<&ChildOf>,
    mut commands: Commands,
) {
    let fallback = CupertinoLocalizations::default();
    let localizations = localizations.as_deref().unwrap_or(&fallback);
    let catalogue_loc = overrides.as_deref().and_then(|catalogue| {
        theme
            .as_deref()
            .and_then(|theme| catalogue.get(&theme.locale))
    });
    for (entity, marker, mut properties) in &mut marked {
        let scoped_loc = scope_localizations(entity, &scopes, &parents);
        let desired = marker.desired_label(
            scoped_loc
                .as_ref()
                .unwrap_or_else(|| catalogue_loc.unwrap_or(localizations)),
        );
        if let Some(properties) = properties.as_mut() {
            if properties.label != desired {
                properties.label = desired;
            }
        } else if let Some(label) = desired {
            let inserted = SemanticsProperties::new(marker.inserted_role()).label(label);
            commands.entity(entity).try_insert(inserted);
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "assertions on just-spawned fixture entities"
)]
mod tests {
    use super::{
        CupertinoLocalizationLabel, CupertinoLocalizationLabelKind, CupertinoLocalizations,
        sync_cupertino_localization_labels_system,
    };
    use bevy::app::{App, Update};
    use bevy::prelude::MinimalPlugins;
    use bevy_ui_foundation::{DatePickerDateOrder, DatePickerDateTimeOrder, SemanticsProperties};

    #[test]
    fn defaults_match_the_previously_hardcoded_english_strings() {
        // Every default is the exact string the widgets hardcoded
        // before WP-13 (clear "Clear", search "Search", toolbar
        // Cut/Copy/Paste/Select All/Undo/Redo, AM/PM, Today), so hosts
        // without the resource see byte-identical UI.
        let loc = CupertinoLocalizations::default();
        assert_eq!(loc.clear_button_label, "Clear");
        assert_eq!(loc.search_placeholder, "Search");
        assert_eq!(loc.tab_semantics_label(2, 5), "Tab 2 of 5");
        assert_eq!(loc.toolbar_cut_label, "Cut");
        assert_eq!(loc.toolbar_copy_label, "Copy");
        assert_eq!(loc.toolbar_paste_label, "Paste");
        assert_eq!(loc.toolbar_select_all_label, "Select All");
        assert_eq!(loc.toolbar_undo_label, "Undo");
        assert_eq!(loc.toolbar_redo_label, "Redo");
        assert_eq!(loc.am_label, "AM");
        assert_eq!(loc.pm_label, "PM");
        assert_eq!(loc.today_label, "Today");

        // Flutter `localizations.dart:486-490`: "Tab $tabIndex of $tabCount".
        let custom = CupertinoLocalizations::default()
            .with_tab_semantics_format("Onglet {index} sur {count}")
            .with_clear_button_label("Effacer");
        assert_eq!(custom.tab_semantics_label(1, 3), "Onglet 1 sur 3");
        assert_eq!(custom.clear_button_label, "Effacer");
    }

    #[test]
    fn wp7_defaults_match_flutter_default_cupertino_localizations() {
        // Byte-identical to `DefaultCupertinoLocalizations`
        // (`cupertino/localizations.dart:483,532,538,541,544,550,553,556-577`).
        let loc = CupertinoLocalizations::default();
        assert_eq!(loc.alert_dialog_label, "Alert");
        assert_eq!(loc.modal_barrier_dismiss_label, "Dismiss");
        assert_eq!(loc.menu_dismiss_label, "Dismiss menu");
        assert_eq!(loc.cancel_button_label, "Cancel");
        assert_eq!(loc.back_button_label, "Back");
        assert_eq!(loc.look_up_button_label, "Look Up");
        assert_eq!(loc.search_web_button_label, "Search Web");
        assert_eq!(loc.share_button_label, "Share...");
        assert_eq!(
            loc.no_spell_check_replacements_label,
            "No Replacements Found"
        );
        assert_eq!(loc.expansion_tile_expanded_hint, "double tap to collapse");
        assert_eq!(loc.expansion_tile_collapsed_hint, "double tap to expand");
        assert_eq!(loc.expansion_tile_expanded_tap_hint, "Collapse");
        assert_eq!(
            loc.expansion_tile_collapsed_tap_hint,
            "Expand for more details"
        );
        // Flutter's swapped naming (`localizations.dart:574,577`).
        assert_eq!(loc.expanded_hint, "Collapsed");
        assert_eq!(loc.collapsed_hint, "Expanded");
        assert_eq!(loc.date_picker_date_order, DatePickerDateOrder::Mdy);
        assert_eq!(
            loc.date_picker_date_time_order,
            DatePickerDateTimeOrder::DateTimeDayPeriod
        );
    }

    #[test]
    fn wp7_builders_and_format_functions_override_defaults() {
        let loc = CupertinoLocalizations::default()
            .with_alert_dialog_label("Alerte")
            .with_modal_barrier_dismiss_label("Fermer")
            .with_menu_dismiss_label("Fermer le menu")
            .with_look_up_button_label("Rechercher")
            .with_search_web_button_label("Recherche web")
            .with_share_button_label("Partager...")
            .with_no_spell_check_replacements_label("Aucun remplacement")
            .with_date_picker_hour_semantics_format("{hour} heures")
            .with_date_picker_minute_semantics_formats(
                "{minute} minute (sing.)",
                "{minute} minutes (plur.)",
            )
            .with_date_picker_date_order(DatePickerDateOrder::Dmy)
            .with_date_picker_date_time_order(DatePickerDateTimeOrder::TimeDayPeriodDate);
        assert_eq!(loc.alert_dialog_label, "Alerte");
        assert_eq!(loc.modal_barrier_dismiss_label, "Fermer");
        assert_eq!(loc.menu_dismiss_label, "Fermer le menu");
        assert_eq!(loc.look_up_button_label, "Rechercher");
        assert_eq!(loc.search_web_button_label, "Recherche web");
        assert_eq!(loc.share_button_label, "Partager...");
        assert_eq!(loc.no_spell_check_replacements_label, "Aucun remplacement");
        assert_eq!(
            loc.date_picker_hour_semantics_label(3),
            Some("3 heures".to_owned())
        );
        assert_eq!(
            loc.date_picker_minute_semantics_label(1),
            Some("1 minute (sing.)".to_owned())
        );
        assert_eq!(
            loc.date_picker_minute_semantics_label(5),
            Some("5 minutes (plur.)".to_owned())
        );
        assert_eq!(loc.date_picker_date_order, DatePickerDateOrder::Dmy);
        assert_eq!(
            loc.date_picker_date_time_order,
            DatePickerDateTimeOrder::TimeDayPeriodDate
        );

        // Flutter defaults: `"$hour o'clock"` / `"1 minute"` /
        // `"$minute minutes"` (`localizations.dart:446,452-457`).
        let default = CupertinoLocalizations::default();
        assert_eq!(
            default.date_picker_hour_semantics_label(12),
            Some("12 o'clock".to_owned())
        );
        assert_eq!(
            default.date_picker_minute_semantics_label(1),
            Some("1 minute".to_owned())
        );
        assert_eq!(
            default.date_picker_minute_semantics_label(0),
            Some("0 minutes".to_owned())
        );
        assert_eq!(
            default.date_picker_minute_semantics_label(2),
            Some("2 minutes".to_owned())
        );

        // WP-28-1/CUP-F09: cleared formats yield no label
        // (Flutter's nullable `String?` semantics labels).
        let cleared = CupertinoLocalizations::default()
            .with_date_picker_hour_semantics_format_option(None)
            .with_date_picker_minute_semantics_formats_option(
                None,
                Some("{minute} minutes".to_owned()),
            );
        assert_eq!(cleared.date_picker_hour_semantics_label(12), None);
        assert_eq!(cleared.date_picker_minute_semantics_label(1), None);
        assert_eq!(
            cleared.date_picker_minute_semantics_label(4),
            Some("4 minutes".to_owned())
        );
    }

    #[test]
    fn numeric_spinner_tokens_match_flutter_defaults() {
        // WP-28-1/CUP-F09 acceptance, byte-identical to
        // `DefaultCupertinoLocalizations` (`localizations.dart:
        // 425-464,492-511`).
        let loc = CupertinoLocalizations::default();
        assert_eq!(loc.date_picker_year(2018), "2018");
        assert_eq!(loc.date_picker_month(1), "January");
        assert_eq!(loc.date_picker_month(9), "September");
        assert_eq!(loc.date_picker_month(13), "");
        assert_eq!(loc.date_picker_month(0), "");
        assert_eq!(loc.date_picker_standalone_month(2), "February");
        assert_eq!(loc.date_picker_day_of_month(1, None), "1");
        assert_eq!(loc.date_picker_day_of_month(1, Some(1)), " Mon 1 ");
        assert_eq!(loc.date_picker_day_of_month(27, Some(3)), " Wed 27 ");
        assert_eq!(loc.date_picker_day_of_month(5, Some(8)), "5");
        assert_eq!(loc.date_picker_hour(1), "1");
        assert_eq!(loc.date_picker_hour(12), "12");
        assert_eq!(loc.date_picker_minute(1), "01");
        assert_eq!(loc.date_picker_minute(12), "12");
        assert_eq!(loc.timer_picker_hour(1), "1");
        assert_eq!(loc.timer_picker_minute(5), "5");
        assert_eq!(loc.timer_picker_second(9), "9");
        assert_eq!(loc.timer_picker_hour_label(1), Some("hour".to_owned()));
        assert_eq!(loc.timer_picker_hour_label(0), Some("hours".to_owned()));
        assert_eq!(loc.timer_picker_hour_label(23), Some("hours".to_owned()));
        assert_eq!(
            loc.timer_picker_hour_labels(),
            vec!["hour".to_owned(), "hours".to_owned()]
        );
        assert_eq!(loc.timer_picker_minute_label(5), Some("min.".to_owned()));
        assert_eq!(loc.timer_picker_minute_labels(), vec!["min.".to_owned()]);
        assert_eq!(loc.timer_picker_second_label(5), Some("sec.".to_owned()));
        assert_eq!(loc.timer_picker_second_labels(), vec!["sec.".to_owned()]);

        // Custom unit words flow through the label methods.
        let custom = loc.with_timer_unit_labels("Std.", "Std.", "Min.", "Sek.");
        assert_eq!(custom.timer_picker_hour_label(1), Some("Std.".to_owned()));
        assert_eq!(custom.timer_picker_minute_label(0), Some("Min.".to_owned()));
        assert_eq!(custom.timer_picker_second_labels(), vec!["Sek.".to_owned()]);
    }

    #[test]
    fn medium_date_token_matches_flutter_shape() {
        // `datePickerMediumDate` (`localizations.dart:460-464`):
        // `"{Weekday} {Month} {day.padRight(2)}"` — no comma, a
        // trailing space for single-digit days. 2023-09-27 was a
        // Wednesday; 2023-09-07 a Thursday.
        use bevy_ui_foundation::date::{Locale, civil_date};

        let loc = CupertinoLocalizations::default();
        let wed = civil_date(2023, 9, 27).unwrap();
        assert_eq!(loc.date_picker_medium_date(&wed), "Wed Sep 27");
        let thu = civil_date(2023, 9, 7).unwrap();
        assert_eq!(loc.date_picker_medium_date(&thu), "Thu Sep 7 ");

        // Locale variants compose over the foundation formatters.
        let de = Locale::parse("de-DE").unwrap();
        assert_eq!(loc.date_picker_month_with_locale(3, &de), "März");
        assert_eq!(loc.date_picker_standalone_month_with_locale(3, &de), "März");
        assert_eq!(
            loc.date_picker_day_of_month_with_locale(9, Some(6), &de),
            " Sa 9 "
        );
        let localized = loc.date_picker_medium_date_with_locale(&wed, &de);
        assert!(
            localized.ends_with("27"),
            "locale medium keeps the padRight day shape: {localized:?}"
        );
    }

    #[test]
    fn expansion_hint_composition_matches_flutter_tile() {
        // `cupertino/expansion_tile.dart:179-181`: expanded tile reads
        // `collapsedHint` + expanded tap action hint; collapsed tile
        // reads `expandedHint` + collapsed tap action hint.
        let loc = CupertinoLocalizations::default();
        assert_eq!(
            loc.expansion_tile_semantics_hint(true),
            "Expanded\n double tap to collapse"
        );
        assert_eq!(
            loc.expansion_tile_semantics_hint(false),
            "Collapsed\n double tap to expand"
        );
        let custom = loc.with_expansion_tile_hints("a", "b", "c", "d", "e", "f");
        assert_eq!(custom.expansion_tile_semantics_hint(true), "f\n a");
        assert_eq!(custom.expansion_tile_semantics_hint(false), "e\n b");
        assert_eq!(custom.expansion_tile_expanded_tap_hint, "c");
        assert_eq!(custom.expansion_tile_collapsed_tap_hint, "d");
    }

    #[test]
    fn label_sync_writes_barrier_alert_and_menu_labels() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_systems(Update, sync_cupertino_localization_labels_system)
            .insert_resource(
                CupertinoLocalizations::default()
                    .with_modal_barrier_dismiss_label("DismissBar")
                    .with_menu_dismiss_label("DismissMenu")
                    .with_alert_dialog_label("AlertRoot"),
            );
        let (barrier, locked_barrier, menu, alert) = {
            let mut commands = app.world_mut().commands();
            let barrier = commands
                .spawn(CupertinoLocalizationLabel::modal_barrier(true))
                .id();
            let locked_barrier = commands
                .spawn(CupertinoLocalizationLabel::modal_barrier(false))
                .id();
            let menu = commands
                .spawn(CupertinoLocalizationLabel::menu_dismiss())
                .id();
            let alert = commands
                .spawn(CupertinoLocalizationLabel::alert_dialog())
                .id();
            (barrier, locked_barrier, menu, alert)
        };
        app.world_mut().flush();
        app.update();
        let world = app.world();
        let barrier_props = world.get::<SemanticsProperties>(barrier).unwrap();
        assert_eq!(barrier_props.label.as_deref(), Some("DismissBar"));
        assert_eq!(barrier_props.role, accesskit::Role::Button);
        // Non-dismissible barrier: no dismiss announcement is written.
        assert!(
            world
                .get::<SemanticsProperties>(locked_barrier)
                .is_none_or(|props| props.label.is_none()),
            "non-dismissible barrier carries no dismiss label"
        );
        assert_eq!(
            world
                .get::<SemanticsProperties>(menu)
                .unwrap()
                .label
                .as_deref(),
            Some("DismissMenu")
        );
        let alert_props = world.get::<SemanticsProperties>(alert).unwrap();
        assert_eq!(alert_props.label.as_deref(), Some("AlertRoot"));
        assert_eq!(alert_props.role, accesskit::Role::Dialog);

        // Runtime edits announce on the next frame, and revoking
        // dismissibility clears the barrier label again.
        app.world_mut()
            .resource_mut::<CupertinoLocalizations>()
            .menu_dismiss_label = "DismissMenu2".to_owned();
        app.world_mut()
            .get_mut::<CupertinoLocalizationLabel>(barrier)
            .unwrap()
            .kind = CupertinoLocalizationLabelKind::ModalBarrier { dismissible: false };
        app.update();
        let world = app.world();
        assert_eq!(
            world
                .get::<SemanticsProperties>(menu)
                .unwrap()
                .label
                .as_deref(),
            Some("DismissMenu2")
        );
        assert_eq!(
            world.get::<SemanticsProperties>(barrier).unwrap().label,
            None
        );
    }

    #[test]
    fn label_sync_resolves_nearest_localization_scope() {
        // CUP-F09: a subtree scope governs its markers over the
        // global resource (Flutter's enclosing `Localizations`);
        // markers outside any scope keep the global strings, and
        // removing the scope restores them.
        use bevy::ecs::hierarchy::ChildOf;

        use super::super::localization_scope::CupertinoLocalizationScope;

        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_systems(Update, sync_cupertino_localization_labels_system)
            .insert_resource(
                CupertinoLocalizations::default().with_menu_dismiss_label("GlobalMenu"),
            );
        let (scope_root, scoped_menu, plain_menu) = {
            let mut commands = app.world_mut().commands();
            let scope_root = commands
                .spawn(CupertinoLocalizationScope::new(
                    CupertinoLocalizations::default().with_menu_dismiss_label("ScopedMenu"),
                ))
                .id();
            let scoped_menu = commands
                .spawn((
                    CupertinoLocalizationLabel::menu_dismiss(),
                    ChildOf(scope_root),
                ))
                .id();
            let plain_menu = commands
                .spawn(CupertinoLocalizationLabel::menu_dismiss())
                .id();
            (scope_root, scoped_menu, plain_menu)
        };
        app.world_mut().flush();
        app.update();
        let label_of = |app: &App, entity: bevy::ecs::entity::Entity| {
            app.world()
                .get::<SemanticsProperties>(entity)
                .and_then(|props| props.label.clone())
        };
        assert_eq!(label_of(&app, scoped_menu).as_deref(), Some("ScopedMenu"));
        assert_eq!(label_of(&app, plain_menu).as_deref(), Some("GlobalMenu"));

        app.world_mut()
            .entity_mut(scope_root)
            .remove::<CupertinoLocalizationScope>();
        app.update();
        assert_eq!(
            label_of(&app, scoped_menu).as_deref(),
            Some("GlobalMenu"),
            "scope removal falls back to the global resource"
        );
    }
}
