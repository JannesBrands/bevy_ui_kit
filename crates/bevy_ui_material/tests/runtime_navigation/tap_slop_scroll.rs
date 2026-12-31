//! Scroll-acceptance tap cancellation (#386) through real picking:
//! drags a scroll view accepts must not activate the widget the press
//! started on, and must not leave it dead for the next contact.

use super::tap_slop::{
    bare_guarded_node, drag_right_and_release, drag_up_and_release, picking_app, settle_rect,
    spawn_spaced_list, touch, touch_id,
};

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::input::touch::TouchPhase;
use bevy::math::Vec2;
use bevy::picking::events::PointerClick;
use bevy::prelude::Node;
use bevy::ui::{Overflow, Val};
use bevy::window::WindowEvent;

use bevy_ui_foundation::{TapSlopGuard, TapSlopTracker};
use bevy_ui_material::Md3ListItem;
use bevy_ui_material::core::assets::Md3IconId;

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
#[test]
fn scroll_ending_off_the_tile_does_not_leave_it_dead() {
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
    // Scroll drag accepted, then the finger leaves sideways and
    // releases off the tile (the scroll cancel set the owner).
    let (centre, _size) = settle_rect(&mut app, tile);
    touch_id(&mut app, window, 42, TouchPhase::Started, centre);
    app.update();
    app.update();
    let mut pos = centre;
    for _ in 0..6 {
        pos.y -= 25.0;
        touch_id(&mut app, window, 42, TouchPhase::Moved, pos);
        app.update();
    }
    pos.x += 500.0;
    touch_id(&mut app, window, 42, TouchPhase::Moved, pos);
    app.update();
    touch_id(&mut app, window, 42, TouchPhase::Ended, pos);
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(
        clicks.load(Ordering::SeqCst),
        0,
        "scroll drag does not activate"
    );
    // Tap the tile again with a fresh touch id (wherever it scrolled to).
    let (centre2, _size2) = settle_rect(&mut app, tile);
    if centre2.y >= 0.0 && centre2.y < 200.0 {
        touch_id(&mut app, window, 43, TouchPhase::Started, centre2);
        app.update();
        app.update();
        touch_id(&mut app, window, 43, TouchPhase::Ended, centre2);
        for _ in 0..3 {
            app.update();
        }
        assert_eq!(
            clicks.load(Ordering::SeqCst),
            1,
            "tap after the scroll still works"
        );
    }
}

#[test]
fn hit_child_press_is_cancelled_at_the_marked_ancestor() {
    let (mut app, window) = picking_app();
    let clicks = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&clicks);
    let node = bare_guarded_node(&mut app, move |commands, entity| {
        let counter = Arc::clone(&sink);
        commands.entity(entity).observe(move |_: On<PointerClick>| {
            counter.fetch_add(1, Ordering::SeqCst);
        });
        // Pickable host content inside the marked widget: the pressing
        // entry belongs to the child, not the marked ancestor.
        commands.entity(entity).with_children(|parent| {
            parent.spawn((
                bevy::picking::Pickable::default(),
                Node {
                    width: Val::Px(400.0),
                    height: Val::Px(56.0),
                    flex_shrink: 0.0,
                    ..Default::default()
                },
            ));
        });
    });
    drag_right_and_release(&mut app, window, node, 25.0, false, 1.0);
    assert_eq!(
        clicks.load(Ordering::SeqCst),
        0,
        "25 dp from the child does not click the ancestor"
    );
    drag_right_and_release(&mut app, window, node, 10.0, false, 1.0);
    assert_eq!(
        clicks.load(Ordering::SeqCst),
        1,
        "10 dp from the child still clicks"
    );
}

#[test]
fn inner_unmarked_button_keeps_its_tap_under_a_marked_outer() {
    let (mut app, window) = picking_app();
    let outer_clicks = Arc::new(AtomicUsize::new(0));
    let inner_clicks = Arc::new(AtomicUsize::new(0));
    let outer_sink = Arc::clone(&outer_clicks);
    let inner_sink = Arc::clone(&inner_clicks);
    let inner_cell: Arc<std::sync::Mutex<Option<Entity>>> = Arc::new(std::sync::Mutex::new(None));
    let inner_capture = Arc::clone(&inner_cell);
    let _outer = bare_guarded_node(&mut app, move |commands, entity| {
        commands.entity(entity).insert(bevy::ui_widgets::Button);
        let oc = outer_sink;
        commands.entity(entity).observe(move |_: On<PointerClick>| {
            oc.fetch_add(1, Ordering::SeqCst);
        });
        commands.entity(entity).with_children(|parent| {
            let inner = parent
                .spawn((
                    bevy::ui_widgets::Button,
                    bevy::picking::Pickable::default(),
                    bevy::picking::hover::PickingInteraction::default(),
                    Node {
                        width: Val::Px(200.0),
                        height: Val::Px(56.0),
                        ..Default::default()
                    },
                ))
                .id();
            *inner_capture.lock().expect("inner cell") = Some(inner);
            parent
                .commands()
                .entity(inner)
                .observe(move |_: On<bevy::ui_widgets::Activate>| {
                    inner_sink.fetch_add(1, Ordering::SeqCst);
                });
        });
    });
    let inner = inner_cell
        .lock()
        .expect("inner cell")
        .expect("inner spawned");
    drag_right_and_release(&mut app, window, inner, 25.0, false, 1.0);
    assert_eq!(
        inner_clicks.load(Ordering::SeqCst),
        1,
        "inner unmarked button lives by its own rule"
    );
    assert_eq!(
        outer_clicks.load(Ordering::SeqCst),
        0,
        "outer marked widget loses"
    );
}

#[test]
fn right_click_on_a_marked_widget_still_fires() {
    use bevy::input::mouse::MouseButton;
    use bevy::input::mouse::MouseButtonInput;
    let (mut app, window) = picking_app();
    let clicks = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&clicks);
    let node = bare_guarded_node(&mut app, move |commands, entity| {
        let counter = Arc::clone(&sink);
        commands
            .entity(entity)
            .observe(move |click: On<PointerClick>| {
                if click.button == bevy::picking::pointer::PointerButton::Secondary {
                    counter.fetch_add(1, Ordering::SeqCst);
                }
            });
    });
    let (centre, _size) = settle_rect(&mut app, node);
    app.world_mut()
        .resource_mut::<bevy::ecs::message::Messages<WindowEvent>>()
        .write(WindowEvent::CursorMoved(bevy::window::CursorMoved {
            window,
            position: centre,
            delta: Some(Vec2::ZERO),
        }));
    app.world_mut()
        .resource_mut::<bevy::ecs::message::Messages<bevy::window::CursorMoved>>()
        .write(bevy::window::CursorMoved {
            window,
            position: centre,
            delta: Some(Vec2::ZERO),
        });
    for _ in 0..3 {
        app.update();
    }
    let button_input = |app: &mut App, state: bevy::input::ButtonState| {
        let input = MouseButtonInput {
            button: MouseButton::Right,
            state,
            window,
        };
        app.world_mut()
            .resource_mut::<bevy::ecs::message::Messages<WindowEvent>>()
            .write(WindowEvent::MouseButtonInput(input));
        app.world_mut()
            .resource_mut::<bevy::ecs::message::Messages<MouseButtonInput>>()
            .write(input);
    };
    button_input(&mut app, bevy::input::ButtonState::Pressed);
    app.update();
    app.update();
    button_input(&mut app, bevy::input::ButtonState::Released);
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(
        clicks.load(Ordering::SeqCst),
        1,
        "secondary click still fires"
    );
}

#[test]
fn scroll_inside_a_card_cancels_the_cards_tap() {
    let (mut app, window) = picking_app();
    let clicks = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&clicks);
    // Marked card (own click handler) containing a horizontal scroll list.
    let mut commands = app.world_mut().commands();
    let card = commands
        .spawn((
            TapSlopGuard,
            TapSlopTracker::default(),
            bevy::picking::Pickable::default(),
            bevy::picking::hover::PickingInteraction::default(),
            Node {
                width: Val::Px(400.0),
                height: Val::Px(200.0),
                ..Default::default()
            },
        ))
        .id();
    let counter = Arc::clone(&sink);
    commands.entity(card).observe(move |_: On<PointerClick>| {
        counter.fetch_add(1, Ordering::SeqCst);
    });
    let scroll_config = bevy_ui_material::material_scroll_config();
    let mut scroll_view = bevy_ui_foundation::ScrollViewState::default();
    scroll_view.axis = bevy_ui_foundation::ScrollAxis::Horizontal;
    scroll_view.content_extent = Vec2::new(5_000.0, 200.0);
    scroll_view.viewport_extent = Vec2::new(400.0, 200.0);
    scroll_view.auto_measure = false;
    scroll_view.apply_effective_physics(&scroll_config.effective_physics());
    let list = commands
        .spawn((
            Node {
                width: Val::Px(400.0),
                height: Val::Px(200.0),
                flex_direction: bevy::ui::FlexDirection::Row,
                overflow: Overflow::scroll_x(),
                flex_shrink: 0.0,
                ..Default::default()
            },
            bevy::ui::ScrollPosition(Vec2::ZERO),
            scroll_view,
            scroll_config,
            bevy::ecs::hierarchy::ChildOf(card),
        ))
        .id();
    bevy_ui_foundation::register_scroll_drag_observers(&mut commands, list);
    commands.entity(list).with_children(|parent| {
        for _ in 0..30 {
            parent.spawn(Node {
                width: Val::Px(100.0),
                height: Val::Px(100.0),
                flex_shrink: 0.0,
                ..Default::default()
            });
        }
    });
    app.world_mut().flush();
    let (centre, _size) = settle_rect(&mut app, list);
    // Press on the bare list root below the 100 dp items: the press
    // target is the scroll root itself, so cancelling only below the
    // root (the old behaviour) leaves this entry — and the card above
    // it — alive.
    let centre = Vec2::new(centre.x, centre.y + 50.0);
    touch_id(&mut app, window, 42, TouchPhase::Started, centre);
    app.update();
    app.update();
    let mut pos = centre;
    for _ in 0..6 {
        pos.x -= 25.0;
        touch_id(&mut app, window, 42, TouchPhase::Moved, pos);
        app.update();
    }
    for _ in 0..3 {
        app.update();
    }
    touch_id(&mut app, window, 42, TouchPhase::Ended, pos);
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(
        clicks.load(Ordering::SeqCst),
        0,
        "a scroll accepted inside the card cancels the card tap above the root"
    );
}
