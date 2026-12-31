//! md-nav WP-10 acceptance tests: rail expansion interpolation and
//! clipping, animated drawer pill, configured scrims, end placement,
//! and edge-drag width. Flutter refs inline.

use super::common::shared::node;
use super::common::{activate, press_pointer, spawn_ui, test_app_with_keyboard, tick};
use super::{destinations, indicator_of, items_of, scrims};

use std::time::Duration;

use bevy::color::{Alpha, Color};
use bevy::ecs::entity::Entity;
use bevy::prelude::Node;
use bevy::ui::{BackgroundColor, BorderRadius, Display, Overflow, Val};

use bevy_ui_material::components::navigation::{
    Md3NavigationDrawer, Md3NavigationDrawerEdgeStrip, Md3NavigationDrawerPlacement,
    Md3NavigationDrawerVariant, Md3NavigationRail, Md3NavigationRailMode, Md3NavigationScrim,
    Md3NavigationState,
};
use bevy_ui_material::foundations::theme::{LayoutDirection, Md3Theme};

fn px(value: Val) -> f32 {
    match value {
        Val::Px(px) => px,
        other => panic!("expected px, got {other:?}"),
    }
}

#[test]
fn wp10_rail_expansion_lerps_item_geometry_and_clips_root() {
    let mut app = test_app_with_keyboard();
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3)).spawn(parent, theme)
    });
    app.update();
    let items = items_of(&app, rail);
    let first_item = items[0].0;
    assert_eq!(
        px(node(&app, first_item).width),
        80.0,
        "collapsed item spans the full minWidth (`navigation_rail.dart:740-768`)"
    );
    assert_eq!(node(&app, rail).overflow, Overflow::visible());

    app.world_mut()
        .entity_mut(rail)
        .insert(Md3NavigationState::new(0).with_rail_expanded(true));
    // Half of the 200 ms controller (curved ~0.5 at raw 0.5).
    tick(&mut app, Duration::from_millis(100));
    app.update();
    let mid_width = px(node(&app, first_item).width);
    assert!(
        mid_width > 80.0 && mid_width < 256.0,
        "mid-expansion width strictly between ends, got {mid_width}"
    );
    assert_eq!(
        node(&app, rail).overflow,
        Overflow::clip(),
        "root clips during the transition"
    );

    for _ in 0..4 {
        tick(&mut app, Duration::from_millis(100));
    }
    app.update();
    assert_eq!(node(&app, first_item).width, Val::Percent(100.0));
    assert_eq!(node(&app, rail).overflow, Overflow::visible());
}

#[test]
fn wp10_drawer_selection_animates_the_pill() {
    let mut app = test_app_with_keyboard();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3)).spawn(parent, theme)
    });
    app.update();
    let items = items_of(&app, drawer);
    // The pill is a stadium: 28dp radius on the 56dp tile (Flutter's
    // indicatorShape StadiumBorder), its rounded ends inside the tile —
    // not a rectangle clipped at the tile edges.
    let pill_node = app
        .world()
        .entity(indicator_of(&app, items[0].0).expect("selected pill"))
        .get::<Node>()
        .expect("pill node");
    assert_eq!(pill_node.border_radius, BorderRadius::all(Val::Px(28.0)));

    activate(&mut app, items[2].0);
    // One short step into the 500 ms / 100 ms fade controllers: the
    // incoming pill is partially transparent, the outgoing still mostly
    // painted — no instant snap.
    tick(&mut app, Duration::from_millis(16));
    tick(&mut app, Duration::from_millis(16));
    tick(&mut app, Duration::from_millis(16));
    app.update();
    let incoming = app
        .world()
        .entity(indicator_of(&app, items[2].0).expect("incoming pill"))
        .get::<BackgroundColor>()
        .expect("incoming background")
        .0;
    let outgoing = app
        .world()
        .entity(indicator_of(&app, items[0].0).expect("outgoing pill"))
        .get::<BackgroundColor>()
        .expect("outgoing background")
        .0;
    assert!(
        incoming.alpha() > 0.0 && incoming.alpha() < 1.0,
        "incoming pill mid-fade, alpha {}",
        incoming.alpha()
    );
    assert!(
        outgoing.alpha() > incoming.alpha(),
        "outgoing pill still fading out"
    );
    // Flutter's indicator also scales in X from 0.4 along the emphasized
    // curve (`navigation_bar.dart:851-856`): 16 ms into the 500 ms
    // controller the incoming pill is barely past its 40% floor.
    let incoming_scale = app
        .world()
        .entity(indicator_of(&app, items[2].0).expect("incoming pill"))
        .get::<bevy::ui::UiTransform>()
        .expect("pill transform")
        .scale
        .x;
    assert!(
        incoming_scale > 0.39 && incoming_scale < 0.65,
        "incoming pill scale starts at the 0.4 floor, got {incoming_scale}"
    );

    for _ in 0..8 {
        tick(&mut app, Duration::from_millis(100));
    }
    app.update();
    let settled = app
        .world()
        .entity(indicator_of(&app, items[2].0).expect("settled pill"))
        .get::<BackgroundColor>()
        .expect("settled background")
        .0;
    assert_eq!(settled, scheme.secondary_container);
}

fn scrim_of(app: &mut bevy::app::App) -> Entity {
    let world = app.world_mut();
    let mut query = world.query_filtered::<Entity, bevy::ecs::query::With<Md3NavigationScrim>>();
    query.iter(world).next().expect("navigation scrim")
}

#[test]
fn wp10_drawer_scrim_alpha_and_color_are_configured() {
    let mut app = test_app_with_keyboard();
    spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .open(true)
            .scrim_alpha(0.54)
            .scrim_color(Color::srgb(1.0, 0.0, 0.0))
            .spawn(parent, theme)
    });
    app.update();
    app.update();
    let scrim = scrim_of(&mut app);
    let color = app
        .world()
        .entity(scrim)
        .get::<BackgroundColor>()
        .expect("scrim background")
        .0
        .to_srgba();
    assert!((color.alpha - 0.54).abs() < 0.01, "alpha {}", color.alpha);
    assert!((color.red - 1.0).abs() < 0.01, "custom red channel");
    assert!(color.green.abs() < 0.01 && color.blue.abs() < 0.01);
}

fn edge_strip(app: &mut bevy::app::App) -> (Entity, Node, bool) {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &Md3NavigationDrawerEdgeStrip, &Node)>();
    let (entity, strip, node) = query.iter(world).next().expect("edge strip");
    (entity, node.clone(), strip.enabled)
}

#[test]
fn wp10_end_drawer_mirrors_radius_and_strip() {
    // LTR End: left corners rounded, strip on the right edge.
    let mut app = test_app_with_keyboard();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .placement(Md3NavigationDrawerPlacement::End)
            .open(false)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(
        node(&app, drawer).border_radius,
        BorderRadius::px(16.0, 0.0, 0.0, 16.0)
    );
    let (_, strip_node, _) = edge_strip(&mut app);
    assert_eq!(strip_node.right, Val::Px(0.0));
    assert_eq!(strip_node.left, Val::Auto);

    // RTL End: right corners rounded again, strip back on the left.
    let mut app = test_app_with_keyboard();
    app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Rtl;
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .placement(Md3NavigationDrawerPlacement::End)
            .open(false)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(
        node(&app, drawer).border_radius,
        BorderRadius::px(0.0, 16.0, 16.0, 0.0)
    );
    let (_, strip_node, _) = edge_strip(&mut app);
    assert_eq!(strip_node.left, Val::Px(0.0));
    assert_eq!(strip_node.right, Val::Auto);
}

#[test]
fn wp10_zero_edge_drag_width_disables_the_strip() {
    let mut app = test_app_with_keyboard();
    spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .open(false)
            .edge_drag_width_dp(0.0)
            .spawn(parent, theme)
    });
    app.update();
    let (_, strip_node, enabled) = edge_strip(&mut app);
    assert!(!enabled, "strip component disabled at zero width");
    assert_ne!(
        strip_node.display,
        Display::Flex,
        "no active edge strip at zero width"
    );
}

#[test]
fn wp10_despawned_modal_drawer_takes_its_scrim_with_it() {
    // The scrim is a sibling of the panel, not its child: when a host
    // despawns an open modal drawer, the orphaned scrim must not stay
    // behind blocking pointer input.
    let mut app = test_app_with_keyboard();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .open(true)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(scrims(&mut app).len(), 1, "open modal drawer has a scrim");
    app.world_mut().entity_mut(drawer).despawn();
    app.update();
    assert!(
        scrims(&mut app).is_empty(),
        "the drawer scrim despawns together with its drawer"
    );
}

#[test]
fn wp10_despawned_modal_rail_takes_its_scrim_with_it() {
    // The modal rail shares the scrim path with the drawer.
    let mut app = test_app_with_keyboard();
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3))
            .mode(Md3NavigationRailMode::Modal)
            .expanded(true)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(scrims(&mut app).len(), 1, "open modal rail has a scrim");
    app.world_mut().entity_mut(rail).despawn();
    app.update();
    assert!(
        scrims(&mut app).is_empty(),
        "the rail scrim despawns together with its rail"
    );
}

#[test]
fn wp10_drawer_destination_tap_splashes_on_its_pill() {
    // Parity #346/#365 follow-up: Flutter's drawer `InkWell`
    // (`navigation_drawer.dart:388-410`) is a contained ink response
    // with a transparent highlight clipped to the indicator stadium —
    // a tap starts a theme splash on the row's pill, originating at
    // the press point. Before this, drawer rows painted no splash.
    use bevy::ecs::hierarchy::ChildOf;
    use bevy::math::Vec2;
    use bevy_ui_material::Md3RippleState;
    use bevy_ui_material::effects::ripple::{Md3RipplePaintTarget, Md3RipplePhase};

    let mut app = test_app_with_keyboard();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3)).spawn(parent, theme)
    });
    app.update();
    let items = items_of(&app, drawer);
    let item = items[2].0;

    press_pointer(&mut app, item);
    tick(&mut app, Duration::from_millis(50));
    let ripple = app
        .world()
        .entity(item)
        .get::<Md3RippleState>()
        .expect("drawer item ripple state");
    assert_ne!(
        ripple.phase,
        Md3RipplePhase::Idle,
        "a tap starts a splash on the drawer row"
    );
    assert!(
        ripple.ripple_progress > 0.0 && ripple.ripple_progress < 1.0,
        "splash mid-flight at 50 ms, progress {}",
        ripple.ripple_progress
    );
    assert_eq!(
        ripple.corner_radii_px,
        bevy::math::Vec4::splat(28.0),
        "the splash clips to the 56dp stadium pill"
    );
    let target = app
        .world()
        .entity(item)
        .get::<Md3RipplePaintTarget>()
        .expect("drawer splash paint target")
        .0;
    let pill = indicator_of(&app, item).expect("drawer pill");
    assert_eq!(
        app.world().get::<ChildOf>(target).map(ChildOf::parent),
        Some(pill),
        "the splash paints on the overlay inside the pill"
    );
    assert!(
        (ripple.ripple_origin - Vec2::splat(0.5)).length() < 0.01,
        "press_pointer lands at the centre, origin {}",
        ripple.ripple_origin
    );
}
