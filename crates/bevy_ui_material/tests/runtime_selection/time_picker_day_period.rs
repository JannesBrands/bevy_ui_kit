use super::common::{current_theme, has_text, root, test_app};
use super::{click_pointer, labeled_descendant};

use bevy::app::App;
use bevy::ecs::entity::Entity;

use bevy_ui_material::components::selection::{
    Md3TimePicker, Md3TimePickerMode, Md3TimePickerState,
};

/// Issue #22: a 12-hour picker shows both `AM` and `PM` (with the active one
/// highlighted) in portrait dial and input mode too, like Flutter's
/// `_DayPeriodControl` column and the landscape segmented control, instead
/// of a single badge that only shows the current period.
#[test]
fn portrait_time_picker_shows_both_periods_with_active_highlighted() {
    let scheme = {
        let app = test_app();
        current_theme(&app).color_scheme()
    };
    let tertiary = scheme.tertiary_container;

    // Dial mode, portrait (the default orientation).
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(10, 30, false)
            .mode(Md3TimePickerMode::Dial)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let am = labeled_descendant(&app, picker, "AM");
    let pm = labeled_descendant(&app, picker, "PM");
    let background = |app: &App, entity: Entity| {
        app.world()
            .get::<bevy::ui::BackgroundColor>(entity)
            .map(|color| color.0)
    };
    assert_eq!(
        background(&app, am),
        Some(tertiary),
        "the active AM half paints the selected day-period colour"
    );
    assert_ne!(
        background(&app, pm),
        Some(tertiary),
        "the inactive PM half stays unpainted"
    );

    // Both halves are real buttons; clicking PM flips the hour.
    click_pointer(&mut app, pm);
    let state = *app
        .world()
        .get::<Md3TimePickerState>(picker)
        .expect("time picker state");
    assert_eq!(state.hour, 22, "PM shows 10 PM as 22");
    assert_eq!(
        background(&app, am),
        Some(bevy::prelude::Color::NONE),
        "AM becomes inactive after switching to PM"
    );
    assert_eq!(background(&app, pm), Some(tertiary));

    // Input mode shows the same two-part control.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let input = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(21, 30, false)
            .mode(Md3TimePickerMode::Input)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert!(has_text(&app, input, "AM"), "input mode shows AM");
    assert!(has_text(&app, input, "PM"), "input mode shows PM");
    let pm = labeled_descendant(&app, input, "PM");
    assert_eq!(
        background(&app, pm),
        Some(tertiary),
        "21:30 highlights PM in input mode"
    );
}
