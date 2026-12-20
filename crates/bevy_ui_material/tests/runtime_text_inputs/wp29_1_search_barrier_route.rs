//! WP-29-1/F-47 + F-48 acceptance tests: the search view's transparent
//! route barrier is mounted at the viewport/route root (outside the
//! search root's padded, offset, and clipped subtree), spans the route
//! viewport, absorbs its hit exactly once, and keeps the 600 ms pop
//! transition visible when the scrim is clicked.

use super::common::{
    current_theme, hit_data, pointer, search_state, settle, test_app, test_app_with_ui, tick,
};
use super::find_marked;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bevy::app::App;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::math::Rect;
use bevy::picking::Pickable;
use bevy::picking::events::{PointerClick, PointerPress};
use bevy::picking::pointer::PointerButton;
use bevy::ui::{
    ComputedNode, Display, FlexDirection, Node, Overflow, PositionType, UiGlobalTransform, UiRect,
    Val,
};
use bevy_ui_foundation::{MAX_ANCESTOR_WALK, OverlayPortal};

use bevy_ui_material::components::text_inputs::{
    Md3Search, Md3SearchItem, Md3SearchViewBarrier, Md3SearchViewMotion, Md3SearchViewPanel,
};
use bevy_ui_material::core::events::Md3SearchViewClosed;

fn find_barrier(app: &App, search: Entity) -> Option<Entity> {
    app.world().iter_entities().find_map(|entity| {
        entity
            .get::<Md3SearchViewBarrier>()
            .filter(|barrier| barrier.owner == search)
            .map(|_| entity.id())
    })
}

fn spawn_expanded_search(app: &mut App) -> Entity {
    super::common::spawn_ui(app, |parent, theme| {
        Md3Search::new()
            .full_screen(false)
            .expanded(true)
            .suggestions([Md3SearchItem::new("Documents")])
            .spawn(parent, theme)
    })
}

fn observe_closed(app: &mut App, search: Entity) -> Arc<Mutex<Vec<Entity>>> {
    let closed: Arc<Mutex<Vec<Entity>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&closed);
    app.world_mut()
        .entity_mut(search)
        .observe(move |event: On<Md3SearchViewClosed>| {
            sink.lock().expect("closed log").push(event.entity);
        });
    closed
}

fn trigger_press(app: &mut App, entity: Entity) {
    app.world_mut().trigger(PointerPress {
        entity,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
        count: 1,
    });
}

fn trigger_click(app: &mut App, entity: Entity) {
    app.world_mut().trigger(PointerClick {
        entity,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
        duration: Duration::ZERO,
        count: 1,
    });
}

fn laid_out_rect(app: &App, entity: Entity) -> Rect {
    let entity_ref = app.world().entity(entity);
    let computed = entity_ref.get::<ComputedNode>().expect("computed node");
    let inverse = computed.inverse_scale_factor;
    let centre = entity_ref
        .get::<UiGlobalTransform>()
        .expect("global transform")
        .translation
        * inverse;
    Rect::from_center_size(centre, computed.size() * inverse)
}

fn ancestor_chain(app: &App, start: Entity) -> Vec<Entity> {
    let mut chain = Vec::new();
    let mut current = Some(start);
    for _ in 0..MAX_ANCESTOR_WALK {
        let Some(entity) = current else {
            break;
        };
        chain.push(entity);
        current = app.world().get::<ChildOf>(entity).map(ChildOf::parent);
    }
    chain
}

/// F-47: the barrier is mounted at the viewport/route root, outside a
/// padded, offset, clipped wrapper around the search root, and it
/// covers the whole UI root rect under real Taffy layout.
#[test]
fn search_barrier_is_route_anchored_and_covers_viewport_in_layout() {
    let mut app = test_app_with_ui();
    let theme = current_theme(&app);
    let mut search = Entity::PLACEHOLDER;
    let (root, wrapper) = {
        let mut commands = app.world_mut().commands();
        let root = commands
            .spawn(Node {
                width: Val::Px(800.0),
                height: Val::Px(600.0),
                padding: UiRect::all(Val::Px(32.0)),
                flex_direction: FlexDirection::Column,
                ..Node::default()
            })
            .id();
        let wrapper = commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(140.0),
                    top: Val::Px(110.0),
                    width: Val::Px(260.0),
                    height: Val::Px(170.0),
                    padding: UiRect::all(Val::Px(24.0)),
                    overflow: Overflow::clip(),
                    flex_direction: FlexDirection::Column,
                    ..Node::default()
                },
                ChildOf(root),
            ))
            .id();
        commands.entity(wrapper).with_children(|parent| {
            search = Md3Search::new()
                .expanded(true)
                .suggestions([Md3SearchItem::new("Documents")])
                .spawn(parent, &theme);
        });
        (root, wrapper)
    };
    app.world_mut().flush();
    for _ in 0..8 {
        app.update();
    }

    let barrier = find_barrier(&app, search).expect("barrier spawned");
    let chain = ancestor_chain(&app, barrier);
    assert!(
        !chain.contains(&search) && !chain.contains(&wrapper),
        "barrier must not live inside the padded/clipped search subtree"
    );
    assert_eq!(
        app.world()
            .get::<ChildOf>(barrier)
            .expect("barrier parent")
            .parent(),
        root,
        "barrier mounts at the topmost route root"
    );
    assert!(
        chain.iter().all(|entity| app
            .world()
            .get::<Node>(*entity)
            .is_none_or(|node| node.overflow == Overflow::visible())),
        "no ancestor of the barrier clips the route viewport"
    );
    let node = app.world().get::<Node>(barrier).expect("barrier node");
    assert_eq!(node.position_type, PositionType::Absolute);
    assert_eq!(node.left, Val::Px(0.0));
    assert_eq!(node.top, Val::Px(0.0));
    assert_eq!(node.width, Val::Percent(100.0));
    assert_eq!(node.height, Val::Percent(100.0));
    assert_eq!(
        app.world()
            .get::<bevy::ui::BackgroundColor>(barrier)
            .expect("barrier background")
            .0,
        Color::NONE
    );

    let root_rect = laid_out_rect(&app, root);
    let barrier_rect = laid_out_rect(&app, barrier);
    let eps = 0.5;
    assert!((barrier_rect.min.x - root_rect.min.x).abs() < eps);
    assert!((barrier_rect.min.y - root_rect.min.y).abs() < eps);
    assert!((barrier_rect.max.x - root_rect.max.x).abs() < eps);
    assert!((barrier_rect.max.y - root_rect.max.y).abs() < eps);
    assert_eq!(
        root_rect,
        Rect::new(0.0, 0.0, 800.0, 600.0),
        "the layout root is the 800x600 viewport"
    );
}

/// F-47: the route barrier absorbs press/click exactly once (the event
/// does not bubble past it or reach an underlying widget) and the
/// synthetic outside-press observer dismisses only the topmost route.
#[test]
fn search_barrier_absorbs_match_once_and_outside_press_closes_only_topmost() {
    let mut app = test_app();
    let first = spawn_expanded_search(&mut app);
    let second = spawn_expanded_search(&mut app);
    settle(&mut app);
    let barrier = find_barrier(&app, first).expect("first barrier");
    let pickable = app
        .world()
        .get::<Pickable>(barrier)
        .expect("barrier pickable");
    assert!(
        pickable.should_block_lower && pickable.is_hoverable,
        "barrier blocks lower picks and receives its own tap"
    );

    let first_closed = observe_closed(&mut app, first);
    let second_closed = observe_closed(&mut app, second);
    let bubbled = Arc::new(Mutex::new(0_u32));
    let sink = Arc::clone(&bubbled);
    let barrier_parent = app
        .world()
        .get::<ChildOf>(barrier)
        .expect("barrier parent")
        .parent();
    app.world_mut()
        .entity_mut(barrier_parent)
        .observe(move |_: On<PointerClick>| {
            *sink.lock().expect("bubble log") += 1;
        });
    let sink = Arc::clone(&bubbled);
    app.world_mut()
        .entity_mut(barrier_parent)
        .observe(move |_: On<PointerPress>| {
            *sink.lock().expect("bubble log") += 1;
        });

    // Synthetic outside press closes only the topmost route (the second
    // search was spawned later and owns the higher route order).
    let outside = app.world_mut().spawn(Node::default()).id();
    trigger_press(&mut app, outside);
    app.update();
    assert!(
        search_state(&app, first).expanded,
        "the lower search route stays open"
    );
    assert!(
        !search_state(&app, second).expanded,
        "the topmost search route closes"
    );
    assert_eq!(
        *first_closed.lock().expect("closed log"),
        Vec::<Entity>::new()
    );
    assert_eq!(*second_closed.lock().expect("closed log"), vec![second]);

    // A full press + click on the barrier is absorbed at the barrier:
    // nothing bubbles to its parent, and dismissal lands exactly once.
    trigger_press(&mut app, barrier);
    trigger_click(&mut app, barrier);
    app.update();
    assert_eq!(
        *bubbled.lock().expect("bubble log"),
        0,
        "barrier absorbs hits"
    );
    assert!(!search_state(&app, first).expanded);
    assert_eq!(*first_closed.lock().expect("closed log"), vec![first]);
    trigger_click(&mut app, barrier);
    app.update();
    assert_eq!(
        *first_closed.lock().expect("closed log"),
        vec![first],
        "repeated barrier taps never double-dismiss"
    );
}

/// F-48: clicking the scrim keeps the barrier and panel visible through
/// the 600 ms pop transition; `OverlayPortal.open` stays true and only
/// the animation end despawns the route.
#[test]
fn search_barrier_click_keeps_six_hundred_ms_pop_visible() {
    let mut app = test_app();
    let search = spawn_expanded_search(&mut app);
    settle(&mut app);
    let barrier = find_barrier(&app, search).expect("barrier");
    let panel = find_marked::<Md3SearchViewPanel>(&app, search).expect("panel");
    let closed = observe_closed(&mut app, search);

    trigger_click(&mut app, barrier);
    app.update();
    assert!(!search_state(&app, search).expanded);
    assert_eq!(*closed.lock().expect("closed log"), vec![search]);
    let portal = app
        .world()
        .get::<OverlayPortal>(barrier)
        .expect("barrier portal");
    assert!(portal.open, "the scrim portal stays open during the pop");
    assert_eq!(
        app.world()
            .get::<Node>(barrier)
            .expect("barrier node")
            .display,
        Display::Flex,
        "the barrier must not be hidden immediately by the scrim handler"
    );
    assert_eq!(
        app.world().get::<Node>(panel).expect("panel node").display,
        Display::Flex,
        "the panel remains visible while the pop plays"
    );
    assert!(
        app.world()
            .get::<Md3SearchViewMotion>(panel)
            .expect("panel motion")
            .is_closing(),
        "the close transition started"
    );

    tick(&mut app, Duration::from_millis(250));
    assert!(find_barrier(&app, search).is_some());
    assert!(find_marked::<Md3SearchViewPanel>(&app, search).is_some());
    assert_eq!(
        app.world()
            .get::<Node>(barrier)
            .expect("barrier node")
            .display,
        Display::Flex,
        "mid-transition barrier stays displayed"
    );
    assert_eq!(
        app.world().get::<Node>(panel).expect("panel node").display,
        Display::Flex,
        "mid-transition panel stays displayed"
    );
    let motion = *app
        .world()
        .get::<Md3SearchViewMotion>(panel)
        .expect("panel motion");
    assert!(
        motion.is_closing() && motion.progress() > 0.0 && motion.progress() < 1.0,
        "the pop is still running at 250 ms, progress {}",
        motion.progress()
    );

    tick(&mut app, Duration::from_millis(250));
    assert!(find_barrier(&app, search).is_some());
    assert!(find_marked::<Md3SearchViewPanel>(&app, search).is_some());
    tick(&mut app, Duration::from_millis(250));
    assert!(find_barrier(&app, search).is_none());
    assert!(find_marked::<Md3SearchViewPanel>(&app, search).is_none());
    assert_eq!(*closed.lock().expect("closed log"), vec![search]);
}
