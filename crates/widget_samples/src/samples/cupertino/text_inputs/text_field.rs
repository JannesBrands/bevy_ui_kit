//! `CUP-T01`: CupertinoTextField (`cupertino-cupertinotextfield`).

use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoColors, CupertinoEditingComplete, CupertinoIcon, CupertinoOverlayVisibilityMode,
    CupertinoSubmitted, CupertinoTapOutside, CupertinoTextAlign, CupertinoTextChanged,
    CupertinoTextField, CupertinoTextFieldState, CupertinoTextInputAction,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    ensure_icon_font, spawn_caption, spawn_card, spawn_cell, spawn_row, spawn_scroll_body,
    spawn_text, spawn_text_weighted, status_pill, update_status, wrap_text,
};

/// Observes one text field and mirrors its events into the status and live labels.
fn observe_field(
    cx: &mut SampleContext<'_, '_, '_>,
    field: Entity,
    tag: &'static str,
    status: Entity,
    live: Option<(Entity, &'static str)>,
    secure: bool,
) {
    cx.commands.entity(field).observe(
        move |changed: On<CupertinoTextChanged>,
              states: Query<&CupertinoTextFieldState>,
              mut texts: Query<&mut Text>| {
            let shown = if secure {
                states
                    .get(changed.entity)
                    .map_or_else(|_| String::new(), CupertinoTextFieldState::display_text)
            } else {
                changed.text.clone()
            };
            update_status(
                &mut texts,
                status,
                format!("{tag}: \"{shown}\" (CupertinoTextChanged)"),
            );
            if let Some((label, prefix)) = live {
                update_status(&mut texts, label, format!("{prefix}{shown}"));
            }
        },
    );
    cx.commands.entity(field).observe(
        move |submitted: On<CupertinoSubmitted>,
              states: Query<&CupertinoTextFieldState>,
              mut texts: Query<&mut Text>| {
            let shown = if secure {
                states
                    .get(submitted.entity)
                    .map_or_else(|_| String::new(), CupertinoTextFieldState::display_text)
            } else {
                submitted.value.clone()
            };
            update_status(
                &mut texts,
                status,
                format!("{tag}: submitted \"{shown}\" (CupertinoSubmitted)"),
            );
        },
    );
    cx.commands.entity(field).observe(
        move |_complete: On<CupertinoEditingComplete>, mut texts: Query<&mut Text>| {
            update_status(
                &mut texts,
                status,
                format!("{tag}: editing complete (CupertinoEditingComplete)"),
            );
        },
    );
    cx.commands.entity(field).observe(
        move |_outside: On<CupertinoTapOutside>, mut texts: Query<&mut Text>| {
            update_status(
                &mut texts,
                status,
                format!("{tag}: tap outside (CupertinoTapOutside; notification only)"),
            );
        },
    );
}

/// Spawns the `CupertinoTextField` sample page.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoTextField",
        "Editable iOS text fields with prefixes, clear buttons, secure entry, custom decoration, multiline notes, and read-only or disabled states.",
    );
    ensure_icon_font(cx);
    let theme = cx.cupertino_theme;
    let status = status_pill(
        cx,
        page,
        "Type in a field; CupertinoTextChanged, CupertinoEditingComplete, CupertinoSubmitted, and CupertinoTapOutside report here.",
    );
    let body = spawn_scroll_body(cx, page);

    // Standard editable field with live value readout.
    let standard = spawn_card(cx, body);
    spawn_text_weighted(
        cx,
        standard,
        "Standard field",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        standard,
        "Person prefix glyph, WhileEditing clear button, 1 dp hairline border, and the Done keyboard action. Type, use the clear icon, press Enter to submit, or click outside while focused.",
    );
    let value_label = spawn_text(
        cx,
        standard,
        "Value: ",
        13.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    wrap_text(cx, value_label);
    let field = CupertinoTextField::new()
        .placeholder("Type something")
        .prefix(CupertinoIcon::Person.glyph())
        .border_width(1.0)
        .clear_button_mode(CupertinoOverlayVisibilityMode::WhileEditing)
        .text_input_action(CupertinoTextInputAction::Done)
        .accessibility_label("Name")
        .spawn(cx.commands, standard, theme);
    observe_field(
        cx,
        field,
        "Standard field",
        status,
        Some((value_label, "Value: ")),
        false,
    );

    // States: secure, read-only, disabled.
    let states = spawn_card(cx, body);
    spawn_text_weighted(cx, states, "States", 14.0, 600, CupertinoColors::LABEL);
    let row = spawn_row(cx, states, 14.0);

    let secure_cell = spawn_cell(cx, row);
    spawn_text(cx, secure_cell, "Secure", 13.0, CupertinoColors::LABEL);
    let secure_label = spawn_text(
        cx,
        secure_cell,
        "Masked: ",
        12.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    wrap_text(cx, secure_label);
    let secure = CupertinoTextField::new()
        .placeholder("Password")
        .secure(true)
        .obscuring_character('•')
        .border_width(1.0)
        .clear_button_mode(CupertinoOverlayVisibilityMode::WhileEditing)
        .accessibility_label("Password")
        .spawn(cx.commands, secure_cell, theme);
    observe_field(
        cx,
        secure,
        "Secure field",
        status,
        Some((secure_label, "Masked: ")),
        true,
    );

    let readonly_cell = spawn_cell(cx, row);
    spawn_text(cx, readonly_cell, "Read-only", 13.0, CupertinoColors::LABEL);
    let readonly = CupertinoTextField::new()
        .value("Read-only value")
        .border_width(1.0)
        .read_only(true)
        .accessibility_label("Read-only field")
        .spawn(cx.commands, readonly_cell, theme);
    observe_field(cx, readonly, "Read-only field", status, None, false);

    let disabled_cell = spawn_cell(cx, row);
    spawn_text(cx, disabled_cell, "Disabled", 13.0, CupertinoColors::LABEL);
    let _disabled = CupertinoTextField::new()
        .value("Disabled field")
        .border_width(1.0)
        .disabled(true)
        .accessibility_label("Disabled field")
        .spawn(cx.commands, disabled_cell, theme);

    spawn_caption(
        cx,
        states,
        "Secure fields render bullets, scrub clipboard copy/cut, and never autocorrect. Read-only fields keep focus, selection, and Enter submission while refusing edits. Disabled fields reject focus and emit no events.",
    );

    // Overlay visibility modes and decoration variants.
    let variants = spawn_card(cx, body);
    spawn_text_weighted(
        cx,
        variants,
        "Overlay modes, decoration, and multiline",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let row = spawn_row(cx, variants, 14.0);

    let overlay_cell = spawn_cell(cx, row);
    spawn_text(
        cx,
        overlay_cell,
        "NotEditing prefix and suffix",
        13.0,
        CupertinoColors::LABEL,
    );
    let overlay = CupertinoTextField::new()
        .placeholder("0.00")
        .prefix("$ ")
        .prefix_mode(CupertinoOverlayVisibilityMode::NotEditing)
        .suffix(" USD")
        .suffix_mode(CupertinoOverlayVisibilityMode::NotEditing)
        .clear_button_mode(CupertinoOverlayVisibilityMode::WhileEditing)
        .border_width(1.0)
        .accessibility_label("Amount")
        .spawn(cx.commands, overlay_cell, theme);
    observe_field(cx, overlay, "Overlay field", status, None, false);

    let suffix_cell = spawn_cell(cx, row);
    spawn_text(
        cx,
        suffix_cell,
        "Always suffix wins trailing slot",
        13.0,
        CupertinoColors::LABEL,
    );
    let suffix = CupertinoTextField::new()
        .placeholder("Weight")
        .suffix(" kg")
        .suffix_mode(CupertinoOverlayVisibilityMode::Always)
        .clear_button_mode(CupertinoOverlayVisibilityMode::Always)
        .border_width(1.0)
        .accessibility_label("Weight")
        .spawn(cx.commands, suffix_cell, theme);
    observe_field(cx, suffix, "Suffix field", status, None, false);

    let styled_cell = spawn_cell(cx, row);
    spawn_text(
        cx,
        styled_cell,
        "Custom decoration",
        13.0,
        CupertinoColors::LABEL,
    );
    let styled = CupertinoTextField::new()
        .value("Search the web")
        .placeholder("Custom decoration")
        .text_align(CupertinoTextAlign::Center)
        .background_color(CupertinoColors::TERTIARY_SYSTEM_FILL)
        .border_color(CupertinoColors::SYSTEM_BLUE)
        .border_width(2.0)
        .border_radius(14.0)
        .min_height(44.0)
        .cursor_color(CupertinoColors::SYSTEM_BLUE)
        .clear_button_mode(CupertinoOverlayVisibilityMode::WhileEditing)
        .accessibility_label("Decorated field")
        .spawn(cx.commands, styled_cell, theme);
    observe_field(cx, styled, "Decorated field", status, None, false);

    let multiline_cell = spawn_cell(cx, row);
    spawn_text(
        cx,
        multiline_cell,
        "Multiline notes",
        13.0,
        CupertinoColors::LABEL,
    );
    let multiline = CupertinoTextField::new()
        .placeholder("Write a note")
        .max_lines(Some(4))
        .min_lines(Some(2))
        .border_width(1.0)
        .accessibility_label("Notes")
        .spawn(cx.commands, multiline_cell, theme);
    observe_field(cx, multiline, "Multiline notes", status, None, false);

    spawn_caption(
        cx,
        variants,
        "NotEditing overlays show only while the field is empty; WhenEditing clear appears as soon as text is entered. A visible suffix suppresses the clear fallback. Multiline fields accept newlines instead of submitting, and the custom field overrides fill, 2 dp blue border, radius, minimum height, centered text, and caret colour.",
    );

    super::autofill::spawn_autofill(cx, body, status);
}
