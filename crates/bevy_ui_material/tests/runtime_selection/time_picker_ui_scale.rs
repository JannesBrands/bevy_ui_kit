use super::common::{current_theme, root, test_app};
use super::time_pickers::{click_at, install_dial_layout};

use bevy::prelude::Vec2;
use bevy::ui::{ComputedNode, UiGlobalTransform, UiScale};

use bevy_ui_material::components::selection::{
    Md3TimePicker, Md3TimePickerMode, Md3TimePickerState,
};

#[test]
fn time_dial_tap_with_ui_scale() {
    let mut app = test_app();
    app.world_mut().insert_resource(UiScale(2.0));
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let picker = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(10, 30, false)
            .mode(Md3TimePickerMode::Dial)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let dial = install_dial_layout(&mut app, picker);
    // Restamp the 256 dp dial as a UiScale(2.0) layout pass leaves it:
    // physical size and centre times two, `inverse_scale_factor` halved.
    app.world_mut().entity_mut(dial).insert((
        ComputedNode {
            size: Vec2::splat(512.0),
            inverse_scale_factor: 0.5,
            ..ComputedNode::default()
        },
        UiGlobalTransform::from_translation(Vec2::splat(256.0)),
    ));
    app.update();

    // The 3 o'clock point sits 100 dp right of the centre; in window
    // pixels that is (456, 256).
    click_at(&mut app, dial, Vec2::new(456.0, 256.0));
    let state = *app
        .world()
        .get::<Md3TimePickerState>(picker)
        .expect("time picker state");
    assert_eq!((state.hour, state.minute), (3, 30));
}
