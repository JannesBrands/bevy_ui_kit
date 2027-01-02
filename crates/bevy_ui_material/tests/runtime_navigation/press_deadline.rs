//! The press deadline (#397): a finger on a contested ink surface shows
//! nothing for `kPressTimeout`, then splash and pressed look together.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::ecs::world::World;
use bevy::input::touch::TouchPhase;
use bevy::math::Vec2;
use bevy::time::TimeUpdateStrategy;

use bevy_ui_foundation::{DismissibleState, ScrollViewState};
use bevy_ui_material::components::actions::buttons::Md3CommonButton;
use bevy_ui_material::components::communication::Md3Tooltip;
use bevy_ui_material::components::navigation::{Md3NavigationBar, Md3NavigationDestination};
use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::core::events::Activate;
use bevy_ui_material::core::interaction::{Md3InteractionState, Md3LongPressable};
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

/// A common button under `wrap`, which adds what competes with it.
fn button_in(wrap: impl FnOnce(&mut World, Entity, Entity)) -> (App, Entity, Entity, Vec2) {
    let (mut app, window) = picking_app();
    let theme = app.world().resource::<Md3Theme>().clone();
    let (root, button) = {
        let mut commands = app.world_mut().commands();
        let root = commands.spawn(bevy::ui::Node::default()).id();
        let button = Md3CommonButton::new("Press").spawn(&mut commands, root, &theme);
        (root, button)
    };
    app.world_mut().flush();
    wrap(app.world_mut(), root, button);
    app.update();
    let (centre, _) = settle_rect(&mut app, button);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        20,
    )));
    (app, window, button, centre)
}

/// Whether the press shows 40 ms after the finger went down.
fn shows_at_once(wrap: impl FnOnce(&mut World, Entity, Entity)) -> bool {
    let (mut app, window, button, centre) = button_in(wrap);
    touch(&mut app, window, TouchPhase::Started, centre);
    app.update();
    app.update();
    let early = looks(&app, button);
    for _ in 0..6 {
        app.update();
    }
    assert_eq!(looks(&app, button), (true, true), "shows after 100 ms");
    early == (true, true)
}

/// #411: each competitor Flutter measures holds the press back.
#[test]
fn competitors_of_a_button_hold_its_press_back() {
    assert!(shows_at_once(|_, _, _| {}), "nothing competes");
    assert!(!shows_at_once(|world, _, button| {
        world.entity_mut(button).insert(Md3LongPressable);
    }));
    assert!(!shows_at_once(|world, root, _| {
        world.entity_mut(root).insert(DismissibleState::default());
    }));
    assert!(!shows_at_once(|world, _, button| {
        let theme = world.resource::<Md3Theme>().clone();
        let _ = Md3Tooltip::plain("Tip").spawn(&mut world.commands(), button, &theme);
        world.flush();
    }));
    assert!(!shows_at_once(|world, root, _| {
        let mut scroll = ScrollViewState::default();
        scroll.always_scrollable = true;
        world.entity_mut(root).insert(scroll);
    }));
}

/// Holds a finger on the button past the long press and lifts it; returns
/// whether it still looked pressed and how often it activated.
fn long_hold(wrap: impl FnOnce(&mut World, Entity, Entity)) -> (bool, usize) {
    let (mut app, window, button, centre) = button_in(wrap);
    let taps = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&taps);
    app.world_mut()
        .entity_mut(button)
        .observe(move |_: On<Activate>| {
            sink.fetch_add(1, Ordering::Relaxed);
        });
    touch(&mut app, window, TouchPhase::Started, centre);
    for _ in 0..40 {
        app.update();
    }
    let pressed = looks(&app, button).0;
    touch(&mut app, window, TouchPhase::Ended, centre);
    app.update();
    app.update();
    (pressed, taps.load(Ordering::Relaxed))
}

/// #411: a competing long press wins after 500 ms; without one the held
/// button stays pressed and taps at the release.
#[test]
fn a_winning_long_press_ends_the_press_without_a_tap() {
    assert_eq!(long_hold(|_, _, _| {}), (true, 1));
    assert_eq!(
        long_hold(|world, _, button| {
            world.entity_mut(button).insert(Md3LongPressable);
        }),
        (false, 0)
    );
}
