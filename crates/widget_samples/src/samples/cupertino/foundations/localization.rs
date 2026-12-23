//! `CUP-F07`: Localizations (`cupertino-localizations`).

use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoColors, CupertinoLocalizationLabel, CupertinoLocalizations, CupertinoSegmentedChanged,
    CupertinoSegmentedControl, CupertinoThemeData,
};
use bevy_ui_foundation::date::Locale;

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    spawn_caption, spawn_card, spawn_node, spawn_row, spawn_text, spawn_text_weighted,
};

/// Marks the status text so the locale observer can find and refresh it.
#[derive(Component)]
struct LocaleStatus;

/// Identifies which localized string a text entity displays, so switching
/// the preset can rewrite it without tracking entities separately.
#[derive(Component, Clone, Copy)]
enum LocalizationKey {
    Clear,
    Search,
    Tab,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Undo,
    Redo,
    DayPeriod,
    Today,
    Timer,
    Cancel,
    Back,
    PickerHour,
    PickerMinute,
    Alert,
    Dismiss,
    MenuDismiss,
}

/// Bundles one preset's display name, locale tag, and string set.
struct LocalizationPreset {
    /// Display name shown in the status line.
    name: &'static str,
    /// Locale tag written to `CupertinoThemeData::locale`, such as `en-US`.
    tag: &'static str,
    /// String set copied into the `CupertinoLocalizations` resource.
    loc: CupertinoLocalizations,
}

/// Builds the sample page with a preset switcher and localized labels.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "Localizations",
        "Swap CupertinoLocalizations presets and watch every localized label update.",
    );
    let initial = localization_preset(0);
    let theme_locale = initial.tag.to_owned();
    // The initially selected preset also writes the theme locale (as the
    // switch callback does), so status and resource agree from the start.
    cx.commands.queue(|world: &mut World| {
        if let Some(mut theme) = world.get_resource_mut::<CupertinoThemeData>() {
            theme.locale = Locale::parse("en-US").unwrap_or_default();
        }
    });

    let controls = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        controls,
        "Locale switcher (CupertinoLocalizations resource)",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let row = spawn_row(cx, controls, 10.0);
    let segmented = CupertinoSegmentedControl::new(
        [
            (0_u32, "English"),
            (1, "French"),
            (2, "Spanish"),
            (3, "German"),
        ],
        Some(0),
    )
    .spawn(cx.commands, row, cx.cupertino_theme);
    cx.commands.entity(segmented).observe(on_locale_changed);
    let status = spawn_text(
        cx,
        controls,
        format!(
            "Active preset: {} · CupertinoThemeData.locale: {theme_locale}",
            initial.name
        ),
        13.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    cx.commands.entity(status).insert(LocaleStatus);
    spawn_caption(
        cx,
        controls,
        "Strings come from CupertinoLocalizations builders; the selected preset also writes CupertinoThemeData.locale.",
    );

    let table = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        table,
        "Localized labels read from CupertinoLocalizations",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let grid = spawn_row(cx, table, 4.0);
    let keys = [
        LocalizationKey::Clear,
        LocalizationKey::Search,
        LocalizationKey::Tab,
        LocalizationKey::Cut,
        LocalizationKey::Copy,
        LocalizationKey::Paste,
        LocalizationKey::SelectAll,
        LocalizationKey::Undo,
        LocalizationKey::Redo,
        LocalizationKey::DayPeriod,
        LocalizationKey::Today,
        LocalizationKey::Timer,
        LocalizationKey::Cancel,
        LocalizationKey::Back,
        LocalizationKey::PickerHour,
        LocalizationKey::PickerMinute,
    ];
    for key in keys {
        let label = spawn_text(
            cx,
            grid,
            localized_value(&initial.loc, key),
            12.0,
            CupertinoColors::LABEL,
        );
        cx.commands.entity(label).insert(key);
        cx.commands
            .entity(label)
            .entry::<Node>()
            .and_modify(|mut node| node.width = Val::Px(430.0));
    }

    let markers = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        markers,
        "CupertinoLocalizationLabel accessibility markers",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let marker_rows = [
        (
            CupertinoLocalizationLabel::alert_dialog(),
            "Alert dialog root",
            LocalizationKey::Alert,
        ),
        (
            CupertinoLocalizationLabel::modal_barrier(true),
            "Dismissible modal barrier",
            LocalizationKey::Dismiss,
        ),
        (
            CupertinoLocalizationLabel::menu_dismiss(),
            "Context-menu scrim",
            LocalizationKey::MenuDismiss,
        ),
    ];
    for (marker, description, key) in marker_rows {
        let row = spawn_node(
            cx,
            markers,
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::Center,
                column_gap: Val::Px(8.0),
                row_gap: Val::Px(4.0),
                ..default()
            },
        );
        cx.commands.entity(row).insert(marker);
        spawn_caption(cx, row, format!("{description}:"));
        let value = spawn_text(
            cx,
            row,
            localized_value(&initial.loc, key),
            12.0,
            CupertinoColors::LABEL,
        );
        cx.commands.entity(value).insert(key);
    }
    spawn_caption(
        cx,
        markers,
        "sync_cupertino_localization_labels_system writes each resource string onto the marked entity's SemanticsProperties label.",
    );
}

/// Returns the preset for `index`, defaulting to English for other values.
fn localization_preset(index: u32) -> LocalizationPreset {
    match index {
        1 => LocalizationPreset {
            name: "French",
            tag: "fr-FR",
            loc: CupertinoLocalizations::default()
                .with_clear_button_label("Effacer")
                .with_search_placeholder("Rechercher")
                .with_tab_semantics_format("Onglet {index} sur {count}")
                .with_toolbar_cut_label("Couper")
                .with_toolbar_copy_label("Copier")
                .with_toolbar_paste_label("Coller")
                .with_toolbar_select_all_label("Tout sélectionner")
                .with_toolbar_undo_label("Annuler")
                .with_toolbar_redo_label("Rétablir")
                .with_day_period_labels("Matin", "Soir")
                .with_today_label("Aujourd'hui")
                .with_timer_unit_labels("heure", "heures", "min.", "s")
                .with_cancel_button_label("Annuler")
                .with_back_button_label("Retour")
                .with_alert_dialog_label("Alerte")
                .with_modal_barrier_dismiss_label("Fermer")
                .with_menu_dismiss_label("Fermer le menu")
                .with_date_picker_hour_semantics_format("{hour} heures")
                .with_date_picker_minute_semantics_formats("{minute} minute", "{minute} minutes"),
        },
        2 => LocalizationPreset {
            name: "Spanish",
            tag: "es-ES",
            loc: CupertinoLocalizations::default()
                .with_clear_button_label("Borrar")
                .with_search_placeholder("Buscar")
                .with_tab_semantics_format("Pestaña {index} de {count}")
                .with_toolbar_cut_label("Cortar")
                .with_toolbar_copy_label("Copiar")
                .with_toolbar_paste_label("Pegar")
                .with_toolbar_select_all_label("Seleccionar todo")
                .with_toolbar_undo_label("Deshacer")
                .with_toolbar_redo_label("Rehacer")
                .with_day_period_labels("a. m.", "p. m.")
                .with_today_label("Hoy")
                .with_timer_unit_labels("hora", "horas", "min", "s")
                .with_cancel_button_label("Cancelar")
                .with_back_button_label("Atrás")
                .with_alert_dialog_label("Alerta")
                .with_modal_barrier_dismiss_label("Descartar")
                .with_menu_dismiss_label("Descartar menú")
                .with_date_picker_hour_semantics_format("{hour} en punto")
                .with_date_picker_minute_semantics_formats("{minute} minuto", "{minute} minutos"),
        },
        3 => LocalizationPreset {
            name: "German",
            tag: "de-DE",
            loc: CupertinoLocalizations::default()
                .with_clear_button_label("Löschen")
                .with_search_placeholder("Suchen")
                .with_tab_semantics_format("Tab {index} von {count}")
                .with_toolbar_cut_label("Ausschneiden")
                .with_toolbar_copy_label("Kopieren")
                .with_toolbar_paste_label("Einfügen")
                .with_toolbar_select_all_label("Alles auswählen")
                .with_toolbar_undo_label("Rückgängig")
                .with_toolbar_redo_label("Wiederholen")
                .with_day_period_labels("vorm.", "nachm.")
                .with_today_label("Heute")
                .with_timer_unit_labels("Stunde", "Stunden", "Min.", "Sek.")
                .with_cancel_button_label("Abbrechen")
                .with_back_button_label("Zurück")
                .with_alert_dialog_label("Hinweis")
                .with_modal_barrier_dismiss_label("Schließen")
                .with_menu_dismiss_label("Menü schließen")
                .with_date_picker_hour_semantics_format("{hour} Uhr")
                .with_date_picker_minute_semantics_formats("{minute} Minute", "{minute} Minuten"),
        },
        _ => LocalizationPreset {
            name: "English",
            tag: "en-US",
            loc: CupertinoLocalizations::default(),
        },
    }
}

/// Formats the string for `key` from `loc`, for display in the sample table.
fn localized_value(loc: &CupertinoLocalizations, key: LocalizationKey) -> String {
    match key {
        LocalizationKey::Clear => format!("clearButtonLabel: {}", loc.clear_button_label),
        LocalizationKey::Search => format!("searchPlaceholder: {}", loc.search_placeholder),
        LocalizationKey::Tab => format!("tabSemanticsLabel: {}", loc.tab_semantics_label(2, 5)),
        LocalizationKey::Cut => format!("toolbarCut: {}", loc.toolbar_cut_label),
        LocalizationKey::Copy => format!("toolbarCopy: {}", loc.toolbar_copy_label),
        LocalizationKey::Paste => format!("toolbarPaste: {}", loc.toolbar_paste_label),
        LocalizationKey::SelectAll => {
            format!("toolbarSelectAll: {}", loc.toolbar_select_all_label)
        }
        LocalizationKey::Undo => format!("toolbarUndo: {}", loc.toolbar_undo_label),
        LocalizationKey::Redo => format!("toolbarRedo: {}", loc.toolbar_redo_label),
        LocalizationKey::DayPeriod => format!("AM / PM: {} / {}", loc.am_label, loc.pm_label),
        LocalizationKey::Today => format!("todayLabel: {}", loc.today_label),
        LocalizationKey::Timer => format!(
            "timerPicker: {} · {} · {} · {}",
            loc.timer_hour_label_singular,
            loc.timer_hour_label_plural,
            loc.timer_minute_label,
            loc.timer_second_label
        ),
        LocalizationKey::Cancel => format!("cancelButtonLabel: {}", loc.cancel_button_label),
        LocalizationKey::Back => format!("backButtonLabel: {}", loc.back_button_label),
        LocalizationKey::PickerHour => format!(
            "datePickerHour: {}",
            loc.date_picker_hour_semantics_label(9)
                .unwrap_or_else(|| "(unset)".to_owned())
        ),
        LocalizationKey::PickerMinute => format!(
            "datePickerMinute: {}",
            loc.date_picker_minute_semantics_label(1)
                .unwrap_or_else(|| "(unset)".to_owned())
        ),
        LocalizationKey::Alert => format!("alertDialogLabel: {}", loc.alert_dialog_label),
        LocalizationKey::Dismiss => format!(
            "modalBarrierDismissLabel: {}",
            loc.modal_barrier_dismiss_label
        ),
        LocalizationKey::MenuDismiss => {
            format!("menuDismissLabel: {}", loc.menu_dismiss_label)
        }
    }
}

/// Applies the selected preset to the resources and rewrites every label.
fn on_locale_changed(
    changed: On<CupertinoSegmentedChanged>,
    mut localizations: ResMut<CupertinoLocalizations>,
    mut theme: ResMut<CupertinoThemeData>,
    mut labels: Query<(&LocalizationKey, &mut Text), Without<LocaleStatus>>,
    mut status: Query<&mut Text, With<LocaleStatus>>,
) {
    let preset = localization_preset(changed.value);
    *localizations = preset.loc;
    let locale = Locale::parse(preset.tag).unwrap_or_default();
    let locale_tag = locale.as_str().to_owned();
    theme.locale = locale;
    for (key, mut text) in labels.iter_mut() {
        text.0 = localized_value(&localizations, *key);
    }
    for mut text in status.iter_mut() {
        text.0 = format!(
            "Active preset: {} · CupertinoThemeData.locale: {locale_tag}",
            preset.name
        );
    }
}
