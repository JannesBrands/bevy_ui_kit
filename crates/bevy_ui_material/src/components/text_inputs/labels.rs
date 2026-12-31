//! Locale-aware labels for the text inputs and pickers.
//!
//! The strings here are the small set of built-in Material captions the
//! crate paints itself (clear actions, picker dialog actions, selection
//! toolbar actions, and validation messages).
//!
//! They are resolved from the language subtag of the theme
//! [`Locale`](bevy_ui_foundation::date::Locale): English, German, and
//! Arabic tables are kept in sync here; every other language falls back
//! to English. Hosts that need more languages or custom wording pass
//! explicit labels through their builders.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) `Md3BuiltInLabel`/`md3_builtin_label` live in this private submodule and are consumed by the sibling text-input and picker modules"
)]

use bevy_ui_foundation::date::Locale;

/// One built-in caption painted by the text inputs or the pickers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Md3BuiltInLabel {
    /// Clear trailing action tooltip/accessibility label.
    Clear,
    /// Search surface fallback accessibility label.
    Search,
    /// Dialog cancel action.
    Cancel,
    /// Stepper continue control (`MaterialLocalizations.continueButtonLabel`).
    Continue,
    /// Dialog confirm action.
    Ok,
    /// Date picker dialog title.
    DatePicker,
    /// Time picker dialog title.
    TimePicker,
    /// Landscape time-picker help headline.
    SelectTime,
    /// Input-mode time-picker help headline.
    EnterTime,
    /// Date-picker input-presentation field label
    /// (`MaterialLocalizations.dateInputLabel`).
    EnterDate,
    /// Hour input field label.
    Hour,
    /// Minute input field label.
    Minute,
    /// Selection toolbar cut action.
    Cut,
    /// Selection toolbar copy action.
    Copy,
    /// Selection toolbar paste action.
    Paste,
    /// Selection toolbar select-all action.
    SelectAll,
    /// Selection toolbar region accessibility label.
    TextSelection,
    /// Validation message for an unparsable or disabled date.
    InvalidDate,
    /// Validation message for an unparsable or out-of-range time.
    InvalidTime,
    /// Generic close action (snackbar close icon, close button tooltip).
    Close,
    /// Back action (`MaterialLocalizations.backButtonTooltip`).
    Back,
    /// Drawer action (`MaterialLocalizations.openAppDrawerTooltip`).
    OpenNavigationMenu,
    /// Split-button / FAB-menu trigger tooltip/label.
    OpenMenu,
    /// FAB-menu close button label.
    CloseMenu,
    /// `Md3Toolbar` surface label.
    Toolbar,
    /// Navigation bar surface label.
    NavigationBar,
    /// Navigation rail surface label.
    NavigationRail,
    /// Navigation drawer surface label.
    NavigationDrawer,
    /// Navigation scrim dismiss action.
    DismissNavigation,
    /// Drawer header account-details button.
    AccountDetails,
    /// Tab list surface label.
    Tabs,
    /// List surface label.
    List,
    /// Modal dialog scrim label.
    DialogScrim,
    /// Alert dialog surface label (`MaterialLocalizations.alertDialogLabel`).
    AlertDialog,
    /// Semantics hint while an expansion tile is collapsed
    /// (`MaterialLocalizations.expandedHint` = "Collapsed", `expansion_tile.dart:552-554`).
    ExpansionTileCollapsedHint,
    /// Semantics hint while an expansion tile is expanded
    /// (`MaterialLocalizations.collapsedHint` = "Expanded").
    ExpansionTileExpandedHint,
    /// Bottom sheet surface label.
    BottomSheet,
    /// Side sheet surface label.
    SideSheet,
    /// Carousel surface label.
    Carousel,
    /// Calendar today marker in a day's semantics label.
    Today,
    /// Date-picker dialog help headline.
    SelectDate,
    /// Date-picker toggle action switching to the calendar view.
    ShowCalendar,
    /// Date-picker toggle action switching to the input view.
    ShowInput,
    /// Range input start field label.
    StartDate,
    /// Range input end field label.
    EndDate,
    /// Calendar next-month chevron.
    NextMonth,
    /// Calendar previous-month chevron.
    PreviousMonth,
    /// Data-table heading sort state (ascending).
    SortedAscending,
    /// Data-table heading sort state (descending).
    SortedDescending,
    /// Data-table heading sort state (not the sorted column).
    NotSorted,
    /// Chip remove action template with a `{}` placeholder for the chip
    /// label (substituted by the caller).
    RemoveChip,
}

/// Returns the built-in caption for `label` in the language of `locale`.
///
/// Matching is by primary language subtag (`en`, `de`, `ar`); unknown
/// languages fall back to English.
#[must_use]
pub(crate) fn md3_builtin_label(locale: &Locale, label: Md3BuiltInLabel) -> &'static str {
    match locale.language() {
        "de" => german(label),
        "ar" => arabic(label),
        _ => english(label),
    }
}

/// English caption table, used as the fallback for every language without
/// its own table.
const fn english(label: Md3BuiltInLabel) -> &'static str {
    match label {
        Md3BuiltInLabel::Clear => "Clear",
        Md3BuiltInLabel::Search => "Search",
        Md3BuiltInLabel::Cancel => "Cancel",
        Md3BuiltInLabel::Continue => "Continue",
        Md3BuiltInLabel::Ok => "OK",
        Md3BuiltInLabel::DatePicker => "Date picker",
        Md3BuiltInLabel::TimePicker => "Time picker",
        Md3BuiltInLabel::SelectTime => "Select time",
        Md3BuiltInLabel::EnterTime => "Enter time",
        Md3BuiltInLabel::EnterDate => "Enter Date",
        Md3BuiltInLabel::Hour => "Hour",
        Md3BuiltInLabel::Minute => "Minute",
        Md3BuiltInLabel::Cut => "Cut",
        Md3BuiltInLabel::Copy => "Copy",
        Md3BuiltInLabel::Paste => "Paste",
        Md3BuiltInLabel::SelectAll => "Select all",
        Md3BuiltInLabel::TextSelection => "Text selection",
        Md3BuiltInLabel::InvalidDate => "Invalid date",
        Md3BuiltInLabel::InvalidTime => "Invalid time",
        Md3BuiltInLabel::Today => "Today",
        Md3BuiltInLabel::SelectDate => "Select date",
        Md3BuiltInLabel::ShowCalendar => "Calendar",
        Md3BuiltInLabel::ShowInput => "Input",
        Md3BuiltInLabel::StartDate => "Start date",
        Md3BuiltInLabel::EndDate => "End date",
        Md3BuiltInLabel::Close => "Close",
        Md3BuiltInLabel::Back => "Back",
        Md3BuiltInLabel::OpenNavigationMenu => "Open navigation menu",
        Md3BuiltInLabel::OpenMenu => "Open menu",
        Md3BuiltInLabel::CloseMenu => "Close menu",
        Md3BuiltInLabel::Toolbar => "Toolbar",
        Md3BuiltInLabel::NavigationBar => "Navigation bar",
        Md3BuiltInLabel::NavigationRail => "Navigation rail",
        Md3BuiltInLabel::NavigationDrawer => "Navigation drawer",
        Md3BuiltInLabel::DismissNavigation => "Dismiss navigation",
        Md3BuiltInLabel::AccountDetails => "Account details",
        Md3BuiltInLabel::Tabs => "Tabs",
        Md3BuiltInLabel::List => "List",
        Md3BuiltInLabel::DialogScrim => "Dialog scrim",
        Md3BuiltInLabel::AlertDialog => "Alert",
        Md3BuiltInLabel::ExpansionTileCollapsedHint => "Collapsed",
        Md3BuiltInLabel::ExpansionTileExpandedHint => "Expanded",
        Md3BuiltInLabel::BottomSheet => "Bottom sheet",
        Md3BuiltInLabel::SideSheet => "Side sheet",
        Md3BuiltInLabel::Carousel => "Carousel",
        Md3BuiltInLabel::NextMonth => "Next month",
        Md3BuiltInLabel::PreviousMonth => "Previous month",
        Md3BuiltInLabel::SortedAscending => "Sorted ascending",
        Md3BuiltInLabel::SortedDescending => "Sorted descending",
        Md3BuiltInLabel::NotSorted => "Not sorted",
        Md3BuiltInLabel::RemoveChip => "Remove {}",
    }
}

/// German caption table, selected for the `de` language subtag.
const fn german(label: Md3BuiltInLabel) -> &'static str {
    match label {
        Md3BuiltInLabel::Clear => "Löschen",
        Md3BuiltInLabel::Search => "Suche",
        Md3BuiltInLabel::Cancel => "Abbrechen",
        Md3BuiltInLabel::Continue => "Weiter",
        Md3BuiltInLabel::Ok => "OK",
        Md3BuiltInLabel::DatePicker => "Datumsauswahl",
        Md3BuiltInLabel::TimePicker => "Zeitauswahl",
        Md3BuiltInLabel::SelectTime => "Zeit auswählen",
        Md3BuiltInLabel::EnterTime => "Uhrzeit eingeben",
        Md3BuiltInLabel::EnterDate => "Datum eingeben",
        Md3BuiltInLabel::Hour => "Stunde",
        Md3BuiltInLabel::Minute => "Minute",
        Md3BuiltInLabel::Cut => "Ausschneiden",
        Md3BuiltInLabel::Copy => "Kopieren",
        Md3BuiltInLabel::Paste => "Einfügen",
        Md3BuiltInLabel::SelectAll => "Alles auswählen",
        Md3BuiltInLabel::TextSelection => "Textauswahl",
        Md3BuiltInLabel::InvalidDate => "Ungültiges Datum",
        Md3BuiltInLabel::InvalidTime => "Ungültige Uhrzeit",
        Md3BuiltInLabel::Today => "Heute",
        Md3BuiltInLabel::SelectDate => "Datum auswählen",
        Md3BuiltInLabel::ShowCalendar => "Kalender",
        Md3BuiltInLabel::ShowInput => "Eingabe",
        Md3BuiltInLabel::StartDate => "Startdatum",
        Md3BuiltInLabel::EndDate => "Enddatum",
        Md3BuiltInLabel::Close => "Schließen",
        Md3BuiltInLabel::Back => "Zurück",
        Md3BuiltInLabel::OpenNavigationMenu => "Navigationsmenü öffnen",
        Md3BuiltInLabel::OpenMenu => "Menü öffnen",
        Md3BuiltInLabel::CloseMenu => "Menü schließen",
        Md3BuiltInLabel::Toolbar => "Symbolleiste",
        Md3BuiltInLabel::NavigationBar => "Navigationsleiste",
        Md3BuiltInLabel::NavigationRail => "Navigationsschiene",
        Md3BuiltInLabel::NavigationDrawer => "Navigationsmenü",
        Md3BuiltInLabel::DismissNavigation => "Navigation schließen",
        Md3BuiltInLabel::AccountDetails => "Kontodetails",
        Md3BuiltInLabel::Tabs => "Registerkarten",
        Md3BuiltInLabel::List => "Liste",
        Md3BuiltInLabel::DialogScrim => "Dialog-Abdeckung",
        Md3BuiltInLabel::AlertDialog => "Alarmdialog",
        Md3BuiltInLabel::ExpansionTileCollapsedHint => "Reduziert",
        Md3BuiltInLabel::ExpansionTileExpandedHint => "Erweitert",
        Md3BuiltInLabel::BottomSheet => "Bottom-Sheet",
        Md3BuiltInLabel::SideSheet => "Side-Sheet",
        Md3BuiltInLabel::Carousel => "Karussell",
        Md3BuiltInLabel::NextMonth => "Nächster Monat",
        Md3BuiltInLabel::PreviousMonth => "Vorheriger Monat",
        Md3BuiltInLabel::SortedAscending => "Aufsteigend sortiert",
        Md3BuiltInLabel::SortedDescending => "Absteigend sortiert",
        Md3BuiltInLabel::NotSorted => "Nicht sortiert",
        Md3BuiltInLabel::RemoveChip => "{} entfernen",
    }
}

/// Arabic caption table, selected for the `ar` language subtag.
const fn arabic(label: Md3BuiltInLabel) -> &'static str {
    match label {
        Md3BuiltInLabel::Clear => "مسح",
        Md3BuiltInLabel::Search => "بحث",
        Md3BuiltInLabel::Cancel => "إلغاء",
        Md3BuiltInLabel::Continue => "متابعة",
        Md3BuiltInLabel::Ok => "موافق",
        Md3BuiltInLabel::DatePicker => "منتقي التاريخ",
        Md3BuiltInLabel::TimePicker => "منتقي الوقت",
        Md3BuiltInLabel::SelectTime => "اختر الوقت",
        Md3BuiltInLabel::EnterTime => "أدخل الوقت",
        Md3BuiltInLabel::EnterDate => "أدخل التاريخ",
        Md3BuiltInLabel::Hour => "ساعة",
        Md3BuiltInLabel::Minute => "دقيقة",
        Md3BuiltInLabel::Cut => "قص",
        Md3BuiltInLabel::Copy => "نسخ",
        Md3BuiltInLabel::Paste => "لصق",
        Md3BuiltInLabel::SelectAll => "تحديد الكل",
        Md3BuiltInLabel::TextSelection => "تحديد النص",
        Md3BuiltInLabel::InvalidDate => "تاريخ غير صالح",
        Md3BuiltInLabel::InvalidTime => "وقت غير صالح",
        Md3BuiltInLabel::Today => "اليوم",
        Md3BuiltInLabel::SelectDate => "اختر التاريخ",
        Md3BuiltInLabel::ShowCalendar => "التقويم",
        Md3BuiltInLabel::ShowInput => "إدخال",
        Md3BuiltInLabel::StartDate => "تاريخ البدء",
        Md3BuiltInLabel::EndDate => "تاريخ الانتهاء",
        Md3BuiltInLabel::Close => "إغلاق",
        Md3BuiltInLabel::Back => "رجوع",
        Md3BuiltInLabel::OpenNavigationMenu => "فتح قائمة التنقل",
        Md3BuiltInLabel::OpenMenu => "فتح القائمة",
        Md3BuiltInLabel::CloseMenu => "إغلاق القائمة",
        Md3BuiltInLabel::Toolbar => "شريط الأدوات",
        Md3BuiltInLabel::NavigationBar => "شريط التنقل",
        Md3BuiltInLabel::NavigationRail => "سكة التنقل",
        Md3BuiltInLabel::NavigationDrawer => "درج التنقل",
        Md3BuiltInLabel::DismissNavigation => "إغلاق التنقل",
        Md3BuiltInLabel::AccountDetails => "تفاصيل الحساب",
        Md3BuiltInLabel::Tabs => "علامات التبويب",
        Md3BuiltInLabel::List => "قائمة",
        Md3BuiltInLabel::DialogScrim => "خلفية الحوار",
        Md3BuiltInLabel::AlertDialog => "تنبيه",
        Md3BuiltInLabel::ExpansionTileCollapsedHint => "مطوي",
        Md3BuiltInLabel::ExpansionTileExpandedHint => "موسع",
        Md3BuiltInLabel::BottomSheet => "الورقة السفلية",
        Md3BuiltInLabel::SideSheet => "الورقة الجانبية",
        Md3BuiltInLabel::Carousel => "دوّار",
        Md3BuiltInLabel::NextMonth => "الشهر التالي",
        Md3BuiltInLabel::PreviousMonth => "الشهر السابق",
        Md3BuiltInLabel::SortedAscending => "مرتب تصاعديًا",
        Md3BuiltInLabel::SortedDescending => "مرتب تنازليًا",
        Md3BuiltInLabel::NotSorted => "غير مرتب",
        Md3BuiltInLabel::RemoveChip => "إزالة {}",
    }
}

/// Formats Flutter's `semanticCounterText` for a remaining budget
/// (md-inputs WP-5/T32).
///
/// This is `MaterialLocalizations`'
/// `remainingTextFieldCharacterCount` (`material_localizations.dart:555`,
/// English default `:1325-1331`: “No characters remaining” /
/// “1 character remaining” / “{n} characters remaining”).
///
/// The German forms come from `material_de.arb` (“Noch 1 Zeichen” /
/// “Noch {n} Zeichen”, NBSP before “Zeichen”) and the Arabic ICU plural
/// forms from `material_ar.arb` (zero/one/two/few/many/other). Unknown
/// languages fall back to English, like [`md3_builtin_label`].
///
/// The text is the *semantics* label of the counter only; the painted
/// counter stays Flutter's visual `count/max`
/// (`text_field.dart:1245-1252` computes both side by side).
#[must_use]
pub(crate) fn md3_remaining_character_count(locale: &Locale, remaining: usize) -> String {
    match locale.language() {
        "de" => match remaining {
            1 => "Noch 1\u{a0}Zeichen".to_owned(),
            other => format!("Noch {other}\u{a0}Zeichen"),
        },
        "ar" => match remaining {
            0 => "لا أحرف متبقية".to_owned(),
            1 => "حرف واحد متبقٍ".to_owned(),
            2 => "حرفان (2) متبقيان".to_owned(),
            3..=10 => format!("{remaining} أحرف متبقية"),
            11..=99 => format!("{remaining} حرفًا متبقيًا"),
            other => format!("{other} حرف متبقٍ"),
        },
        _ => match remaining {
            0 => "No characters remaining".to_owned(),
            1 => "1 character remaining".to_owned(),
            other => format!("{other} characters remaining"),
        },
    }
}

/// Formats the accessibility label of one dial digit (md-inputs
/// WP-11/TP5): hour digits read `<value> o'clock` / `<value> Uhr`,
/// minute digits `<value> minutes` / `<value> Minuten`.
///
/// English and German patterns are kept here (the other builtin
/// tables fall back to English for this label, matching
/// [`md3_builtin_label`]'s unknown-language rule); no ICU pass is
/// forced for clock-face digits.
#[must_use]
pub(crate) fn md3_time_digit_label(locale: &Locale, is_hour: bool, value: u8) -> String {
    match (locale.language(), is_hour) {
        ("de", true) => format!("{value} Uhr"),
        ("de", false) => format!("{value:02} Minuten"),
        (_, true) => format!("{value} o'clock"),
        (_, false) => format!("{value:02} minutes"),
    }
}

#[cfg(test)]
mod tests {
    use bevy_ui_foundation::date::Locale;

    use super::{Md3BuiltInLabel, md3_builtin_label, md3_remaining_character_count};

    fn locale(tag: &str) -> Locale {
        Locale::parse(tag).unwrap_or_default()
    }

    #[test]
    fn builtin_labels_match_language_subtag_with_english_fallback() {
        assert_eq!(
            md3_builtin_label(&Locale::default(), Md3BuiltInLabel::Clear),
            "Clear"
        );
        assert_eq!(
            md3_builtin_label(&locale("de-DE"), Md3BuiltInLabel::Cancel),
            "Abbrechen"
        );
        assert_eq!(
            md3_builtin_label(&locale("de"), Md3BuiltInLabel::Paste),
            "Einfügen"
        );
        assert_eq!(
            md3_builtin_label(&locale("ar-EG"), Md3BuiltInLabel::Ok),
            "موافق"
        );
        assert_eq!(
            md3_builtin_label(&locale("fr-FR"), Md3BuiltInLabel::DatePicker),
            "Date picker"
        );
    }

    /// md-inputs WP-5/T32: Flutter's `remainingTextFieldCharacterCount`
    /// (`material_localizations.dart:1325-1331`, `material_de.arb`,
    /// `material_ar.arb`) — only the grammar singular/plural/zero forms
    /// differ per language.
    #[test]
    fn remaining_character_count_matches_flutter_localizations() {
        let english = Locale::default();
        assert_eq!(
            md3_remaining_character_count(&english, 0),
            "No characters remaining"
        );
        assert_eq!(
            md3_remaining_character_count(&english, 1),
            "1 character remaining"
        );
        assert_eq!(
            md3_remaining_character_count(&english, 5),
            "5 characters remaining"
        );
        let german = locale("de-DE");
        assert_eq!(
            md3_remaining_character_count(&german, 1),
            "Noch 1\u{a0}Zeichen"
        );
        assert_eq!(
            md3_remaining_character_count(&german, 0),
            "Noch 0\u{a0}Zeichen"
        );
        assert_eq!(
            md3_remaining_character_count(&german, 5),
            "Noch 5\u{a0}Zeichen"
        );
        let arabic = locale("ar-EG");
        assert_eq!(md3_remaining_character_count(&arabic, 0), "لا أحرف متبقية");
        assert_eq!(md3_remaining_character_count(&arabic, 1), "حرف واحد متبقٍ");
        assert_eq!(
            md3_remaining_character_count(&arabic, 2),
            "حرفان (2) متبقيان"
        );
        assert_eq!(md3_remaining_character_count(&arabic, 5), "5 أحرف متبقية");
        // Unknown languages fall back to English, like the builtin labels.
        assert_eq!(
            md3_remaining_character_count(&locale("fr-FR"), 3),
            "3 characters remaining"
        );
    }
}
