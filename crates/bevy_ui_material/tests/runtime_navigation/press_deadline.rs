//! The press deadline (#397): a finger on a contested ink surface shows
//! nothing for `kPressTimeout`, then splash and pressed look together.

use std::time::Duration;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::input::touch::TouchPhase;
use bevy::math::Vec2;
use bevy::time::TimeUpdateStrategy;

use bevy_ui_material::components::navigation::{Md3NavigationBar, Md3NavigationDestination};
use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::core::interaction::Md3InteractionState;
use bevy_ui_material::effects::ripple::{Md3RipplePhase, Md3RippleState};
use bevy_ui_material::foundations::theme::Md3Theme;

use super::tap_slop::{picking_app, settle_rect, touch};

/// A navigation bar destination: Flutter wraps each in a tooltip.
fn destination() -> (App, Entity, Entity, Vec2) {
    let (mut app, window) = picking_app();
    let theme = app.world().resource::<Md3Theme>().clone();
    let mut bar = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        let root = commands.spawn(bevy::ui::Node::default()).id();
        commands.entity(root).with_children(|parent| {
            bar = Md3NavigationBar::new(vec![
                Md3NavigationDestination::new(0, "Home", Md3IconId::Home),
                Md3NavigationDestination::new(1, "Search", Md3IconId::Search),
                Md3NavigationDestination::new(2, "Star", Md3IconId::Star),
            ])
            .spawn(parent, &theme);
        });
    }
    app.world_mut().flush();
    app.update();
    let item = super::items_of(&app, bar)[1].0;
    let (centre, _) = settle_rect(&mut app, item);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        20,
    )));
    (app, window, item, centre)
}

fn looks(app: &App, item: Entity) -> (bool, bool) {
    let pressed = app
        .world()
        .get::<Md3InteractionState>(item)
        .is_some_and(|state| state.pressed);
    let splash = app
        .world()
        .get::<Md3RippleState>(item)
        .is_some_and(|ripple| ripple.phase != Md3RipplePhase::Idle);
    (pressed, splash)
}

#[test]
fn a_held_finger_shows_the_press_after_the_deadline() {
    let (mut app, window, item, centre) = destination();
    touch(&mut app, window, TouchPhase::Started, centre);
    app.update();
    app.update();
    assert_eq!(looks(&app, item), (false, false), "nothing before 100 ms");
    for _ in 0..6 {
        app.update();
    }
    assert_eq!(looks(&app, item), (true, true));
}

#[test]
fn a_quick_tap_still_splashes() {
    let (mut app, window, item, centre) = destination();
    touch(&mut app, window, TouchPhase::Started, centre);
    app.update();
    touch(&mut app, window, TouchPhase::Ended, centre);
    app.update();
    app.update();
    assert!(looks(&app, item).1, "the splash starts at the release");
}

#[test]
fn a_swipe_before_the_deadline_shows_nothing() {
    let (mut app, window, item, centre) = destination();
    touch(&mut app, window, TouchPhase::Started, centre);
    app.update();
    touch(
        &mut app,
        window,
        TouchPhase::Moved,
        centre + Vec2::new(25.0, 0.0),
    );
    for _ in 0..8 {
        app.update();
    }
    assert_eq!(looks(&app, item), (false, false));
}
