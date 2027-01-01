//! A switch drag past the tap slop keeps its reaction: Flutter's drag
//! start runs the reaction controller forward again
//! (`material/switch.dart`, `_handleDragStart`).

use bevy::input::touch::TouchPhase;
use bevy::math::Vec2;

use bevy_ui_material::Md3Switch;
use bevy_ui_material::core::interaction::Md3InteractionState;
use bevy_ui_material::foundations::theme::Md3Theme;

use super::tap_slop::{picking_app, settle_rect, touch};

/// Touches a switch, moves by `delta` and reports the pressed look.
fn pressed_after_move(delta: Vec2) -> bool {
    let (mut app, window) = picking_app();
    let theme = app.world().resource::<Md3Theme>().clone();
    let root = app.world_mut().spawn(bevy::ui::Node::default()).id();
    let switch = Md3Switch::new(false).spawn(&mut app.world_mut().commands(), root, &theme);
    app.world_mut().flush();
    let (centre, _) = settle_rect(&mut app, switch);
    touch(&mut app, window, TouchPhase::Started, centre);
    app.update();
    app.update();
    let pressed = |app: &bevy::app::App| {
        app.world()
            .get::<Md3InteractionState>(switch)
            .expect("interaction state")
            .pressed
    };
    assert!(pressed(&app), "pressed on touch down");
    touch(&mut app, window, TouchPhase::Moved, centre + delta);
    app.update();
    app.update();
    pressed(&app)
}

#[test]
fn a_dragged_switch_stays_pressed_past_the_tap_slop() {
    assert!(pressed_after_move(Vec2::new(25.0, 0.0)));
}

#[test]
fn a_vertical_swipe_releases_the_switch() {
    assert!(!pressed_after_move(Vec2::new(0.0, 25.0)));
}
