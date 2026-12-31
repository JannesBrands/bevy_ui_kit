//! Navigation-bar destination tooltips (issue #382).
//!
//! Flutter wraps bar destinations in a tooltip (`tooltip ?? label`,
//! `navigation_bar.dart:619-620`) with `verticalOffset: 42`,
//! `preferBelow: false` and `excludeFromSemantics: true`
//! (`navigation_bar.dart:1076-1083`), the stock hover/long-press timing
//! (`tooltip.dart:429-434`) and no tooltip on rail/drawer destinations.

use super::common::{observe_selection, press_pointer, release_pointer, spawn_ui, test_app, tick};
use super::items_of;

use std::time::Duration;

use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy::picking::events::{
    Pointer, PointerClick, PointerDrag, PointerMove, PointerPress, PointerRelease,
};
use bevy::picking::hover::PickingInteraction;
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::prelude::{Children, Text};
use bevy::ui_widgets::Activate;
use bevy_ui_foundation::test_support::hit_data;

use bevy_ui_material::components::communication::{Md3TooltipState, Md3TooltipSurface};
use bevy_ui_material::components::navigation::{
    Md3NavigationBar, Md3NavigationDestination, Md3NavigationRail, Md3NavigationState,
};
use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::foundations::theme::{LayoutDirection, Md3Theme};

fn destinations() -> Vec<Md3NavigationDestination> {
    vec![
        Md3NavigationDestination::new(0, "Home", Md3IconId::Home),
        Md3NavigationDestination::new(1, "Search", Md3IconId::Search).tooltip("Find things"),
        Md3NavigationDestination::new(2, "Star", Md3IconId::Star).tooltip(""),
        Md3NavigationDestination::new(3, "Person", Md3IconId::Person).disabled(true),
    ]
}

fn bar_app() -> (App, Entity, Vec<Entity>) {
    let mut app = test_app();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations())
            .selected_index(0)
            .spawn(parent, theme)
    });
    app.update();
    let items = items_of(&app, bar).into_iter().map(|(e, _)| e).collect();
    (app, bar, items)
}

/// The live tooltip surfaces with their state and painted text.
fn surfaces(app: &mut App) -> Vec<(Entity, Md3TooltipState, String)> {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &Md3TooltipSurface, &Md3TooltipState, &Children)>();
    query
        .iter(world)
        .map(|(entity, _, state, children)| {
            let text = children
                .first()
                .and_then(|child| world.get::<Text>(*child).map(|t| t.0.clone()))
                .unwrap_or_default();
            (entity, state.clone(), text)
        })
        .collect()
}

fn set_picking(app: &mut App, entity: Entity, picking: PickingInteraction) {
    app.world_mut().entity_mut(entity).insert(picking);
}

fn tick_ms(app: &mut App, ms: u64) {
    tick(app, Duration::from_millis(ms));
}

fn touch_pointer() -> Pointer {
    touch_pointer_at(7, Vec2::new(8.0, 8.0))
}

fn touch_pointer_at(id: u64, position: Vec2) -> Pointer {
    Pointer::new(
        PointerId::Touch(id),
        Location {
            target: NormalizedRenderTarget::None {
                width: 1280,
                height: 720,
            },
            position,
        },
    )
}

fn touch_move(app: &mut App, entity: Entity, position: Vec2) {
    app.world_mut().trigger(PointerMove {
        entity,
        pointer: touch_pointer_at(7, position),
        hit: hit_data(),
        delta: position - Vec2::new(8.0, 8.0),
    });
    // The picking backend emits PointerDrag alongside PointerMove while
    // a press is held, with the distance from the press origin (#386
    // cancels the tap there); mirror that so the manual sequence stays
    // backend-faithful.
    app.world_mut().trigger(PointerDrag {
        entity,
        pointer: touch_pointer_at(7, position),
        button: PointerButton::Primary,
        distance: position - Vec2::new(8.0, 8.0),
        delta: position - Vec2::new(8.0, 8.0),
    });
    app.update();
}

fn touch_press(app: &mut App, entity: Entity) {
    app.world_mut()
        .entity_mut(entity)
        .insert(PickingInteraction::Pressed);
    app.world_mut().trigger(PointerPress {
        entity,
        pointer: touch_pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
        count: 1,
    });
    app.update();
}

fn touch_release(app: &mut App, entity: Entity) {
    // One picking pass, like the real backend: release, then click (which
    // is what the stock button turns into `Activate`), before any frame
    // system runs again.
    app.world_mut()
        .entity_mut(entity)
        .insert(PickingInteraction::None);
    app.world_mut().trigger(PointerRelease {
        entity,
        pointer: touch_pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    app.world_mut().trigger(PointerClick {
        entity,
        pointer: touch_pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
        duration: Duration::ZERO,
        count: 1,
    });
    app.update();
}

#[test]
fn hover_shows_default_and_own_text_empty_shows_nothing_and_leave_hides() {
    let (mut app, _bar, items) = bar_app();
    assert!(surfaces(&mut app).is_empty(), "no tooltip entity at rest");

    // Default text is the label.
    set_picking(&mut app, items[0], PickingInteraction::Hovered);
    tick_ms(&mut app, 100);
    tick_ms(&mut app, 100);
    let shown = surfaces(&mut app);
    assert_eq!(shown.len(), 1, "hover spawns exactly one surface");
    let (surface, state, text) = &shown[0];
    assert_eq!(text, "Home");
    assert!(state.is_visible(), "hover shows after the zero delay");
    assert!(!state.prefer_below, "bar tooltips prefer above");
    assert_eq!(state.vertical_offset_dp, 42.0);
    assert!(state.exclude_from_semantics);
    assert!(
        app.world()
            .get::<bevy_ui_material::core::a11y::Md3A11yMeta>(*surface)
            .is_none(),
        "excluded from semantics: no second reading of the label"
    );
    assert_eq!(
        app.world()
            .entity(items[0])
            .get::<bevy_ui_material::core::a11y::Md3A11yMeta>()
            .and_then(|meta| meta.label.as_deref()),
        Some("Home"),
        "the destination keeps its own accessible name"
    );

    // Leaving hides it and the surface is despawned once faded out.
    set_picking(&mut app, items[0], PickingInteraction::None);
    for _ in 0..6 {
        tick_ms(&mut app, 100);
    }
    assert!(
        surfaces(&mut app).is_empty(),
        "surface despawned after exit fade"
    );

    // Own text wins over the label.
    set_picking(&mut app, items[1], PickingInteraction::Hovered);
    tick_ms(&mut app, 100);
    tick_ms(&mut app, 100);
    let shown = surfaces(&mut app);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].2, "Find things");
    set_picking(&mut app, items[1], PickingInteraction::None);
    for _ in 0..6 {
        tick_ms(&mut app, 100);
    }
    assert!(surfaces(&mut app).is_empty());

    // Empty text disables the tooltip entirely.
    set_picking(&mut app, items[2], PickingInteraction::Hovered);
    tick_ms(&mut app, 100);
    tick_ms(&mut app, 100);
    assert!(
        surfaces(&mut app).is_empty(),
        "empty tooltip text spawns nothing"
    );
}

#[test]
fn touch_long_press_shows_at_500ms_and_its_release_does_not_select() {
    let (mut app, bar, items) = bar_app();
    let selected = observe_selection(&mut app, bar);

    touch_press(&mut app, items[1]);
    for _ in 0..4 {
        tick_ms(&mut app, 100);
    }
    assert!(
        surfaces(&mut app).is_empty(),
        "400 ms is before the long press"
    );
    tick_ms(&mut app, 100);
    tick_ms(&mut app, 100);
    let shown = surfaces(&mut app);
    assert_eq!(shown.len(), 1, "long press spawns the surface");
    assert!(shown[0].1.is_visible(), "long press shows the tooltip");
    assert_eq!(shown[0].2, "Find things");

    // Release after the long press: the tooltip holds for its touch delay
    // and the destination is not selected (the long-press recognizer won
    // the arena over the tap).
    touch_release(&mut app, items[1]);
    tick_ms(&mut app, 100);
    assert_eq!(
        *selected.lock().expect("selection log"),
        Vec::<usize>::new(),
        "a long-press release must not select"
    );
    let shown = surfaces(&mut app);
    assert!(shown[0].1.is_visible(), "touch hold keeps it after release");

    for _ in 0..18 {
        tick_ms(&mut app, 100);
    }
    assert!(
        surfaces(&mut app).is_empty(),
        "despawned after the touch hold"
    );

    // A quick touch tap still selects and never spawns a surface, not
    // even on the frames after the finger lifts.
    touch_press(&mut app, items[1]);
    tick_ms(&mut app, 50);
    touch_release(&mut app, items[1]);
    assert!(
        surfaces(&mut app).is_empty(),
        "no surface right after a quick tap"
    );
    for _ in 0..6 {
        tick_ms(&mut app, 100);
        assert!(
            surfaces(&mut app).is_empty(),
            "no surface on frames after a quick tap"
        );
    }
    assert_eq!(*selected.lock().expect("selection log"), vec![1]);
}

#[test]
fn press_moving_past_the_slop_never_shows_the_tooltip() {
    let (mut app, bar, items) = bar_app();
    let selected = observe_selection(&mut app, bar);

    // The press starts at (8, 8); moving 25 dp stays inside the
    // destination but leaves Flutter's 18 dp long-press slop, so the
    // recognizer rejects the press before its deadline.
    touch_press(&mut app, items[1]);
    touch_move(&mut app, items[1], Vec2::new(33.0, 8.0));
    for _ in 0..7 {
        tick_ms(&mut app, 100);
    }
    assert!(
        surfaces(&mut app).is_empty(),
        "slop rejection: no tooltip at 700 ms"
    );

    // Moving back inside the slop does not revive the rejected press.
    touch_move(&mut app, items[1], Vec2::new(8.0, 8.0));
    for _ in 0..3 {
        tick_ms(&mut app, 100);
    }
    assert!(
        surfaces(&mut app).is_empty(),
        "rejection is latched for this press"
    );

    // Flutter rejects the tap here too (its recognizer shares the
    // slop): the release does not select (#386 cancels the tap at the
    // slop crossing, before the click is created).
    touch_release(&mut app, items[1]);
    tick_ms(&mut app, 50);
    assert_eq!(
        *selected.lock().expect("selection log"),
        Vec::<usize>::new(),
        "a slop-rejected release does not select"
    );
}

#[test]
fn movement_after_the_long_press_was_accepted_keeps_the_tooltip() {
    let (mut app, bar, items) = bar_app();
    let selected = observe_selection(&mut app, bar);
    touch_press(&mut app, items[1]);
    for _ in 0..6 {
        tick_ms(&mut app, 100);
    }
    assert_eq!(surfaces(&mut app).len(), 1, "accepted long press shows it");
    touch_move(&mut app, items[1], Vec2::new(33.0, 8.0));
    tick_ms(&mut app, 100);
    let shown = surfaces(&mut app);
    assert_eq!(shown.len(), 1);
    assert!(
        shown[0].1.is_visible(),
        "post-accept movement does not cancel"
    );
    touch_release(&mut app, items[1]);
    tick_ms(&mut app, 50);
    assert_eq!(
        *selected.lock().expect("selection log"),
        Vec::<usize>::new(),
        "release after acceptance still does not select"
    );
}

#[test]
fn second_finger_and_non_primary_press_do_not_reset_the_running_press() {
    let (mut app, _bar, items) = bar_app();
    touch_press(&mut app, items[1]);
    tick_ms(&mut app, 200);
    // A non-primary press from another pointer arrives mid-hold.
    app.world_mut().trigger(PointerPress {
        entity: items[1],
        pointer: touch_pointer_at(9, Vec2::new(8.0, 8.0)),
        button: PointerButton::Secondary,
        hit: hit_data(),
        count: 1,
    });
    app.update();
    tick_ms(&mut app, 200);
    // A second finger pressing the same destination must not restart
    // the first finger's long-press timer.
    app.world_mut().trigger(PointerPress {
        entity: items[1],
        pointer: touch_pointer_at(8, Vec2::new(8.0, 8.0)),
        button: PointerButton::Primary,
        hit: hit_data(),
        count: 1,
    });
    app.update();
    tick_ms(&mut app, 200);
    tick_ms(&mut app, 100);
    let shown = surfaces(&mut app);
    assert_eq!(shown.len(), 1, "600 ms from the first press: tooltip shows");
    assert!(shown[0].1.is_visible());
}

#[test]
fn configured_long_press_threshold_replaces_the_default() {
    let (mut app, _bar, items) = bar_app();
    let mut thresholds = bevy_ui_material::core::a11y::Md3TouchThresholds::default();
    thresholds.long_press_secs = 0.2;
    app.insert_resource(thresholds);
    touch_press(&mut app, items[1]);
    tick_ms(&mut app, 100);
    assert!(
        surfaces(&mut app).is_empty(),
        "100 ms is before the configured 200 ms"
    );
    tick_ms(&mut app, 100);
    tick_ms(&mut app, 100);
    let shown = surfaces(&mut app);
    assert_eq!(
        shown.len(),
        1,
        "shows at the configured threshold, not 500 ms"
    );
    assert!(shown[0].1.is_visible());
}

#[test]
fn mouse_hold_selects_and_shows_no_long_press_tooltip() {
    let (mut app, bar, items) = bar_app();
    let selected = observe_selection(&mut app, bar);

    // The mouse paths the tooltip recognizer excludes: holding the primary
    // button past 500 ms still activates on release.
    press_pointer(&mut app, items[1]);
    for _ in 0..6 {
        tick_ms(&mut app, 100);
    }
    assert!(
        surfaces(&mut app).is_empty(),
        "a held mouse press spawns no long-press tooltip"
    );
    // The click completes the press; the release alone activates nothing.
    app.world_mut().trigger(PointerClick {
        entity: items[1],
        pointer: bevy_ui_foundation::test_support::pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
        duration: Duration::ZERO,
        count: 1,
    });
    release_pointer(&mut app, items[1]);
    tick_ms(&mut app, 50);
    assert_eq!(*selected.lock().expect("selection log"), vec![1]);
}

#[test]
fn disabled_destination_shows_tooltip_but_never_selects() {
    let (mut app, bar, items) = bar_app();
    let selected = observe_selection(&mut app, bar);

    set_picking(&mut app, items[3], PickingInteraction::Hovered);
    tick_ms(&mut app, 100);
    tick_ms(&mut app, 100);
    let shown = surfaces(&mut app);
    assert_eq!(shown.len(), 1, "disabled destinations still show theirs");
    assert_eq!(shown[0].2, "Person");

    app.world_mut().trigger(Activate { entity: items[3] });
    app.update();
    assert_eq!(
        *selected.lock().expect("selection log"),
        Vec::<usize>::new()
    );
    assert_eq!(
        app.world()
            .get::<Md3NavigationState>(bar)
            .expect("bar state")
            .selected_index,
        0
    );
}

#[test]
fn rail_destinations_have_no_tooltip() {
    let mut app = test_app();
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations()[..3].to_vec()).spawn(parent, theme)
    });
    app.update();
    let items = items_of(&app, rail)
        .into_iter()
        .map(|(e, _)| e)
        .collect::<Vec<_>>();
    set_picking(&mut app, items[1], PickingInteraction::Hovered);
    tick_ms(&mut app, 100);
    tick_ms(&mut app, 100);
    assert!(
        surfaces(&mut app).is_empty(),
        "Flutter rails have no destination tooltip"
    );
}

#[test]
fn keyboard_activation_still_selects_after_a_long_press() {
    let (mut app, bar, items) = bar_app();
    let selected = observe_selection(&mut app, bar);
    touch_press(&mut app, items[1]);
    for _ in 0..6 {
        tick_ms(&mut app, 100);
    }
    touch_release(&mut app, items[1]);
    tick_ms(&mut app, 50);
    // Semantic/keyboard activation is unaffected by the consumed press.
    app.world_mut().trigger(Activate { entity: items[1] });
    app.update();
    assert_eq!(*selected.lock().expect("selection log"), vec![1]);
}

#[test]
fn rtl_hover_shows_the_same_tooltip() {
    let mut app = test_app();
    app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Rtl;
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations())
            .selected_index(0)
            .spawn(parent, theme)
    });
    app.update();
    let items = items_of(&app, bar)
        .into_iter()
        .map(|(e, _)| e)
        .collect::<Vec<_>>();
    set_picking(&mut app, items[1], PickingInteraction::Hovered);
    tick_ms(&mut app, 100);
    tick_ms(&mut app, 100);
    let shown = surfaces(&mut app);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].2, "Find things");
    assert!(shown[0].1.is_visible());
}

#[test]
fn tooltip_at_window_bottom_sits_42dp_above_the_destination_centre() {
    use bevy::ui::{ComputedNode, FlexDirection, JustifyContent, Node, UiGlobalTransform, Val};
    let mut app = super::common::test_app_with_ui();
    let theme = app.world().resource::<Md3Theme>().clone();
    let mut bar = Entity::PLACEHOLDER;
    let mut commands = app.world_mut().commands();
    let root = commands
        .spawn(Node {
            width: Val::Px(360.0),
            height: Val::Px(240.0),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::FlexEnd,
            ..Default::default()
        })
        .id();
    commands.entity(root).with_children(|children| {
        bar = Md3NavigationBar::new(destinations())
            .selected_index(0)
            .spawn(children, &theme);
    });
    app.world_mut().flush();
    for _ in 0..5 {
        app.update();
    }
    let items = items_of(&app, bar)
        .into_iter()
        .map(|(e, _)| e)
        .collect::<Vec<_>>();
    set_picking(&mut app, items[1], PickingInteraction::Hovered);
    for _ in 0..10 {
        tick_ms(&mut app, 50);
    }
    let shown = surfaces(&mut app);
    assert_eq!(shown.len(), 1, "hover at the bottom shows the tooltip");
    let rect_of = |app: &App, entity: Entity| {
        let world = app.world();
        let computed = world.get::<ComputedNode>(entity).expect("laid out");
        let size = computed.size() * computed.inverse_scale_factor();
        let centre = world
            .get::<UiGlobalTransform>(entity)
            .expect("global transform")
            .to_scale_angle_translation()
            .2
            * computed.inverse_scale_factor();
        (centre, size)
    };
    let (item_centre, _) = rect_of(&app, items[1]);
    let (tip_centre, tip_size) = rect_of(&app, shown[0].0);
    let tip_lower_edge = tip_centre.y + tip_size.y / 2.0;
    assert!(
        (tip_lower_edge - (item_centre.y - 42.0)).abs() <= 2.0,
        "tooltip lower edge {tip_lower_edge} sits 42dp above destination centre {}",
        item_centre.y
    );
    assert!(
        (tip_centre.x - item_centre.x).abs() <= 2.0,
        "tooltip centres on the destination ({} vs {})",
        tip_centre.x,
        item_centre.x
    );
}

/// A quick touch tap through the real picking/touch path (window touch
/// input -> picking backend -> `PointerPress`/`PointerClick`) never
/// spawns a tooltip surface, on the tap frame or the frames after the
/// finger lifts (when picking may briefly report `Hovered`).
#[test]
fn quick_touch_tap_through_real_picking_never_spawns_a_surface() {
    use bevy::input::touch::{TouchInput, TouchPhase};
    use bevy::ui::{ComputedNode, UiGlobalTransform};
    use bevy::window::WindowEvent;

    let mut app = super::common::test_app_with_ui();
    app.add_message::<WindowEvent>();
    app.add_message::<bevy::window::CursorMoved>();
    app.add_plugins(bevy::picking::input::PointerInputPlugin);
    app.world_mut().spawn(PointerId::Mouse);
    let window = app
        .world_mut()
        .spawn((bevy::window::Window::default(), bevy::window::PrimaryWindow))
        .id();
    app.world_mut().spawn((
        bevy::camera::Camera::default(),
        bevy::camera::RenderTarget::Window(bevy::window::WindowRef::Primary),
        bevy::prelude::UiPickingCamera,
    ));
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations())
            .selected_index(0)
            .spawn(parent, theme)
    });
    let selected = observe_selection(&mut app, bar);
    let items = items_of(&app, bar)
        .into_iter()
        .map(|(e, _)| e)
        .collect::<Vec<_>>();
    let target = items[1];
    let rect_of = |app: &App| {
        let world = app.world();
        let computed = world.get::<ComputedNode>(target).expect("item laid out");
        let size = computed.size() * computed.inverse_scale_factor();
        let centre = world
            .get::<UiGlobalTransform>(target)
            .expect("item global transform")
            .to_scale_angle_translation()
            .2
            * computed.inverse_scale_factor();
        (centre, size)
    };
    let (mut centre, mut size) = rect_of(&app);
    for _ in 0..30 {
        app.update();
        let next = rect_of(&app);
        if next == (centre, size) && size.x > 0.0 {
            break;
        }
        (centre, size) = next;
    }
    assert!(
        size.x > 0.0 && size.y > 0.0,
        "item has a laid-out size {size:?}"
    );

    let touch = |app: &mut App, phase: TouchPhase| {
        app.world_mut()
            .resource_mut::<bevy::ecs::message::Messages<WindowEvent>>()
            .write(WindowEvent::TouchInput(TouchInput {
                phase,
                position: centre,
                window,
                force: None,
                id: 42,
            }));
    };
    touch(&mut app, TouchPhase::Started);
    app.update();
    app.update();
    assert!(
        surfaces(&mut app).is_empty(),
        "no surface while the tap is held briefly"
    );
    touch(&mut app, TouchPhase::Ended);
    for _ in 0..3 {
        app.update();
        assert!(
            surfaces(&mut app).is_empty(),
            "no surface as the tap completes"
        );
    }
    for _ in 0..8 {
        tick_ms(&mut app, 100);
        assert!(
            surfaces(&mut app).is_empty(),
            "no surface on frames after the tap"
        );
    }
    assert_eq!(
        *selected.lock().expect("selection log"),
        vec![1],
        "the real touch tap still selects"
    );
}

#[derive(bevy::ecs::resource::Resource, Default)]
struct IdleLog {
    dests: Vec<Entity>,
    nodes: Vec<Entity>,
    backgrounds: Vec<Entity>,
}

fn record_idle(
    dests: bevy::ecs::system::Query<Entity, bevy::ecs::query::Changed<Md3NavigationDestination>>,
    nodes: bevy::ecs::system::Query<Entity, bevy::ecs::query::Changed<bevy::ui::Node>>,
    backgrounds: bevy::ecs::system::Query<
        Entity,
        bevy::ecs::query::Changed<bevy::ui::BackgroundColor>,
    >,
    mut log: bevy::ecs::system::ResMut<IdleLog>,
) {
    log.dests = dests.iter().collect();
    log.nodes = nodes.iter().collect();
    log.backgrounds = backgrounds.iter().collect();
}

#[test]
fn settled_bar_has_no_tooltip_entity_and_no_per_frame_writes() {
    let (mut app, _bar, items) = bar_app();
    app.init_resource::<IdleLog>();
    app.add_systems(bevy::app::Last, record_idle);
    for _ in 0..10 {
        tick_ms(&mut app, 100);
    }
    assert!(
        surfaces(&mut app).is_empty(),
        "no tooltip entity while none is shown"
    );
    for frame in 0..5 {
        tick_ms(&mut app, 16);
        let log = app.world().resource::<IdleLog>();
        let hits = items
            .iter()
            .filter(|e| {
                log.dests.contains(e) || log.nodes.contains(e) || log.backgrounds.contains(e)
            })
            .count();
        assert_eq!(
            hits, 0,
            "frame {frame}: no item component is rewritten at rest"
        );
    }
    assert!(surfaces(&mut app).is_empty());
}
