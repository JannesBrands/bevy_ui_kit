//! md-inputs WP-9 acceptance tests (`plans/md-inputs.md` WP-9).

use super::common::{children_of, current_theme, root, test_app, text_token};
use super::helpers::px;
use super::labeled_descendant;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::input::ButtonInput;
use bevy::input::keyboard::KeyCode;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::Node;
use bevy::ui::Val;

use bevy_ui_material::components::selection::{
    Md3DatePicker, Md3DatePickerMode, Md3DatePickerState, Md3PickerDialogOrientation,
};
use bevy_ui_material::core::events::Md3Date;
use bevy_ui_material::core::interaction::Md3InteractionState;
use bevy_ui_material::foundations::breakpoints::Md3ViewportContext;
use bevy_ui_material::foundations::color::SemanticToken;

fn weekdays_only(date: Md3Date) -> bool {
    // Sunday0 index: 0 = Sunday, 6 = Saturday.
    !matches!(date.weekday(), 0 | 6)
}

/// Returns the first weekday slot height of a spawned picker.
/// (WP-10 structure: root → content container → calendar → weekday row.)
fn first_weekday_slot_height(app: &App, picker: Entity) -> f32 {
    let content = children_of(app, picker)[1];
    let calendar = children_of(app, content)[0];
    // Weekday row and day grid sit inside the clipped slide area.
    let slide_area = children_of(app, calendar)[0];
    let weekday_row = children_of(app, slide_area)[0];
    let slot = children_of(app, weekday_row)[0];
    px(app.world().get::<Node>(slot).expect("slot node").height)
}

/// Returns the calendar node padding-left of a spawned picker.
fn calendar_pad_left(app: &App, picker: Entity) -> f32 {
    // The page padding rides on the day grid inside the
    // surface-wide clip viewport (Flutter's `PageView` pages pad
    // 12dp inside the surface bounds).
    let content = children_of(app, picker)[1];
    let calendar = children_of(app, content)[0];
    let clip_area = children_of(app, calendar)[0];
    let day_grid = children_of(app, clip_area)[1];
    px(app
        .world()
        .get::<Node>(day_grid)
        .expect("day grid node")
        .padding
        .left)
}

/// WP-9/X4: a builder orientation override resolves synchronously to
/// the portrait dialog geometry (360 wide, 48 dp rows, 12 dp padding).
#[test]
fn portrait_override_uses_dialog_geometry() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_single(
            Md3DatePickerMode::Modal,
            Md3Date::new(2026, 8, 31),
        ))
        .dialog_orientation(Md3PickerDialogOrientation::Portrait)
        .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let node = app.world().get::<Node>(picker).expect("picker node");
    assert!(
        (px(node.width) - 360.0).abs() < 1e-3,
        "portrait modal width 360"
    );
    assert_eq!(node.border.left, Val::ZERO, "modal surface is borderless");
    assert_eq!(
        calendar_pad_left(&app, picker),
        12.0,
        "portrait page padding 12"
    );
    assert!((first_weekday_slot_height(&app, picker) - 48.0).abs() < 1e-3);
}

/// WP-9/X4: without an override the viewport snapshot resolves the
/// orientation at spawn (portrait and landscape).
#[test]
fn viewport_snapshot_resolves_orientation() {
    // Portrait viewport.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    app.world_mut()
        .insert_resource(Md3ViewportContext::new(400.0, 800.0));
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_single(
            Md3DatePickerMode::Modal,
            Md3Date::new(2026, 8, 31),
        ))
        .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let state = app
        .world()
        .get::<Md3DatePickerState>(picker)
        .expect("picker state");
    assert_eq!(
        state.dialog_orientation,
        Md3PickerDialogOrientation::Portrait
    );
    assert!((px(app.world().get::<Node>(picker).expect("node").width) - 360.0).abs() < 1e-3);
    assert!((first_weekday_slot_height(&app, picker) - 48.0).abs() < 1e-3);

    // Landscape viewport.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    app.world_mut()
        .insert_resource(Md3ViewportContext::new(1000.0, 600.0));
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_single(
            Md3DatePickerMode::Modal,
            Md3Date::new(2026, 8, 31),
        ))
        .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let state = app
        .world()
        .get::<Md3DatePickerState>(picker)
        .expect("picker state");
    assert_eq!(
        state.dialog_orientation,
        Md3PickerDialogOrientation::Landscape
    );
    let node = app.world().get::<Node>(picker).expect("picker node");
    assert!(
        (px(node.width) - 496.0).abs() < 1e-3,
        "landscape modal width 496"
    );
    assert!(
        (px(node.height) - 346.0).abs() < 1e-3,
        "landscape modal height 346"
    );
}

/// WP-9/DP2: the selectable-day predicate disables weekend days at
/// spawn and repaint, while weekdays stay enabled.
#[test]
fn selectable_day_predicate_disables_weekends() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_single(
            Md3DatePickerMode::Modal,
            Md3Date::new(2026, 8, 31),
        ))
        .selectable_day(weekdays_only)
        .spawn(&mut commands, parent, &theme)
    };
    app.update();
    // Aug 29 2026 is a Saturday; Aug 31 is a Monday.
    let saturday = labeled_descendant(&app, picker, "Saturday, Aug 29, 2026");
    let monday = labeled_descendant(&app, picker, "Monday, Aug 31, 2026");
    let saturday_state = app
        .world()
        .get::<Md3InteractionState>(saturday)
        .expect("saturday state");
    assert!(saturday_state.disabled, "Saturday disabled by predicate");
    let monday_state = app
        .world()
        .get::<Md3InteractionState>(monday)
        .expect("monday state");
    assert!(!monday_state.disabled, "Monday stays enabled");
}

/// WP-9/DP2: a selected day moved out of bounds repaints
/// disabled/unselected; WP-9/DP4: today takes the primary foreground
/// and the three-part semantics suffix.
#[test]
fn out_of_bounds_selection_repaints_disabled_and_today_is_primary() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let selected = Md3Date::new(2026, 8, 28);
    let today = Md3Date::new(2026, 8, 31);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(
            Md3DatePickerState::new_single(Md3DatePickerMode::Modal, selected).with_today(today),
        )
        .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let today_cell = labeled_descendant(&app, picker, "Monday, Aug 31, 2026, Today");
    assert_eq!(
        text_token(&app, today_cell),
        Some(SemanticToken::Primary),
        "today foreground is primary"
    );

    // Move the maximum bound before the selected day.
    app.world_mut()
        .get_mut::<Md3DatePickerState>(picker)
        .expect("picker state")
        .max_date = Some(Md3Date::new(2026, 8, 27));
    app.update();
    let selected_cell = labeled_descendant(&app, picker, "Friday, Aug 28, 2026");
    let cell_state = app
        .world()
        .get::<Md3InteractionState>(selected_cell)
        .expect("cell state");
    assert!(cell_state.disabled, "out-of-bounds day paints disabled");
    assert!(!cell_state.selected, "out-of-bounds day paints unselected");
}

/// WP-9/DP4: chevrons disable at the bound months (previous at the
/// minimum month; next stays enabled).
#[test]
fn chevrons_disable_at_bounds() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(
            Md3DatePickerState::new_single(Md3DatePickerMode::Modal, Md3Date::new(2026, 8, 31))
                .with_min_date(Md3Date::new(2026, 8, 1))
                .with_max_date(Md3Date::new(2026, 10, 31)),
        )
        .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let previous = labeled_descendant(&app, picker, "Previous month");
    let next = labeled_descendant(&app, picker, "Next month");
    assert!(
        app.world()
            .get::<Md3InteractionState>(previous)
            .expect("previous chevron")
            .disabled,
        "previous chevron disabled at the minimum month"
    );
    assert!(
        !app.world()
            .get::<Md3InteractionState>(next)
            .expect("next chevron")
            .disabled,
        "next chevron enabled"
    );
}

fn ensure_test_resources(app: &mut App) {
    if !app.world().contains_resource::<ButtonInput<KeyCode>>() {
        app.world_mut()
            .insert_resource(ButtonInput::<KeyCode>::default());
    }
    if !app.world().contains_resource::<InputFocus>() {
        app.world_mut().insert_resource(InputFocus::default());
    }
}

fn press_key(app: &mut App, key: KeyCode) {
    // No input plugin runs in this harness to clear edges between
    // frames, so emulate the per-frame edge lifecycle explicitly.
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.clear();
    keys.press(key);
}

/// WP-9/DP4: arrow keys move grid focus by ±1/±7 days (clamped to
/// enabled days); the selection does not move.
#[test]
fn arrow_keys_move_grid_focus() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_single(
            Md3DatePickerMode::Modal,
            Md3Date::new(2026, 8, 31),
        ))
        .spawn(&mut commands, parent, &theme)
    };
    app.update();
    ensure_test_resources(&mut app);

    let monday = labeled_descendant(&app, picker, "Monday, Aug 31, 2026");
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(monday, FocusCause::Navigated);

    // Right: +1 day crosses into September and rebuilds the page.
    press_key(&mut app, KeyCode::ArrowRight);
    app.update();
    let tuesday = labeled_descendant(&app, picker, "Tuesday, Sep 1, 2026");
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(tuesday),
        "ArrowRight focuses the next day"
    );
    let state = app
        .world()
        .get::<Md3DatePickerState>(picker)
        .expect("picker state");
    assert_eq!(
        state.selection.start(),
        Md3Date::new(2026, 8, 31),
        "selection unchanged"
    );
    assert_eq!((state.visible_year, state.visible_month), (2026, 9));

    // Release ArrowRight first: without an input plugin nothing clears
    // `just_pressed` between frames, so the held key would re-fire.
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .release(KeyCode::ArrowRight);

    // Down: +7 days stays on the rebuilt page.
    press_key(&mut app, KeyCode::ArrowDown);
    app.update();
    let next_week = labeled_descendant(&app, picker, "Tuesday, Sep 8, 2026");
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(next_week));

    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .release(KeyCode::ArrowDown);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .release(KeyCode::ArrowRight);
}

/// Issue #368 inventory: the date grid's own arrow handler swaps
/// horizontally in RTL (physical: Right goes to the previous day,
/// whose cell sits to the right in the mirrored grid), and the
/// shared directional traversal now agrees instead of stepping the
/// opposite way. Selection does not move.
#[test]
fn arrow_keys_move_grid_focus_rtl_physically() {
    use bevy_ui_material::foundations::theme::LayoutDirection;

    let mut app = test_app();
    app.world_mut()
        .resource_mut::<bevy_ui_material::Md3Theme>()
        .direction = LayoutDirection::Rtl;
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_single(
            Md3DatePickerMode::Modal,
            Md3Date::new(2026, 8, 31),
        ))
        .spawn(&mut commands, parent, &theme)
    };
    app.update();
    ensure_test_resources(&mut app);

    let monday = labeled_descendant(&app, picker, "Monday, Aug 31, 2026");
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(monday, FocusCause::Navigated);

    press_key(&mut app, KeyCode::ArrowRight);
    app.update();
    let sunday = labeled_descendant(&app, picker, "Sunday, Aug 30, 2026");
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(sunday),
        "RTL ArrowRight focuses the previous day (physical east in the mirrored grid)"
    );
    let state = app
        .world()
        .get::<Md3DatePickerState>(picker)
        .expect("picker state");
    assert_eq!(
        state.selection.start(),
        Md3Date::new(2026, 8, 31),
        "selection unchanged"
    );
    assert_eq!((state.visible_year, state.visible_month), (2026, 8));

    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .release(KeyCode::ArrowRight);

    press_key(&mut app, KeyCode::ArrowLeft);
    app.update();
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(monday),
        "RTL ArrowLeft focuses the next day back"
    );
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .release(KeyCode::ArrowLeft);
}
