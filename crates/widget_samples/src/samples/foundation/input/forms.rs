//! FormField, FormGroup, and TextEditCore/Formatters samples.

use bevy::ecs::observer::On;
use bevy::input::ButtonState;
use bevy::input::keyboard::{KeyCode, KeyboardInput};
use bevy::input_focus::{FocusCause, FocusLost, FocusedInput, InputFocus};
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::text_edit::filter::apply_text_formatters_to_insert;
use bevy_ui_foundation::{
    FormFieldState, FormGroupState, FormattedTextValue, GestureActivated, MaxLengthEnforcement,
    TextEditCore, TextInputFormatter,
};

use super::common::*;
use crate::runtime::SampleContext;
use crate::ui::Fluid;

/// Returns an error when the email value is empty or lacks `@` and a domain.
fn validate_email(field: &FormFieldState) -> Option<String> {
    let value = field.value.trim();
    if value.is_empty() {
        Some("Email is required.".to_owned())
    } else if !value.contains('@') || !value.contains('.') {
        Some("Enter a valid email containing @ and a domain.".to_owned())
    } else {
        None
    }
}

/// Dispatches validation by field id: `name` requires at least two characters
/// and `email` uses `validate_email`.
fn validate_form_field(field: &FormFieldState) -> Option<String> {
    match field.id.as_str() {
        "name" => {
            let name = field.value.trim();
            if name.is_empty() {
                Some("Name is required.".to_owned())
            } else if name.chars().count() < 2 {
                Some("Name must be at least 2 characters.".to_owned())
            } else {
                None
            }
        }
        "email" => validate_email(field),
        _ => None,
    }
}

/// Renders the `FormField` sample with blur validation, a manual validate
/// button, reset, and a forced error.
pub(super) fn sample_formfield(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "FormField",
        "Click the field and type; the validator runs on blur (AutovalidateMode::OnUnfocus) and when you press Validate.",
    );
    let holder = panel(cx, page, 420.0, 300.0);
    caption(cx, holder, "Email (required, must contain @ and a domain)");
    let field_state = FormFieldState::new("email", "name@example.com")
        .with_value("ada@example.com")
        .autovalidate_mode(Some(AutovalidateMode::OnUnfocus))
        .validator(validate_email);
    let (field, error_label) = spawn_text_field(cx, holder, 360.0, field_state);
    let status_label = status(
        cx,
        holder,
        "Field loaded. Edit and click away to validate on blur.",
    );
    let row = Row::new()
        .spacing(8.0)
        .wrap_row()
        .spawn_into(cx.commands, Some(holder));
    let validate_button = button(cx, row, "Validate");
    let reset_button = button(cx, row, "Reset");
    let force_button = button(cx, row, "Force error");

    cx.commands.entity(field).observe(
        move |_: On<FocusLost>, fields: Query<&FormFieldState>, mut texts: Query<&mut Text>| {
            if let Ok(field) = fields.get(field) {
                match &field.error {
                    Some(message) => {
                        set_text(&mut texts, error_label, message.clone());
                        set_text(
                            &mut texts,
                            status_label,
                            format!("Blur validation (OnUnfocus): {message}"),
                        );
                    }
                    None => {
                        set_text(&mut texts, error_label, "");
                        set_text(
                            &mut texts,
                            status_label,
                            "Blur validation (OnUnfocus): valid email.",
                        );
                    }
                }
            }
        },
    );
    cx.commands.entity(validate_button).observe(
        move |_: On<GestureActivated>,
              mut fields: Query<&mut FormFieldState>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut field) = fields.get_mut(field) {
                let valid = field.validate_with(validate_email);
                let message = field.error.clone().unwrap_or_default();
                set_text(&mut texts, error_label, message.clone());
                set_text(
                    &mut texts,
                    status_label,
                    if valid {
                        "Validate: valid email.".to_owned()
                    } else {
                        format!("Validate: {message}")
                    },
                );
            }
        },
    );
    cx.commands.entity(reset_button).observe(
        move |_: On<GestureActivated>,
              mut fields: Query<&mut FormFieldState>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut field) = fields.get_mut(field) {
                field.force_error(None::<&str>);
                field.reset_to_initial();
                set_text(&mut texts, error_label, "");
                set_text(
                    &mut texts,
                    status_label,
                    "Reset to initial value “ada@example.com”.",
                );
            }
        },
    );
    cx.commands.entity(force_button).observe(
        move |_: On<GestureActivated>,
              mut fields: Query<&mut FormFieldState>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut field) = fields.get_mut(field) {
                field.force_error(Some("Forced server-side error"));
                let message = field.error.clone().unwrap_or_default();
                set_text(&mut texts, error_label, message.clone());
                set_text(
                    &mut texts,
                    status_label,
                    format!("force_error active: {message}"),
                );
            }
        },
    );
}

/// Renders the `FormGroup` sample where submit validates both fields and reset
/// restores initial values.
pub(super) fn sample_formgroup(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "FormGroup",
        "Two fields belong to one FormGroupState; Submit validates the group, blur validates individual fields, and Reset restores initial values.",
    );
    let holder = panel(cx, page, 420.0, 380.0);
    let name_state = FormFieldState::new("name", "Your name")
        .with_value("Ada")
        .autovalidate_mode(Some(AutovalidateMode::OnUnfocus))
        .validator(validate_form_field);
    let email_state = FormFieldState::new("email", "name@example.com")
        .with_value("ada@example")
        .autovalidate_mode(Some(AutovalidateMode::OnUnfocus))
        .validator(validate_form_field);
    let group = FormGroupState::new(vec![name_state.clone(), email_state.clone()])
        .with_autovalidate(AutovalidateMode::OnUnfocus);
    cx.commands.insert_resource(group);

    caption(cx, holder, "Name (required, at least 2 characters)");
    let (name_field, name_error) = spawn_text_field(cx, holder, 360.0, name_state);
    caption(cx, holder, "Email (required, must contain @ and a domain)");
    let (email_field, email_error) = spawn_text_field(cx, holder, 360.0, email_state);
    let status_label = status(
        cx,
        holder,
        "Submit validates both fields through FormGroupState; initial email is invalid.",
    );
    let row = Row::new()
        .spacing(8.0)
        .wrap_row()
        .spawn_into(cx.commands, Some(holder));
    let submit_button = button(cx, row, "Submit");
    let reset_button = button(cx, row, "Reset");

    for (field_entity, error_label, label) in [
        (name_field, name_error, "Name"),
        (email_field, email_error, "Email"),
    ] {
        cx.commands.entity(field_entity).observe(
            move |_: On<FocusLost>, fields: Query<&FormFieldState>, mut texts: Query<&mut Text>| {
                if let Ok(field) = fields.get(field_entity) {
                    let message = field.error.clone().unwrap_or_default();
                    set_text(&mut texts, error_label, message.clone());
                    let summary = if message.is_empty() {
                        format!("{label} blur validation passed.")
                    } else {
                        format!("{label} blur validation: {message}")
                    };
                    set_text(&mut texts, status_label, summary);
                }
            },
        );
    }

    cx.commands.entity(submit_button).observe(
        move |_: On<GestureActivated>,
              mut group: ResMut<FormGroupState>,
              mut fields: Query<&mut FormFieldState>,
              mut texts: Query<&mut Text>| {
            let mut current = Vec::with_capacity(2);
            for entity in [name_field, email_field] {
                if let Ok(field) = fields.get(entity) {
                    current.push(field.clone());
                }
            }
            if current.len() == 2 {
                group.fields = current;
            }
            let valid = group.validate_with(validate_form_field);
            for (entity, id, error_label) in [
                (name_field, "name", name_error),
                (email_field, "email", email_error),
            ] {
                let error = group.field(id).and_then(|field| field.error.clone());
                if let Ok(mut field) = fields.get_mut(entity) {
                    field.error = error.clone();
                }
                set_text(&mut texts, error_label, error.clone().unwrap_or_default());
            }
            let summary = if valid {
                "FormGroup valid — all fields passed validation.".to_owned()
            } else {
                format!(
                    "FormGroup invalid — first error: {}",
                    group.first_error().unwrap_or("unknown validation failure")
                )
            };
            set_text(&mut texts, status_label, summary);
        },
    );
    cx.commands.entity(reset_button).observe(
        move |_: On<GestureActivated>,
              mut group: ResMut<FormGroupState>,
              mut fields: Query<&mut FormFieldState>,
              mut texts: Query<&mut Text>| {
            group.reset_to_initial();
            for (entity, error_label) in [(name_field, name_error), (email_field, email_error)] {
                if let Ok(mut field) = fields.get_mut(entity) {
                    field.reset_to_initial();
                    field.error = None;
                }
                set_text(&mut texts, error_label, "");
            }
            set_text(
                &mut texts,
                status_label,
                "Reset to initial values; errors and interaction flags cleared.",
            );
        },
    );
}

/// Resource holding the persistent `TextEditCore` and the formatter chain
/// applied to inserts.
#[derive(Resource)]
struct CoreDemo {
    core: TextEditCore,
    formatters: Vec<TextInputFormatter>,
}

/// Writes the current core value and caret/undo status to the display and
/// status labels.
fn refresh_core_view(
    demo: &CoreDemo,
    texts: &mut Query<&mut Text>,
    display: Entity,
    status_label: Entity,
) {
    let value = demo.core.value();
    set_text(
        texts,
        display,
        if value.is_empty() {
            "(empty — type digits)".to_owned()
        } else {
            value.to_owned()
        },
    );
    set_text(
        texts,
        status_label,
        format!(
            "value \"{}\" · caret {} · can_undo {} · can_redo {}",
            value,
            demo.core.cursor(),
            demo.core.can_undo(),
            demo.core.can_redo()
        ),
    );
}

/// Renders the `TextEditCore` sample: a focused surface that filters typed
/// input through digit and length formatters.
pub(super) fn sample_texteditcore_formatters(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "TextEditCore & Formatters",
        "Focus and type digits (0-9, max 6); inserts pass through DigitsOnly + LengthLimiting formatters into a persistent TextEditCore.",
    );
    cx.commands.insert_resource(CoreDemo {
        core: TextEditCore::with_value("12".to_owned()),
        formatters: vec![
            TextInputFormatter::DigitsOnly,
            TextInputFormatter::LengthLimiting {
                max_length: 6,
                enforcement: MaxLengthEnforcement::Enforced,
            },
        ],
    });
    let holder = panel(cx, page, 420.0, 290.0);
    caption(
        cx,
        holder,
        "Digits only · max 6 graphemes · Backspace / Delete / Arrow keys supported",
    );
    let surface = FocusSurface::new("formatter-input")
        .autofocus(true)
        .fluid_w(360.0)
        .h_px(48.0)
        .rounded(8.0)
        .bg(FIELD_BG)
        .border(1.0, BORDER)
        .padding_xy(12.0, 0.0)
        .align_items(AlignItems::Center)
        .spawn_into(cx.commands, Some(holder));
    let display = UiText::new("12")
        .size(15.0)
        .color(WHITE)
        .spawn_into(cx.commands, Some(surface));
    let status_label = status(
        cx,
        holder,
        "Focused — type digits. value \"12\" · caret 2 · can_undo false · can_redo false",
    );
    let row = Row::new()
        .spacing(8.0)
        .wrap_row()
        .spawn_into(cx.commands, Some(holder));
    let undo_button = button(cx, row, "Undo");
    let redo_button = button(cx, row, "Redo");
    let clear_button = button(cx, row, "Clear");

    cx.commands.entity(surface).observe(
        move |event: On<FocusedInput<KeyboardInput>>,
              mut demo: ResMut<CoreDemo>,
              mut texts: Query<&mut Text>| {
            if event.input.state != ButtonState::Pressed {
                return;
            }
            match event.input.key_code {
                KeyCode::Backspace => {
                    demo.core.backspace();
                }
                KeyCode::Delete => {
                    demo.core.delete_forward();
                }
                KeyCode::ArrowLeft => demo.core.move_left(),
                KeyCode::ArrowRight => demo.core.move_right(),
                KeyCode::Enter | KeyCode::Tab | KeyCode::Escape => return,
                _ => {
                    let Some(text) = &event.input.text else {
                        return;
                    };
                    let incoming: String = text.chars().filter(|ch| !ch.is_control()).collect();
                    if incoming.is_empty() {
                        return;
                    }
                    let old = FormattedTextValue::new(
                        demo.core.value().to_owned(),
                        demo.core.cursor(),
                        demo.core.anchor(),
                        false,
                    );
                    let formatted =
                        apply_text_formatters_to_insert(&demo.formatters, &old, &incoming);
                    if formatted.text == old.text {
                        set_text(
                            &mut texts,
                            status_label,
                            format!(
                                "Formatter chain rejected insert {incoming:?} (digits only, max 6)."
                            ),
                        );
                        return;
                    }
                    demo.core.set_value(formatted.text);
                    if let Some(anchor) = formatted.anchor {
                        demo.core.set_selection(anchor, formatted.cursor);
                    } else {
                        demo.core.set_cursor(formatted.cursor);
                    }
                }
            }
            refresh_core_view(&demo, &mut texts, display, status_label);
        },
    );
    cx.commands.entity(undo_button).observe(
        move |_: On<GestureActivated>,
              mut demo: ResMut<CoreDemo>,
              mut focus: ResMut<InputFocus>,
              mut texts: Query<&mut Text>| {
            focus.set(surface, FocusCause::Navigated);
            if demo.core.undo() {
                refresh_core_view(&demo, &mut texts, display, status_label);
            } else {
                set_text(&mut texts, status_label, "Nothing to undo.");
            }
        },
    );
    cx.commands.entity(redo_button).observe(
        move |_: On<GestureActivated>,
              mut demo: ResMut<CoreDemo>,
              mut focus: ResMut<InputFocus>,
              mut texts: Query<&mut Text>| {
            focus.set(surface, FocusCause::Navigated);
            if demo.core.redo() {
                refresh_core_view(&demo, &mut texts, display, status_label);
            } else {
                set_text(&mut texts, status_label, "Nothing to redo.");
            }
        },
    );
    cx.commands.entity(clear_button).observe(
        move |_: On<GestureActivated>,
              mut demo: ResMut<CoreDemo>,
              mut focus: ResMut<InputFocus>,
              mut texts: Query<&mut Text>| {
            focus.set(surface, FocusCause::Navigated);
            if demo.core.clear() {
                refresh_core_view(&demo, &mut texts, display, status_label);
            } else {
                set_text(&mut texts, status_label, "TextEditCore is already empty.");
            }
        },
    );
}
