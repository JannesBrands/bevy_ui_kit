//! Shared-code regression tests for the Batch-23/24 Material selection
//! sample audit. These pin widget-level expectations that the audit
//! screenshots contradicted; where the fix belongs in shared widget
//! code (`bevy_ui_material/src/**`) the test stays red as a handoff.
//!
//! Covered here: S09-1 (download/share/upload glyphs resolve through
//! the menu icon table), B5/B10 (dropdown hints are effectively
//! visible while nothing is selected), B6 (leading icon size), B7/B12
//! (disabled content keeps the spec 38% alpha, not less), B9
//! (dropdown-menu form-field error texts reach the supporting line),
//! B21 (time-picker input tiles show their initial values), and B22
//! (the mode-toggle glyph carries `Md3ButtonIcon` so the icon font
//! applies).
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::items_after_statements,
    clippy::too_many_lines
)]

#[allow(
    dead_code,
    missing_docs,
    clippy::expect_used,
    clippy::must_use_candidate,
    clippy::panic,
    clippy::redundant_pub_crate,
    unreachable_pub,
    clippy::unwrap_used
)]
#[path = "common/mod.rs"]
mod common;
use common::{current_theme, has_text, root, test_app, tick};

use std::time::Duration;

use bevy::app::App;
use bevy::color::Alpha;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::prelude::{Text, TextColor, TextFont};
use bevy_ui_foundation::AutovalidateMode;
use bevy_ui_material::components::selection::{
    Md3DropdownMenu, Md3DropdownMenuFormField, Md3DropdownMenuFormFieldState, Md3MenuItem,
    Md3TimePicker, Md3TimePickerMode,
};
use bevy_ui_material::core::assets::{Md3ButtonIcon, Md3IconId, material_symbol_glyph};

fn descendants(app: &App, root_entity: Entity) -> Vec<Entity> {
    let world = app.world();
    let mut found = vec![root_entity];
    let mut index = 0;
    while index < found.len() {
        let entity = found[index];
        index += 1;
        if let Some(children) = world.get::<Children>(entity) {
            found.extend(children.iter().copied());
        }
    }
    found
}

fn texts_of(app: &App, root_entity: Entity) -> Vec<String> {
    descendants(app, root_entity)
        .into_iter()
        .filter_map(|entity| app.world().get::<Text>(entity).map(|text| text.0.clone()))
        .collect()
}

fn require_choice(value: &str) -> Option<String> {
    value
        .is_empty()
        .then(|| "Please choose an option".to_owned())
}

fn reject_work(value: &str) -> Option<String> {
    (value == "work").then(|| "Work is not available here".to_owned())
}

/// S09-1: the menu icon path resolves names through
/// `material_symbol_glyph`, whose table lacks download/share (and
/// upload), so those icons fall back to a bullet that the icon font
/// cannot render (tofu box). The named variants and the custom-name
/// path must resolve to the same official codepoints the button icon
/// table (`md3_icon_glyph`) uses.
#[test]
fn material_symbol_glyphs_cover_download_share_upload() {
    for (icon, expected) in [
        (Md3IconId::Download, "\u{F090}"),
        (Md3IconId::Share, "\u{E80D}"),
        (Md3IconId::Upload, "\u{F09B}"),
    ] {
        assert_eq!(
            material_symbol_glyph(&icon),
            expected,
            "{icon:?} must resolve to its Material Symbols codepoint"
        );
        assert_eq!(
            material_symbol_glyph(&Md3IconId::custom(icon.name())),
            expected,
            "custom {:?} (the menu path) must resolve like the named variant",
            icon.name()
        );
    }
}

/// B9: validated dropdown-menu form fields paint their error state but
/// keep showing the helper text in the supporting line. Each invalid
/// field's error text must be a visible `Text` descendant.
#[test]
fn dropdown_form_field_error_text_is_visible() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let required = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenuFormField::new("Destination")
            .items([
                Md3MenuItem::new("home", "Home"),
                Md3MenuItem::new("work", "Work"),
            ])
            .hint_text("Choose a destination")
            .helper_text("Selecting an option clears the error")
            .validator(require_choice)
            .autovalidate(AutovalidateMode::Always)
            .spawn(&mut commands, parent, &theme)
    };
    let rejected = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenuFormField::new("Destination")
            .items([
                Md3MenuItem::new("work", "Work"),
                Md3MenuItem::new("home", "Home"),
            ])
            .selected_index(0)
            .helper_text("Choose Home to clear the error")
            .validator(reject_work)
            .autovalidate(AutovalidateMode::Always)
            .spawn(&mut commands, parent, &theme)
    };
    let forced = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenuFormField::new("Server check")
            .items([
                Md3MenuItem::new("a", "Value A"),
                Md3MenuItem::new("b", "Value B"),
            ])
            .selected_index(1)
            .helper_text("Server rejection overrides validation")
            .force_error_text("This value was rejected by the server")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    tick(&mut app, Duration::from_millis(250));

    for (field, expected_error) in [
        (required, "Please choose an option"),
        (rejected, "Work is not available here"),
        (forced, "This value was rejected by the server"),
    ] {
        let state = app
            .world()
            .get::<Md3DropdownMenuFormFieldState>(field)
            .expect("form field state");
        assert_eq!(
            state.error_text, expected_error,
            "validator/forced error must be stored on the field state"
        );
        assert!(
            has_text(&app, field, expected_error),
            "error text {expected_error:?} must be visible in the \
             supporting line, got texts {:?}",
            texts_of(&app, field)
        );
    }
}

/// B5/B10: a dropdown with a hint and no selection must effectively
/// show the hint (non-transparent placeholder text) at rest, not only
/// as a hidden node. The hint text entity's colour alpha must be
/// clearly above zero after the hint animation settles.
#[test]
fn dropdown_hint_is_effectively_visible_without_selection() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("Size")
            .items([
                Md3MenuItem::new("small", "Small"),
                Md3MenuItem::new("medium", "Medium"),
            ])
            .hint_text("Choose a size")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    tick(&mut app, Duration::from_millis(250));
    tick(&mut app, Duration::from_millis(250));

    let hint = descendants(&app, dropdown)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Text>(*entity)
                .is_some_and(|text| text.0 == "Choose a size")
        })
        .expect("hint placeholder text node");
    let alpha = app
        .world()
        .get::<TextColor>(hint)
        .map_or(0.0, |color| color.0.alpha());
    assert!(
        alpha > 0.05,
        "hint must be effectively visible at rest, got alpha {alpha}"
    );
}

/// B6: the leading-icon slot mirrors the selected entry icon; the icon
/// glyph must be typeset at (at least) the value text size rather
/// than tiny next to the label.
#[test]
fn dropdown_leading_icon_matches_value_text_size() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("Place")
            .items([Md3MenuItem::new("home", "Home").leading_icon("home")])
            .selected_index(0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let font_size_of = |needle: &str| -> f32 {
        descendants(&app, dropdown)
            .into_iter()
            .find_map(|entity| {
                let is_text = app
                    .world()
                    .get::<Text>(entity)
                    .is_some_and(|text| text.0 == needle);
                is_text.then(|| {
                    app.world()
                        .get::<TextFont>(entity)
                        .and_then(|font| match font.font_size {
                            bevy::text::FontSize::Px(px) => Some(px),
                            _ => None,
                        })
                        .unwrap_or(0.0)
                })
            })
            .unwrap_or_else(|| panic!("no text {needle:?}"))
    };
    let icon_size = font_size_of("\u{E88A}");
    let value_size = font_size_of("Home");
    assert!(
        icon_size >= value_size,
        "leading icon ({icon_size} px) must not be smaller than the \
         value text ({value_size} px)"
    );
}

/// B7/B12: disabled dropdown content dims to the MD3 spec 38% content
/// alpha — visible but muted. It must not drop below that (e.g. by
/// applying the disabled alpha twice).
#[test]
fn disabled_dropdown_content_keeps_spec_alpha() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("Locked")
            .items([Md3MenuItem::new("a", "Option A")])
            .selected_index(0)
            .disabled()
            .spawn(&mut commands, parent, &theme)
    };
    let form_field = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenuFormField::new("Locked")
            .items([Md3MenuItem::new("a", "Option A")])
            .selected_index(0)
            .disabled()
            .helper_text("This field cannot be edited")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    tick(&mut app, Duration::from_millis(250));

    for (picker, needle, what) in [
        (dropdown, "Option A", "disabled value"),
        (
            form_field,
            "This field cannot be edited",
            "disabled helper text",
        ),
    ] {
        let entity = descendants(&app, picker)
            .into_iter()
            .find(|entity| {
                app.world()
                    .get::<Text>(*entity)
                    .is_some_and(|text| text.0 == needle)
            })
            .unwrap_or_else(|| panic!("{what} {needle:?} not found"));
        let alpha = app
            .world()
            .get::<TextColor>(entity)
            .map_or(0.0, |color| color.0.alpha());
        assert!(
            alpha >= 0.35,
            "{what} alpha {alpha} is below the 38% disabled spec"
        );
    }
}

/// B21 (widget level): input-mode time pickers constructed with a
/// value must keep showing it in their hour/minute tiles after
/// settling frames — including the disabled picker.
#[test]
fn time_picker_input_fields_show_initial_values() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let enabled = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(9, 15, false)
            .mode(Md3TimePickerMode::Input)
            .spawn(&mut commands, parent, &theme)
    };
    let disabled = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(7, 0, true)
            .mode(Md3TimePickerMode::Input)
            .disabled()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    tick(&mut app, Duration::from_millis(250));
    tick(&mut app, Duration::from_millis(250));
    app.update();

    let enabled_texts = texts_of(&app, enabled);
    assert!(
        enabled_texts.iter().any(|t| t == "09") && enabled_texts.iter().any(|t| t == "15"),
        "9:15 input tiles must show 09/15, got {enabled_texts:?}"
    );
    let disabled_texts = texts_of(&app, disabled);
    assert!(
        disabled_texts.iter().any(|t| t == "07") && disabled_texts.iter().any(|t| t == "00"),
        "disabled 07:00 input tiles must show 07/00, got {disabled_texts:?}"
    );
}

/// B22: the dial/input mode-toggle glyph (edit in dial mode,
/// schedule in input mode) is a Material Symbols glyph; its text node
/// must carry `Md3ButtonIcon` so the icon-font override applies,
/// exactly like the date picker's header icons.
#[test]
fn time_picker_mode_toggle_glyph_carries_button_icon() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let dial = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(10, 30, false)
            .mode(Md3TimePickerMode::Dial)
            .spawn(&mut commands, parent, &theme)
    };
    let input = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(9, 15, false)
            .mode(Md3TimePickerMode::Input)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    for (picker, glyph, icon_name) in [(dial, "\u{E3C9}", "edit"), (input, "\u{E8B5}", "schedule")]
    {
        let node = descendants(&app, picker)
            .into_iter()
            .find(|entity| {
                app.world()
                    .get::<Text>(*entity)
                    .is_some_and(|text| text.0 == glyph)
            })
            .unwrap_or_else(|| panic!("toggle glyph for {icon_name} not found"));
        let marker = app.world().get::<Md3ButtonIcon>(node).unwrap_or_else(|| {
            panic!(
                "{icon_name} toggle glyph node must carry Md3ButtonIcon \
                     so the icon font is applied"
            )
        });
        assert_eq!(marker.icon.name(), icon_name);
    }
}
