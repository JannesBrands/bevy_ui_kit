//! WP-25-4 (NAV-14): bar/rail/drawer destinations join the foundation
//! directional feed (`AutoDirectionalNavigation`, WP-22-9/F-08) so
//! arrow keys step between them geometrically, like Flutter's
//! `FocusNode.focusInDirection` (`focus_manager.dart:1256`) bound to
//! the arrow keys by default (`focus_traversal.dart:2474`). Only
//! enabled destinations carry the marker; a disabled destination is
//! never an arrow target.

use super::common::{destinations, press_key_chord, spawn_ui, test_app, test_app_with_keyboard};
use super::{focus, items_of};

use bevy::app::App;
use bevy::camera::visibility::InheritedVisibility;
use bevy::ecs::entity::Entity;
use bevy::input::keyboard::KeyCode;
use bevy::input_focus::InputFocus;
use bevy::input_focus::directional_navigation::{DirectionalNavigationMap, NavNeighbor};
use bevy::math::{CompassOctant, Vec2};
use bevy::ui::auto_directional_navigation::AutoDirectionalNavigation;
use bevy::ui::{ComputedNode, ComputedUiTargetCamera, UiGlobalTransform};

use bevy_ui_material::components::navigation::{
    Md3NavigationBar, Md3NavigationDestination, Md3NavigationDrawer, Md3NavigationRail,
};

/// Three destinations with the middle one disabled.
fn destinations_with_disabled_middle() -> Vec<Md3NavigationDestination> {
    let mut destinations = destinations(3);
    destinations[1] = destinations[1].clone().disabled(true);
    destinations
}

/// Whether `item` carries the directional-feed marker.
fn carries_marker(app: &App, item: Entity) -> bool {
    app.world().get::<AutoDirectionalNavigation>(item).is_some()
}

/// Fakes headless layout geometry for `item` at `center` (the
/// foundation feed reads `ComputedNode`/`UiGlobalTransform`; no
/// `UiPlugin` layout pass runs in this harness), so the feed can
/// generate geometric edges between marked destinations.
fn fake_geometry(app: &mut App, item: Entity, center: Vec2, size: Vec2) {
    app.world_mut().entity_mut(item).insert((
        ComputedUiTargetCamera::default(),
        ComputedNode {
            size,
            ..ComputedNode::default()
        },
        UiGlobalTransform::from_translation(center),
        InheritedVisibility::VISIBLE,
    ));
}

/// Enabled bar/rail/drawer destinations carry the marker; the disabled
/// middle destination does not.
#[test]
fn wp25_destinations_carry_directional_marker_only_when_enabled() {
    let mut app = test_app();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations_with_disabled_middle()).spawn(parent, theme)
    });
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations_with_disabled_middle()).spawn(parent, theme)
    });
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations_with_disabled_middle()).spawn(parent, theme)
    });
    app.update();

    for (surface, owner) in [("bar", bar), ("rail", rail), ("drawer", drawer)] {
        let items = items_of(&app, owner);
        assert_eq!(items.len(), 3, "{surface}: three destinations spawned");
        assert!(
            carries_marker(&app, items[0].0),
            "{surface}: enabled destination 0 carries the marker"
        );
        assert!(
            !carries_marker(&app, items[1].0),
            "{surface}: disabled destination 1 carries no marker"
        );
        assert!(
            carries_marker(&app, items[2].0),
            "{surface}: enabled destination 2 carries the marker"
        );
    }
}

/// Bar destinations sit side by side: the feed generates East/West
/// edges between them (100 dp centres, 80×72 dp items) and one arrow
/// press steps focus exactly once, stopping at the edge instead of
/// wrapping (Flutter's `directionalTraversalEdgeBehavior: stop`).
#[test]
fn wp25_bar_destinations_arrow_navigate_horizontally() {
    let mut app = test_app_with_keyboard();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(3)).spawn(parent, theme)
    });
    app.update();
    let items: Vec<Entity> = items_of(&app, bar)
        .into_iter()
        .map(|(entity, _)| entity)
        .collect();
    assert_eq!(items.len(), 3);
    for (item, center_x) in items.iter().zip([40.0, 140.0, 240.0]) {
        fake_geometry(
            &mut app,
            *item,
            Vec2::new(center_x, 36.0),
            Vec2::new(80.0, 72.0),
        );
    }
    app.update();
    app.update();

    let map = app.world().resource::<DirectionalNavigationMap>();
    assert_eq!(
        map.get_neighbor(items[0], CompassOctant::East),
        NavNeighbor::Set(items[1]),
        "the foundation feed generated the East edge 0 -> 1"
    );
    assert_eq!(
        map.get_neighbor(items[2], CompassOctant::West),
        NavNeighbor::Set(items[1]),
        "the foundation feed generated the West edge 2 -> 1"
    );

    focus(&mut app, items[0]);
    app.update();
    press_key_chord(&mut app, KeyCode::ArrowRight, false);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(items[1]),
        "one ArrowRight steps exactly once to destination 1"
    );
    press_key_chord(&mut app, KeyCode::ArrowRight, false);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(items[2]),
        "a second ArrowRight steps to destination 2"
    );
    press_key_chord(&mut app, KeyCode::ArrowRight, false);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(items[2]),
        "at the last destination ArrowRight stops (no wrap)"
    );
    press_key_chord(&mut app, KeyCode::ArrowLeft, false);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(items[1]),
        "ArrowLeft steps back to destination 1"
    );
}

/// Rail destinations stack vertically: ArrowDown/ArrowUp step between
/// them through the same fed edges (100 dp centres, 56×56 dp items).
#[test]
fn wp25_rail_destinations_arrow_navigate_vertically() {
    let mut app = test_app_with_keyboard();
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3)).spawn(parent, theme)
    });
    app.update();
    let items: Vec<Entity> = items_of(&app, rail)
        .into_iter()
        .map(|(entity, _)| entity)
        .collect();
    assert_eq!(items.len(), 3);
    for (item, center_y) in items.iter().zip([28.0, 128.0, 228.0]) {
        fake_geometry(
            &mut app,
            *item,
            Vec2::new(28.0, center_y),
            Vec2::new(56.0, 56.0),
        );
    }
    app.update();
    app.update();

    let map = app.world().resource::<DirectionalNavigationMap>();
    assert_eq!(
        map.get_neighbor(items[0], CompassOctant::South),
        NavNeighbor::Set(items[1]),
        "the foundation feed generated the South edge 0 -> 1"
    );

    focus(&mut app, items[0]);
    app.update();
    press_key_chord(&mut app, KeyCode::ArrowDown, false);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(items[1]),
        "one ArrowDown steps exactly once to destination 1"
    );
    press_key_chord(&mut app, KeyCode::ArrowDown, false);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(items[2]),
        "a second ArrowDown steps to destination 2"
    );
    press_key_chord(&mut app, KeyCode::ArrowUp, false);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(items[1]),
        "ArrowUp steps back to destination 1"
    );
}

/// Issue #368: in RTL the bar container mirrors (destination 0 at
/// the right edge), and arrows are physical — `ArrowRight` at the
/// right edge stays, `ArrowLeft` steps to the next destination.
/// This is the shared-root behaviour after the Md3 directional
/// octant stopped mirroring in RTL (Flutter's directional
/// traversal is physical, `focus_traversal.dart`).
#[test]
fn wp25_bar_destinations_arrow_navigate_physically_in_rtl() {
    let mut app = test_app_with_keyboard();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(3)).spawn(parent, theme)
    });
    app.update();
    let items: Vec<Entity> = items_of(&app, bar)
        .into_iter()
        .map(|(entity, _)| entity)
        .collect();
    assert_eq!(items.len(), 3);
    // Mirrored geometry: destination 0 rightmost.
    for (item, center_x) in items.iter().zip([240.0, 140.0, 40.0]) {
        fake_geometry(
            &mut app,
            *item,
            Vec2::new(center_x, 36.0),
            Vec2::new(80.0, 72.0),
        );
    }
    app.update();
    app.update();

    focus(&mut app, items[0]);
    app.update();
    press_key_chord(&mut app, KeyCode::ArrowRight, false);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(items[0]),
        "rtl: ArrowRight at the right edge stays"
    );
    press_key_chord(&mut app, KeyCode::ArrowLeft, false);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(items[1]),
        "rtl: ArrowLeft steps to destination 1"
    );
    press_key_chord(&mut app, KeyCode::ArrowLeft, false);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(items[2]),
        "rtl: ArrowLeft steps to destination 2"
    );
    press_key_chord(&mut app, KeyCode::ArrowLeft, false);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(items[2]),
        "rtl: ArrowLeft at the left edge stays"
    );
    press_key_chord(&mut app, KeyCode::ArrowRight, false);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(items[1]),
        "rtl: ArrowRight steps back to destination 1"
    );
}
