//! `CUP-T03`: CupertinoTextFormFieldRow (`cupertino-cupertinotextformfieldrow`).

use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoActivated, CupertinoColors, CupertinoFormSection, CupertinoOverlayVisibilityMode,
    CupertinoTextCapitalization, CupertinoTextChanged, CupertinoTextField, CupertinoTextFieldState,
    CupertinoTextFormFieldLink, CupertinoTextFormFieldRow, CupertinoTextFormFieldRowState,
    CupertinoTextFormFieldSaved, CupertinoValidatorId,
};
use bevy_ui_foundation::AutovalidateMode;

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    ensure_icon_font, small_button, spawn_caption, spawn_card, spawn_dark_log_panel, spawn_row,
    spawn_scroll_body, spawn_text_weighted,
};

/// Marks the status panel that mirrors form change and save events.
#[derive(Component)]
struct T03Status;

/// Marks the button that requests validation for every form row.
#[derive(Component)]
struct T03ValidateAll;

/// Logs text changes, masking secure values behind bullets.
fn on_form_changed(
    changed: On<CupertinoTextChanged>,
    links: Query<&CupertinoTextFormFieldLink>,
    fields: Query<&CupertinoTextFieldState>,
    rows: Query<&CupertinoTextFormFieldRowState>,
    mut status: Query<&mut Text, With<T03Status>>,
) {
    let Ok(link) = links.get(changed.entity) else {
        return;
    };
    let label = rows
        .get(link.row)
        .map_or("Form field", |row| row.label.as_str());
    let shown = fields.get(changed.entity).map_or_else(
        |_| changed.text.clone(),
        |state| {
            if state.secure {
                state.display_text()
            } else {
                changed.text.clone()
            }
        },
    );
    for mut text in &mut status {
        text.0 = format!("Change · {label}: \"{shown}\" (CupertinoTextChanged)");
    }
}

/// Logs saved rows, masking secure values behind bullets.
fn on_form_saved(
    saved: On<CupertinoTextFormFieldSaved>,
    rows: Query<&CupertinoTextFormFieldRowState>,
    fields: Query<(&CupertinoTextFormFieldLink, &CupertinoTextFieldState)>,
    mut status: Query<&mut Text, With<T03Status>>,
) {
    let label = rows
        .get(saved.entity)
        .map_or("Form field", |row| row.label.as_str());
    let secure = fields
        .iter()
        .find(|(link, _)| link.row == saved.entity)
        .is_some_and(|(_, state)| state.secure);
    let shown = fields
        .iter()
        .find(|(link, _)| link.row == saved.entity)
        .map_or_else(
            || saved.value.clone(),
            |(_, state)| {
                if secure {
                    state.display_text()
                } else {
                    saved.value.clone()
                }
            },
        );
    for mut text in &mut status {
        text.0 = format!("Saved · {label}: \"{shown}\" (CupertinoTextFormFieldSaved)");
    }
}

/// Requests validation on every row and reports how many were asked.
fn on_validate_all(
    event: On<CupertinoActivated>,
    buttons: Query<&T03ValidateAll>,
    mut rows: Query<&mut CupertinoTextFormFieldRowState>,
    mut status: Query<&mut Text, With<T03Status>>,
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
            "Validate All: requested validation for {count} row(s) — invalid rows paint inline errors beneath them."
        );
    }
}

/// Spawns the `CupertinoTextFormFieldRow` sample page.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoTextFormFieldRow",
        "Validated iOS form rows with preset and closure validators, helper and inline error lines, autovalidate modes, and submit-save events.",
    );
    ensure_icon_font(cx);
    let theme = cx.cupertino_theme;
    let _ = cx.commands.add_observer(on_form_changed);
    let _ = cx.commands.add_observer(on_form_saved);

    let status = spawn_dark_log_panel(
        cx,
        page,
        "Form events: edit a row, clear it, or press Enter to submit; saved rows emit CupertinoTextFormFieldSaved.",
    );
    cx.commands.entity(status).insert(T03Status);
    let body = spawn_scroll_body(cx, page);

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
        "Each row wraps a borderless CupertinoTextField inside a CupertinoFormRow with a leading label, optional clear button, and inline error line. Errors paint in destructive red at weight 500; Enter submits once and emits CupertinoTextFormFieldSaved on the row.",
    );
    let buttons = spawn_row(cx, controls, 8.0);
    let validate = small_button(cx, buttons, "Validate All");
    cx.commands
        .entity(validate)
        .insert(T03ValidateAll)
        .observe(on_validate_all);
    spawn_caption(
        cx,
        controls,
        "Rows use OnUserInteraction, so errors appear after the first edit; Validate All forces one-shot validation across every row. Password is secure: bullets render and the log masks its value.",
    );

    let _account = CupertinoFormSection::inset_grouped()
        .header("Create account")
        .footer("Name uses Required, Email uses the email preset, and Password uses MinLength(8). Clear a field to see its inline error, then fix it to restore validity.")
        .text_row(
            CupertinoTextFormFieldRow::new("Name")
                .text_field(
                    CupertinoTextField::borderless().placeholder("Jane Doe").clear_button_mode(
                        CupertinoOverlayVisibilityMode::WhileEditing,
                    ),
                )
                .value("Jane")
                .text_capitalization(CupertinoTextCapitalization::Words)
                .validator(CupertinoValidatorId::Required)
                .autovalidate_mode(AutovalidateMode::OnUserInteraction),
        )
        .text_row(
            CupertinoTextFormFieldRow::new("Email")
                .text_field(
                    CupertinoTextField::borderless()
                        .placeholder("name@example.com")
                        .clear_button_mode(CupertinoOverlayVisibilityMode::WhileEditing),
                )
                .value("jane@")
                .validator(CupertinoValidatorId::Email)
                .autovalidate_mode(AutovalidateMode::OnUserInteraction),
        )
        .text_row(
            CupertinoTextFormFieldRow::new("Password")
                .text_field(
                    CupertinoTextField::borderless()
                        .placeholder("At least 8 characters")
                        .secure(true)
                        .clear_button_mode(CupertinoOverlayVisibilityMode::WhileEditing),
                )
                .validator(CupertinoValidatorId::MinLength(8))
                .autovalidate_mode(AutovalidateMode::OnUserInteraction),
        )
        .spawn(cx.commands, body, theme);

    let _modes = CupertinoFormSection::inset_grouped()
        .header("Validator variants and autovalidate modes")
        .footer("Custom closures receive the current string and return an optional message. Always validates every pass, showing the prefilled errors immediately; OnUnfocus waits until focus leaves the row.")
        .text_row(
            CupertinoTextFormFieldRow::new("Username")
                .placeholder("At least 2 characters")
                .value("A")
                .validator_fn(|value| {
                    if value.trim().chars().count() < 2 {
                        Some("Use at least 2 characters".to_owned())
                    } else {
                        None
                    }
                })
                .autovalidate_mode(AutovalidateMode::Always),
        )
        .text_row(
            CupertinoTextFormFieldRow::new("Bio")
                .placeholder("Short bio")
                .value("This bio is definitely too long")
                .validator(CupertinoValidatorId::MaxLength(20))
                .autovalidate_mode(AutovalidateMode::Always),
        )
        .text_row(
            CupertinoTextFormFieldRow::new("Nickname")
                .placeholder("Type then click away")
                .validator(CupertinoValidatorId::Required)
                .autovalidate_mode(AutovalidateMode::OnUnfocus),
        )
        .spawn(cx.commands, body, theme);
}
