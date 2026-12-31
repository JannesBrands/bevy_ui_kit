//! #380: scroll drag slop is discarded only when something on the
//! hit→root path competes. Over plain content the drag follows the
//! finger from the first pixel; over Cupertino tappables (button,
//! switch, segmented) the behaviour is exactly as before.
#![allow(clippy::cast_precision_loss)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::math::Vec2;
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerDrag, PointerDragEnd, PointerDragStart, PointerPress};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::prelude::Node;
use bevy_ui_cupertino::components::actions::{CupertinoActivated, CupertinoButton};
use bevy_ui_cupertino::components::selection::{CupertinoSegmentedControl, CupertinoSwitch};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;
use bevy_ui_foundation::IntoUiElement;
use bevy_ui_foundation::ScrollViewState;

use super::common::{actions_test_app, children_of, theme};

fn touch_pointer(id: u64) -> Pointer {
    Pointer::new(
        PointerId::Touch(id),
        Location {
            target: NormalizedRenderTarget::None {
                width: 800,
                height: 600,
            },
            position: Vec2::new(100.0, 100.0),
        },
    )
}

fn trigger_press(app: &mut App, entity: Entity, pointer: &Pointer) {
    app.world_mut().commands().trigger(PointerPress {
        entity,
        pointer: pointer.clone(),
        button: PointerButton::Primary,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
        count: 1,
    });
    app.world_mut().flush();
}

fn trigger_drag_start(app: &mut App, entity: Entity, pointer: &Pointer) {
    app.world_mut().commands().trigger(PointerDragStart {
        entity,
        pointer: pointer.clone(),
        button: PointerButton::Primary,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
    });
    app.world_mut().flush();
}

fn trigger_drag(app: &mut App, entity: Entity, pointer: &Pointer, distance_y: f32, delta_y: f32) {
    app.world_mut().commands().trigger(PointerDrag {
        entity,
        pointer: pointer.clone(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, distance_y),
        delta: Vec2::new(0.0, delta_y),
    });
    app.world_mut().flush();
}

fn trigger_drag_end(app: &mut App, entity: Entity, pointer: &Pointer, distance_y: f32) {
    app.world_mut().commands().trigger(PointerDragEnd {
        entity,
        pointer: pointer.clone(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, distance_y),
    });
    app.world_mut().flush();
}

fn list_offset(app: &App, root: Entity) -> f32 {
    app.world()
        .entity(root)
        .get::<ScrollViewState>()
        .expect("scroll state")
        .offset
        .y
}

/// Spawns a pinned-extent vertical foundation list plus one widget
/// child, returning (list root, widget target).
fn spawn_list_with_widget(
    app: &mut App,
    widget: impl FnOnce(&mut bevy::ecs::system::Commands<'_, '_>, Entity, &CupertinoThemeData) -> Entity,
) -> (Entity, Entity) {
    let theme = theme(app);
    let mut commands = app.world_mut().commands();
    let root = bevy_ui_foundation::ScrollView::vertical()
        .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 5_000.0))
        .spawn_into(&mut commands, None);
    let target = widget(&mut commands, root, &theme);
    app.world_mut().flush();
    (root, target)
}

fn drag_touch_80(app: &mut App, root: Entity, target: Entity) -> f32 {
    let pointer = touch_pointer(51);
    trigger_press(app, target, &pointer);
    trigger_drag_start(app, target, &pointer);
    // Ten 8 px steps: uncontested travel applies in full (80);
    // contested travel discards pending at acceptance (#384) and
    // applies the remaining 56.
    for step in 1..=10 {
        trigger_drag(app, target, &pointer, -8.0 * step as f32, -8.0);
        app.update();
    }
    let offset = list_offset(app, root);
    trigger_drag_end(app, target, &pointer, -80.0);
    app.update();
    offset
}

#[test]
fn plain_content_drag_follows_finger_from_first_pixel() {
    let mut app = actions_test_app();
    let (root, target) = {
        let mut commands = app.world_mut().commands();
        let root = bevy_ui_foundation::ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 5_000.0))
            .spawn_into(&mut commands, None);
        let mut target = Entity::PLACEHOLDER;
        commands.entity(root).with_children(|parent| {
            target = parent.spawn(Node::default()).id();
        });
        (root, target)
    };
    app.world_mut().flush();
    assert_eq!(drag_touch_80(&mut app, root, target), 80.0);
}

#[test]
fn cupertino_button_contests_and_small_tap_still_taps() {
    let mut app = actions_test_app();
    let activations = Arc::new(AtomicUsize::new(0));
    let (root, button) = spawn_list_with_widget(&mut app, |commands, root, theme| {
        CupertinoButton::new("Save").spawn(commands, root, theme)
    });
    {
        let counter = Arc::clone(&activations);
        app.world_mut()
            .entity_mut(button)
            .observe(move |_: On<CupertinoActivated>| {
                counter.fetch_add(1, Ordering::SeqCst);
            });
        app.world_mut().flush();
    }
    let pointer = touch_pointer(52);
    trigger_press(&mut app, button, &pointer);
    trigger_drag_start(&mut app, button, &pointer);
    trigger_drag(&mut app, button, &pointer, -8.0, -8.0);
    app.world_mut()
        .commands()
        .trigger(bevy::picking::events::PointerMove {
            entity: button,
            hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
            delta: Vec2::new(0.0, -8.0),
            pointer: Pointer::new(
                pointer.id,
                Location {
                    target: NormalizedRenderTarget::None {
                        width: 800,
                        height: 600,
                    },
                    position: Vec2::new(100.0, 92.0),
                },
            ),
        });
    app.world_mut().flush();
    app.update();
    assert_eq!(
        list_offset(&app, root),
        0.0,
        "small drag on a button never scrolls"
    );
    let gesture = app
        .world()
        .entity(button)
        .get::<bevy_ui_cupertino::foundation::GestureState>()
        .expect("button gesture state");
    assert!(
        !gesture.tap_cancelled,
        "8 px movement does not cancel the tap"
    );
    trigger_drag_end(&mut app, button, &pointer, -8.0);
    app.world_mut()
        .trigger(bevy::ui_widgets::Activate { entity: button });
    app.update();
    assert_eq!(
        activations.load(Ordering::SeqCst),
        1,
        "button still activates on the small-move tap"
    );
}

#[test]
fn cupertino_button_drag_keeps_slop() {
    let mut app = actions_test_app();
    let (root, button) = spawn_list_with_widget(&mut app, |commands, root, theme| {
        CupertinoButton::new("Save").spawn(commands, root, theme)
    });
    assert_eq!(drag_touch_80(&mut app, root, button), 56.0);
}

#[test]
fn cupertino_switch_contests() {
    let mut app = actions_test_app();
    app.add_plugins(bevy_ui_cupertino::CupertinoSelectionPlugin);
    let (root, target) = spawn_list_with_widget(&mut app, |commands, root, theme| {
        CupertinoSwitch::new(false).spawn(commands, root, theme)
    });
    assert_eq!(drag_touch_80(&mut app, root, target), 56.0);
}

#[test]
fn cupertino_segmented_contests() {
    let mut app = actions_test_app();
    app.add_plugins(bevy_ui_cupertino::CupertinoSelectionPlugin);
    let (root, segmented) = spawn_list_with_widget(&mut app, |commands, root, theme| {
        CupertinoSegmentedControl::new([(0, "One"), (1, "Two")], Some(0))
            .spawn(commands, root, theme)
    });
    // The tap target is a segment button (it carries the press
    // observers), not the segmented container itself.
    let press_key = app
        .world()
        .event_key::<PointerPress>()
        .expect("press event key");
    let target = find_press_target(&app, segmented, press_key).expect("segment button");
    assert_eq!(drag_touch_80(&mut app, root, target), 56.0);
}

/// First descendant whose observers include a `PointerPress` observer.
fn find_press_target(
    app: &App,
    root: Entity,
    press_key: bevy::ecs::event::EventKey,
) -> Option<Entity> {
    let mut queue = vec![root];
    let mut index = 0;
    while index < queue.len() {
        let entity = queue[index];
        index += 1;
        if entity != root
            && let Some(observed) = app
                .world()
                .entity(entity)
                .get::<bevy::ecs::observer::ObservedBy>()
        {
            for observer_entity in observed.get() {
                if let Some(observer) = app
                    .world()
                    .entity(*observer_entity)
                    .get::<bevy::ecs::observer::Observer>()
                    && observer.descriptor().event_keys().contains(&press_key)
                {
                    return Some(entity);
                }
            }
        }
        queue.extend(children_of(app, entity));
    }
    None
}
