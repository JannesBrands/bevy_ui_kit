//! Md3TextFormField sample (MD3-T02).

use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::prelude::*;
use bevy_ui_foundation::AutovalidateMode;
use bevy_ui_material::components::text_inputs::{Md3TextFieldState, Md3TextFormField};
use bevy_ui_material::core::events::Activate;

use super::helpers;
use crate::runtime::SampleContext;

/// Returns an error message unless `value` contains both `@` and `.`.
fn require_email(value: &str) -> Option<String> {
    let valid = value.contains('@') && value.contains('.');
    (!valid).then(|| "Enter a valid email address".to_owned())
}

/// Returns an error message when `value` is empty after trimming.
fn require_name(value: &str) -> Option<String> {
    value
        .trim()
        .is_empty()
        .then(|| "Name is required".to_owned())
}

/// Returns an error message unless `value` is non-empty and made of ASCII
/// letters, digits, and underscores only.
fn require_username(value: &str) -> Option<String> {
    let valid = !value.is_empty()
        && value
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_');
    (!valid).then(|| "Use letters, numbers, or underscores".to_owned())
}

/// Returns an error message when `value` has fewer than eight characters.
fn require_password(value: &str) -> Option<String> {
    (value.chars().count() < 8).then(|| "Use at least 8 characters".to_owned())
}

/// MD3-T02: validated form fields with interaction, unfocus, always-on, and
/// forced-error configurations, plus buttons that write presets into the live
/// states and trigger real change events.
pub(super) fn spawn_text_form_field(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3TextFormField",
        "Validated fields with on-interaction, on-unfocus, always-on, and forced-error feedback.",
    );
    let status = helpers::status(
        cx,
        page,
        "Edit a field and press Enter or leave it to see validation feedback here.",
    );

    let modes = helpers::section(cx, page, "Autovalidation modes");
    let row = helpers::row(cx, modes);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "On user interaction · seeded invalid value");
    let email = helpers::spawn_widget(cx, cell, |parent, theme| {
        Md3TextFormField::new("Email")
            .value("ada@")
            .placeholder("ada@example.com")
            .validator(require_email)
            .autovalidate(AutovalidateMode::OnUserInteraction)
            .spawn(parent, theme)
    });
    helpers::observe_text_events(cx, email, status, "Interaction email");

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "On unfocus · validates when focus leaves");
    let name = helpers::spawn_widget(cx, cell, |parent, theme| {
        Md3TextFormField::new("Full name")
            .placeholder("Ada Lovelace")
            .validator(require_name)
            .autovalidate(AutovalidateMode::OnUnfocus)
            .spawn(parent, theme)
    });
    helpers::observe_text_events(cx, name, status, "Name");

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Always · invalid value shows at once");
    let username = helpers::spawn_widget(cx, cell, |parent, theme| {
        Md3TextFormField::new("Username")
            .value("Ada Lovelace")
            .validator(require_username)
            .autovalidate(AutovalidateMode::Always)
            .spawn(parent, theme)
    });
    helpers::observe_text_events(cx, username, status, "Username");

    let extras = helpers::section(cx, page, "Valid, forced-error, and interaction validation");
    let row = helpers::row(cx, extras);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Valid seeded value");
    let valid_email = helpers::spawn_widget(cx, cell, |parent, theme| {
        Md3TextFormField::new("Contact email")
            .value("ada@example.com")
            .validator(require_email)
            .autovalidate(AutovalidateMode::OnUserInteraction)
            .spawn(parent, theme)
    });
    helpers::observe_text_events(cx, valid_email, status, "Contact email");

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Forced error text overrides validation");
    let forced = helpers::spawn_widget(cx, cell, |parent, theme| {
        Md3TextFormField::new("Seat")
            .value("A1")
            .force_error_text("This seat is already taken")
            .spawn(parent, theme)
    });
    helpers::observe_text_events(cx, forced, status, "Seat");

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(
        cx,
        cell,
        "Access code · needs at least 8 characters (plain text: form-field wrapper has no obscure option)",
    );
    let password = helpers::spawn_widget(cx, cell, |parent, theme| {
        Md3TextFormField::new("Access code")
            .value("short")
            .placeholder("At least 8 characters")
            .validator(require_password)
            .autovalidate(AutovalidateMode::OnUserInteraction)
            .spawn(parent, theme)
    });
    helpers::observe_text_events(cx, password, status, "Access code");

    let controls = helpers::section(cx, page, "Presets");
    let row = helpers::row(cx, controls);

    let fill_valid = helpers::action_button(cx, row, "Fill valid values");
    cx.commands.entity(fill_valid).observe(
        move |_: On<Activate>,
              mut fields: Query<&mut Md3TextFieldState>,
              mut commands: Commands,
              mut texts: Query<&mut Text>| {
            let edits = [
                (email, "ada@example.com"),
                (name, "Ada Lovelace"),
                (username, "ada_lovelace"),
                (valid_email, "ada@example.com"),
                (password, "material3"),
            ];
            for (entity, value) in edits {
                if let Ok(mut state) = fields.get_mut(entity)
                    && let Some(changed) = state.set_value(entity, value)
                {
                    commands.trigger(changed);
                }
            }
            helpers::update_status(&mut texts, status, "Applied valid preset values");
        },
    );

    let fill_invalid = helpers::action_button(cx, row, "Fill invalid values");
    cx.commands.entity(fill_invalid).observe(
        move |_: On<Activate>,
              mut fields: Query<&mut Md3TextFieldState>,
              mut commands: Commands,
              mut texts: Query<&mut Text>| {
            let edits = [
                (email, "ada@"),
                (name, " "),
                (username, "Ada Lovelace"),
                (valid_email, "ada@"),
                (password, "short"),
            ];
            for (entity, value) in edits {
                if let Ok(mut state) = fields.get_mut(entity)
                    && let Some(changed) = state.set_value(entity, value)
                {
                    commands.trigger(changed);
                }
            }
            helpers::update_status(&mut texts, status, "Applied invalid preset values");
        },
    );

    let clear = helpers::action_button(cx, row, "Clear validated fields");
    cx.commands.entity(clear).observe(
        move |_: On<Activate>,
              mut fields: Query<&mut Md3TextFieldState>,
              mut commands: Commands,
              mut texts: Query<&mut Text>| {
            for entity in [email, name, username, valid_email, password] {
                if let Ok(mut state) = fields.get_mut(entity)
                    && let Some(changed) = state.clear(entity)
                {
                    commands.trigger(changed);
                }
            }
            helpers::update_status(&mut texts, status, "Cleared validated fields");
        },
    );

    helpers::caption(
        cx,
        controls,
        "The forced-error field keeps its message; the unfocus field validates when focus leaves it.",
    );
}
