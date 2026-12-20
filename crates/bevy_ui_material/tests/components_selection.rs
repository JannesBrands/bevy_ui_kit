//! Headless integration tests for the eight Material Design 3 selection
//! components.
//!
//! The suite runs on `MinimalPlugins` plus [`Md3Plugin`]. No renderer, window,
//! asset server, or pointer backend is required: builders only spawn ECS
//! components, and every state machine is exercised directly.

// Tests assert on exact state and use expect/panic, so the lints below are allowed crate-wide.
#![allow(clippy::panic, clippy::unwrap_used)]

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
use common::{current_theme, root, test_app};

use std::assert_matches;

use bevy::ecs::entity::Entity;

use bevy_ui_foundation::date::Locale;
use bevy_ui_material::components::selection::{
    Md3Checkbox, Md3CheckboxState, Md3CheckboxValue, Md3Chip, Md3ChipKind, Md3ChipState,
    Md3DatePicker, Md3DatePickerMode, Md3DatePickerSelection, Md3DatePickerState, Md3Menu,
    Md3MenuAnchor, Md3MenuDensity, Md3MenuItem, Md3MenuState, Md3MenuStyle, Md3RadioButton,
    Md3RadioGroupState, Md3Slider, Md3SliderState, Md3Switch, Md3SwitchState, Md3TimePicker,
    Md3TimePickerMode, Md3TimePickerState, md_chip, md_slider, weekday,
};
use bevy_ui_material::core::events::{DismissReason, Md3Date};
use bevy_ui_material::core::states::Md3Selected;
use bevy_ui_material::foundations::theme::ThemeContext;

#[test]
fn checkbox_cycles_tri_state_and_syncs_children() {
    let mut state = Md3CheckboxState::from_bool(false);
    assert!(!state.is_checked());

    assert_eq!(state.activate(), Md3CheckboxValue::Checked);
    assert!(state.is_checked());
    assert_eq!(state.activate(), Md3CheckboxValue::Unchecked);

    let children = [
        Md3CheckboxState::new(Md3CheckboxValue::Checked),
        Md3CheckboxState::new(Md3CheckboxValue::Unchecked),
    ];
    let parent = Md3CheckboxState::from_children(&children);
    assert!(parent.is_indeterminate());

    let mut app = test_app();
    let parent_entity = root(&mut app);
    let theme = current_theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::checked().error().label("Active field").spawn(
            &mut commands,
            parent_entity,
            &theme,
        )
    };
    app.update();

    let spawned = app.world().get::<Md3CheckboxState>(entity).unwrap();
    assert!(spawned.is_checked());
    assert!(spawned.error);
    assert_eq!(
        spawned.changed_event(entity).state,
        Md3CheckboxValue::Checked
    );
}

#[test]
fn radio_group_keeps_a_single_selection() {
    let mut group = Md3RadioGroupState::new(3);
    assert!(group.select(1));
    assert!(!group.select(1));
    assert!(group.select(2));
    assert_eq!(group.selected_event(Entity::PLACEHOLDER).unwrap().index, 2);
    assert!(!group.select(3));
    assert!(group.is_selected(2));

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(2)
            .selected(true)
            .label("Option 2")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    assert_matches!(app.world().get::<Md3Selected>(entity), Some(_));
}

#[test]
fn switch_toggles_and_reports_the_new_value() {
    let mut state = Md3SwitchState::new(false).with_icons();
    assert!(state.toggle());
    assert!(state.checked);
    assert!(!state.toggle());
    assert!(!state.checked);
    assert!(!state.toggled_event(Entity::PLACEHOLDER).selected);

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(true)
            .with_icons()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let spawned = app.world().get::<Md3SwitchState>(entity).unwrap();
    assert!(spawned.checked);
    assert!(spawned.show_icons);
}

#[test]
fn chip_carries_kind_elevation_and_selection() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Winter wheat", Md3ChipKind::Filter)
            .elevated()
            .selected(true)
            .checkmark()
            .trailing_remove()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let spawned = app.world().get::<Md3ChipState>(entity).unwrap();
    assert_eq!(spawned.kind, Md3ChipKind::Filter);
    assert!(spawned.elevated);
    assert!(spawned.selected);
    assert!(spawned.leading.is_checkmark());
    assert!(spawned.trailing_remove);
    assert_eq!(spawned.label, "Winter wheat");
    // WP-5 defaults: framework checkmark resolution, 195 ms select run
    // (`chip.dart:42`) and 75 ms enable animation (`chip.dart:47`).
    assert_eq!(spawned.show_checkmark, None);
    assert!((spawned.effective_select_duration_secs() - 0.195).abs() < f32::EPSILON);
    assert!((spawned.effective_enable_duration_secs() - 0.075).abs() < f32::EPSILON);

    let parent = root(&mut app);
    let helper = {
        let mut commands = app.world_mut().commands();
        md_chip(&mut commands, parent, &theme, "Assist", Md3ChipKind::Assist)
    };
    app.update();
    assert_eq!(
        app.world().get::<Md3ChipState>(helper).unwrap().kind,
        Md3ChipKind::Assist
    );
}

#[test]
fn slider_snaps_steps_and_exposes_range_values() {
    let mut state = Md3SliderState::range();
    state.set_bounds(0.0, 10.0);
    state.steps = Some(5);
    assert_eq!(state.set_range_end(7.3), 8.0);
    assert_eq!(state.set_value(3.3), 4.0);
    assert_eq!(state.stops().len(), 6);
    assert_eq!(
        state.changed_event(Entity::PLACEHOLDER, true).range_end,
        Some(8.0)
    );
    assert!((state.normalized_value() - 0.4).abs() < f32::EPSILON);

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3Slider::range()
            .bounds(0.0, 10.0)
            .steps(Some(5))
            .value(4.0)
            .range_end(8.0)
            .value_label()
            .inset_icon()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let spawned = app.world().get::<Md3SliderState>(entity).unwrap();
    assert_eq!(spawned.value, 4.0);
    assert_eq!(spawned.range_end, 8.0);
    assert!(spawned.value_label);
    assert!(spawned.inset_icon);

    let parent = root(&mut app);
    let helper = {
        let mut commands = app.world_mut().commands();
        md_slider(&mut commands, parent, &theme, 0.0, 100.0, 25.0)
    };
    app.update();
    assert_eq!(
        app.world().get::<Md3SliderState>(helper).unwrap().value,
        25.0
    );
}

#[test]
fn menu_manages_submenus_dividers_and_dismissal() {
    let trigger = Entity::PLACEHOLDER;
    let mut state = Md3MenuState::new();
    state.push_item(Md3MenuItem::new("open", "Open"));
    state.push_item(Md3MenuItem::new("recent", "Recent").divider_after());
    state.open_at(Md3MenuAnchor::Entity(trigger));

    assert!(state.is_open());
    assert!(state.push_submenu(0));
    assert_eq!(state.active_submenu(), Some(0));
    assert_eq!(state.pop_submenu(), Some(0));
    assert!(!state.push_submenu(99));

    let event = state.dismiss(trigger, DismissReason::Escape);
    assert_eq!(event.reason, DismissReason::Escape);
    assert!(!state.is_open());

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .density(Md3MenuDensity::VerticalExpressive)
            .style(Md3MenuStyle::Vibrant)
            .item(Md3MenuItem::new("open", "Open"))
            .item(Md3MenuItem::new("recent", "Recent").divider_after())
            .dividers()
            .dropdown(trigger)
            .opened()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let spawned = app.world().get::<Md3MenuState>(entity).unwrap();
    assert!(spawned.open);
    assert!(spawned.show_dividers);
    assert_eq!(spawned.items.len(), 2);
    assert_eq!(
        app.world().get::<ThemeContext>(entity),
        Some(&ThemeContext::Menu)
    );
}

#[test]
fn date_picker_builds_a_calendar_and_respects_constraints() {
    assert_eq!(weekday(Md3Date::new(2024, 2, 1)), 4);

    let mut state =
        Md3DatePickerState::new_range(Md3DatePickerMode::Modal, Md3Date::new(2024, 2, 10), None);
    assert_eq!(state.calendar_grid().len(), 42);
    assert_eq!(state.calendar_grid().into_iter().flatten().count(), 29);

    state = state
        .with_min_date(Md3Date::new(2024, 2, 5))
        .with_max_date(Md3Date::new(2024, 2, 25));
    assert!(!state.is_date_enabled(Md3Date::new(2024, 2, 1)));
    assert!(!state.is_date_enabled(Md3Date::new(2024, 2, 26)));

    state = state.with_disabled_date(Md3Date::new(2024, 2, 12));
    assert!(!state.is_date_enabled(Md3Date::new(2024, 2, 12)));
    assert!(!state.select(Md3Date::new(2024, 2, 12)));
    assert!(state.select(Md3Date::new(2024, 2, 20)));

    match state.selection {
        Md3DatePickerSelection::Range(start, end) => {
            assert_eq!(start, Md3Date::new(2024, 2, 10));
            assert_eq!(end, Some(Md3Date::new(2024, 2, 20)));
        }
        Md3DatePickerSelection::Single(_) => panic!("range picker lost its selection mode"),
        _ => panic!("unexpected picker selection"),
    }

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(state)
            .mode(Md3DatePickerMode::ModalInput)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let spawned = app.world().get::<Md3DatePickerState>(entity).unwrap();
    assert!(spawned.mode.is_modal());
    assert_eq!(
        spawned.picked_event(entity).end,
        Some(Md3Date::new(2024, 2, 20))
    );
}

#[test]
fn date_picker_calendar_localizes_week_start_labels_and_month_names() {
    // January 2026 starts on a Thursday (Sunday0 = 4), so the default
    // Sunday-first grid has four leading blanks and day 1 sits in column 4.
    let january =
        Md3DatePickerState::new_single(Md3DatePickerMode::Modal, Md3Date::new(2026, 1, 15));
    assert_eq!(january.locale.as_str(), "en");
    let default_labels = january.weekday_labels();
    assert_eq!(default_labels, ["S", "M", "T", "W", "T", "F", "S"]);
    let default_grid = january.calendar_grid();
    assert_eq!(
        default_grid
            .iter()
            .take_while(|cell| cell.is_none())
            .count(),
        4
    );
    assert_eq!(default_grid[4], Some(Md3Date::new(2026, 1, 1)));
    assert_eq!(default_grid.iter().flatten().count(), 31);

    // Explicit `en-US` is Sunday-first too and must reproduce the default
    // grid and weekday labels exactly.
    let en_us = january.clone().with_locale(Locale::parse("en-US").unwrap());
    assert_eq!(en_us.calendar_grid(), default_grid);
    assert_eq!(en_us.weekday_labels(), default_labels);

    // `de-DE` starts on Monday: the Thursday first-of-month moves to column
    // 3, the header starts with the German narrow Monday initial, and the
    // month name localizes.
    let german = january.with_locale(Locale::parse("de-DE").unwrap());
    assert_eq!(german.locale.language(), "de");
    assert_eq!(german.weekday_labels(), ["M", "D", "M", "D", "F", "S", "S"]);
    let german_grid = german.calendar_grid();
    assert_eq!(
        german_grid.iter().take_while(|cell| cell.is_none()).count(),
        3
    );
    assert_eq!(german_grid[3], Some(Md3Date::new(2026, 1, 1)));
    assert_eq!(german_grid.iter().flatten().count(), 31);

    let march_en =
        Md3DatePickerState::new_single(Md3DatePickerMode::Docked, Md3Date::new(2026, 3, 10));
    assert_eq!(march_en.month_name(), "March");
    let march_de = march_en.with_locale(Locale::parse("de-DE").unwrap());
    assert_eq!(march_de.month_name(), "März");
}

#[test]
fn time_picker_clamps_fields_and_wraps_the_dial() {
    let mut state = Md3TimePickerState::new(99, 99, false);
    assert_eq!(state.hour, 23);
    assert_eq!(state.minute, 59);
    assert!(state.is_pm());
    assert_eq!(state.display_hour(), 11);

    assert_eq!(state.set_hour(13), 13);
    assert_eq!(state.set_minute(5), 5);
    assert_eq!(state.display_hour(), 1);
    assert_eq!(state.increment_hour(), 14);
    assert_eq!(state.decrement_hour(), 13);
    let expected_angle = 5.0 / 60.0 * core::f32::consts::TAU;
    assert!((state.minute_dial_angle() - expected_angle).abs() < f32::EPSILON);

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(13, 5, false)
            .mode(Md3TimePickerMode::Input)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let spawned = app.world().get::<Md3TimePickerState>(entity).unwrap();
    assert_eq!(spawned.hour, 13);
    assert_eq!(spawned.minute, 5);
    assert_eq!(spawned.picked_event(entity).hour, 13);
}
