//! `CUP-X07`: `CupertinoFormSection` (`cupertino-cupertinoformsection`).

use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoActivated, CupertinoColors, CupertinoFormRow, CupertinoFormSection,
    CupertinoTextFormFieldRow, CupertinoTextFormFieldRowState, CupertinoTextFormFieldSaved,
    CupertinoValidatorId,
};
use bevy_ui_foundation::AutovalidateMode;

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    small_button, spawn_caption, spawn_card, spawn_dark_log_panel, spawn_row, spawn_scroll_body,
    spawn_text_weighted,
};

/// Marks the button that requests validation for every form field row.
#[derive(Component)]
struct ValidateAllButton;

/// Marks the status line that reports validation and save results for the form.
#[derive(Component)]
struct FormSectionStatus;

/// Builds the `CUP-X07` page with validated account fields and preset
/// validator rows.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoFormSection",
        "Edit form field rows inside inset-grouped and base form sections, trigger validation, and watch helper and error lines appear beneath their rows.",
    );
    let _ = cx.commands.add_observer(on_field_saved);
    let body = spawn_scroll_body(cx, page);
    let theme = cx.cupertino_theme;

    let controls = spawn_card(cx, body);
    spawn_text_weighted(
        cx,
        controls,
        "Validated account form",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        controls,
        "Text-form-field rows integrate with the shared FormFieldState. Edit a field or press Validate All; validators run on user interaction or submission, and errors paint in destructive red at weight 500 beneath the row while helper text stays secondary.",
    );
    let row = spawn_row(cx, controls, 8.0);
    let validate = small_button(cx, row, "Validate All");
    cx.commands
        .entity(validate)
        .insert(ValidateAllButton)
        .observe(on_validate_all);
    let status = spawn_dark_log_panel(
        cx,
        controls,
        "Status: validation runs on interaction or when you press Validate All.",
    );
    cx.commands.entity(status).insert(FormSectionStatus);

    let _account = CupertinoFormSection::inset_grouped()
        .header("Account")
        .footer("Changes save automatically. Try clearing Name, fixing Email, or shortening Password, then validate.")
        .text_row(
            CupertinoTextFormFieldRow::new("Name")
                .placeholder("Jane Doe")
                .validator(CupertinoValidatorId::Required)
                .autovalidate_mode(AutovalidateMode::OnUserInteraction),
        )
        .text_row(
            CupertinoTextFormFieldRow::new("Email")
                .placeholder("jane@example.com")
                .value("jane@")
                .validator(CupertinoValidatorId::Email)
                .autovalidate_mode(AutovalidateMode::OnUserInteraction),
        )
        .text_row(
            CupertinoTextFormFieldRow::new("Password")
                .placeholder("At least 8 characters")
                .validator(CupertinoValidatorId::MinLength(8))
                .autovalidate_mode(AutovalidateMode::OnUserInteraction),
        )
        .row(
            CupertinoFormRow::new("Pro")
                .prefix("Plan")
                .helper("Renews monthly. Cancel anytime."),
        )
        .spawn(cx.commands, body, theme);

    let _presets = CupertinoFormSection::new()
        .header("Preset row validators")
        .footer("Row validators run when the row is spawned; explicit errors take precedence over validator verdicts.")
        .row(
            CupertinoFormRow::new("not-an-email")
                .prefix("Backup email")
                .validator_id(CupertinoValidatorId::Email),
        )
        .row(
            CupertinoFormRow::new("Expired")
                .prefix("License")
                .error("Your license has expired."),
        )
        .row(
            CupertinoFormRow::new("Works on all your devices")
                .prefix("Syncing")
                .helper("Helper text explains the row without an error state."),
        )
        .spawn(cx.commands, body, theme);
}

/// Requests validation for all form field rows and reports how many were checked.
fn on_validate_all(
    event: On<CupertinoActivated>,
    buttons: Query<&ValidateAllButton>,
    mut rows: Query<&mut CupertinoTextFormFieldRowState>,
    mut status: Query<&mut Text, With<FormSectionStatus>>,
) {
    if buttons.get(event.entity).is_err() {
        return;
    }
    let mut count = 0_u32;
    for mut row in &mut rows {
        row.validate_requested = true;
        count = count.saturating_add(1);
    }
    for mut text in &mut status {
        text.0 = format!(
            "Status: validate requested for {count} field(s) — invalid fields show errors beneath their rows."
        );
    }
}

/// Reports the saved label and value in the status line when a field row saves.
fn on_field_saved(
    event: On<CupertinoTextFormFieldSaved>,
    rows: Query<&CupertinoTextFormFieldRowState>,
    mut status: Query<&mut Text, With<FormSectionStatus>>,
) {
    let label = rows
        .get(event.entity)
        .map_or("field", |row| row.label.as_str());
    for mut text in &mut status {
        text.0 = format!(
            "Status: saved {label} = \"{}\" (CupertinoTextFormFieldSaved)",
            event.value
        );
    }
}
