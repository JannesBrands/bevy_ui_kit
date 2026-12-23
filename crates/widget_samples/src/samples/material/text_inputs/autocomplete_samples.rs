//! Md3Autocomplete sample (MD3-T04).

use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::prelude::*;
use bevy_ui_material::components::text_inputs::{
    Md3Autocomplete, Md3AutocompleteSelected, Md3AutocompleteState, Md3TextFieldState,
};
use bevy_ui_material::core::events::{Activate, Md3TextChanged, Md3TextSubmitted};

use super::helpers;
use crate::runtime::SampleContext;

/// Returns the indexes of `options` whose lowercase text starts with the
/// lowercase `text`.
fn prefix_only(text: &str, options: &[String]) -> Vec<usize> {
    let needle = text.to_lowercase();
    options
        .iter()
        .enumerate()
        .filter(|(_, option)| option.to_lowercase().starts_with(&needle))
        .map(|(index, _)| index)
        .collect()
}

/// Reports selections from the autocomplete rooted at `root` in the status
/// pill, prefixed with `label`.
fn observe_autocomplete(
    cx: &mut SampleContext<'_, '_, '_>,
    root: Entity,
    status: Entity,
    label: &'static str,
) {
    cx.commands.entity(root).observe(
        move |event: On<Md3AutocompleteSelected>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "{label} selected \"{}\" (option #{})",
                    event.text,
                    event.index + 1
                ),
            );
        },
    );
}

/// MD3-T04: default substring autocomplete, a custom prefix options builder,
/// keyboard navigation and selection events, plus live query and reset
/// readouts.
pub(super) fn spawn_autocomplete(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3Autocomplete",
        "Text fields paired with filtered options panes: type to filter, navigate with keys, and commit a suggestion.",
    );
    let status = helpers::status(
        cx,
        page,
        "Click a field and type to filter options; use arrow keys and Enter to select.",
    );
    let theme = cx.md3_theme;

    let _ = cx.commands.add_observer(
        move |event: On<Md3TextChanged>,
              roots: Query<&Md3AutocompleteState>,
              mut texts: Query<&mut Text>| {
            if roots.iter().any(|root| root.field == event.entity) {
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("Autocomplete query: \"{}\"", event.value),
                );
            }
        },
    );
    let _ = cx.commands.add_observer(
        move |event: On<Md3TextSubmitted>,
              roots: Query<&Md3AutocompleteState>,
              mut texts: Query<&mut Text>| {
            if roots.iter().any(|root| root.field == event.entity) {
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("Autocomplete submitted: \"{}\"", event.value),
                );
            }
        },
    );

    let fields = helpers::section(cx, page, "Autocomplete fields");
    let row = helpers::row(cx, fields);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(
        cx,
        cell,
        "Default substring filter · try \"bev\" or \"mat\"",
    );
    let framework = Md3Autocomplete::new("Framework")
        .hint("Start typing")
        .options([
            "Bevy",
            "Bevy UI",
            "Bevy ECS",
            "Bevy Foundation",
            "Material Design 3",
        ])
        .options_max_height(190.0)
        .spawn(cx.commands, cell, theme);
    observe_autocomplete(cx, framework, status, "Framework");

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Custom prefix builder · try \"ap\" or \"ba\"");
    let fruit = Md3Autocomplete::new("Fruit")
        .hint("Start typing, e.g. \"ap\"")
        .options(["Apple", "Apricot", "Pineapple", "Banana", "Blueberry"])
        .options_builder(prefix_only)
        .options_max_height(180.0)
        .spawn(cx.commands, cell, theme);
    observe_autocomplete(cx, fruit, status, "Fruit");

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "City names · capped pane height");
    let city = Md3Autocomplete::new("City")
        .hint("Try \"lon\" or \"ber\"")
        .options([
            "London",
            "Lisbon",
            "Lyon",
            "Lima",
            "Berlin",
            "Boston",
            "Barcelona",
        ])
        .options_max_height(150.0)
        .spawn(cx.commands, cell, theme);
    observe_autocomplete(cx, city, status, "City");

    let controls = helpers::section(cx, page, "Controls");
    let row = helpers::row(cx, controls);

    let clear = helpers::action_button(cx, row, "Clear framework field");
    cx.commands.entity(clear).observe(
        move |_: On<Activate>,
              states: Query<&Md3AutocompleteState>,
              mut fields: Query<&mut Md3TextFieldState>,
              mut commands: Commands,
              mut texts: Query<&mut Text>| {
            let Ok(state) = states.get(framework) else {
                return;
            };
            let field = state.field;
            if let Ok(mut field_state) = fields.get_mut(field) {
                if let Some(changed) = field_state.clear(field) {
                    commands.trigger(changed);
                }
                helpers::update_status(&mut texts, status, "Cleared framework field");
            }
        },
    );

    let pick_fruit = helpers::action_button(cx, row, "Write \"Apricot\" to fruit");
    cx.commands.entity(pick_fruit).observe(
        move |_: On<Activate>,
              states: Query<&Md3AutocompleteState>,
              mut fields: Query<&mut Md3TextFieldState>,
              mut commands: Commands,
              mut texts: Query<&mut Text>| {
            let Ok(state) = states.get(fruit) else {
                return;
            };
            let field = state.field;
            if let Ok(mut field_state) = fields.get_mut(field) {
                if let Some(changed) = field_state.set_value(field, "Apricot") {
                    commands.trigger(changed);
                }
                helpers::update_status(&mut texts, status, "Wrote \"Apricot\" to fruit field");
            }
        },
    );

    helpers::caption(
        cx,
        controls,
        "While the pane is open: arrows move the highlight, Page Up/Down step four rows, Home/End jump, Enter commits, and Escape closes only the pane.",
    );
}
