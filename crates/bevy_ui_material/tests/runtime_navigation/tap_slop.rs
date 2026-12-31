//! Tap-slop cancellation (#386) through the real picking path: a touch
//! drag that the scroll view accepts must not activate the widget the
//! press started on, even when the finger is released over it again
//! (the tile travels with the finger). A plain tap in the list still
//! activates.

use super::common::test_app_with_ui;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::input::touch::{TouchInput, TouchPhase};
use bevy::math::Vec2;
use bevy::picking::events::PointerClick;
use bevy::picking::pointer::PointerId;
use bevy::prelude::Node;
use bevy::ui::{ComputedNode, Overflow, UiGlobalTransform, Val};
use bevy::window::WindowEvent;

use bevy_ui_foundation::{TapSlopGuard, TapSlopTracker};
use bevy_ui_material::components::navigation::Md3NavigationBar;
use bevy_ui_material::components::navigation::{Md3NavigationDestination, Md3NavigationState};
use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::core::interaction::Md3InteractionState;
use bevy_ui_material::foundations::theme::Md3Theme;
use bevy_ui_material::{Md3Checkbox, Md3ListItem};

/// Real-picking app: window events, pointer input, a primary window and
/// a UI picking camera, like a running app's `DefaultPlugins` subset.
fn picking_app() -> (App, Entity) {
    let mut app = test_app_with_ui();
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
    (app, window)
}

fn rect_of(app: &App, entity: Entity) -> (Vec2, Vec2) {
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
}

fn settle_rect(app: &mut App, entity: Entity) -> (Vec2, Vec2) {
    let (mut centre, mut size) = rect_of(app, entity);
    let mut stable = 0;
    for _ in 0..40 {
        app.update();
        let next = rect_of(app, entity);
        if next == (centre, size) && size.x > 0.0 {
            stable += 1;
            if stable >= 3 {
                break;
            }
        } else {
            stable = 0;
        }
        (centre, size) = next;
    }
    (centre, size)
}

fn touch(app: &mut App, window: Entity, phase: TouchPhase, position: Vec2) {
    app.world_mut()
        .resource_mut::<bevy::ecs::message::Messages<WindowEvent>>()
        .write(WindowEvent::TouchInput(TouchInput {
            phase,
            position,
            window,
            force: None,
            id: 42,
        }));
}

/// Spawns a hand-built Md3-style scroll root (the bundle `Md3List`
/// spawns: scroll-y container, `ScrollViewState`, material scroll
/// config, registered drag observers) whose content starts with a
/// 150 dp spacer, then runs `build_target` as the first tappable row.
fn spawn_spaced_list(
    app: &mut App,
    build_target: impl FnOnce(&mut bevy::ecs::system::Commands<'_, '_>, Entity, &Md3Theme) -> Entity,
) -> (Entity, Entity) {
    let theme = app.world().resource::<Md3Theme>().clone();
    let scroll_config = bevy_ui_material::material_scroll_config();
    let mut scroll_view = bevy_ui_foundation::ScrollViewState::default();
    scroll_view.axis = bevy_ui_foundation::ScrollAxis::Vertical;
    scroll_view.content_extent = Vec2::new(400.0, 5_000.0);
    scroll_view.viewport_extent = Vec2::new(400.0, 200.0);
    scroll_view.auto_measure = false;
    scroll_view.apply_effective_physics(&scroll_config.effective_physics());
    let mut commands = app.world_mut().commands();
    let root = commands
        .spawn((
            Node {
                width: Val::Px(400.0),
                height: Val::Px(200.0),
                flex_direction: bevy::ui::FlexDirection::Column,
                overflow: Overflow::scroll_y(),
                ..Default::default()
            },
            bevy::ui::ScrollPosition(Vec2::ZERO),
            scroll_view,
            scroll_config,
        ))
        .id();
    bevy_ui_foundation::register_scroll_drag_observers(&mut commands, root);
    commands.entity(root).with_children(|parent| {
        parent.spawn(Node {
            width: Val::Px(400.0),
            height: Val::Px(150.0),
            flex_shrink: 0.0,
            overflow: Overflow::visible(),
            ..Default::default()
        });
    });
    let target = build_target(&mut commands, root, &theme);
    // Real laid-out content height, so the scroll translation is not
    // clamped to the spacer-plus-target height.
    commands.entity(root).with_children(|parent| {
        for _ in 0..30 {
            parent.spawn(Node {
                width: Val::Px(400.0),
                height: Val::Px(56.0),
                flex_shrink: 0.0,
                ..Default::default()
            });
        }
    });
    app.world_mut().flush();
    (root, target)
}

/// Presses `target` centre, drags up `total_dp` in 25 dp steps (one
/// frame each), then releases at the final finger position — over the
/// same (now scrolled) target.
fn drag_up_and_release(app: &mut App, window: Entity, target: Entity, total_dp: f32) {
    let (centre, size) = settle_rect(app, target);
    assert!(size.x > 0.0 && size.y > 0.0, "target laid out {size:?}");
    touch(app, window, TouchPhase::Started, centre);
    app.update();
    app.update();
    let mut pos = centre;
    let steps = (total_dp / 25.0).ceil() as i32;
    for i in 0..steps {
        let step = (total_dp - f32::from(i as i16) * 25.0).min(25.0);
        pos.y -= step;
        touch(app, window, TouchPhase::Moved, pos);
        app.update();
    }
    // Rest over the (scrolled) target for a few frames, like a finger
    // pausing before it lifts.
    for _ in 0..3 {
        app.update();
    }
    touch(app, window, TouchPhase::Ended, pos);
    for _ in 0..3 {
        app.update();
    }
}

#[test]
fn scroll_drag_starting_on_a_list_tile_does_not_activate_it() {
    let (mut app, window) = picking_app();
    let (_root, tile) = spawn_spaced_list(&mut app, |commands, root, theme| {
        let mut target = Entity::PLACEHOLDER;
        commands.entity(root).with_children(|parent| {
            target = Md3ListItem::<()>::new()
                .headline("Ada Lovelace")
                .leading_icon(Md3IconId::Person)
                .spawn(parent, theme);
        });
        target
    });
    app.world_mut()
        .get_mut::<Node>(tile)
        .expect("tile node")
        .flex_shrink = 0.0;
    // A standalone tile keeps the stock Activate for host observers
    // (and selection state lives on Md3ListState only inside a list);
    // count activations through the tile's own Activate event.
    let clicks = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&clicks);
    app.world_mut()
        .entity_mut(tile)
        .observe(move |_: On<bevy::ui_widgets::Activate>| {
            sink.fetch_add(1, Ordering::SeqCst);
        });

    drag_up_and_release(&mut app, window, tile, 150.0);
    assert_eq!(
        clicks.load(Ordering::SeqCst),
        0,
        "a scroll drag released over the same tile must not activate it"
    );
}

#[test]
fn plain_tap_in_the_list_still_activates_the_tile() {
    let (mut app, window) = picking_app();
    let (_root, tile) = spawn_spaced_list(&mut app, |commands, root, theme| {
        let mut target = Entity::PLACEHOLDER;
        commands.entity(root).with_children(|parent| {
            target = Md3ListItem::<()>::new()
                .headline("Ada Lovelace")
                .leading_icon(Md3IconId::Person)
                .spawn(parent, theme);
        });
        target
    });
    app.world_mut()
        .get_mut::<Node>(tile)
        .expect("tile node")
        .flex_shrink = 0.0;
    let clicks = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&clicks);
    app.world_mut()
        .entity_mut(tile)
        .observe(move |_: On<bevy::ui_widgets::Activate>| {
            sink.fetch_add(1, Ordering::SeqCst);
        });
    let (centre, _size) = settle_rect(&mut app, tile);
    touch(&mut app, window, TouchPhase::Started, centre);
    app.update();
    app.update();
    touch(&mut app, window, TouchPhase::Ended, centre);
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(
        clicks.load(Ordering::SeqCst),
        1,
        "a plain tap still activates"
    );
}

#[test]
fn scroll_drag_starting_on_a_host_node_does_not_click_it() {
    let (mut app, window) = picking_app();
    let clicks = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&clicks);
    let (_root, host) = spawn_spaced_list(&mut app, move |commands, root, _theme| {
        let mut target = Entity::PLACEHOLDER;
        let counter = Arc::clone(&sink);
        commands.entity(root).with_children(|parent| {
            target = parent
                .spawn((
                    bevy::picking::Pickable::default(),
                    Node {
                        width: Val::Px(400.0),
                        height: Val::Px(56.0),
                        flex_shrink: 0.0,
                        ..Default::default()
                    },
                ))
                .id();
            parent
                .commands()
                .entity(target)
                .observe(move |_: On<PointerClick>| {
                    counter.fetch_add(1, Ordering::SeqCst);
                });
        });
        target
    });

    drag_up_and_release(&mut app, window, host, 150.0);
    assert_eq!(
        clicks.load(Ordering::SeqCst),
        0,
        "a scroll drag released over the same node must not click it"
    );
}

/// Horizontal touch drag through real picking: press inside `target`,
/// move right `dist_dp` in ≤10 dp steps (one frame each), optionally
/// return to the start, rest, release. Positions are window (physical)
/// pixels: logical layout values times `scale`.
#[allow(
    clippy::too_many_arguments,
    reason = "test driver parameters mirror the touch sequences it drives"
)]
fn drag_right_and_release(
    app: &mut App,
    window: Entity,
    target: Entity,
    dist_dp: f32,
    back: bool,
    scale: f32,
) {
    let (centre, size) = settle_rect(app, target);
    assert!(size.x > 0.0 && size.y > 0.0, "target laid out {size:?}");
    let start_logical = if size.x > dist_dp + 12.0 {
        Vec2::new(centre.x - dist_dp / 2.0, centre.y)
    } else {
        Vec2::new(centre.x - size.x / 2.0 + 6.0, centre.y)
    };
    let touch_at = |app: &mut App, phase: TouchPhase, logical: Vec2| {
        touch(app, window, phase, logical * scale);
    };
    touch_at(app, TouchPhase::Started, start_logical);
    app.update();
    app.update();
    let mut logical = start_logical;
    let steps = (dist_dp / 10.0).ceil() as i32;
    for i in 0..steps {
        let step = (dist_dp - f32::from(i as i16) * 10.0).min(10.0);
        logical.x += step;
        touch_at(app, TouchPhase::Moved, logical);
        app.update();
    }
    if back {
        logical = start_logical;
        touch_at(app, TouchPhase::Moved, logical);
        app.update();
    }
    touch_at(app, TouchPhase::Ended, logical);
    for _ in 0..3 {
        app.update();
    }
}

fn bare_guarded_node(
    app: &mut App,
    extra: impl FnOnce(&mut bevy::ecs::system::Commands<'_, '_>, Entity),
) -> Entity {
    let mut commands = app.world_mut().commands();
    let entity = commands
        .spawn((
            TapSlopGuard,
            TapSlopTracker::default(),
            bevy::picking::Pickable::default(),
            bevy::picking::hover::PickingInteraction::default(),
            Node {
                width: Val::Px(400.0),
                height: Val::Px(56.0),
                ..Default::default()
            },
        ))
        .id();
    extra(&mut commands, entity);
    app.world_mut().flush();
    entity
}

#[test]
fn stock_button_tap_slop_and_pressed_look() {
    let (mut app, window) = picking_app();
    let clicks = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&clicks);
    let button = bare_guarded_node(&mut app, move |commands, entity| {
        commands.entity(entity).insert(bevy::ui_widgets::Button);
        let counter = Arc::clone(&sink);
        commands
            .entity(entity)
            .observe(move |_: On<bevy::ui_widgets::Activate>| {
                counter.fetch_add(1, Ordering::SeqCst);
            });
    });
    // 10 dp: activates.
    drag_right_and_release(&mut app, window, button, 10.0, false, 1.0);
    assert_eq!(clicks.load(Ordering::SeqCst), 1, "10 dp still taps");
    // 25 dp: no activation, and the pressed look is already gone while
    // the finger is still down (Md3InteractionState synced from
    // PickingInteraction but latching the slop cancellation).
    let (centre, _size) = settle_rect(&mut app, button);
    let start = Vec2::new(centre.x - 12.5, centre.y);
    touch(&mut app, window, TouchPhase::Started, start);
    app.update();
    app.update();
    touch(
        &mut app,
        window,
        TouchPhase::Moved,
        start + Vec2::new(25.0, 0.0),
    );
    app.update();
    assert!(
        app.world().get::<bevy::ui::Pressed>(button).is_none(),
        "Pressed marker removed at the slop crossing"
    );
    assert!(
        !app.world()
            .get::<Md3InteractionState>(button)
            .is_some_and(|state| state.pressed),
        "pressed look cleared right after crossing, finger still down"
    );
    touch(
        &mut app,
        window,
        TouchPhase::Ended,
        start + Vec2::new(25.0, 0.0),
    );
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(clicks.load(Ordering::SeqCst), 1, "25 dp does not activate");
    // Away and back: still no activation.
    drag_right_and_release(&mut app, window, button, 60.0, true, 1.0);
    assert_eq!(
        clicks.load(Ordering::SeqCst),
        1,
        "away-and-back does not revive"
    );
    // Semantic/keyboard activation is unaffected by the latch.
    app.world_mut()
        .trigger(bevy::ui_widgets::Activate { entity: button });
    app.update();
    assert_eq!(
        clicks.load(Ordering::SeqCst),
        2,
        "direct Activate still works"
    );
}

#[test]
fn own_pointer_click_handler_respects_the_slop() {
    let (mut app, window) = picking_app();
    let clicks = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&clicks);
    let node = bare_guarded_node(&mut app, move |commands, entity| {
        let counter = Arc::clone(&sink);
        commands.entity(entity).observe(move |_: On<PointerClick>| {
            counter.fetch_add(1, Ordering::SeqCst);
        });
    });
    drag_right_and_release(&mut app, window, node, 10.0, false, 1.0);
    assert_eq!(clicks.load(Ordering::SeqCst), 1, "10 dp clicks");
    drag_right_and_release(&mut app, window, node, 25.0, false, 1.0);
    assert_eq!(clicks.load(Ordering::SeqCst), 1, "25 dp does not click");
    drag_right_and_release(&mut app, window, node, 60.0, true, 1.0);
    assert_eq!(
        clicks.load(Ordering::SeqCst),
        1,
        "away-and-back does not click"
    );
}

#[test]
fn stock_checkbox_tap_slop() {
    let (mut app, window) = picking_app();
    let toggles = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&toggles);
    let checkbox = bare_guarded_node(&mut app, move |commands, entity| {
        commands.entity(entity).insert((
            bevy::ui_widgets::Checkbox,
            bevy::a11y::AccessibilityNode::default(),
        ));
        let counter = Arc::clone(&sink);
        commands
            .entity(entity)
            .observe(move |_: On<bevy::ui_widgets::ValueChange<bool>>| {
                counter.fetch_add(1, Ordering::SeqCst);
            });
    });
    drag_right_and_release(&mut app, window, checkbox, 25.0, false, 1.0);
    assert_eq!(toggles.load(Ordering::SeqCst), 0, "25 dp does not toggle");
    drag_right_and_release(&mut app, window, checkbox, 10.0, false, 1.0);
    assert_eq!(toggles.load(Ordering::SeqCst), 1, "10 dp toggles");
}

#[test]
fn second_finger_does_not_activate_or_cancel_the_first_press() {
    let (mut app, window) = picking_app();
    let clicks = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&clicks);
    let node = bare_guarded_node(&mut app, move |commands, entity| {
        let counter = Arc::clone(&sink);
        commands.entity(entity).observe(move |_: On<PointerClick>| {
            counter.fetch_add(1, Ordering::SeqCst);
        });
    });
    let (centre, _size) = settle_rect(&mut app, node);
    let touch_id = |app: &mut App, id: u64, phase: TouchPhase, position: Vec2| {
        app.world_mut()
            .resource_mut::<bevy::ecs::message::Messages<WindowEvent>>()
            .write(WindowEvent::TouchInput(TouchInput {
                phase,
                position,
                window,
                force: None,
                id,
            }));
    };
    touch_id(&mut app, 42, TouchPhase::Started, centre);
    app.update();
    touch_id(
        &mut app,
        43,
        TouchPhase::Started,
        centre + Vec2::new(5.0, 0.0),
    );
    app.update();
    app.update();
    // Second finger lifts first: no click from it.
    touch_id(
        &mut app,
        43,
        TouchPhase::Ended,
        centre + Vec2::new(5.0, 0.0),
    );
    app.update();
    app.update();
    assert_eq!(
        clicks.load(Ordering::SeqCst),
        0,
        "second finger release does not click"
    );
    // First finger lifts without moving: still clicks.
    touch_id(&mut app, 42, TouchPhase::Ended, centre);
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(clicks.load(Ordering::SeqCst), 1, "first finger still taps");
}

#[test]
fn slop_is_measured_in_dp_at_scale_factor_two() {
    let (mut app, window) = picking_app();
    // UiScale 2: layout is enlarged twofold, pointer positions stay in
    // logical pixels, and PointerSpace divides distances by the scale,
    // so 12 logical px of travel is 6 dp and 50 px is 25 dp.
    app.insert_resource(bevy::ui::UiScale(2.0));
    let clicks = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&clicks);
    let button = bare_guarded_node(&mut app, move |commands, entity| {
        commands.entity(entity).insert(bevy::ui_widgets::Button);
        let counter = Arc::clone(&sink);
        commands
            .entity(entity)
            .observe(move |_: On<bevy::ui_widgets::Activate>| {
                counter.fetch_add(1, Ordering::SeqCst);
            });
    });
    let (centre, _size) = settle_rect(&mut app, button);
    let tap_with_travel = |app: &mut App, travel_px: f32| {
        touch(app, window, TouchPhase::Started, centre);
        app.update();
        app.update();
        let mut pos = centre;
        let steps = (travel_px / 10.0).ceil() as i32;
        for i in 0..steps {
            let step = (travel_px - f32::from(i as i16) * 10.0).min(10.0);
            pos.x += step;
            touch(app, window, TouchPhase::Moved, pos);
            app.update();
        }
        touch(app, window, TouchPhase::Ended, pos);
        for _ in 0..3 {
            app.update();
        }
    };
    tap_with_travel(&mut app, 12.0);
    assert_eq!(clicks.load(Ordering::SeqCst), 1, "6 dp at scale 2 taps");
    tap_with_travel(&mut app, 50.0);
    assert_eq!(
        clicks.load(Ordering::SeqCst),
        1,
        "25 dp at scale 2 does not tap"
    );
}

#[test]
fn navigation_destination_and_checkbox_widget_tap_slop() {
    let (mut app, window) = picking_app();
    let theme = app.world().resource::<Md3Theme>().clone();
    let mut bar = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        let root = commands.spawn(Node::default()).id();
        commands.entity(root).with_children(|parent| {
            bar = Md3NavigationBar::new(vec![
                Md3NavigationDestination::new(0, "Home", Md3IconId::Home),
                Md3NavigationDestination::new(1, "Search", Md3IconId::Search),
                Md3NavigationDestination::new(2, "Star", Md3IconId::Star),
            ])
            .selected_index(0)
            .spawn(parent, &theme);
        });
    }
    app.world_mut().flush();
    let items = super::items_of(&app, bar);
    let search = items[1].0;
    drag_right_and_release(&mut app, window, search, 25.0, false, 1.0);
    assert_eq!(
        app.world()
            .get::<Md3NavigationState>(bar)
            .expect("bar state")
            .selected_index,
        0,
        "25 dp press on a destination does not select it"
    );
    drag_right_and_release(&mut app, window, search, 10.0, false, 1.0);
    assert_eq!(
        app.world()
            .get::<Md3NavigationState>(bar)
            .expect("bar state")
            .selected_index,
        1,
        "10 dp press still selects"
    );

    // Kit checkbox widget (stock Checkbox inside).
    let mut commands = app.world_mut().commands();
    let parent = commands.spawn(Node::default()).id();
    let checkbox = Md3Checkbox::new().spawn(&mut commands, parent, &theme);
    app.world_mut().flush();
    let was_checked = app
        .world()
        .get::<Md3InteractionState>(checkbox)
        .is_some_and(|s| s.selected);
    drag_right_and_release(&mut app, window, checkbox, 25.0, false, 1.0);
    let still = app
        .world()
        .get::<Md3InteractionState>(checkbox)
        .is_some_and(|s| s.selected);
    assert_eq!(
        was_checked, still,
        "25 dp press does not toggle the checkbox"
    );
}

#[test]
fn drag_end_still_fires_after_slop_cancellation() {
    let (mut app, window) = picking_app();
    let drag_ends = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&drag_ends);
    let node = bare_guarded_node(&mut app, move |commands, entity| {
        let counter = Arc::clone(&sink);
        commands
            .entity(entity)
            .observe(move |_: On<bevy::picking::events::PointerDragEnd>| {
                counter.fetch_add(1, Ordering::SeqCst);
            });
    });
    drag_right_and_release(&mut app, window, node, 25.0, false, 1.0);
    assert_eq!(
        drag_ends.load(Ordering::SeqCst),
        1,
        "cancelling the tap leaves drag delivery intact"
    );
}

#[test]
fn kit_radio_group_tap_slop() {
    use bevy_ui_material::components::selection::{Md3RadioButton, Md3RadioGroupState};
    let (mut app, window) = picking_app();
    let theme = app.world().resource::<Md3Theme>().clone();
    let mut commands = app.world_mut().commands();
    let parent = commands.spawn(Node::default()).id();
    let group = commands
        .spawn((
            Node::default(),
            Md3RadioGroupState::new(2),
            bevy::ui_widgets::RadioGroup,
        ))
        .id();
    commands.entity(parent).add_child(group);
    let radio_a =
        Md3RadioButton::new(0)
            .selected(true)
            .group(group)
            .spawn(&mut commands, group, &theme);
    let radio_b = Md3RadioButton::new(1)
        .group(group)
        .spawn(&mut commands, group, &theme);
    let _ = radio_a;
    let _ = (radio_a, commands);
    app.world_mut().flush();
    app.world_mut()
        .get_mut::<Node>(radio_b)
        .expect("radio node")
        .flex_shrink = 0.0;
    drag_right_and_release(&mut app, window, radio_b, 25.0, false, 1.0);
    assert_eq!(
        app.world()
            .get::<Md3RadioGroupState>(group)
            .expect("group state")
            .selected_index,
        Some(0),
        "25 dp press does not select the radio"
    );
    drag_right_and_release(&mut app, window, radio_b, 10.0, false, 1.0);
    assert_eq!(
        app.world()
            .get::<Md3RadioGroupState>(group)
            .expect("group state")
            .selected_index,
        Some(1),
        "10 dp press selects the radio"
    );
}
