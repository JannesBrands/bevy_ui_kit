//! Material Design 3 dropdown menu/button samples (MD3-S13 through MD3-S16).

use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::prelude::*;
use bevy_ui_foundation::AutovalidateMode;
use bevy_ui_material::components::selection::{
    Md3DropdownButton, Md3DropdownButtonAlignment, Md3DropdownButtonFormField,
    Md3DropdownButtonFormFieldState, Md3DropdownButtonItem, Md3DropdownButtonSelected,
    Md3DropdownMenu, Md3DropdownMenuFormField, Md3DropdownMenuFormFieldState,
    Md3DropdownMenuSelected, Md3MenuItem,
};
use bevy_ui_material::core::events::Activate;

use super::helpers;
use crate::runtime::SampleContext;

/// Validates that a choice was made, returning an error message when the value is empty.
fn require_choice(value: &str) -> Option<String> {
    value
        .is_empty()
        .then(|| "Please choose an option".to_owned())
}

/// Validates the choice, rejecting the `work` value with an error message.
fn reject_work(value: &str) -> Option<String> {
    (value == "work").then(|| "Work is not available here".to_owned())
}

/// MD3-S13: editable dropdown menus with selection write-back, hints,
/// leading icons, helper/error text, disabled state, and live filtering.
pub(super) fn spawn_dropdown_menu(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3DropdownMenu",
        "Dropdown menus with selected entries, hint text, leading icons, helper and error text, disabled state, filtering, and selection events.",
    );
    let status = helpers::status(
        cx,
        page,
        "Click a dropdown field or its caret, then choose an entry or type to filter.",
    );
    let _ = cx.commands.add_observer(
        move |event: On<Md3DropdownMenuSelected>, mut texts: Query<&mut Text>| {
            let choice = event.index.map_or_else(
                || "no entry".to_owned(),
                |index| format!("#{} \"{}\"", index + 1, event.text),
            );
            helpers::update_status(
                &mut texts,
                status,
                format!("Dropdown selected {choice} (value \"{}\")", event.value),
            );
        },
    );
    let theme = cx.md3_theme;

    let section = helpers::section(cx, page, "Dropdown menus");
    let row = helpers::row(cx, section);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Enabled, preselected");
    let _ = Md3DropdownMenu::new("Flavor")
        .width(240.0)
        .items([
            Md3MenuItem::new("vanilla", "Vanilla"),
            Md3MenuItem::new("chocolate", "Chocolate"),
            Md3MenuItem::new("strawberry", "Strawberry"),
        ])
        .selected_index(0)
        .spawn(cx.commands, cell, theme);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Hint without a selection");
    let _ = Md3DropdownMenu::new("Size")
        .width(240.0)
        .items([
            Md3MenuItem::new("small", "Small"),
            Md3MenuItem::new("medium", "Medium"),
            Md3MenuItem::new("large", "Large"),
        ])
        .hint_text("Choose a size")
        .spawn(cx.commands, cell, theme);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Leading icon mirrors the selection");
    let _ = Md3DropdownMenu::new("Place")
        .width(240.0)
        .items([
            Md3MenuItem::new("home", "Home").leading_icon("home"),
            Md3MenuItem::new("work", "Work").leading_icon("settings"),
            Md3MenuItem::new("star", "Favourite").leading_icon("star"),
        ])
        .selected_index(0)
        .spawn(cx.commands, cell, theme);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Helper text");
    let _ = Md3DropdownMenu::new("Delivery")
        .width(240.0)
        .items([
            Md3MenuItem::new("standard", "Standard"),
            Md3MenuItem::new("express", "Express"),
        ])
        .selected_index(0)
        .helper_text("Arrives in 3–5 days")
        .spawn(cx.commands, cell, theme);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Error text");
    let _ = Md3DropdownMenu::new("Country")
        .width(240.0)
        .items([
            Md3MenuItem::new("canada", "Canada"),
            Md3MenuItem::new("japan", "Japan"),
        ])
        .selected_index(0)
        .error_text("Shipping is unavailable here")
        .spawn(cx.commands, cell, theme);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Disabled");
    let _ = Md3DropdownMenu::new("Locked")
        .width(240.0)
        .items([
            Md3MenuItem::new("a", "Option A"),
            Md3MenuItem::new("b", "Option B"),
        ])
        .selected_index(0)
        .disabled()
        .spawn(cx.commands, cell, theme);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Filter and search as you type");
    let _ = Md3DropdownMenu::new("Fruit")
        .width(240.0)
        .items([
            Md3MenuItem::new("apple", "Apple"),
            Md3MenuItem::new("apricot", "Apricot"),
            Md3MenuItem::new("banana", "Banana"),
            Md3MenuItem::new("blueberry", "Blueberry"),
        ])
        .hint_text("Type to filter")
        .enable_filter(true)
        .enable_search(true)
        .spawn(cx.commands, cell, theme);

    helpers::caption(
        cx,
        section,
        "Choosing an entry writes its label into the field and reports the entry value.",
    );
}

/// MD3-S14: validated dropdown menu form fields with required, rejected,
/// disabled, and forced-error states plus live validation inspection.
pub(super) fn spawn_dropdown_menu_form_field(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3DropdownMenuFormField",
        "Validated dropdown menu form fields with required, rejected, disabled, and forced-error states.",
    );
    let status = helpers::status(
        cx,
        page,
        "Choose an entry to run validation; invalid fields show their error text.",
    );
    let _ = cx.commands.add_observer(
        move |event: On<Md3DropdownMenuSelected>, mut texts: Query<&mut Text>| {
            let choice = event.index.map_or_else(
                || "no entry".to_owned(),
                |index| format!("#{} \"{}\"", index + 1, event.text),
            );
            helpers::update_status(&mut texts, status, format!("Form field selected {choice}"));
        },
    );
    let theme = cx.md3_theme;

    let section = helpers::section(cx, page, "Validated dropdown form fields");
    let row = helpers::row(cx, section);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Required selection");
    let _ = Md3DropdownMenuFormField::new("Destination")
        .width(240.0)
        .items([
            Md3MenuItem::new("home", "Home"),
            Md3MenuItem::new("work", "Work"),
        ])
        .hint_text("Choose a destination")
        .helper_text("Selecting an option clears the error")
        .validator(require_choice)
        .autovalidate(AutovalidateMode::Always)
        .spawn(cx.commands, cell, theme);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Rejected initial value (Work)");
    let _ = Md3DropdownMenuFormField::new("Destination")
        .width(240.0)
        .items([
            Md3MenuItem::new("work", "Work"),
            Md3MenuItem::new("home", "Home"),
        ])
        .selected_index(0)
        .helper_text("Choose Home to clear the error")
        .validator(reject_work)
        .autovalidate(AutovalidateMode::Always)
        .spawn(cx.commands, cell, theme);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Disabled");
    let _ = Md3DropdownMenuFormField::new("Locked")
        .width(240.0)
        .items([
            Md3MenuItem::new("a", "Option A"),
            Md3MenuItem::new("b", "Option B"),
        ])
        .selected_index(0)
        .disabled()
        .helper_text("This field cannot be edited")
        .spawn(cx.commands, cell, theme);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Forced error text");
    let _ = Md3DropdownMenuFormField::new("Server check")
        .width(240.0)
        .items([
            Md3MenuItem::new("a", "Value A"),
            Md3MenuItem::new("b", "Value B"),
        ])
        .selected_index(1)
        .helper_text("Server rejection overrides validation")
        .force_error_text("This value was rejected by the server")
        .spawn(cx.commands, cell, theme);

    let controls = helpers::row(cx, section);
    let inspect = helpers::action_button(cx, controls, "Inspect validation");
    cx.commands.entity(inspect).observe(
        move |_: On<Activate>,
              forms: Query<&Md3DropdownMenuFormFieldState>,
              mut texts: Query<&mut Text>| {
            let total = forms.iter().count();
            let errors: Vec<String> = forms
                .iter()
                .filter(|form| !form.error_text.is_empty())
                .map(|form| form.error_text.clone())
                .collect();
            let message = if errors.is_empty() {
                format!("Validation: {total} form fields are valid")
            } else {
                format!(
                    "Validation: {} of {total} invalid — {}",
                    errors.len(),
                    errors.join("; ")
                )
            };
            helpers::update_status(&mut texts, status, message);
        },
    );
}

/// MD3-S15: classic dropdown buttons with hints, dense rows, typed values,
/// disabled entries, centered expansions, and selection events.
pub(super) fn spawn_dropdown_button(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3DropdownButton",
        "Underlined dropdown buttons with presets, hints, dense rows, typed values, disabled entries, expanded alignment, and selection events.",
    );
    let status = helpers::status(
        cx,
        page,
        "Click a dropdown button, then choose an entry to see its label and value.",
    );
    let _ = cx.commands.add_observer(
        move |event: On<Md3DropdownButtonSelected>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "Dropdown button selected \"{}\" (#{}) with value \"{}\"",
                    event.text,
                    event.index + 1,
                    event.value
                ),
            );
        },
    );
    let theme = cx.md3_theme;

    let section = helpers::section(cx, page, "Dropdown buttons");
    let row = helpers::row(cx, section);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Preselected entry");
    let _ = Md3DropdownButton::new()
        .width(220.0)
        .items(["Alpha", "Beta", "Gamma"])
        .selected_index(0)
        .spawn(cx.commands, cell, theme);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Hint without selection");
    let _ = Md3DropdownButton::new()
        .width(220.0)
        .items(["Small", "Medium", "Large"])
        .hint("Select a size")
        .spawn(cx.commands, cell, theme);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Dense (24 dp) rows");
    let _ = Md3DropdownButton::new()
        .width(220.0)
        .items(["Day", "Week", "Month"])
        .selected_index(1)
        .is_dense(true)
        .spawn(cx.commands, cell, theme);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Typed values and disabled entry");
    let _ = Md3DropdownButton::new()
        .width(220.0)
        .items_typed([
            Md3DropdownButtonItem::with_value("One", "1"),
            Md3DropdownButtonItem::with_value("Two", "2"),
            Md3DropdownButtonItem::new("Unavailable").disabled(),
        ])
        .selected_index(0)
        .spawn(cx.commands, cell, theme);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Expanded trigger, centered label");
    let _ = Md3DropdownButton::new()
        .alignment(Md3DropdownButtonAlignment::Center)
        .is_expanded(true)
        .items(["Red", "Green", "Blue"])
        .selected_index(1)
        .spawn(cx.commands, cell, theme);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Disabled");
    let _ = Md3DropdownButton::new()
        .width(220.0)
        .items(["Locked A", "Locked B"])
        .selected_index(0)
        .disabled(true)
        .disabled_hint("Unavailable")
        .spawn(cx.commands, cell, theme);

    helpers::caption(
        cx,
        section,
        "The trigger caret rotates while the menu is open; choosing an entry closes it and updates the trigger label.",
    );
}

/// MD3-S16: validated dropdown button form fields with required, rejected,
/// disabled, and forced-error states plus live validation inspection.
pub(super) fn spawn_dropdown_button_form_field(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3DropdownButtonFormField",
        "Validated dropdown button form fields with required, rejected, disabled, and forced-error states.",
    );
    let status = helpers::status(
        cx,
        page,
        "Choose an entry to run validation; invalid triggers show an error underline.",
    );
    let _ = cx.commands.add_observer(
        move |event: On<Md3DropdownButtonSelected>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "Button form selected \"{}\" (value \"{}\")",
                    event.text, event.value
                ),
            );
        },
    );
    let theme = cx.md3_theme;

    let section = helpers::section(cx, page, "Validated dropdown buttons");
    let row = helpers::row(cx, section);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Required selection");
    let _ = Md3DropdownButtonFormField::new()
        .button(Md3DropdownButton::new().width(230.0))
        .items(["Home", "Work"])
        .hint("Choose a destination")
        .validator(require_choice)
        .autovalidate(AutovalidateMode::Always)
        .spawn(cx.commands, cell, theme);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Rejected initial value (Work)");
    let _ = Md3DropdownButtonFormField::new()
        .button(Md3DropdownButton::new().width(230.0))
        .items_with_values([("Work", "work"), ("Home", "home")])
        .selected_index(0)
        .validator(reject_work)
        .autovalidate(AutovalidateMode::Always)
        .spawn(cx.commands, cell, theme);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Disabled");
    let _ = Md3DropdownButtonFormField::new()
        .button(Md3DropdownButton::new().width(230.0))
        .items(["Option A", "Option B"])
        .selected_index(1)
        .disabled(true)
        .spawn(cx.commands, cell, theme);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Forced error text");
    let _ = Md3DropdownButtonFormField::new()
        .button(Md3DropdownButton::new().width(230.0))
        .items(["Value A", "Value B"])
        .selected_index(0)
        .force_error_text("This value was rejected by the server")
        .spawn(cx.commands, cell, theme);

    let controls = helpers::row(cx, section);
    let inspect = helpers::action_button(cx, controls, "Inspect validation");
    cx.commands.entity(inspect).observe(
        move |_: On<Activate>,
              forms: Query<&Md3DropdownButtonFormFieldState>,
              mut texts: Query<&mut Text>| {
            let total = forms.iter().count();
            let errors: Vec<String> = forms
                .iter()
                .filter(|form| !form.error_text.is_empty())
                .map(|form| form.error_text.clone())
                .collect();
            let message = if errors.is_empty() {
                format!("Validation: {total} button forms are valid")
            } else {
                format!(
                    "Validation: {} of {total} invalid — {}",
                    errors.len(),
                    errors.join("; ")
                )
            };
            helpers::update_status(&mut texts, status, message);
        },
    );
}
