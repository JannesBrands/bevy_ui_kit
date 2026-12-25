//! Md3TextField sample (MD3-T01).

use bevy_ui_material::components::text_inputs::{Md3TextField, Md3TextFieldVariant};

use super::helpers;
use crate::runtime::SampleContext;

/// MD3-T01: filled and outlined text fields across supporting text, prefix and
/// suffix, error, counter, clear action, obscured, disabled, and read-only
/// states with live change and submit readouts.
pub(super) fn spawn_text_field(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3TextField",
        "Filled and outlined fields with labels, affixes, errors, counters, clear actions, and state variants.",
    );
    let status = helpers::status(
        cx,
        page,
        "Click a field and type; edits and Enter submissions appear here.",
    );

    let variants = helpers::section(cx, page, "Filled and outlined variants");
    let row = helpers::row(cx, variants);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Filled · prefix, suffix, supporting text");
    let price = helpers::spawn_widget(cx, cell, |parent, theme| {
        Md3TextField::new("Price")
            .variant(Md3TextFieldVariant::Filled)
            .value("12.00")
            .prefix("$")
            .suffix("USD")
            .supporting_text("Tax excluded")
            .spawn(parent, theme)
    });
    helpers::observe_text_events(cx, price, status, "Filled price");

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Outlined · placeholder reveals on focus");
    let email = helpers::spawn_widget(cx, cell, |parent, theme| {
        Md3TextField::new("Email")
            .variant(Md3TextFieldVariant::Outlined)
            .placeholder("ada@example.com")
            .supporting_text("We will never share it")
            .spawn(parent, theme)
    });
    helpers::observe_text_events(cx, email, status, "Outlined email");

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Error state");
    let error = helpers::spawn_widget(cx, cell, |parent, theme| {
        Md3TextField::new("Email")
            .variant(Md3TextFieldVariant::Filled)
            .value("ada@")
            .error_text("Enter a valid email")
            .spawn(parent, theme)
    });
    helpers::observe_text_events(cx, error, status, "Error field");

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Character counter · 7 character limit");
    let code = helpers::spawn_widget(cx, cell, |parent, theme| {
        Md3TextField::new("Code")
            .variant(Md3TextFieldVariant::Outlined)
            .value("ABC-123")
            .max_chars(7)
            .supporting_text("Up to 7 characters")
            .spawn(parent, theme)
    });
    helpers::observe_text_events(cx, code, status, "Code field");

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Trailing clear action · focus to reveal it");
    let clear = helpers::spawn_widget(cx, cell, |parent, theme| {
        Md3TextField::new("Search term")
            .value("haystack")
            .clear_button(true)
            .supporting_text("Clear keeps the focus")
            .spawn(parent, theme)
    });
    helpers::observe_text_events(cx, clear, status, "Clear-action field");

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Obscured password");
    let password = helpers::spawn_widget(cx, cell, |parent, theme| {
        Md3TextField::new("Password")
            .value("material3")
            .obscure_text(true)
            .supporting_text("Displayed value is masked")
            .spawn(parent, theme)
    });
    helpers::observe_text_events(cx, password, status, "Password");

    let states = helpers::section(cx, page, "Disabled, read-only, and counter error");
    let row = helpers::row(cx, states);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Disabled");
    let _ = helpers::spawn_widget(cx, cell, |parent, theme| {
        Md3TextField::new("Email")
            .value("ada@example.com")
            .disabled(true)
            .supporting_text("Disabled fields ignore edits and focus")
            .spawn(parent, theme)
    });

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Read-only");
    let read_only = helpers::spawn_widget(cx, cell, |parent, theme| {
        Md3TextField::new("Account ID")
            .variant(Md3TextFieldVariant::Outlined)
            .value("ACC-0042")
            .read_only(true)
            .supporting_text("Select and copy still work")
            .spawn(parent, theme)
    });
    helpers::observe_text_events(cx, read_only, status, "Read-only field");

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Error with counter");
    let invalid_code = helpers::spawn_widget(cx, cell, |parent, theme| {
        Md3TextField::new("Promo code")
            .value("ABC-123")
            .max_chars(7)
            .error_text("This code has expired")
            .spawn(parent, theme)
    });
    helpers::observe_text_events(cx, invalid_code, status, "Promo code");

    super::autofill::spawn_autofill(cx, page, status);
}
