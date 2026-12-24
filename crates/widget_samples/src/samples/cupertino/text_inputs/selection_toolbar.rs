//! `CUP-T04`: CupertinoTextSelectionToolbar (`cupertino-cupertinotextselectiontoolbar`).

use bevy::ecs::query::Has;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::math::{Rect, Vec2};
use bevy::prelude::*;
use bevy::ui::{BorderRadius, PositionType};
use bevy_ui_cupertino::{
    CupertinoActivated, CupertinoColors, CupertinoEditingComplete, CupertinoOverlayVisibilityMode,
    CupertinoSubmitted, CupertinoTapOutside, CupertinoTextChanged, CupertinoTextField,
    CupertinoTextFieldState, CupertinoTextSelectionAction, CupertinoTextSelectionActionKind,
    CupertinoTextSelectionFormFactor, CupertinoTextSelectionToolbar,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    ensure_icon_font, small_button, spawn_caption, spawn_card, spawn_cell, spawn_column,
    spawn_dark_log_panel, spawn_node, spawn_row, spawn_split_row, spawn_text, spawn_text_weighted,
    update_status, wrap_text,
};

/// Marks the dark log panel that mirrors toolbar and field events.
#[derive(Component)]
struct T04Status;

/// Marks the label that shows the primary field's current value.
#[derive(Component)]
struct T04ValueLabel;

/// Marks the label that shows the primary field's selection.
#[derive(Component)]
struct T04SelectionLabel;

/// Marks the field whose selection the toolbar actions target.
#[derive(Component)]
struct T04PrimaryField;

/// A short name used when logging events from a field.
#[derive(Component)]
struct T04FieldTag(&'static str);

/// Which selection shortcut a button performs.
#[derive(Clone, Copy)]
enum T04SelectMode {
    Range,
    All,
    Collapse,
}

/// A button that selects text in `field` using `mode`.
#[derive(Component, Clone, Copy)]
struct T04SelectButton {
    field: Entity,
    mode: T04SelectMode,
}

/// Formats a field's selection range and selected text for display.
fn selection_text(state: &CupertinoTextFieldState) -> String {
    match state.selection_range() {
        Some((start, end)) => format!("Selection: \"{}\" ({start}..{end})", state.selected_text()),
        None => "Selection: none".to_owned(),
    }
}

/// Applies a selection shortcut to the button's field and focuses it.
fn on_select_button(
    event: On<CupertinoActivated>,
    buttons: Query<&T04SelectButton>,
    mut fields: Query<(&mut CupertinoTextFieldState, Has<T04PrimaryField>)>,
    mut focus: Option<ResMut<InputFocus>>,
    mut texts: Query<(&mut Text, Has<T04SelectionLabel>, Has<T04Status>)>,
) {
    let Ok(button) = buttons.get(event.entity) else {
        return;
    };
    let Ok((mut state, is_primary)) = fields.get_mut(button.field) else {
        return;
    };
    let message = match button.mode {
        T04SelectMode::Range => {
            let end = 4.min(state.grapheme_len());
            if end > 0 {
                state.set_selection(0, end);
            }
            state.selection_from_keyboard = false;
            format!("Select range: 0..{end} selected (handles + auto toolbar)")
        }
        T04SelectMode::All => {
            state.select_all();
            state.selection_from_keyboard = false;
            "Select all: whole value selected (handles + auto toolbar)".to_owned()
        }
        T04SelectMode::Collapse => {
            state.clear_selection();
            "Selection collapsed — auto toolbar retires".to_owned()
        }
    };
    state.focused = true;
    if let Some(focus) = focus.as_deref_mut() {
        focus.set(button.field, FocusCause::Navigated);
    }
    let info = is_primary.then(|| selection_text(&state));
    for (mut text, is_selection, is_status) in &mut texts {
        if is_status {
            text.0 = message.clone();
        } else if is_selection && let Some(info) = info.as_ref() {
            text.0 = info.clone();
        }
    }
}

/// Spawns a small button that runs `mode` on `field`.
#[allow(
    clippy::too_many_arguments,
    reason = "sample setup threads UI entities and the field anchor together"
)]
fn spawn_select_button(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    label: &'static str,
    field: Entity,
    mode: T04SelectMode,
) -> Entity {
    let button = small_button(cx, parent, label);
    cx.commands
        .entity(button)
        .insert(T04SelectButton { field, mode })
        .observe(on_select_button);
    button
}

/// Spawns the `CupertinoTextSelectionToolbar` sample page.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoTextSelectionToolbar",
        "Floating selection toolbars with live mobile and desktop selections, programmatic ranges, and clipboard actions.",
    );
    ensure_icon_font(cx);
    let theme = cx.cupertino_theme;
    let status = spawn_dark_log_panel(
        cx,
        page,
        "Events: select text or press a toolbar action; actions and changes log here.",
    );
    cx.commands.entity(status).insert(T04Status);

    let columns = spawn_split_row(cx, page, 12.0);
    let left = spawn_cell(cx, columns);
    let right = spawn_cell(cx, columns);

    // Live selection field with programmatic selection shortcuts.
    let live_card = spawn_card(cx, left);
    spawn_text_weighted(
        cx,
        live_card,
        "Live selection field · mobile",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        live_card,
        "Drag across the text to select. A focused mobile field with a live pointer selection auto-spawns its toolbar via OverlayPortal; teardrop handles and the loupe show while dragging, and Escape dismisses the auto bar.",
    );
    let field = CupertinoTextField::new()
        .value("The quick brown fox jumps over the lazy dog.")
        .placeholder("Type a sentence")
        .border_width(1.0)
        .clear_button_mode(CupertinoOverlayVisibilityMode::WhileEditing)
        .selection_form_factor(CupertinoTextSelectionFormFactor::Mobile)
        .autofocus(true)
        .accessibility_label("Live selection field")
        .spawn(cx.commands, live_card, theme);
    cx.commands
        .entity(field)
        .insert((T04PrimaryField, T04FieldTag("Live field")));

    let buttons = spawn_row(cx, live_card, 8.0);
    let _ = spawn_select_button(cx, buttons, "Select 4 chars", field, T04SelectMode::Range);
    let _ = spawn_select_button(cx, buttons, "Select all", field, T04SelectMode::All);
    let _ = spawn_select_button(cx, buttons, "Collapse", field, T04SelectMode::Collapse);

    let value_label = spawn_text(
        cx,
        live_card,
        "Value: \"The quick brown fox jumps over the lazy dog.\"",
        13.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    wrap_text(cx, value_label);
    cx.commands.entity(value_label).insert(T04ValueLabel);
    let selection_label = spawn_text(
        cx,
        live_card,
        "Selection: none",
        13.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    wrap_text(cx, selection_label);
    cx.commands
        .entity(selection_label)
        .insert(T04SelectionLabel);

    // Desktop form factor comparison.
    let desktop_card = spawn_card(cx, left);
    spawn_text_weighted(
        cx,
        desktop_card,
        "Desktop form factor",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let desktop_demo = spawn_column(cx, desktop_card, 6.0);
    spawn_caption(
        cx,
        desktop_demo,
        "selection_form_factor(Desktop) replaces the auto bar with the vertical 222 dp macOS-style CupertinoDesktopTextSelectionToolbar, without handles or loupe. A secondary click opens it at the pointer.",
    );
    let desktop_field = CupertinoTextField::new()
        .value("Right-click a word to open the vertical menu.")
        .border_width(1.0)
        .selection_form_factor(CupertinoTextSelectionFormFactor::Desktop)
        .accessibility_label("Desktop selection field")
        .spawn(cx.commands, desktop_demo, theme);
    cx.commands
        .entity(desktop_field)
        .insert(T04FieldTag("Desktop field"));
    let desktop_buttons = spawn_row(cx, desktop_demo, 8.0);
    let _ = spawn_select_button(
        cx,
        desktop_buttons,
        "Select 4 chars",
        desktop_field,
        T04SelectMode::Range,
    );
    let _ = spawn_select_button(
        cx,
        desktop_buttons,
        "Select all",
        desktop_field,
        T04SelectMode::All,
    );
    let _ = spawn_select_button(
        cx,
        desktop_buttons,
        "Collapse",
        desktop_field,
        T04SelectMode::Collapse,
    );

    // Manual toolbar builder preview.
    let toolbar_card = spawn_card(cx, right);
    spawn_text_weighted(
        cx,
        toolbar_card,
        "CupertinoTextSelectionToolbar builder",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        toolbar_card,
        "Cut / Copy / Paste / Select All on the iOS floating surface: hairline dividers, a rotated 7 dp arrow, and a 125 ms fade.",
    );
    let frame = spawn_node(
        cx,
        toolbar_card,
        Node {
            width: Val::Percent(100.0),
            height: Val::Px(176.0),
            border_radius: BorderRadius::all(Val::Px(12.0)),
            ..default()
        },
    );
    let fill = CupertinoColors::TERTIARY_SYSTEM_FILL;
    cx.commands
        .entity(frame)
        .insert(BackgroundColor(theme.resolved_color(&fill)));
    let hint = spawn_text(
        cx,
        frame,
        "Floating builder preview · synthetic anchor rect",
        12.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    cx.commands
        .entity(hint)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.position_type = PositionType::Absolute;
            node.left = Val::Px(12.0);
            node.top = Val::Px(10.0);
        });
    let anchor = Rect::from_corners(Vec2::new(120.0, 136.0), Vec2::new(360.0, 154.0));
    let highlight = spawn_node(
        cx,
        frame,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(anchor.min.x),
            top: Val::Px(anchor.min.y),
            width: Val::Px(anchor.max.x - anchor.min.x),
            max_width: Val::Percent(100.0),
            height: Val::Px(anchor.max.y - anchor.min.y),
            border_radius: BorderRadius::all(Val::Px(3.0)),
            ..default()
        },
    );
    cx.commands
        .entity(highlight)
        .insert(BackgroundColor(Color::srgba(0.0, 0.48, 1.0, 0.28)));
    let _toolbar = CupertinoTextSelectionToolbar::new(anchor)
        .actions(CupertinoTextSelectionActionKind::ALL)
        .spawn(cx.commands, frame, theme);
    spawn_caption(
        cx,
        toolbar_card,
        "Buttons act on the focused text field and emit CupertinoTextSelectionAction; keep the live field focused. Clipboard access is optional: state edits and events always fire.",
    );

    // Event observers shared by the manual and auto toolbars.
    let primary = field;
    let status_entity = status;
    let value_entity = value_label;
    let selection_entity = selection_label;
    cx.commands.add_observer(
        move |changed: On<CupertinoTextChanged>,
              tags: Query<&T04FieldTag>,
              states: Query<&CupertinoTextFieldState>,
              mut texts: Query<&mut Text>| {
            let label = tags.get(changed.entity).map_or("Field", |tag| tag.0);
            update_status(
                &mut texts,
                status_entity,
                format!("{label}: \"{}\" (CupertinoTextChanged)", changed.text),
            );
            if changed.entity == primary {
                update_status(
                    &mut texts,
                    value_entity,
                    format!("Value: \"{}\"", changed.text),
                );
                if let Ok(state) = states.get(changed.entity) {
                    update_status(&mut texts, selection_entity, selection_text(state));
                }
            }
        },
    );
    cx.commands.add_observer(
        move |submitted: On<CupertinoSubmitted>,
              tags: Query<&T04FieldTag>,
              mut texts: Query<&mut Text>| {
            let label = tags.get(submitted.entity).map_or("Field", |tag| tag.0);
            update_status(
                &mut texts,
                status_entity,
                format!(
                    "{label}: submitted \"{}\" (CupertinoSubmitted)",
                    submitted.value
                ),
            );
        },
    );
    cx.commands.add_observer(
        move |complete: On<CupertinoEditingComplete>,
              tags: Query<&T04FieldTag>,
              mut texts: Query<&mut Text>| {
            let label = tags.get(complete.entity).map_or("Field", |tag| tag.0);
            update_status(
                &mut texts,
                status_entity,
                format!("{label}: editing complete (CupertinoEditingComplete)"),
            );
        },
    );
    cx.commands.add_observer(
        move |outside: On<CupertinoTapOutside>,
              tags: Query<&T04FieldTag>,
              mut texts: Query<&mut Text>| {
            let label = tags.get(outside.entity).map_or("Field", |tag| tag.0);
            update_status(
                &mut texts,
                status_entity,
                format!("{label}: tap outside (CupertinoTapOutside; notification only)"),
            );
        },
    );
    cx.commands.add_observer(
        move |action: On<CupertinoTextSelectionAction>,
              states: Query<&CupertinoTextFieldState>,
              mut texts: Query<&mut Text>| {
            update_status(
                &mut texts,
                status_entity,
                format!(
                    "Toolbar action: {} (CupertinoTextSelectionAction)",
                    action.action.label()
                ),
            );
            if let Ok(state) = states.get(primary) {
                update_status(
                    &mut texts,
                    value_entity,
                    format!("Value: \"{}\"", state.value),
                );
                update_status(&mut texts, selection_entity, selection_text(state));
            }
        },
    );
}
