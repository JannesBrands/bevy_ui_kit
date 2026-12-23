//! `CUP-T05`: CupertinoTextMagnifier (`cupertino-cupertinotextmagnifier`).

use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoActivated, CupertinoColors, CupertinoEditingComplete, CupertinoOverlayVisibilityMode,
    CupertinoSearchTextField, CupertinoSubmitted, CupertinoTapOutside, CupertinoTextChanged,
    CupertinoTextField, CupertinoTextFieldState, CupertinoTextSelectionFormFactor,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    ensure_icon_font, small_button, spawn_caption, spawn_card, spawn_cell, spawn_column, spawn_row,
    spawn_split_row, spawn_text, spawn_text_weighted, status_pill, update_status, wrap_text,
};

/// Marks the status pill that mirrors field events.
#[derive(Component)]
struct T05Status;

/// Marks the primary magnifier field used by the selection buttons.
#[derive(Component)]
struct T05PrimaryField;

/// Which selection shortcut a button performs.
#[derive(Clone, Copy)]
enum T05SelectMode {
    Range,
    Collapse,
}

/// A button that selects or collapses text in `field`.
#[derive(Component, Clone, Copy)]
struct T05SelectButton {
    field: Entity,
    mode: T05SelectMode,
}

/// Observes one field's text events and mirrors them into the status and live labels.
fn observe_field(
    cx: &mut SampleContext<'_, '_, '_>,
    field: Entity,
    tag: &'static str,
    status: Entity,
    live: Option<Entity>,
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
            if let Some(live) = live {
                update_status(&mut texts, live, format!("Value: {shown}"));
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

/// Applies a selection shortcut to the button's field and focuses it.
fn on_select_button(
    event: On<CupertinoActivated>,
    buttons: Query<&T05SelectButton>,
    mut fields: Query<&mut CupertinoTextFieldState>,
    mut focus: Option<ResMut<InputFocus>>,
    mut status: Query<&mut Text, With<T05Status>>,
) {
    let Ok(button) = buttons.get(event.entity) else {
        return;
    };
    let Ok(mut state) = fields.get_mut(button.field) else {
        return;
    };
    let message = match button.mode {
        T05SelectMode::Range => {
            let end = 4.min(state.grapheme_len());
            if end > 0 {
                state.set_selection(0, end);
            }
            state.selection_from_keyboard = false;
            format!("Selected 0..{end} — handles and toolbar active; drag to summon the loupe")
        }
        T05SelectMode::Collapse => {
            state.clear_selection();
            "Selection collapsed".to_owned()
        }
    };
    state.focused = true;
    if let Some(focus) = focus.as_deref_mut() {
        focus.set(button.field, FocusCause::Navigated);
    }
    for mut text in &mut status {
        text.0 = message.clone();
    }
}

/// Spawns the `CupertinoTextMagnifier` sample page.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoTextMagnifier",
        "The iOS text loupe for dragging selections in Cupertino text fields, with opt-out, desktop gating, secure masking, and search support.",
    );
    ensure_icon_font(cx);
    let theme = cx.cupertino_theme;
    let status = status_pill(
        cx,
        page,
        "Drag across the primary field to show the loupe; release to hide it.",
    );
    cx.commands.entity(status).insert(T05Status);

    let columns = spawn_split_row(cx, page, 12.0);
    let left = spawn_cell(cx, columns);
    let right = spawn_cell(cx, columns);

    // Primary magnifier field.
    let primary_card = spawn_card(cx, left);
    spawn_text_weighted(
        cx,
        primary_card,
        "Magnifier enabled · mobile",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        primary_card,
        "Click into the field and drag horizontally across the text. The loupe follows the pointer above the caret; drag far below the line or release to fade it out.",
    );
    let field = CupertinoTextField::new()
        .value("Drag across this line to magnify the text")
        .placeholder("Drag to magnify")
        .border_width(1.0)
        .min_height(44.0)
        .selection_form_factor(CupertinoTextSelectionFormFactor::Mobile)
        .magnifier_enabled(true)
        .clear_button_mode(CupertinoOverlayVisibilityMode::WhileEditing)
        .accessibility_label("Magnifier demo field")
        .spawn(cx.commands, primary_card, theme);
    cx.commands.entity(field).insert(T05PrimaryField);

    let buttons = spawn_row(cx, primary_card, 8.0);
    let range = small_button(cx, buttons, "Select 4 chars");
    cx.commands
        .entity(range)
        .insert(T05SelectButton {
            field,
            mode: T05SelectMode::Range,
        })
        .observe(on_select_button);
    let collapse = small_button(cx, buttons, "Collapse");
    cx.commands
        .entity(collapse)
        .insert(T05SelectButton {
            field,
            mode: T05SelectMode::Collapse,
        })
        .observe(on_select_button);

    let value_label = spawn_text(
        cx,
        primary_card,
        "Value: Drag across this line to magnify the text",
        13.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    wrap_text(cx, value_label);
    observe_field(
        cx,
        field,
        "Magnifier field",
        status,
        Some(value_label),
        false,
    );

    spawn_caption(
        cx,
        primary_card,
        "80 × 47.5 dp lens · 2 dp primary outline · 26 dp focal offset · 10 dp edge inset · 10× vertical drag resistance · 45 ms glide · 150 ms fade · hides 48 dp below the line.",
    );

    // Opt-out, desktop, secure, and search variants.
    let variants = spawn_card(cx, right);
    spawn_text_weighted(
        cx,
        variants,
        "Gating and variants",
        14.0,
        600,
        CupertinoColors::LABEL,
    );

    let disabled_cell = spawn_column(cx, variants, 6.0);
    spawn_text(
        cx,
        disabled_cell,
        "magnifier_enabled(false)",
        13.0,
        CupertinoColors::LABEL,
    );
    let no_loupe = CupertinoTextField::new()
        .value("Drag selects text without a loupe")
        .border_width(1.0)
        .magnifier_enabled(false)
        .selection_form_factor(CupertinoTextSelectionFormFactor::Mobile)
        .accessibility_label("Magnifier disabled field")
        .spawn(cx.commands, disabled_cell, theme);
    observe_field(
        cx,
        no_loupe,
        "Magnifier disabled field",
        status,
        None,
        false,
    );

    let desktop_cell = spawn_column(cx, variants, 6.0);
    spawn_text(
        cx,
        desktop_cell,
        "Desktop form factor",
        13.0,
        CupertinoColors::LABEL,
    );
    let desktop = CupertinoTextField::new()
        .value("Desktop form factor gates the loupe off")
        .border_width(1.0)
        .selection_form_factor(CupertinoTextSelectionFormFactor::Desktop)
        .accessibility_label("Desktop magnifier-gated field")
        .spawn(cx.commands, desktop_cell, theme);
    observe_field(cx, desktop, "Desktop field", status, None, false);

    let secure_cell = spawn_column(cx, variants, 6.0);
    spawn_text(
        cx,
        secure_cell,
        "Secure field",
        13.0,
        CupertinoColors::LABEL,
    );
    let secure = CupertinoTextField::new()
        .value("Secret123")
        .placeholder("Password")
        .secure(true)
        .border_width(1.0)
        .clear_button_mode(CupertinoOverlayVisibilityMode::WhileEditing)
        .accessibility_label("Secure magnifier field")
        .spawn(cx.commands, secure_cell, theme);
    observe_field(cx, secure, "Secure field", status, None, true);

    let search_cell = spawn_column(cx, variants, 6.0);
    spawn_text(
        cx,
        search_cell,
        "Search field",
        13.0,
        CupertinoColors::LABEL,
    );
    let search = CupertinoSearchTextField::new()
        .query("Search also magnifies")
        .placeholder("Search")
        .magnifier_enabled(true)
        .accessibility_label("Magnifier search field")
        .spawn(cx.commands, search_cell, theme);
    observe_field(cx, search, "Search field", status, None, false);

    spawn_caption(
        cx,
        variants,
        "magnifier_enabled(false) keeps selection and handles without the loupe. The desktop form factor gates it off along with handles and the mobile bar. Secure fields paint bullets in the lens, so secrets never appear. Search fields share the same loupe.",
    );
}
