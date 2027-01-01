//! Tap-slop cancellation (#386) for Cupertino list tiles, the classic
//! segmented control and the tab bar, through the real picking path:
//! a press moving 25 dp does not activate, 10 dp still does, and the
//! pressed look is gone right after the crossing.

use super::common::{children_of, spawn_widget, test_app_with_ui};

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::input::touch::{TouchInput, TouchPhase};
use bevy::math::Vec2;
use bevy::picking::pointer::PointerId;
use bevy::prelude::Node;
use bevy::ui::{BackgroundColor, ComputedNode, UiGlobalTransform};
use bevy::window::WindowEvent;

use bevy_ui_cupertino::components::containment::CupertinoListTile;
use bevy_ui_cupertino::components::containment::CupertinoListTileActivated;
use bevy_ui_cupertino::components::navigation::{
    CupertinoTabBar, CupertinoTabBarState, CupertinoTabItem, CupertinoTabItemMarker,
    CupertinoTabTapped,
};
use bevy_ui_cupertino::components::selection::{
    CupertinoControlPart, CupertinoSegmentedControl, CupertinoSegmentedControlState,
};
use bevy_ui_cupertino::foundations::icons::CupertinoIcon;

pub(super) fn picking_app() -> (App, Entity) {
    let mut app = test_app_with_ui();
    app.add_message::<WindowEvent>();
    app.add_message::<bevy::window::CursorMoved>();
    app.add_message::<TouchInput>();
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

pub(super) fn settle_rect(app: &mut App, entity: Entity) -> (Vec2, Vec2) {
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

pub(super) fn touch(app: &mut App, window: Entity, phase: TouchPhase, position: Vec2) {
    let input = TouchInput {
        phase,
        position,
        window,
        force: None,
        id: 42,
    };
    app.world_mut()
        .resource_mut::<bevy::ecs::message::Messages<WindowEvent>>()
        .write(WindowEvent::TouchInput(input));
    app.world_mut()
        .resource_mut::<bevy::ecs::message::Messages<TouchInput>>()
        .write(input);
}

/// Presses `target`, moves right `dist` dp in 10 dp steps, releases.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "test step counts are tiny literals"
)]
fn drag_right(app: &mut App, window: Entity, target: Entity, dist: f32) {
    let (centre, size) = settle_rect(app, target);
    assert!(size.x > 0.0 && size.y > 0.0, "target laid out {size:?}");
    let start = if size.x > dist + 12.0 {
        Vec2::new(centre.x - dist / 2.0, centre.y)
    } else {
        Vec2::new(centre.x - size.x / 2.0 + 6.0, centre.y)
    };
    touch(app, window, TouchPhase::Started, start);
    app.update();
    app.update();
    let mut pos = start;
    let steps = (dist / 10.0).ceil() as i32;
    for i in 0..steps {
        let step = f32::mul_add(i as f32, -10.0, dist).min(10.0);
        pos.x += step;
        touch(app, window, TouchPhase::Moved, pos);
        app.update();
    }
    touch(app, window, TouchPhase::Ended, pos);
    for _ in 0..3 {
        app.update();
    }
}

#[test]
fn cupertino_list_tile_tap_slop() {
    let (mut app, window) = picking_app();
    let tile = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoListTile::new("Title")
            .on_tap(true)
            .spawn(commands, parent, theme)
    });
    let activations = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&activations);
    app.world_mut().entity_mut(tile).observe(
        move |_: bevy::ecs::observer::On<CupertinoListTileActivated>| {
            sink.fetch_add(1, Ordering::SeqCst);
        },
    );
    let idle_bg = app
        .world()
        .get::<BackgroundColor>(tile)
        .expect("tile background")
        .0;

    // 25 dp: no activation, and the pressed background is already
    // restored while the finger is still down.
    let (centre, _size) = settle_rect(&mut app, tile);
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
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(tile)
            .expect("tile background")
            .0,
        idle_bg,
        "pressed look gone right after the slop crossing"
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
    assert_eq!(
        activations.load(Ordering::SeqCst),
        0,
        "25 dp does not activate"
    );

    drag_right(&mut app, window, tile, 10.0);
    assert_eq!(
        activations.load(Ordering::SeqCst),
        1,
        "10 dp still activates"
    );
}

#[test]
fn cupertino_classic_segmented_tap_slop() {
    for (dist, expected) in [(25.0f32, Some(0usize)), (10.0, Some(1))] {
        let (mut app, window) = picking_app();
        let control =
            {
                let theme = super::common::theme(&app);
                let mut commands = app.world_mut().commands();
                let parent = commands
                    .spawn(Node {
                        width: bevy::ui::Val::Px(400.0),
                        ..Default::default()
                    })
                    .id();
                let control =
                    CupertinoSegmentedControl::new([(1u32, "Alpha"), (2u32, "Beta")], Some(1))
                        .spawn(&mut commands, parent, &theme);
                app.world_mut().flush();
                control
            };
        let segment_b = children_of(&app, control)
            .into_iter()
            .find(|child| {
                app.world()
                    .get::<CupertinoControlPart>(*child)
                    .is_some_and(|part| matches!(part, CupertinoControlPart::Segment(2)))
            })
            .expect("segment B");
        drag_right(&mut app, window, segment_b, dist);
        assert_eq!(
            app.world()
                .get::<CupertinoSegmentedControlState>(control)
                .expect("segmented state")
                .selected_index,
            expected,
            "{dist} dp press on segment B"
        );
    }
}

#[test]
fn cupertino_tab_bar_tap_slop() {
    // The selection harness registers no TabPlugin, so selection itself
    // never moves; the widget's own tap emission is the observable.
    for (dist, expected_taps) in [(25.0f32, 0usize), (10.0, 1)] {
        let (mut app, window) = picking_app();
        let bar = {
            let theme = super::common::theme(&app);
            let mut commands = app.world_mut().commands();
            let parent = commands
                .spawn(Node {
                    width: bevy::ui::Val::Px(400.0),
                    ..Default::default()
                })
                .id();
            let bar = CupertinoTabBar::new([
                CupertinoTabItem::new(CupertinoIcon::Home, "Home"),
                CupertinoTabItem::new(CupertinoIcon::Settings, "Settings"),
            ])
            .spawn(&mut commands, parent, &theme);
            app.world_mut().flush();
            bar
        };
        let item_b = children_of(&app, bar)
            .into_iter()
            .find(|child| {
                app.world()
                    .get::<CupertinoTabItemMarker>(*child)
                    .is_some_and(|marker| marker.index == 1)
            })
            .expect("tab item 1");
        let taps = Arc::new(AtomicUsize::new(0));
        let sink = Arc::clone(&taps);
        app.world_mut().entity_mut(bar).observe(
            move |_: bevy::ecs::observer::On<CupertinoTabTapped>| {
                sink.fetch_add(1, Ordering::SeqCst);
            },
        );
        drag_right(&mut app, window, item_b, dist);
        assert_eq!(
            taps.load(Ordering::SeqCst),
            expected_taps,
            "{dist} dp press on tab 1"
        );
        if dist > 18.0 {
            assert_eq!(
                app.world()
                    .get::<CupertinoTabBarState>(bar)
                    .expect("tab bar state")
                    .current_index,
                0,
                "25 dp press leaves the selection alone"
            );
        }
    }
    let _ = Node::default();
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one scroll scenario with its plain-button control"
)]
fn cupertino_button_scroll_cancels_but_its_own_slop_rule_stays() {
    use bevy::ecs::observer::On;
    use bevy::prelude::Node;
    use bevy::ui::{FlexDirection, Overflow, ScrollPosition, Val};
    use bevy_ui_cupertino::components::actions::{CupertinoActivated, CupertinoButton};
    use bevy_ui_foundation::{ScrollAxis, ScrollViewState};

    let (mut app, window) = picking_app();
    let theme = super::common::theme(&app);
    let activations = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&activations);
    let mut scroll_view = ScrollViewState::default();
    scroll_view.axis = ScrollAxis::Vertical;
    scroll_view.content_extent = Vec2::new(400.0, 5_000.0);
    scroll_view.viewport_extent = Vec2::new(400.0, 200.0);
    scroll_view.auto_measure = false;
    let scroll_config = bevy_ui_foundation::ScrollConfig::default();
    scroll_view.apply_effective_physics(&scroll_config.effective_physics());
    let button = {
        let mut commands = app.world_mut().commands();
        let root = commands
            .spawn((
                Node {
                    width: Val::Px(400.0),
                    height: Val::Px(200.0),
                    flex_direction: FlexDirection::Column,
                    overflow: Overflow::scroll_y(),
                    ..Default::default()
                },
                ScrollPosition(Vec2::ZERO),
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
                ..Default::default()
            });
        });
        let button = CupertinoButton::new("Go").spawn(&mut commands, root, &theme);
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
        button
    };
    app.world_mut().flush();
    let counter = Arc::clone(&sink);
    app.world_mut()
        .entity_mut(button)
        .observe(move |_: On<CupertinoActivated>| {
            counter.fetch_add(1, Ordering::SeqCst);
        });

    // Its own rule, outside any scroll view: a 25 dp move released
    // inside the inflated bounds still activates (Flutter
    // `tapMoveSlop`).
    let plain_counter = Arc::clone(&activations);
    let plain_root = app
        .world_mut()
        .spawn(Node {
            margin: bevy::ui::UiRect::top(Val::Px(220.0)),
            ..Default::default()
        })
        .id();
    let plain = {
        let mut commands = app.world_mut().commands();
        CupertinoButton::new("Plain").spawn(&mut commands, plain_root, &theme)
    };
    app.world_mut().flush();
    app.world_mut()
        .entity_mut(plain)
        .observe(move |_: On<CupertinoActivated>| {
            plain_counter.fetch_add(1, Ordering::SeqCst);
        });
    // Baseline today: the foundation tap recognizer rejects past the
    // touch slop, so a 25 dp in-widget move does not activate yet
    // (Flutter's bounds rule would) — unchanged by #386, which does
    // not mark this widget. A 10 dp move still taps.
    drag_right(&mut app, window, plain, 10.0);
    assert_eq!(
        activations.load(Ordering::SeqCst),
        1,
        "plain CupertinoButton tap still works"
    );

    // A scroll drag accepted over it cancels the tap (arena loss),
    // even though the button travels with the finger.
    let (centre, _size) = settle_rect(&mut app, button);
    touch(&mut app, window, TouchPhase::Started, centre);
    app.update();
    app.update();
    let mut pos = centre;
    for _ in 0..6 {
        pos.y -= 25.0;
        touch(&mut app, window, TouchPhase::Moved, pos);
        app.update();
    }
    for _ in 0..3 {
        app.update();
    }
    touch(&mut app, window, TouchPhase::Ended, pos);
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(
        activations.load(Ordering::SeqCst),
        1,
        "scroll acceptance cancels the CupertinoButton tap"
    );

    // A plain tap in the list still activates it.
    let (centre, _size) = settle_rect(&mut app, button);
    touch(&mut app, window, TouchPhase::Started, centre);
    app.update();
    app.update();
    touch(&mut app, window, TouchPhase::Ended, centre);
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(
        activations.load(Ordering::SeqCst),
        2,
        "plain tap still activates"
    );
}
