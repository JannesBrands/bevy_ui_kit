//! WP-13 hero subsystem tests: `HeroRegistry` pairing, shuttle flights
//! on an `OverlayHost`, placeholder/visibility handling, divert, and
//! reverse flights (ANIM-13, FEH-01; Flutter `widgets/heroes.dart`),
//! plus the WP-21-2 default shuttle (ANIM-01): without any builder the
//! arrival hero's children fly under the shuttle and hang back on
//! landing instead of the shuttle flying empty.

use bevy::camera::visibility::Visibility;
use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::ui::{ComputedNode, UiGlobalTransform, Val};
use bevy_ui_foundation::display::UiOpacity;
use bevy_ui_foundation::input::OverlayHost;
use bevy_ui_foundation::layout::TickerModeNode;
use bevy_ui_foundation::motion::{
    EasingCurve, Hero, HeroFlight, HeroFlightDirection, HeroRegistry, HeroState,
};
use bevy_ui_foundation::prelude::*;

use super::common::children_of;
use super::{CompletionLog, motion_test_app};

/// Fake a laid-out rect: `center` is the `UiGlobalTransform` centre and
/// `size` the `ComputedNode` size, so the hero origin (top-left) is
/// `center - size / 2` — the convention `layer_link_position` and the
/// portal positioning code use.
fn set_hero_rect(app: &mut bevy::app::App, entity: Entity, center: Vec2, size: Vec2) {
    let mut entity_mut = app.world_mut().entity_mut(entity);
    entity_mut.insert((
        ComputedNode {
            size,
            inverse_scale_factor: 1.0,
            ..ComputedNode::default()
        },
        UiGlobalTransform::from_xy(center.x, center.y),
    ));
}

/// Spawns an overlay host carrying the registry, a source hero at
/// `(0, 0)` 40×40 with a placeholder builder, and a destination hero at
/// `(180, 120)` 80×80 with a shuttle builder; registers the pair.
fn spawn_hero_pair(app: &mut bevy::app::App) -> (Entity, Entity, Entity, Entity, Entity) {
    let (host, source, dest) = {
        let mut commands = app.world_mut().commands();
        let host = OverlayHost::spawn(&mut commands, None);
        commands.entity(host).insert(HeroRegistry::new());
        let source = Hero::new("avatar")
            .placeholder_builder(|_size| Container::new().size_px(40.0, 40.0).into_any())
            .child(Container::new().size_px(40.0, 40.0))
            .spawn_into(&mut commands, None);
        let dest = Hero::new("avatar")
            .flight_shuttle_builder(|| Container::new().size_px(80.0, 80.0).into_any())
            .child(Container::new().size_px(80.0, 80.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        (host, source, dest)
    };
    let source_child = children_of(app, source)[0];
    let dest_child = children_of(app, dest)[0];
    set_hero_rect(app, source, Vec2::new(20.0, 20.0), Vec2::new(40.0, 40.0));
    set_hero_rect(app, dest, Vec2::new(220.0, 160.0), Vec2::new(80.0, 80.0));
    {
        let mut host_entity = app.world_mut().entity_mut(host);
        let mut registry = host_entity.get_mut::<HeroRegistry>().unwrap();
        assert!(registry.register("avatar", source));
        assert!(registry.register("avatar", dest));
        assert_eq!(registry.pair("avatar"), Some((source, dest)));
    }
    (host, source, dest, source_child, dest_child)
}

fn entity_gone(app: &bevy::app::App, entity: Entity) -> bool {
    app.world().get_entity(entity).is_err()
}

fn visibility_of(app: &bevy::app::App, entity: Entity) -> Option<Visibility> {
    app.world().entity(entity).get::<Visibility>().copied()
}

fn flight_shuttle(app: &bevy::app::App, host: Entity) -> Option<Entity> {
    app.world()
        .entity(host)
        .get::<HeroRegistry>()
        .unwrap()
        .flight_entity("avatar")
}

#[test]
fn hero_push_flight_shuttles_on_overlay_host_and_lands_on_destination() {
    // Flutter push flight (`heroes.dart:749-760`): both heroes start
    // their flight (content hidden, source placeholder shown), the
    // shuttle flies on the overlay, and on completion the destination
    // becomes visible while the source keeps its placeholder state
    // (`heroes.dart:590-610`).
    let mut app = motion_test_app();
    let (host, source, dest, source_child, dest_child) = spawn_hero_pair(&mut app);

    {
        let mut host_entity = app.world_mut().entity_mut(host);
        let mut registry = host_entity.get_mut::<HeroRegistry>().unwrap();
        assert!(registry.start_flight("avatar", 0.3, EasingCurve::Linear, None));
    }
    app.update();

    let shuttle = flight_shuttle(&app, host).expect("flight spawns its shuttle");
    let flight = app
        .world()
        .entity(shuttle)
        .get::<HeroFlight>()
        .unwrap()
        .clone();
    assert_eq!(flight.tag.as_str(), Some("avatar"));
    assert_eq!(flight.source, source);
    assert_eq!(flight.dest, dest);
    assert_eq!(flight.direction, HeroFlightDirection::Push);
    // The shuttle is an entry of the overlay host with builder content
    // (the destination hero's flightShuttleBuilder wins,
    // `heroes.dart:1022-1023`).
    assert!(
        app.world()
            .entity(host)
            .get::<OverlayHost>()
            .unwrap()
            .entries()
            .contains(&shuttle)
    );
    assert_eq!(children_of(&app, shuttle).len(), 1);
    // Both heroes' real content is hidden in flight...
    assert_eq!(visibility_of(&app, source_child), Some(Visibility::Hidden));
    assert_eq!(visibility_of(&app, dest_child), Some(Visibility::Hidden));
    // ...and the source shows its placeholder next to the hidden child.
    let source_children = children_of(&app, source);
    assert_eq!(source_children.len(), 2, "placeholder spawned under source");
    assert!(source_children.contains(&source_child));
    let placeholder = *source_children
        .iter()
        .find(|child| **child != source_child)
        .unwrap();
    assert_eq!(flight.placeholder, Some(placeholder));
    // The shuttle Node sits between the source and destination rects.
    let node = app.world().entity(shuttle).get::<bevy::ui::Node>().unwrap();
    let (left, width) = match (node.left, node.width) {
        (Val::Px(left), Val::Px(width)) => (left, width),
        other => panic!("shuttle edges must be pixels, got {other:?}"),
    };
    assert!(
        (0.0..=180.0).contains(&left),
        "shuttle left {left} en route"
    );
    assert!(
        (40.0..=80.0).contains(&width),
        "shuttle width {width} en route"
    );

    // Fly to completion (100 ms frames over a 300 ms flight).
    for _ in 0..8 {
        app.update();
        if entity_gone(&app, shuttle) {
            break;
        }
    }
    assert!(entity_gone(&app, shuttle), "shuttle despawns on arrival");
    assert_eq!(flight_shuttle(&app, host), None);
    assert!(
        !app.world()
            .entity(host)
            .get::<OverlayHost>()
            .unwrap()
            .entries()
            .contains(&shuttle),
        "overlay entry removed on arrival"
    );
    // Destination content is visible again; the source keeps its
    // placeholder state (hidden), and the placeholder entity is gone.
    assert_eq!(visibility_of(&app, dest_child), Some(Visibility::Inherited));
    assert_eq!(visibility_of(&app, source_child), Some(Visibility::Hidden));
    assert_eq!(children_of(&app, source), vec![source_child]);
    assert!(
        app.world()
            .resource::<CompletionLog>()
            .events
            .contains(&dest),
        "arrival emits AnimatedPrimitiveCompleted for the destination"
    );
}

#[test]
fn hero_reverse_flight_mirrors_rects_and_reveals_source() {
    // Flutter pop flight (`heroes.dart:57-68`): the shuttle flies from
    // the destination rect back to the source rect, and on completion
    // the source becomes visible while the destination keeps its
    // placeholder (`heroes.dart:590-610`, dismissed branch).
    let mut app = motion_test_app();
    let (host, source, dest, source_child, dest_child) = spawn_hero_pair(&mut app);

    {
        let mut host_entity = app.world_mut().entity_mut(host);
        let mut registry = host_entity.get_mut::<HeroRegistry>().unwrap();
        assert!(registry.start_reverse_flight("avatar", 0.3, EasingCurve::Linear, None));
    }
    app.update();

    let shuttle = flight_shuttle(&app, host).expect("reverse flight spawns its shuttle");
    let flight = app
        .world()
        .entity(shuttle)
        .get::<HeroFlight>()
        .unwrap()
        .clone();
    assert_eq!(flight.direction, HeroFlightDirection::Pop);
    // Rects mirror the push flight: from destination to source.
    assert_eq!(flight.state.from_origin, Vec2::new(180.0, 120.0));
    assert_eq!(flight.state.from_size, Vec2::new(80.0, 80.0));
    assert_eq!(flight.state.to_origin, Vec2::new(0.0, 0.0));
    assert_eq!(flight.state.to_size, Vec2::new(40.0, 40.0));
    assert_eq!(source, flight.source);
    assert_eq!(dest, flight.dest);

    for _ in 0..8 {
        app.update();
        if entity_gone(&app, shuttle) {
            break;
        }
    }
    assert!(entity_gone(&app, shuttle), "shuttle despawns");
    assert_eq!(
        visibility_of(&app, source_child),
        Some(Visibility::Inherited)
    );
    assert_eq!(visibility_of(&app, dest_child), Some(Visibility::Hidden));
    assert!(
        app.world()
            .resource::<CompletionLog>()
            .events
            .contains(&source),
        "pop arrival emits AnimatedPrimitiveCompleted for the source"
    );
}

#[test]
fn hero_flight_divert_retargets_shuttle_to_moved_destination() {
    // Flutter divert (`heroes.dart:720-748`): a second transition for
    // the same tag redirects the in-flight shuttle to the new
    // destination rect without a position jump.
    let mut app = motion_test_app();
    let (host, _source, dest, _source_child, dest_child) = spawn_hero_pair(&mut app);

    {
        let mut host_entity = app.world_mut().entity_mut(host);
        let mut registry = host_entity.get_mut::<HeroRegistry>().unwrap();
        assert!(registry.start_flight("avatar", 0.6, EasingCurve::Linear, None));
    }
    app.update();
    let shuttle = flight_shuttle(&app, host).unwrap();

    // The destination hero moves (380, 280 origin) and a new flight
    // request for the tag diverts the running shuttle onto it.
    set_hero_rect(
        &mut app,
        dest,
        Vec2::new(420.0, 320.0),
        Vec2::new(80.0, 80.0),
    );
    {
        let mut host_entity = app.world_mut().entity_mut(host);
        let mut registry = host_entity.get_mut::<HeroRegistry>().unwrap();
        assert!(registry.start_flight("avatar", 0.6, EasingCurve::Linear, None));
    }
    app.update();
    assert_eq!(
        flight_shuttle(&app, host),
        Some(shuttle),
        "divert keeps the running shuttle"
    );
    let flight = app.world().entity(shuttle).get::<HeroFlight>().unwrap();
    assert_eq!(
        flight.state.to_origin,
        Vec2::new(380.0, 280.0),
        "diverted target"
    );

    for _ in 0..12 {
        app.update();
        if entity_gone(&app, shuttle) {
            break;
        }
    }
    assert!(entity_gone(&app, shuttle), "diverted flight lands");
    assert_eq!(visibility_of(&app, dest_child), Some(Visibility::Inherited));
    assert!(
        app.world()
            .resource::<CompletionLog>()
            .events
            .contains(&dest),
        "diverted arrival completes on the destination"
    );
}

/// Spawns the hero pair like [`spawn_hero_pair`] but without any
/// shuttle/placeholder builders, plus an unregistered spare
/// destination hero (same tag) for divert tests. `dest_has_child`
/// controls whether the destination carries a child at all.
/// Returns `(host, source, dest, spare, source_child, dest_child,
/// spare_child)` with the child slots `None` when childless — only
/// the destination can be childless here.
#[allow(clippy::type_complexity)]
fn spawn_default_hero_pair(
    app: &mut bevy::app::App,
    dest_has_child: bool,
) -> (
    Entity,
    Entity,
    Entity,
    Entity,
    Entity,
    Option<Entity>,
    Entity,
) {
    let (host, source, dest, spare) = {
        let mut commands = app.world_mut().commands();
        let host = OverlayHost::spawn(&mut commands, None);
        commands.entity(host).insert(HeroRegistry::new());
        let source = Hero::new("avatar")
            .child(Container::new().size_px(40.0, 40.0))
            .spawn_into(&mut commands, None);
        let dest = if dest_has_child {
            Hero::new("avatar")
                .child(Container::new().size_px(80.0, 80.0))
                .spawn_into(&mut commands, None)
        } else {
            Hero::new("avatar").spawn_into(&mut commands, None)
        };
        let spare = Hero::new("avatar")
            .child(Container::new().size_px(80.0, 80.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        (host, source, dest, spare)
    };
    let source_child = children_of(app, source)[0];
    let dest_children = children_of(app, dest);
    let dest_child = if dest_has_child {
        assert_eq!(dest_children.len(), 1);
        Some(dest_children[0])
    } else {
        assert!(dest_children.is_empty(), "childless destination");
        None
    };
    let spare_child = children_of(app, spare)[0];
    set_hero_rect(app, source, Vec2::new(20.0, 20.0), Vec2::new(40.0, 40.0));
    set_hero_rect(app, dest, Vec2::new(220.0, 160.0), Vec2::new(80.0, 80.0));
    set_hero_rect(app, spare, Vec2::new(420.0, 320.0), Vec2::new(80.0, 80.0));
    {
        let mut host_entity = app.world_mut().entity_mut(host);
        let mut registry = host_entity.get_mut::<HeroRegistry>().unwrap();
        assert!(registry.register("avatar", source));
        assert!(registry.register("avatar", dest));
        assert_eq!(registry.pair("avatar"), Some((source, dest)));
    }
    (
        host,
        source,
        dest,
        spare,
        source_child,
        dest_child,
        spare_child,
    )
}

fn fly_to_landing(app: &mut bevy::app::App, shuttle: Entity) {
    for _ in 0..12 {
        app.update();
        if entity_gone(app, shuttle) {
            break;
        }
    }
    assert!(entity_gone(app, shuttle), "shuttle despawns on arrival");
}

#[test]
fn hero_default_shuttle_push_flies_destination_child_and_hangs_it_back() {
    // ANIM-01 / Flutter default (`heroes.dart:144-147`): with no
    // flightShuttleBuilder anywhere, the destination hero's child is
    // the shuttle content for the flight (reparented under the
    // shuttle, visible) and returns under the destination on landing;
    // the source content stays hidden.
    let mut app = motion_test_app();
    let (host, source, dest, _spare, source_child, dest_child, _spare_child) =
        spawn_default_hero_pair(&mut app, true);
    let dest_child = dest_child.expect("destination has a child");

    {
        let mut host_entity = app.world_mut().entity_mut(host);
        let mut registry = host_entity.get_mut::<HeroRegistry>().unwrap();
        assert!(registry.start_flight("avatar", 0.3, EasingCurve::Linear, None));
    }
    app.update();

    let shuttle = flight_shuttle(&app, host).expect("flight spawns its shuttle");
    let flight = app
        .world()
        .entity(shuttle)
        .get::<HeroFlight>()
        .unwrap()
        .clone();
    assert!(
        flight.uses_default_shuttle,
        "builder-free flight uses the default shuttle"
    );
    assert_eq!(flight.default_shuttle_children, vec![dest_child]);
    assert_eq!(
        children_of(&app, shuttle),
        vec![dest_child],
        "destination child flies under the shuttle"
    );
    assert!(
        children_of(&app, dest).is_empty(),
        "destination hero is empty while its child flies"
    );
    assert_ne!(
        visibility_of(&app, dest_child),
        Some(Visibility::Hidden),
        "shuttle content stays visible in flight"
    );
    assert_eq!(visibility_of(&app, source_child), Some(Visibility::Hidden));
    assert_eq!(children_of(&app, source), vec![source_child]);

    fly_to_landing(&mut app, shuttle);
    assert_eq!(
        children_of(&app, dest),
        vec![dest_child],
        "destination child hangs back under the destination on landing"
    );
    assert_ne!(
        visibility_of(&app, dest_child),
        Some(Visibility::Hidden),
        "landed destination content is visible again"
    );
    assert_eq!(visibility_of(&app, source_child), Some(Visibility::Hidden));
    assert!(
        app.world()
            .resource::<CompletionLog>()
            .events
            .contains(&dest),
        "arrival emits AnimatedPrimitiveCompleted for the destination"
    );
}

#[test]
fn hero_default_shuttle_pop_flies_source_child_and_hangs_it_back() {
    // Pop mirrors push (`heroes.dart:57-68`): the default shuttle
    // shows the flight-target hero's child — on a pop that is the
    // source hero — and hangs it back there on landing while the
    // destination content stays hidden.
    let mut app = motion_test_app();
    let (host, source, _dest, _spare, source_child, dest_child, _spare_child) =
        spawn_default_hero_pair(&mut app, true);
    let dest_child = dest_child.expect("destination has a child");

    {
        let mut host_entity = app.world_mut().entity_mut(host);
        let mut registry = host_entity.get_mut::<HeroRegistry>().unwrap();
        assert!(registry.start_reverse_flight("avatar", 0.3, EasingCurve::Linear, None));
    }
    app.update();

    let shuttle = flight_shuttle(&app, host).expect("reverse flight spawns its shuttle");
    let flight = app
        .world()
        .entity(shuttle)
        .get::<HeroFlight>()
        .unwrap()
        .clone();
    assert!(flight.uses_default_shuttle);
    assert_eq!(flight.default_shuttle_children, vec![source_child]);
    assert_eq!(children_of(&app, shuttle), vec![source_child]);
    assert!(
        children_of(&app, source).is_empty(),
        "source hero is empty while its child flies"
    );
    assert_eq!(visibility_of(&app, dest_child), Some(Visibility::Hidden));

    fly_to_landing(&mut app, shuttle);
    assert_eq!(
        children_of(&app, source),
        vec![source_child],
        "source child hangs back under the source on landing"
    );
    assert_ne!(
        visibility_of(&app, source_child),
        Some(Visibility::Hidden),
        "landed source content is visible again"
    );
    assert_eq!(visibility_of(&app, dest_child), Some(Visibility::Hidden));
    assert!(
        app.world()
            .resource::<CompletionLog>()
            .events
            .contains(&source),
        "pop arrival emits AnimatedPrimitiveCompleted for the source"
    );
}

#[test]
fn hero_default_shuttle_childless_destination_flies_empty_and_reveals() {
    // A childless arrival hero has no content to reparent: the
    // default shuttle stays an empty frame and the hero entity itself
    // is hidden for the flight, revealed again on landing.
    let mut app = motion_test_app();
    let (host, _source, dest, _spare, source_child, dest_child, _spare_child) =
        spawn_default_hero_pair(&mut app, false);
    assert_eq!(dest_child, None);

    {
        let mut host_entity = app.world_mut().entity_mut(host);
        let mut registry = host_entity.get_mut::<HeroRegistry>().unwrap();
        assert!(registry.start_flight("avatar", 0.3, EasingCurve::Linear, None));
    }
    app.update();

    let shuttle = flight_shuttle(&app, host).expect("flight spawns its shuttle");
    let flight = app
        .world()
        .entity(shuttle)
        .get::<HeroFlight>()
        .unwrap()
        .clone();
    assert!(flight.uses_default_shuttle);
    assert!(
        flight.default_shuttle_children.is_empty(),
        "childless arrival hero contributes no shuttle content"
    );
    assert!(children_of(&app, shuttle).is_empty(), "empty shuttle frame");
    assert_eq!(visibility_of(&app, dest), Some(Visibility::Hidden));
    assert_eq!(visibility_of(&app, source_child), Some(Visibility::Hidden));

    fly_to_landing(&mut app, shuttle);
    assert_eq!(
        visibility_of(&app, dest),
        Some(Visibility::Inherited),
        "childless destination itself is revealed on landing"
    );
}

#[test]
fn hero_default_shuttle_divert_to_new_destination_swaps_content() {
    // Divert (`heroes.dart:720-748`) in default mode: the shuttle
    // content follows the new target — the previous destination's
    // child returns under it (hidden, like builder-mode divert), the
    // new destination's child takes over under the shuttle, and lands
    // back under the new destination.
    let mut app = motion_test_app();
    let (host, source, dest, spare, source_child, dest_child, spare_child) =
        spawn_default_hero_pair(&mut app, true);
    let dest_child = dest_child.expect("destination has a child");

    {
        let mut host_entity = app.world_mut().entity_mut(host);
        let mut registry = host_entity.get_mut::<HeroRegistry>().unwrap();
        assert!(registry.start_flight("avatar", 0.6, EasingCurve::Linear, None));
    }
    app.update();
    let shuttle = flight_shuttle(&app, host).unwrap();
    assert_eq!(children_of(&app, shuttle), vec![dest_child]);

    // Re-pair the tag onto the spare hero and divert onto it.
    {
        let mut host_entity = app.world_mut().entity_mut(host);
        let mut registry = host_entity.get_mut::<HeroRegistry>().unwrap();
        assert!(registry.unregister_entity(dest));
        assert!(registry.register("avatar", spare));
        assert_eq!(registry.pair("avatar"), Some((source, spare)));
        assert!(registry.start_flight("avatar", 0.6, EasingCurve::Linear, None));
    }
    app.update();
    assert_eq!(
        flight_shuttle(&app, host),
        Some(shuttle),
        "divert keeps the running shuttle"
    );
    let flight = app.world().entity(shuttle).get::<HeroFlight>().unwrap();
    assert!(flight.uses_default_shuttle);
    assert_eq!(flight.default_shuttle_children, vec![spare_child]);
    assert_eq!(flight.state.to_origin, Vec2::new(380.0, 280.0));
    assert_eq!(
        children_of(&app, shuttle),
        vec![spare_child],
        "new destination child takes over the shuttle"
    );
    assert!(children_of(&app, spare).is_empty());
    assert_eq!(
        children_of(&app, dest),
        vec![dest_child],
        "previous destination child returns under its hero"
    );
    assert_eq!(
        visibility_of(&app, dest_child),
        Some(Visibility::Hidden),
        "previous destination stays hidden after the divert"
    );

    fly_to_landing(&mut app, shuttle);
    assert_eq!(
        children_of(&app, spare),
        vec![spare_child],
        "new destination child hangs back under the spare on landing"
    );
    assert_ne!(
        visibility_of(&app, spare_child),
        Some(Visibility::Hidden),
        "diverted arrival content is visible again"
    );
    assert_eq!(visibility_of(&app, dest_child), Some(Visibility::Hidden));
    assert_eq!(visibility_of(&app, source_child), Some(Visibility::Hidden));
    assert!(
        app.world()
            .resource::<CompletionLog>()
            .events
            .contains(&spare),
        "diverted arrival completes on the new destination"
    );
}

#[test]
fn hero_flight_tracks_moved_destination_and_ignores_pointer() {
    // WP-23-4/OV-06 live destination tracking (Flutter `onTick`,
    // `heroes.dart:661-679`): a destination hero that moves mid-flight
    // retargets the shuttle without a new flight request, and the
    // shuttle itself ignores the pointer like Flutter's
    // `IgnorePointer` (`heroes.dart:585-590`) while hidden hero
    // content's tickers stay paused.
    let mut app = motion_test_app();
    let (host, source, dest, source_child, dest_child) = spawn_hero_pair(&mut app);
    let _ = source;

    {
        let mut host_entity = app.world_mut().entity_mut(host);
        let mut registry = host_entity.get_mut::<HeroRegistry>().unwrap();
        assert!(registry.start_flight("avatar", 0.6, EasingCurve::Linear, None));
    }
    app.update();
    let shuttle = flight_shuttle(&app, host).expect("flight spawns its shuttle");
    assert_eq!(
        app.world().entity(shuttle).get::<Pickable>(),
        Some(&Pickable::IGNORE),
        "shuttle root ignores the pointer mid-flight"
    );
    assert_eq!(
        app.world().entity(source_child).get::<TickerModeNode>(),
        Some(&TickerModeNode { enabled: false }),
        "hidden source content does not tick"
    );
    assert_eq!(
        app.world().entity(dest_child).get::<TickerModeNode>(),
        Some(&TickerModeNode { enabled: false }),
        "hidden destination content does not tick"
    );

    // The destination moves (no new request, no divert): the running
    // flight retargets onto the live rect.
    set_hero_rect(
        &mut app,
        dest,
        Vec2::new(420.0, 320.0),
        Vec2::new(80.0, 80.0),
    );
    app.update();
    let flight = app.world().entity(shuttle).get::<HeroFlight>().unwrap();
    assert_eq!(
        flight.state.to_origin,
        Vec2::new(380.0, 280.0),
        "flight tracks the moved destination live"
    );
    assert_eq!(flight.state.to_size, Vec2::new(80.0, 80.0));
    assert!(!flight.aborted);

    fly_to_landing(&mut app, shuttle);
    assert_eq!(
        visibility_of(&app, dest_child),
        Some(Visibility::Inherited),
        "tracked flight lands on the moved destination"
    );
    assert_eq!(
        app.world().entity(dest_child).get::<TickerModeNode>(),
        Some(&TickerModeNode { enabled: true }),
        "landed destination content ticks again"
    );
    assert!(
        app.world()
            .resource::<CompletionLog>()
            .events
            .contains(&dest),
        "live-tracked arrival completes on the destination"
    );
}

#[test]
fn hero_flight_aborts_fades_and_restores_origin_when_target_vanishes() {
    // WP-23-4/OV-06 abort (Flutter `onTick` else-branch +
    // `_performAnimationUpdate`, `heroes.dart:680-688,595-610`): when
    // the target hero vanishes mid-flight the shuttle keeps flying
    // while fading out over the remaining leg (`Interval` from the
    // abort progress to 1.0), then lands cancelled — the origin hero
    // is restored and the target stays hidden, with no arrival
    // completion.
    let mut app = motion_test_app();
    let (host, source, dest, source_child, dest_child) = spawn_hero_pair(&mut app);

    {
        let mut host_entity = app.world_mut().entity_mut(host);
        let mut registry = host_entity.get_mut::<HeroRegistry>().unwrap();
        assert!(registry.start_flight("avatar", 0.6, EasingCurve::Linear, None));
    }
    app.update();
    let shuttle = flight_shuttle(&app, host).expect("flight spawns its shuttle");
    assert_eq!(
        app.world().entity(shuttle).get::<UiOpacity>(),
        Some(&UiOpacity(1.0)),
        "shuttle starts fully opaque"
    );

    // The destination hero vanishes as a flight target: its state and
    // laid-out rect are gone (the entity and its hidden child remain,
    // so the kept-hidden landing is observable).
    {
        let mut dest_entity = app.world_mut().entity_mut(dest);
        dest_entity.remove::<HeroState>();
        dest_entity.remove::<ComputedNode>();
    }
    app.update();
    let flight = app.world().entity(shuttle).get::<HeroFlight>().unwrap();
    assert!(flight.aborted, "vanished target aborts the flight");
    let faded_once = app
        .world()
        .entity(shuttle)
        .get::<UiOpacity>()
        .map_or(1.0, |held| held.0);
    assert!(
        (0.0..1.0).contains(&faded_once),
        "aborted shuttle fades out mid-flight, got {faded_once}"
    );
    app.update();
    let faded_twice = app
        .world()
        .entity(shuttle)
        .get::<UiOpacity>()
        .map_or(1.0, |held| held.0);
    assert!(
        faded_twice < faded_once && faded_twice > 0.0,
        "fade-out progresses over the remaining leg: {faded_once} -> {faded_twice}"
    );

    fly_to_landing(&mut app, shuttle);
    assert_eq!(
        visibility_of(&app, source_child),
        Some(Visibility::Inherited),
        "cancelled landing restores the origin hero"
    );
    assert_eq!(
        app.world().entity(source_child).get::<TickerModeNode>(),
        Some(&TickerModeNode { enabled: true }),
        "restored origin content ticks again"
    );
    assert_eq!(
        children_of(&app, source),
        vec![source_child],
        "origin placeholder is removed on the cancelled landing"
    );
    assert_eq!(
        visibility_of(&app, dest_child),
        Some(Visibility::Hidden),
        "target stays hidden on the cancelled landing"
    );
    assert!(
        !app.world()
            .resource::<CompletionLog>()
            .events
            .contains(&dest),
        "cancelled flight emits no arrival completion for the target"
    );
}

#[test]
fn hero_default_shuttle_cancel_hangs_children_back_hidden_under_target() {
    // Cancelled landing in default-shuttle mode (WP-23-4/OV-06): the
    // target's real children that flew under the shuttle hang back
    // under the (still hidden) target, while the origin's in-place
    // hidden content is restored.
    let mut app = motion_test_app();
    let (host, _source, dest, _spare, source_child, dest_child, _spare_child) =
        spawn_default_hero_pair(&mut app, true);
    let dest_child = dest_child.expect("destination has a child");

    {
        let mut host_entity = app.world_mut().entity_mut(host);
        let mut registry = host_entity.get_mut::<HeroRegistry>().unwrap();
        assert!(registry.start_flight("avatar", 0.6, EasingCurve::Linear, None));
    }
    app.update();
    let shuttle = flight_shuttle(&app, host).expect("flight spawns its shuttle");
    assert_eq!(children_of(&app, shuttle), vec![dest_child]);

    {
        let mut dest_entity = app.world_mut().entity_mut(dest);
        dest_entity.remove::<HeroState>();
        dest_entity.remove::<ComputedNode>();
    }
    app.update();
    assert!(
        app.world()
            .entity(shuttle)
            .get::<HeroFlight>()
            .is_some_and(|flight| flight.aborted),
        "vanished target aborts the default-shuttle flight"
    );

    fly_to_landing(&mut app, shuttle);
    assert_eq!(
        children_of(&app, dest),
        vec![dest_child],
        "default-shuttle children hang back under the target on cancel"
    );
    assert_eq!(
        visibility_of(&app, dest_child),
        Some(Visibility::Hidden),
        "target content stays hidden on the cancelled landing"
    );
    assert_eq!(
        app.world().entity(dest_child).get::<TickerModeNode>(),
        Some(&TickerModeNode { enabled: false }),
        "kept-hidden target content stays paused"
    );
    assert_ne!(
        visibility_of(&app, source_child),
        Some(Visibility::Hidden),
        "origin content is restored on the cancelled landing"
    );
}
