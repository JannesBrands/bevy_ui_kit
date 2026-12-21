//! Text Selection Toolbar sample (MD3-T05).

use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::prelude::*;
use bevy_ui_material::components::text_inputs::{
    Md3AnchoredSelectionToolbar, Md3TextField, Md3TextFieldState, Md3TextSelectionAction,
    Md3TextSelectionActionRequested, Md3TextSelectionToolbar,
};
use bevy_ui_material::core::events::Activate;

use super::helpers;
use crate::runtime::SampleContext;

/// Sample-local clipboard so toolbar actions can be applied by the host.
#[derive(Resource, Default)]
struct SelectionClipboard(String);

/// MD3-T05: standalone selection toolbars with full and restricted actions,
/// plus editable and obscured fields with anchored, policy-filtered toolbars
/// and host-applied Cut, Copy, Paste, and Select all requests.
pub(super) fn spawn_selection_toolbar(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Text Selection Toolbar",
        "A compact selection action pill with full and restricted action sets, plus anchored toolbars on live fields.",
    );
    let status = helpers::status(
        cx,
        page,
        "Activate a toolbar action to see its request; select text in the note to open its anchored toolbar.",
    );
    cx.commands.insert_resource(SelectionClipboard::default());

    let _ = cx.commands.add_observer(
        move |event: On<Md3TextSelectionActionRequested>,
              links: Query<&Md3AnchoredSelectionToolbar>,
              parents: Query<&ChildOf>,
              mut fields: Query<&mut Md3TextFieldState>,
              mut clipboard: ResMut<SelectionClipboard>,
              mut commands: Commands,
              mut texts: Query<&mut Text>| {
            let mut owner = None;
            let mut current = Some(event.entity);
            while let Some(entity) = current {
                if let Ok(link) = links.get(entity) {
                    owner = Some(link.owner);
                    break;
                }
                current = parents.get(entity).ok().map(ChildOf::parent);
            }
            let action = event.action;
            let Some(owner) = owner else {
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("Toolbar requested {}", action.label()),
                );
                return;
            };
            let Ok(mut field) = fields.get_mut(owner) else {
                return;
            };
            let message = match action {
                Md3TextSelectionAction::Cut => match field.selected_text().map(str::to_owned) {
                    Some(selected) if !selected.is_empty() => {
                        clipboard.0.clone_from(&selected);
                        if let Some(changed) = field.delete_selection(owner) {
                            commands.trigger(changed);
                        }
                        format!("Cut \"{selected}\" to sample clipboard")
                    }
                    _ => "Cut ignored: no selected text".to_owned(),
                },
                Md3TextSelectionAction::Copy => match field.selected_text().map(str::to_owned) {
                    Some(selected) if !selected.is_empty() => {
                        clipboard.0.clone_from(&selected);
                        format!("Copied \"{selected}\" to sample clipboard")
                    }
                    _ => "Copy ignored: no selected text".to_owned(),
                },
                Md3TextSelectionAction::Paste => {
                    if clipboard.0.is_empty() {
                        "Paste ignored: sample clipboard is empty".to_owned()
                    } else {
                        let text = clipboard.0.clone();
                        if let Some(changed) = field.insert_str(owner, &text) {
                            commands.trigger(changed);
                        }
                        format!("Pasted \"{text}\"")
                    }
                }
                Md3TextSelectionAction::SelectAll => {
                    field.select_all();
                    "Selected all text".to_owned()
                }
                _ => format!("Toolbar requested {}", action.label()),
            };
            helpers::update_status(&mut texts, status, message);
        },
    );

    let standalone = helpers::section(cx, page, "Standalone toolbars");
    let row = helpers::row(cx, standalone);

    let cell = helpers::cell(cx, row, 44.0);
    helpers::caption(cx, cell, "Full action set · Cut, Copy, Paste, Select all");
    let full = helpers::spawn_widget(cx, cell, |parent, theme| {
        Md3TextSelectionToolbar::new()
            .actions(Md3TextSelectionAction::ALL)
            .spawn(parent, theme)
    });
    // The cell stretches its children; the pill must shrink-wrap its
    // actions instead of filling the cell with dead surface (B25-16).
    helpers::shrink_wrap_width(cx, full);

    let cell = helpers::cell(cx, row, 44.0);
    helpers::caption(cx, cell, "Restricted action set · Copy and Select all");
    let restricted = helpers::spawn_widget(cx, cell, |parent, theme| {
        Md3TextSelectionToolbar::new()
            .actions([
                Md3TextSelectionAction::Copy,
                Md3TextSelectionAction::SelectAll,
            ])
            .spawn(parent, theme)
    });
    helpers::shrink_wrap_width(cx, restricted);

    let anchored = helpers::section(cx, page, "Anchored field toolbars");
    let row = helpers::row(cx, anchored);

    let cell = helpers::cell(cx, row, 54.0);
    helpers::caption(
        cx,
        cell,
        "Editable note · selection toolbar and handles enabled",
    );
    let note = helpers::spawn_widget(cx, cell, |parent, theme| {
        Md3TextField::new("Note")
            .value("Select some text to reveal the toolbar")
            .supporting_text("Drag to select, or use the controls below")
            .selection_toolbar(true)
            .selection_handles(true)
            .spawn(parent, theme)
    });
    helpers::observe_text_events(cx, note, status, "Note");

    let cell = helpers::cell(cx, row, 40.0);
    helpers::caption(
        cx,
        cell,
        "Obscured password · Cut and Copy are filtered out",
    );
    let password = helpers::spawn_widget(cx, cell, |parent, theme| {
        Md3TextField::new("Password")
            .value("material")
            .obscure_text(true)
            .supporting_text("The anchored toolbar keeps Paste and Select all")
            .selection_toolbar(true)
            .spawn(parent, theme)
    });
    helpers::observe_text_events(cx, password, status, "Password");

    let controls = helpers::section(cx, page, "Anchored toolbar controls");
    let row = helpers::row(cx, controls);

    let select_word = helpers::action_button(cx, row, "Select first word");
    cx.commands.entity(select_word).observe(
        move |_: On<Activate>,
              mut fields: Query<&mut Md3TextFieldState>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut state) = fields.get_mut(note) {
                state.set_selection_grapheme(0, 6);
                helpers::update_status(
                    &mut texts,
                    status,
                    "Selected \"Select\"; the anchored toolbar opens above the selection",
                );
            }
        },
    );

    let collapse = helpers::action_button(cx, row, "Collapse selection");
    cx.commands.entity(collapse).observe(
        move |_: On<Activate>,
              mut fields: Query<&mut Md3TextFieldState>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut state) = fields.get_mut(note) {
                state.selection = None;
                helpers::update_status(
                    &mut texts,
                    status,
                    "Selection collapsed; anchored toolbar closed",
                );
            }
        },
    );

    helpers::caption(
        cx,
        controls,
        "Anchored toolbars are backend-neutral: this page observes their requested action and edits the note or sample clipboard.",
    );
}
