use super::common::{pointer, spawn_ui, test_app_with_keyboard, test_app_with_step, tick};

use super::{destinations, finish_drawer_settle, subtree};

use bevy::app::App;
use bevy::color::Color;
use std::time::Duration;

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::With;

use bevy::picking::Pickable;
use bevy::picking::events::{PointerDrag, PointerDragEnd};

use bevy::picking::pointer::PointerButton;
use bevy::prelude::Node;

use bevy::ui::{BackgroundColor, Display, PositionType, UiTransform, Val};

use bevy_ui_material::components::navigation::{
    Md3NavigationDrawer, Md3NavigationDrawerEdgeStrip, Md3NavigationDrawerPlacement,
    Md3NavigationDrawerRevealMode, Md3NavigationDrawerVariant, Md3NavigationState,
    NAVIGATION_DRAWER_EDGE_DRAG_WIDTH_DP,
};

use bevy_ui_material::foundations::theme::{LayoutDirection, Md3Theme};

/// Returns every closed-drawer edge-drag strip in the world.
fn drawer_edge_strips(app: &mut App) -> Vec<Entity> {
    let world = app.world_mut();
    let mut query = world.query_filtered::<Entity, With<Md3NavigationDrawerEdgeStrip>>();
    query.iter(world).collect()
}

/// Returns the horizontal pixel translation of a drawer panel.
fn drawer_translation_x(app: &App, drawer: Entity) -> f32 {
    match app
        .world()
        .entity(drawer)
        .get::<UiTransform>()
        .expect("drawer transform")
        .translation
        .x
    {
        Val::Px(x) => x,
        other => panic!("translation in pixels, got {other:?}"),
    }
}

#[test]
fn drawer_panel_drag_moves_the_progress_and_release_flings() {
    // Translation opt-in: this suite asserts slide geometry; the
    // default WidthFactor painting is covered by `md_nav_wp21`.
    let mut app = test_app_with_keyboard();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .open(false)
            .reveal_mode(Md3NavigationDrawerRevealMode::Translation)
            .spawn(parent, theme)
    });
    app.update();
    let translation_x = |app: &App| match app
        .world()
        .entity(drawer)
        .get::<UiTransform>()
        .expect("drawer transform")
        .translation
        .x
    {
        Val::Px(x) => x,
        other => panic!("translation in pixels, got {other:?}"),
    };
    assert_eq!(translation_x(&app), -304.0);

    // Drag the panel 200 dp right: progress ≈ 0.66, held by the drag.
    app.world_mut().trigger(PointerDrag {
        entity: drawer,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: bevy::math::Vec2::new(200.0, 0.0),
        delta: bevy::math::Vec2::new(200.0, 0.0),
    });
    app.update();
    let dragged = translation_x(&app);
    assert!(
        (dragged - (-104.0)).abs() < 2.0,
        "the drag moves the panel by the pointer delta, got {dragged}"
    );
    assert_eq!(
        app.world()
            .entity(drawer)
            .get::<Node>()
            .expect("dragged drawer node")
            .display,
        Display::Flex
    );

    // Release with fling velocity: the drawer settles open from here.
    app.world_mut().trigger(PointerDragEnd {
        entity: drawer,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: bevy::math::Vec2::new(200.0, 0.0),
    });
    tick(&mut app, Duration::from_millis(100));
    let settling = translation_x(&app);
    assert!(
        settling > dragged && settling < 0.0,
        "the fling continues the drag motion, got {settling}"
    );
    finish_drawer_settle(&mut app);
    assert_eq!(translation_x(&app), 0.0);
    assert!(
        app.world()
            .entity(drawer)
            .get::<Md3NavigationState>()
            .expect("drawer state")
            .drawer_open
    );

    // Drag most of the way shut and release: the fling closes it.
    app.world_mut().trigger(PointerDrag {
        entity: drawer,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: bevy::math::Vec2::new(-260.0, 0.0),
        delta: bevy::math::Vec2::new(-260.0, 0.0),
    });
    app.world_mut().trigger(PointerDragEnd {
        entity: drawer,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: bevy::math::Vec2::new(-260.0, 0.0),
    });
    finish_drawer_settle(&mut app);
    assert_eq!(translation_x(&app), -304.0);
    assert!(
        !app.world()
            .entity(drawer)
            .get::<Md3NavigationState>()
            .expect("drawer state")
            .drawer_open
    );
}

#[test]
fn navigation_drawer_edge_strip_spawns_when_closed_and_hides_when_open() {
    let mut app = test_app_with_keyboard();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .open(false)
            .spawn(parent, theme)
    });
    app.update();

    // Flutter's dismissed drawer collapses to a translucent 20 dp edge
    // detector (`drawer.dart:663-679`): a sibling of the hidden panel, since
    // a child of the `Display::None` panel could never be picked.
    let strips = drawer_edge_strips(&mut app);
    assert_eq!(strips.len(), 1);
    let strip = strips[0];
    let strip_state = *app
        .world()
        .entity(strip)
        .get::<Md3NavigationDrawerEdgeStrip>()
        .expect("edge strip");
    assert_eq!(strip_state.owner, drawer);
    assert!(strip_state.enabled);
    let strip_parent = app
        .world()
        .entity(strip)
        .get::<ChildOf>()
        .expect("strip parent")
        .parent();
    let drawer_parent = app
        .world()
        .entity(drawer)
        .get::<ChildOf>()
        .expect("drawer parent")
        .parent();
    assert_eq!(strip_parent, drawer_parent);
    assert_ne!(strip_parent, drawer);

    assert_eq!(
        app.world()
            .entity(strip)
            .get::<Node>()
            .expect("strip node")
            .width,
        Val::Px(NAVIGATION_DRAWER_EDGE_DRAG_WIDTH_DP),
        "the edge strip is Flutter's `_kEdgeDragWidth` wide"
    );
    assert_eq!(
        app.world()
            .entity(strip)
            .get::<Node>()
            .expect("strip node")
            .width,
        Val::Px(20.0)
    );
    assert_eq!(
        app.world()
            .entity(strip)
            .get::<Node>()
            .expect("strip node")
            .height,
        Val::Percent(100.0),
        "the strip spans the full height like `SizedBox(height: double.infinity)`"
    );
    let node = app.world().entity(strip).get::<Node>().expect("strip node");
    assert_eq!(node.position_type, PositionType::Absolute);
    assert_eq!(node.left, Val::Px(0.0));
    assert_eq!(node.right, Val::Auto);
    assert_eq!(node.top, Val::Px(0.0));
    assert_eq!(node.display, Display::Flex);
    assert_eq!(
        app.world()
            .entity(strip)
            .get::<BackgroundColor>()
            .expect("strip background")
            .0,
        Color::NONE,
        "the strip paints nothing (translucent hit area)"
    );
    assert_eq!(
        app.world().entity(strip).get::<Pickable>(),
        Some(&Pickable::default())
    );
    assert!(
        !app.world()
            .entity(drawer)
            .get::<Md3NavigationState>()
            .expect("drawer state")
            .drawer_open
    );

    // A programmatic/keyboard open hides the strip immediately (even on the
    // frozen first frame, before the settle moves), so it cannot block the
    // panel's own interactions.
    app.world_mut()
        .entity_mut(drawer)
        .get_mut::<Md3NavigationState>()
        .expect("drawer state")
        .set_drawer_open(true);
    app.update();
    assert_eq!(
        app.world()
            .entity(strip)
            .get::<Node>()
            .expect("strip node")
            .display,
        Display::None,
        "the strip hides as soon as the drawer opens programmatically"
    );
    assert_eq!(
        app.world().entity(strip).get::<Pickable>(),
        Some(&Pickable::IGNORE)
    );
    finish_drawer_settle(&mut app);
    assert_eq!(
        app.world()
            .entity(strip)
            .get::<Node>()
            .expect("strip node")
            .display,
        Display::None,
        "the settled-open drawer keeps the strip hidden"
    );

    // Closing at runtime brings the strip back once the settle reaches zero.
    app.world_mut()
        .entity_mut(drawer)
        .get_mut::<Md3NavigationState>()
        .expect("drawer state")
        .set_drawer_open(false);
    finish_drawer_settle(&mut app);
    assert_eq!(
        app.world()
            .entity(strip)
            .get::<Node>()
            .expect("strip node")
            .display,
        Display::Flex,
        "the strip returns when the drawer is fully closed again"
    );
    assert_eq!(
        app.world().entity(strip).get::<Pickable>(),
        Some(&Pickable::default())
    );
}

#[test]
fn navigation_drawer_edge_strip_disabled_hides_and_ignores_drag() {
    let mut app = test_app_with_keyboard();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .open(false)
            .enable_open_drag_gesture(false)
            .reveal_mode(Md3NavigationDrawerRevealMode::Translation)
            .spawn(parent, theme)
    });
    app.update();

    let strips = drawer_edge_strips(&mut app);
    assert_eq!(strips.len(), 1);
    let strip = strips[0];
    let strip_state = *app
        .world()
        .entity(strip)
        .get::<Md3NavigationDrawerEdgeStrip>()
        .expect("edge strip");
    assert_eq!(strip_state.owner, drawer);
    assert!(!strip_state.enabled);
    let node = app.world().entity(strip).get::<Node>().expect("strip node");
    assert_eq!(node.width, Val::Px(NAVIGATION_DRAWER_EDGE_DRAG_WIDTH_DP));
    assert_eq!(node.height, Val::Percent(100.0));
    assert_eq!(node.position_type, PositionType::Absolute);
    assert_eq!(node.left, Val::Px(0.0));
    assert_eq!(
        node.display,
        Display::None,
        "the disabled strip keeps its geometry but stays out of layout"
    );
    assert_eq!(
        app.world().entity(strip).get::<Pickable>(),
        Some(&Pickable::IGNORE)
    );

    // Even a direct drag event on the hidden strip must not move the panel:
    // `enableOpenDragGesture: false` removes the edge gesture entirely
    // (`drawer.dart:664`).
    app.world_mut().trigger(PointerDrag {
        entity: strip,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: bevy::math::Vec2::new(200.0, 0.0),
        delta: bevy::math::Vec2::new(200.0, 0.0),
    });
    app.world_mut().trigger(PointerDragEnd {
        entity: strip,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: bevy::math::Vec2::new(200.0, 0.0),
    });
    app.update();
    assert!(
        !app.world()
            .entity(drawer)
            .get::<Md3NavigationState>()
            .expect("drawer state")
            .drawer_open
    );
    assert_eq!(drawer_translation_x(&app, drawer), -304.0);

    // Re-enabling at runtime revives the strip without respawning the drawer.
    app.world_mut()
        .entity_mut(strip)
        .get_mut::<Md3NavigationDrawerEdgeStrip>()
        .expect("edge strip")
        .enabled = true;
    app.update();
    assert_eq!(
        app.world()
            .entity(strip)
            .get::<Node>()
            .expect("strip node")
            .display,
        Display::Flex
    );
    assert_eq!(
        app.world().entity(strip).get::<Pickable>(),
        Some(&Pickable::default())
    );
}

#[test]
fn navigation_drawer_edge_strip_drag_opens_and_release_settles() {
    let mut app = test_app_with_keyboard();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .open(false)
            .reveal_mode(Md3NavigationDrawerRevealMode::Translation)
            .spawn(parent, theme)
    });
    app.update();
    let strip = drawer_edge_strips(&mut app)[0];
    assert_eq!(
        app.world()
            .entity(strip)
            .get::<Node>()
            .expect("strip node")
            .display,
        Display::Flex
    );
    assert_eq!(drawer_translation_x(&app, drawer), -304.0);

    // Drag right from the strip: the panel follows the finger exactly like
    // the panel drag (200 dp of the 304 dp width -> progress ≈ 0.66).
    app.world_mut().trigger(PointerDrag {
        entity: strip,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: bevy::math::Vec2::new(200.0, 0.0),
        delta: bevy::math::Vec2::new(200.0, 0.0),
    });
    app.update();
    let dragged = drawer_translation_x(&app, drawer);
    assert!(
        (dragged - (-104.0)).abs() < 2.0,
        "the strip drag moves the panel by the pointer delta, got {dragged}"
    );
    assert_eq!(
        app.world()
            .entity(drawer)
            .get::<Node>()
            .expect("drawer node")
            .display,
        Display::Flex,
        "the panel mounts as soon as the edge drag reveals it"
    );
    assert!(
        app.world()
            .entity(drawer)
            .get::<Md3NavigationState>()
            .expect("drawer state")
            .drawer_open,
        "crossing the half-way threshold reports the drawer open mid-drag"
    );
    assert_eq!(
        app.world()
            .entity(strip)
            .get::<Node>()
            .expect("strip node")
            .display,
        Display::Flex,
        "the strip stays pickable while its own drag owns the gesture"
    );

    // Release with fling velocity: the drawer settles open and the strip
    // hands hit-testing back to the panel.
    app.world_mut().trigger(PointerDragEnd {
        entity: strip,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: bevy::math::Vec2::new(200.0, 0.0),
    });
    tick(&mut app, Duration::from_millis(100));
    let settling = drawer_translation_x(&app, drawer);
    assert!(
        settling > dragged && settling < 0.0,
        "the fling continues the drag motion, got {settling}"
    );
    finish_drawer_settle(&mut app);
    assert_eq!(drawer_translation_x(&app, drawer), 0.0);
    assert!(
        app.world()
            .entity(drawer)
            .get::<Md3NavigationState>()
            .expect("drawer state")
            .drawer_open
    );
    assert_eq!(
        app.world()
            .entity(strip)
            .get::<Node>()
            .expect("strip node")
            .display,
        Display::None,
        "the settled-open drawer hides the strip again"
    );

    // A short, slow strip drag that never crosses the half-way threshold
    // settles closed on release (the panel drag's `_settle` position rule).
    app.world_mut()
        .entity_mut(drawer)
        .get_mut::<Md3NavigationState>()
        .expect("drawer state")
        .set_drawer_open(false);
    finish_drawer_settle(&mut app);
    assert_eq!(drawer_translation_x(&app, drawer), -304.0);
    assert_eq!(
        app.world()
            .entity(strip)
            .get::<Node>()
            .expect("strip node")
            .display,
        Display::Flex
    );
    app.world_mut().trigger(PointerDrag {
        entity: strip,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: bevy::math::Vec2::new(20.0, 0.0),
        delta: bevy::math::Vec2::new(20.0, 0.0),
    });
    app.update();
    let nudged = drawer_translation_x(&app, drawer);
    assert!(
        (nudged - (-284.0)).abs() < 2.0,
        "the short drag nudges the panel by 20 dp, got {nudged}"
    );
    assert!(
        !app.world()
            .entity(drawer)
            .get::<Md3NavigationState>()
            .expect("drawer state")
            .drawer_open
    );
    app.world_mut().trigger(PointerDragEnd {
        entity: strip,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: bevy::math::Vec2::new(20.0, 0.0),
    });
    finish_drawer_settle(&mut app);
    assert_eq!(drawer_translation_x(&app, drawer), -304.0);
    assert!(
        !app.world()
            .entity(drawer)
            .get::<Md3NavigationState>()
            .expect("drawer state")
            .drawer_open,
        "the slow short release settles closed"
    );
    assert_eq!(
        app.world()
            .entity(strip)
            .get::<Node>()
            .expect("strip node")
            .display,
        Display::Flex,
        "the closed drawer exposes its edge strip again"
    );
}

#[test]
fn navigation_drawer_edge_strip_mirrors_to_the_right_edge_in_rtl() {
    let mut app = test_app_with_keyboard();
    // RTL: Flutter anchors the edge detector to the right edge and a
    // leftwards drag opens (`drawer.dart:653-661`, `_directionFactor`).
    app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Rtl;
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .open(false)
            .reveal_mode(Md3NavigationDrawerRevealMode::Translation)
            .spawn(parent, theme)
    });
    app.update();
    let strip = drawer_edge_strips(&mut app)[0];
    let node = app.world().entity(strip).get::<Node>().expect("strip node");
    assert_eq!(node.width, Val::Px(NAVIGATION_DRAWER_EDGE_DRAG_WIDTH_DP));
    assert_eq!(node.right, Val::Px(0.0), "RTL anchors the strip right");
    assert_eq!(node.left, Val::Auto);
    assert_eq!(node.display, Display::Flex);
    assert_eq!(drawer_translation_x(&app, drawer), 304.0);

    app.world_mut().trigger(PointerDrag {
        entity: strip,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: bevy::math::Vec2::new(-200.0, 0.0),
        delta: bevy::math::Vec2::new(-200.0, 0.0),
    });
    app.update();
    let dragged = drawer_translation_x(&app, drawer);
    assert!(
        (dragged - 104.0).abs() < 2.0,
        "the RTL strip drag reveals the panel from the right, got {dragged}"
    );
    app.world_mut().trigger(PointerDragEnd {
        entity: strip,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: bevy::math::Vec2::new(-200.0, 0.0),
    });
    finish_drawer_settle(&mut app);
    assert_eq!(drawer_translation_x(&app, drawer), 0.0);
    assert!(
        app.world()
            .entity(drawer)
            .get::<Md3NavigationState>()
            .expect("drawer state")
            .drawer_open
    );
    assert_eq!(
        app.world()
            .entity(strip)
            .get::<Node>()
            .expect("strip node")
            .display,
        Display::None
    );
}

use bevy::picking::events::PointerDragStart;

/// A drag that starts on a destination item (not the panel surface or the
/// edge strip) bubbles to the panel observer, moves the panel with the
/// finger, and the release fling settles the drawer open.
#[test]
fn drawer_drag_started_on_destination_item_settles_on_release() {
    let mut app = test_app_with_keyboard();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .open(false)
            .reveal_mode(Md3NavigationDrawerRevealMode::Translation)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(drawer_translation_x(&app, drawer), -304.0);

    // The destination item is a child of the panel; the drag must start
    // there and still drive the panel.
    let item = children_of_items(&app, drawer)
        .into_iter()
        .next()
        .expect("first destination item");

    app.world_mut().trigger(PointerDragStart {
        entity: item,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: super::common::hit_data(),
    });
    app.world_mut().trigger(PointerDrag {
        entity: item,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: bevy::math::Vec2::new(200.0, 0.0),
        delta: bevy::math::Vec2::new(200.0, 0.0),
    });
    app.update();
    let dragged = drawer_translation_x(&app, drawer);
    assert!(
        (dragged - (-104.0)).abs() < 2.0,
        "the item drag moves the panel by the pointer delta, got {dragged}"
    );

    app.world_mut().trigger(PointerDragEnd {
        entity: item,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: bevy::math::Vec2::new(200.0, 0.0),
    });
    tick(&mut app, Duration::from_millis(100));
    let settling = drawer_translation_x(&app, drawer);
    assert!(
        settling > dragged && settling < 0.0,
        "the release fling continues the item drag, got {settling}"
    );
    finish_drawer_settle(&mut app);
    assert_eq!(drawer_translation_x(&app, drawer), 0.0);
    assert!(
        app.world()
            .entity(drawer)
            .get::<Md3NavigationState>()
            .expect("drawer state")
            .drawer_open,
        "the item-started drag settles the drawer open"
    );
}

/// The release fling reads the windowed velocity estimate — the average of
/// the last three `(delta, dt)` samples — not the latest sample and not the
/// whole gesture. Four 100 ms samples (−0.5, +0.9, +0.9, −1.2 in progress
/// units) leave the window at (+0.9 +0.9 −1.2) / 0.3 s = +2.0 progress/s, a
/// forward fling, even though the last sample is strongly backward, the
/// whole-gesture average is only +0.25/s, and the panel sits fully closed
/// (progress 0) at release.
#[test]
fn drawer_drag_windowed_velocity_averages_last_three_samples() {
    let mut app = test_app_with_step(Duration::from_millis(100));
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .open(true)
            .reveal_mode(Md3NavigationDrawerRevealMode::Translation)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(drawer_translation_x(&app, drawer), 0.0);

    for delta_dp in [-152.0, 273.6, 273.6, -364.8] {
        app.world_mut().trigger(PointerDrag {
            entity: drawer,
            pointer: pointer(),
            button: PointerButton::Primary,
            distance: bevy::math::Vec2::new(delta_dp, 0.0),
            delta: bevy::math::Vec2::new(delta_dp, 0.0),
        });
        app.update();
    }
    assert!(
        (drawer_translation_x(&app, drawer) - (-304.0)).abs() < 2.0,
        "the last drag leaves the panel fully closed, got {}",
        drawer_translation_x(&app, drawer)
    );
    assert!(
        !app.world()
            .entity(drawer)
            .get::<Md3NavigationState>()
            .expect("drawer state")
            .drawer_open,
        "below the half-way threshold the drag reports closed"
    );

    app.world_mut().trigger(PointerDragEnd {
        entity: drawer,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: bevy::math::Vec2::new(-364.8, 0.0),
    });
    finish_drawer_settle(&mut app);
    assert_eq!(drawer_translation_x(&app, drawer), 0.0);
    assert!(
        app.world()
            .entity(drawer)
            .get::<Md3NavigationState>()
            .expect("drawer state")
            .drawer_open,
        "the windowed +2.0/s release velocity flings the drawer open"
    );
}

/// A frozen (zero-dt) clock records drag samples over the nominal 100 ms
/// step instead of dividing by zero: a single 48 dp nudge reads
/// (48/304)/0.1 ≈ 1.58 progress/s, clearing the 365/304 ≈ 1.20 fling
/// threshold, so the release flings open from progress ≈0.16 — far below
/// the half-way settle threshold.
#[test]
fn drawer_drag_zero_dt_uses_nominal_tenth_second_velocity() {
    let mut app = test_app_with_keyboard();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .open(false)
            .reveal_mode(Md3NavigationDrawerRevealMode::Translation)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(drawer_translation_x(&app, drawer), -304.0);

    app.world_mut().trigger(PointerDrag {
        entity: drawer,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: bevy::math::Vec2::new(48.0, 0.0),
        delta: bevy::math::Vec2::new(48.0, 0.0),
    });
    app.update();
    let dragged = drawer_translation_x(&app, drawer);
    assert!(
        (dragged - (-256.0)).abs() < 2.0,
        "the nudge moves the panel by the pointer delta, got {dragged}"
    );
    assert!(
        !app.world()
            .entity(drawer)
            .get::<Md3NavigationState>()
            .expect("drawer state")
            .drawer_open,
        "the nudge stays below the half-way threshold mid-drag"
    );

    app.world_mut().trigger(PointerDragEnd {
        entity: drawer,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: bevy::math::Vec2::new(48.0, 0.0),
    });
    finish_drawer_settle(&mut app);
    assert_eq!(drawer_translation_x(&app, drawer), 0.0);
    assert!(
        app.world()
            .entity(drawer)
            .get::<Md3NavigationState>()
            .expect("drawer state")
            .drawer_open,
        "the nominal-step velocity flings the drawer open on release"
    );
}

/// Destination items rendered by `drawer`, in destination order.
/// Md-nav WP-3 (NAV-06): items nest below the scroll wrapper, so the
/// search walks the whole subtree instead of direct children.
fn children_of_items(app: &App, drawer: Entity) -> Vec<Entity> {
    use bevy_ui_material::components::navigation::Md3NavigationItem;
    let mut items: Vec<(Entity, usize)> = subtree(app, drawer)
        .into_iter()
        .filter_map(|entity| {
            app.world()
                .entity(entity)
                .get::<Md3NavigationItem>()
                .map(|item| (entity, item.index))
        })
        .collect();
    items.sort_by_key(|(_, index)| *index);
    items.into_iter().map(|(entity, _)| entity).collect()
}

#[test]
fn end_drawer_opens_leftwards_from_its_strip_and_closes_rightwards() {
    let mut app = test_app_with_keyboard();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .placement(Md3NavigationDrawerPlacement::End)
            .open(false)
            .reveal_mode(Md3NavigationDrawerRevealMode::Translation)
            .spawn(parent, theme)
    });
    app.update();
    let strip = drawer_edge_strips(&mut app)[0];
    assert_eq!(drawer_translation_x(&app, drawer), 304.0);

    app.world_mut().trigger(PointerDrag {
        entity: strip,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: bevy::math::Vec2::new(-200.0, 0.0),
        delta: bevy::math::Vec2::new(-200.0, 0.0),
    });
    app.update();
    let opened = drawer_translation_x(&app, drawer);
    assert!((opened - 104.0).abs() < 2.0, "got {opened}");

    // The panel drag uses the same direction: rightwards closes it again.
    app.world_mut().trigger(PointerDrag {
        entity: drawer,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: bevy::math::Vec2::new(100.0, 0.0),
        delta: bevy::math::Vec2::new(100.0, 0.0),
    });
    app.update();
    let closing = drawer_translation_x(&app, drawer);
    assert!((closing - 204.0).abs() < 2.0, "got {closing}");
}
