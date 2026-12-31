use super::common::{children_of, current_theme, node, px, root, settle, test_app};

use super::descendants;

use std::assert_matches;

use bevy::ecs::entity::Entity;

use bevy::ui::Val;

use bevy_ui_material::components::selection::{
    DATE_PICKER_GRID_CELLS, DATE_PICKER_WIDTH_DP, Md3DatePicker, Md3DatePickerMode,
    Md3DatePickerState, Md3TimePicker, Md3TimePickerState, weekday,
};

use bevy_ui_material::core::a11y::Md3A11yMeta;

use bevy_ui_material::core::events::Md3Date;

use bevy_ui_material::foundations::elevation::{ElevationLevel, ThemeElevation};
use bevy_ui_material::foundations::theme::ThemeContext;

/// Ports `calendar_date_picker_test.dart` and `date_picker_test.dart` ->
/// 'Default Calendar mode layout (Portrait)'.
#[test]
fn date_picker_builds_six_week_sunday_first_grid() {
    let state = Md3DatePickerState::new_single(Md3DatePickerMode::Modal, Md3Date::new(2024, 2, 1));
    let grid = state.calendar_grid();
    assert_eq!(grid.len(), DATE_PICKER_GRID_CELLS);
    assert_eq!(grid.len(), 42);
    assert_eq!(weekday(Md3Date::new(2024, 2, 1)), 4);

    let first = grid.first().copied().expect("first grid cell");
    assert!(first.is_none());
    let first_day = grid.get(4).copied().expect("fifth grid cell");
    assert_eq!(first_day, Some(Md3Date::new(2024, 2, 1)));
    assert_eq!(grid.into_iter().flatten().count(), 29);

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(state)
            .mode(Md3DatePickerMode::Modal)
            .spawn(&mut commands, parent, &theme)
    };
    settle(&mut app);
    assert_eq!(
        app.world().entity(entity).get::<ThemeContext>(),
        Some(&ThemeContext::Dialog)
    );
    assert!((px(node(&app, entity).width) - DATE_PICKER_WIDTH_DP).abs() < 1e-3);
    assert_eq!(
        app.world().entity(entity).get::<ThemeElevation>(),
        Some(&ThemeElevation::new(ElevationLevel::Level3)),
        "modal pickers use M3 level 3 (6 dp)"
    );
}

/// Mirrors Flutter's `_MonthPicker` geometry: 52 dp header, seven 42 dp rows
/// across a 326 dp grid, a 42 dp day circle, and a 12 dp action gap.
#[test]
fn date_picker_matches_flutter_calendar_geometry() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_single(
            Md3DatePickerMode::Docked,
            Md3Date::new(2026, 6, 15),
        ))
        .spawn(&mut commands, parent, &theme)
    };
    settle(&mut app);

    let card = node(&app, picker);
    assert!((px(card.width) - DATE_PICKER_WIDTH_DP).abs() < 1e-3);
    assert_eq!(
        app.world().entity(picker).get::<ThemeElevation>(),
        Some(&ThemeElevation::new(ElevationLevel::Level0)),
        "the inline docked picker is a level-0 surface"
    );
    assert_eq!(card.row_gap, Val::Px(0.0));
    assert_eq!(px(card.padding.left), 12.0);
    assert_eq!(px(card.border.left), 1.0);

    // WP-10 structure: [header block, content container]; the docked
    // picker spawns no dialog actions.
    let parts = children_of(&app, picker);
    assert_eq!(parts.len(), 2, "header block, content container");

    let month_row = children_of(&app, parts[0])[0];
    let header = node(&app, month_row);
    assert_eq!(px(header.height), 52.0);
    assert_eq!(px(header.padding.left), 16.0);
    assert_eq!(px(header.padding.right), 4.0);

    let calendar_entity = children_of(&app, parts[1])[0];
    let calendar = node(&app, calendar_entity);
    // The slide viewport spans the full surface; each page
    // (weekday row and day grid) carries its own 8dp padding.
    assert_eq!(px(calendar.padding.left), 0.0);
    assert_eq!(px(calendar.padding.right), 0.0);
    // The weekday row and day grid sit inside the clipped slide area.
    let calendar_children = children_of(&app, calendar_entity);
    assert_eq!(calendar_children.len(), 1, "clipped slide area");
    let calendar_children = children_of(&app, calendar_children[0]);
    assert_eq!(calendar_children.len(), 2, "weekday row and day grid");

    let weekday_row = calendar_children[0];
    assert_eq!(px(node(&app, weekday_row).padding.left), 8.0);
    assert_eq!(px(node(&app, calendar_children[1]).padding.left), 8.0);
    let weekday_cells = children_of(&app, weekday_row);
    assert_eq!(weekday_cells.len(), 7, "seven weekday columns");
    let weekday_slot = node(&app, weekday_cells[0]);
    assert!((px(weekday_slot.height) - 42.0).abs() < 1e-3);
    assert_matches!(weekday_slot.width, Val::Percent(_));

    let day_grid = calendar_children[1];
    let weeks = children_of(&app, day_grid);
    assert_eq!(weeks.len(), 6, "six week rows");
    for row in &weeks {
        let cells = children_of(&app, *row);
        assert_eq!(cells.len(), 7, "seven calendar columns");
        let slot = node(&app, cells[0]);
        assert!((px(slot.height) - 42.0).abs() < 1e-3);
        assert_matches!(slot.width, Val::Percent(_));
    }

    // Every column is a seventh of the 326 dp grid, and the first in-month day
    // is a 42 dp circle inside that slot.
    let first_week = weeks[0];
    let slots = children_of(&app, first_week);
    // June 2026 starts on a Monday, so the second slot is day 1.
    assert_eq!(slots.len(), 7);
    let day = children_of(&app, slots[1])[0];
    let day_node = node(&app, day);
    assert!((px(day_node.width) - 42.0).abs() < 1e-3);
    assert!((px(day_node.height) - 42.0).abs() < 1e-3);
    assert_eq!(day_node.border_radius.top_left.x, Val::Px(21.0));

    let day_count = weekday_cells.len()
        + weeks
            .into_iter()
            .map(|row| children_of(&app, row).len())
            .sum::<usize>();
    assert_eq!(day_count, 7 + 42);

    // WP-10: docked pickers carry no Cancel/OK action row.
    assert!(
        descendants(&app, picker).into_iter().all(|entity| {
            app.world()
                .get::<Md3A11yMeta>(entity)
                .and_then(|meta| meta.label.as_deref())
                .is_none_or(|label| label != "OK" && label != "Cancel")
        }),
        "docked picker has no dialog actions"
    );
}

/// Ports `date_picker_test.dart` -> 'Cannot select a day outside bounds'.
#[test]
fn date_picker_rejects_days_outside_bounds() {
    let mut state =
        Md3DatePickerState::new_single(Md3DatePickerMode::Modal, Md3Date::new(2017, 1, 15));
    state = state.with_disabled_date(Md3Date::new(2017, 1, 16));
    assert!(!state.is_date_enabled(Md3Date::new(2017, 1, 16)));
    assert!(!state.select(Md3Date::new(2017, 1, 16)));

    state = state
        .with_min_date(Md3Date::new(2017, 1, 15))
        .with_max_date(Md3Date::new(2017, 1, 15));
    assert!(!state.is_date_enabled(Md3Date::new(2017, 1, 10)));
    assert!(!state.is_date_enabled(Md3Date::new(2017, 1, 20)));
    assert!(!state.select(Md3Date::new(2017, 1, 10)));
    assert!(!state.select(Md3Date::new(2017, 1, 20)));
    assert_eq!(state.selection.start(), Md3Date::new(2017, 1, 15));
}

/// Ports `date_picker_test.dart` -> 'Selecting date does not change displayed
/// month'.
#[test]
fn date_picker_does_not_select_adjacent_month_cells() {
    let mut state =
        Md3DatePickerState::new_single(Md3DatePickerMode::Modal, Md3Date::new(2020, 3, 15));
    state.show_month(2020, 3);
    assert!(!state.select(Md3Date::new(2020, 2, 25)));
}

/// Ports `time_picker_test.dart` ->
/// '`Material3` - respects `MediaQueryData.alwaysUse24HourFormat == true`' and
/// 'can increment and decrement hours' / '... minutes'.
#[test]
fn time_picker_displays_12h_and_24h_hours() {
    let midnight = Md3TimePickerState::new(0, 0, false);
    assert_eq!(midnight.display_hour(), 12);
    assert!(!midnight.is_pm());

    let afternoon = Md3TimePickerState::new(13, 5, false);
    assert_eq!(afternoon.display_hour(), 1);
    assert!(afternoon.is_pm());

    let military = Md3TimePickerState::new(13, 5, true);
    assert_eq!(military.display_hour(), 13);
    let event = military.picked_event(Entity::PLACEHOLDER);
    assert_eq!(event.hour, 13);
    assert_eq!(event.minute, 5);

    let mut wrapped = Md3TimePickerState::new(23, 59, true);
    assert_eq!(wrapped.increment_hour(), 0);
    assert_eq!(wrapped.decrement_hour(), 23);
    assert_eq!(wrapped.increment_minute(), 0);
    assert_eq!(wrapped.decrement_minute(), 59);
}

/// Ports `time_picker_test.dart` ->
/// '`Material3` - respects `MediaQueryData.alwaysUse24HourFormat == true`'
/// (dial labels).
#[test]
fn time_picker_24h_dial_shows_24_hours() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(13, 0, true).spawn(&mut commands, parent, &theme)
    };
    settle(&mut app);

    let labels = descendants(&app, entity)
        .into_iter()
        .filter_map(|child| {
            app.world()
                .entity(child)
                .get::<Md3A11yMeta>()
                .and_then(|meta| meta.label.clone())
        })
        .filter(|label| label.ends_with("o'clock"))
        .count();
    assert_eq!(labels, 24);
}
