//! Regression tests for the date-picker year grid (issue #31): the
//! grid must show exactly one decade page (10 years) and the paging
//! chevrons must disable when no earlier/later selectable year exists.

use super::common::{children_of, current_theme, root, test_app};
use super::{click_pointer, descendants, labeled_descendant};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::Pickable;
use bevy::prelude::Node;
use bevy::ui::Val;

use bevy_ui_material::components::selection::{
    Md3DatePicker, Md3DatePickerMode, Md3DatePickerState,
};
use bevy_ui_material::core::a11y::Md3A11yMeta;
use bevy_ui_material::core::events::Md3Date;
use bevy_ui_material::core::interaction::Md3InteractionState;

/// Returns the content container of a spawned picker (root children
/// are [header block, content, actions?]).
fn content_of(app: &App, picker: Entity) -> Entity {
    children_of(app, picker)[1]
}

/// Returns the sorted years shown as year-grid buttons.
fn year_labels(app: &App, picker: Entity) -> Vec<i32> {
    let mut years = descendants(app, picker)
        .into_iter()
        .filter_map(|entity| {
            let label = app
                .world()
                .get::<Md3A11yMeta>(entity)
                .and_then(|meta| meta.label.as_deref())?;
            label.parse::<i32>().ok()
        })
        .filter(|year| (1000..=9999).contains(year))
        .collect::<Vec<_>>();
    years.sort_unstable();
    years
}

/// Spawns a docked picker showing the year grid for `state`.
fn spawn_year_picker(app: &mut App, state: Md3DatePickerState) -> Entity {
    let parent = root(app);
    let theme = current_theme(app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(state)
            .show_years(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    picker
}

/// Asserts the last row keeps its third-column layout with inert
/// placeholders: one real button for `last_year`, then two cells with
/// the same geometry that are not focusable, clickable, or announced.
fn assert_last_row_placeholders(app: &App, picker: Entity, last_year: i32) {
    let rows = children_of(app, content_of(app, picker));
    assert_eq!(rows.len(), 4, "four year rows");
    let cells = children_of(app, rows[3]);
    assert_eq!(cells.len(), 3, "last row keeps three columns");
    let first_label = app
        .world()
        .get::<Md3A11yMeta>(cells[0])
        .and_then(|meta| meta.label.as_deref());
    assert_eq!(
        first_label,
        Some(last_year.to_string().as_str()),
        "last year cell"
    );
    for placeholder in &cells[1..] {
        let node = app
            .world()
            .get::<Node>(*placeholder)
            .expect("placeholder node");
        assert_eq!(node.width, Val::Percent(100.0 / 3.0), "placeholder width");
        assert_eq!(node.height, Val::Px(52.0), "placeholder height");
        assert!(
            app.world().get::<TabIndex>(*placeholder).is_none(),
            "placeholder must not be focusable"
        );
        assert_eq!(
            app.world().get::<Pickable>(*placeholder),
            Some(&Pickable::IGNORE),
            "placeholder must not be clickable"
        );
        assert!(
            app.world().get::<Md3A11yMeta>(*placeholder).is_none(),
            "placeholder must not be announced"
        );
    }
}

/// Issue #31 reproduction (state level): with the minimum on the
/// first year of the page there is no earlier selectable year, so
/// the previous-page step must report disabled.
#[test]
fn year_grid_previous_decade_at_min_bound() {
    let state = Md3DatePickerState::new_single(Md3DatePickerMode::Docked, Md3Date::new(2026, 6, 1))
        .with_min_date(Md3Date::new(2020, 1, 1));
    assert!(!state.can_previous_decade(), "no earlier year before 2020");

    // One year earlier in the previous decade is selectable.
    let state = Md3DatePickerState::new_single(Md3DatePickerMode::Docked, Md3Date::new(2026, 6, 1))
        .with_min_date(Md3Date::new(2019, 6, 1));
    assert!(
        state.can_previous_decade(),
        "2019 lies in the previous decade"
    );

    // Unbounded pickers can always page back.
    let state = Md3DatePickerState::new_single(Md3DatePickerMode::Docked, Md3Date::new(2026, 6, 1));
    assert!(state.can_previous_decade());
}

/// Next-page boundary (state level): paging forward needs a
/// selectable year in the next decade.
#[test]
fn year_grid_next_decade_at_max_bound() {
    let state = Md3DatePickerState::new_single(Md3DatePickerMode::Docked, Md3Date::new(2026, 6, 1))
        .with_max_date(Md3Date::new(2029, 12, 31));
    assert!(!state.can_next_decade(), "no later year after 2029");

    let state = Md3DatePickerState::new_single(Md3DatePickerMode::Docked, Md3Date::new(2026, 6, 1))
        .with_max_date(Md3Date::new(2030, 1, 1));
    assert!(state.can_next_decade(), "2030 lies in the next decade");

    let state = Md3DatePickerState::new_single(Md3DatePickerMode::Docked, Md3Date::new(2026, 6, 1));
    assert!(state.can_next_decade());
}

/// Consecutive pages must be disjoint decades of exactly ten years,
/// in both directions (the in-place rebuild path repaints the grid).
#[test]
fn year_grid_pages_do_not_overlap() {
    let mut app = test_app();
    let picker = spawn_year_picker(
        &mut app,
        Md3DatePickerState::new_single(Md3DatePickerMode::Docked, Md3Date::new(2026, 6, 1)),
    );
    let first_page = year_labels(&app, picker);
    assert_eq!(first_page, (2020..=2029).collect::<Vec<_>>(), "2020s page");

    let next = labeled_descendant(&app, picker, "Next month");
    click_pointer(&mut app, next);
    app.update();
    let second_page = year_labels(&app, picker);
    assert_eq!(second_page, (2030..=2039).collect::<Vec<_>>(), "2030s page");

    let previous = labeled_descendant(&app, picker, "Previous month");
    click_pointer(&mut app, previous);
    app.update();
    assert_eq!(
        year_labels(&app, picker),
        (2020..=2029).collect::<Vec<_>>(),
        "back on the 2020s page"
    );
}

/// The short last row (ten years in three columns) pads with inert
/// placeholders, on the spawn path and after an in-place page turn.
#[test]
fn year_grid_last_row_placeholders_are_inert() {
    let mut app = test_app();
    let picker = spawn_year_picker(
        &mut app,
        Md3DatePickerState::new_single(Md3DatePickerMode::Docked, Md3Date::new(2026, 6, 1)),
    );
    assert_last_row_placeholders(&app, picker, 2029);

    let next = labeled_descendant(&app, picker, "Next month");
    click_pointer(&mut app, next);
    app.update();
    assert_last_row_placeholders(&app, picker, 2039);
}

/// The previous chevron is disabled when the minimum sits on the
/// first year of the page, and enabled when the previous decade
/// holds a selectable year.
#[test]
fn year_grid_previous_chevron_disabled_at_min() {
    let mut app = test_app();
    let picker = spawn_year_picker(
        &mut app,
        Md3DatePickerState::new_single(Md3DatePickerMode::Docked, Md3Date::new(2026, 6, 1))
            .with_min_date(Md3Date::new(2020, 1, 1)),
    );
    let previous = labeled_descendant(&app, picker, "Previous month");
    assert!(
        app.world()
            .get::<Md3InteractionState>(previous)
            .expect("chevron state")
            .disabled,
        "previous chevron disabled without an earlier year"
    );
    click_pointer(&mut app, previous);
    app.update();
    assert_eq!(
        year_labels(&app, picker),
        (2020..=2029).collect::<Vec<_>>(),
        "disabled chevron does not page"
    );

    let mut app = test_app();
    let picker = spawn_year_picker(
        &mut app,
        Md3DatePickerState::new_single(Md3DatePickerMode::Docked, Md3Date::new(2026, 6, 1))
            .with_min_date(Md3Date::new(2019, 6, 1)),
    );
    let previous = labeled_descendant(&app, picker, "Previous month");
    assert!(
        !app.world()
            .get::<Md3InteractionState>(previous)
            .expect("chevron state")
            .disabled,
        "previous chevron enabled with 2019 selectable"
    );
    click_pointer(&mut app, previous);
    app.update();
    assert_eq!(
        year_labels(&app, picker),
        (2010..=2019).collect::<Vec<_>>(),
        "enabled chevron pages to the 2010s"
    );
}

/// The next chevron mirrors the previous one at the maximum bound.
#[test]
fn year_grid_next_chevron_disabled_at_max() {
    let mut app = test_app();
    let picker = spawn_year_picker(
        &mut app,
        Md3DatePickerState::new_single(Md3DatePickerMode::Docked, Md3Date::new(2026, 6, 1))
            .with_max_date(Md3Date::new(2029, 12, 31)),
    );
    let next = labeled_descendant(&app, picker, "Next month");
    assert!(
        app.world()
            .get::<Md3InteractionState>(next)
            .expect("chevron state")
            .disabled,
        "next chevron disabled without a later year"
    );
    click_pointer(&mut app, next);
    app.update();
    assert_eq!(
        year_labels(&app, picker),
        (2020..=2029).collect::<Vec<_>>(),
        "disabled chevron does not page"
    );

    let mut app = test_app();
    let picker = spawn_year_picker(
        &mut app,
        Md3DatePickerState::new_single(Md3DatePickerMode::Docked, Md3Date::new(2026, 6, 1))
            .with_max_date(Md3Date::new(2030, 1, 1)),
    );
    let next = labeled_descendant(&app, picker, "Next month");
    assert!(
        !app.world()
            .get::<Md3InteractionState>(next)
            .expect("chevron state")
            .disabled,
        "next chevron enabled with 2030 selectable"
    );
    click_pointer(&mut app, next);
    app.update();
    assert_eq!(
        year_labels(&app, picker),
        (2030..=2039).collect::<Vec<_>>(),
        "enabled chevron pages to the 2030s"
    );
}
