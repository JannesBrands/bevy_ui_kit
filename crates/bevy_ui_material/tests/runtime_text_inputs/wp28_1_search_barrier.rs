//! WP-28-1/F-19-Rest: the search view's transparent barrier portal,
//! outside-tap dismissal, and Escape continuity.
//!
//! Flutter's `_SearchViewRoute` is a `PopupRoute` with
//! `barrierDismissible: true` and a transparent `barrierColor`
//! (`search_anchor.dart:587,662,665`). The barrier must be a transparent
//! full-viewport foundation `OverlayPortal` scrim, an outside tap must
//! collapse `Md3SearchState` exactly once (`Md3SearchViewClosed` once and
//! the route despawned after the 600 ms pop), and Escape must keep
//! closing the view once.

use super::common::{
    children_of, hit_data, pointer, press_logical_key, search_state, settle, spawn_ui, test_app,
    tick,
};
use super::{find_marked, focus};

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::input::keyboard::{Key, KeyCode};
use bevy::input_focus::FocusCause;
use bevy::picking::events::{PointerClick, PointerPress};
use bevy::picking::pointer::PointerButton;
use bevy::ui::{BackgroundColor, Node, PositionType, Val};
use bevy_ui_foundation::OverlayPortal;

use bevy_ui_material::components::text_inputs::{
    Md3Search, Md3SearchItem, Md3SearchViewBarrier, Md3SearchViewPanel,
};
use bevy_ui_material::core::events::Md3SearchViewClosed;

fn spawn_expanded_search(app: &mut bevy::app::App) -> Entity {
    spawn_ui(app, |parent, theme| {
        Md3Search::new()
            .full_screen(false)
            .expanded(true)
            .suggestions([Md3SearchItem::new("Documents")])
            .spawn(parent, theme)
    })
}

fn observe_closed(app: &mut bevy::app::App, search: Entity) -> Arc<Mutex<Vec<Entity>>> {
    let closed: Arc<Mutex<Vec<Entity>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&closed);
    app.world_mut()
        .entity_mut(search)
        .observe(move |event: On<Md3SearchViewClosed>| {
            sink.lock().expect("closed log").push(event.entity);
        });
    closed
}

fn find_barrier(app: &bevy::app::App, search: Entity) -> Option<Entity> {
    app.world().iter_entities().find_map(|entity| {
        entity
            .get::<Md3SearchViewBarrier>()
            .filter(|barrier| barrier.owner == search)
            .map(|_| entity.id())
    })
}

fn click_barrier(app: &mut bevy::app::App, barrier: Entity) {
    app.world_mut().trigger(PointerClick {
        entity: barrier,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
        duration: Duration::ZERO,
        count: 1,
    });
    app.update();
}

#[test]
fn search_view_spawns_transparent_barrier_portal_around_panel() {
    let mut app = test_app();
    let search = spawn_expanded_search(&mut app);
    settle(&mut app);

    let barrier = find_barrier(&app, search).expect("barrier spawned");
    let panel = find_marked::<Md3SearchViewPanel>(&app, search).expect("panel spawned");
    let node = app.world().get::<Node>(barrier).expect("barrier node");
    assert_eq!(
        node.position_type,
        PositionType::Absolute,
        "barrier overlays the viewport"
    );
    assert_eq!(node.left, Val::Px(0.0));
    assert_eq!(node.top, Val::Px(0.0));
    assert_eq!(node.width, Val::Percent(100.0), "full-route width");
    assert_eq!(node.height, Val::Percent(100.0), "full-route height");
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(barrier)
            .expect("barrier background")
            .0,
        Color::NONE,
        "Flutter's SearchView barrierColor is transparent"
    );
    let portal = app
        .world()
        .get::<OverlayPortal>(barrier)
        .expect("barrier portal");
    assert!(
        !portal.dismiss_on_scrim,
        "the state-driven click observer owns dismissal so the 600 ms pop stays visible"
    );
    assert!(
        !portal.dismiss_on_escape,
        "Escape stays on the search dispatch"
    );
    let barrier_parent = app
        .world()
        .get::<ChildOf>(barrier)
        .expect("barrier parent")
        .parent();
    let mut root = search;
    while let Some(parent) = app.world().get::<ChildOf>(root).map(ChildOf::parent) {
        root = parent;
    }
    assert_eq!(
        barrier_parent, root,
        "barrier is mounted at the viewport/route root, outside the search root"
    );
    assert_ne!(barrier_parent, search);
    assert_eq!(
        app.world()
            .get::<ChildOf>(panel)
            .expect("panel parent")
            .parent(),
        search,
        "panel stays mounted under the search root"
    );
}

#[test]
fn search_barrier_outside_tap_closes_exactly_once_and_despawns_route() {
    let mut app = test_app();
    let search = spawn_expanded_search(&mut app);
    settle(&mut app);
    let barrier = find_barrier(&app, search).expect("barrier");
    let closed = observe_closed(&mut app, search);

    click_barrier(&mut app, barrier);
    assert!(
        !search_state(&app, search).expanded,
        "outside tap closes the view"
    );
    assert_eq!(
        *closed.lock().expect("closed log"),
        vec![search],
        "exactly one Closed event for the outside tap"
    );

    // A repeated tap while the close transition runs is a no-op.
    click_barrier(&mut app, barrier);
    assert!(!search_state(&app, search).expanded);
    assert_eq!(
        *closed.lock().expect("closed log"),
        vec![search],
        "repeated outside taps never double-dismiss"
    );

    for _ in 0..3 {
        tick(&mut app, Duration::from_millis(250));
    }
    assert_eq!(
        children_of(&app, search).len(),
        1,
        "barrier and panel despawn together after the 600 ms pop"
    );
    assert!(find_barrier(&app, search).is_none());
    assert!(find_marked::<Md3SearchViewPanel>(&app, search).is_none());
}

#[test]
fn search_outside_press_on_unrelated_widget_closes_once() {
    let mut app = test_app();
    let search = spawn_expanded_search(&mut app);
    settle(&mut app);
    let closed = observe_closed(&mut app, search);
    let outside = app.world_mut().spawn(Node::default()).id();
    app.world_mut().trigger(PointerPress {
        entity: outside,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
        count: 1,
    });
    app.update();
    assert!(
        !search_state(&app, search).expanded,
        "an outside press dismisses the open search view like Flutter's modal barrier"
    );
    assert_eq!(*closed.lock().expect("closed log"), vec![search]);
}

#[test]
fn search_barrier_keeps_escape_dismissal_working_once() {
    let mut app = test_app();
    let search = spawn_expanded_search(&mut app);
    settle(&mut app);
    let closed = observe_closed(&mut app, search);

    focus(&mut app, search, FocusCause::Pressed);
    press_logical_key(&mut app, KeyCode::Escape, Key::Escape);
    assert!(
        !search_state(&app, search).expanded,
        "Escape closes the view"
    );
    assert_eq!(
        *closed.lock().expect("closed log"),
        vec![search],
        "Escape reports one Closed event"
    );
    assert!(
        find_marked::<Md3SearchViewPanel>(&app, search).is_some(),
        "the panel stays mounted during the pop transition"
    );

    for _ in 0..3 {
        tick(&mut app, Duration::from_millis(250));
    }
    assert!(find_barrier(&app, search).is_none());
    assert!(find_marked::<Md3SearchViewPanel>(&app, search).is_none());
    assert_eq!(
        *closed.lock().expect("closed log"),
        vec![search],
        "closing stays single-shot"
    );
}
