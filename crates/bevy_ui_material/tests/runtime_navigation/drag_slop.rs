//! #380: scroll drag slop is discarded only when something on the
//! hit→root path competes for the pointer. Over plain content the
//! drag follows the finger from the first pixel; over Material
//! tappables (button, list tile, chip, switch, segmented, tab, text
//! field) and the slider the behaviour is exactly as before.

#![allow(unused_assignments, clippy::cast_precision_loss)]

use super::common::{children_of, current_theme, tab_items, test_app_with_keyboard};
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
use bevy::ui_widgets::Activate;
use bevy_ui_foundation::ScrollViewState;

use bevy_ui_foundation::IntoUiElement;
use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::actions::Md3SegmentedButtonState;
use bevy_ui_material::components::navigation::Md3Tabs;
use bevy_ui_material::core::interaction::Md3TouchGestureState;
use bevy_ui_material::md_filled_button;
use bevy_ui_material::{
    Md3Chip, Md3ChipKind, Md3ListItem, Md3SegmentedButton, Md3Slider, Md3Switch, Md3TextField,
};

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

/// Spawns a pinned-extent vertical foundation list and one widget
/// child under it, returning (list root, widget tap target).
fn spawn_list_with_widget(
    app: &mut App,
    widget: impl FnOnce(&mut bevy::ecs::system::Commands<'_, '_>, Entity, &Md3Theme) -> Entity,
) -> (Entity, Entity) {
    let theme = current_theme(app);
    let mut root = Entity::PLACEHOLDER;
    let mut target = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        root = bevy_ui_foundation::ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 5_000.0))
            .spawn_into(&mut commands, None);
        target = widget(&mut commands, root, &theme);
    }
    app.world_mut().flush();
    (root, target)
}

/// Drags touch ten `-8` steps (80 total) starting on `target`;
/// returns the list offset after the last sample (before release).
/// Uncontested travel applies in full (80); contested travel
/// discards the pending travel at acceptance (#384) and applies
/// the remaining 56.
fn drag_touch_80(app: &mut App, root: Entity, target: Entity) -> f32 {
    let pointer = touch_pointer(41);
    trigger_press(app, target, &pointer);
    trigger_drag_start(app, target, &pointer);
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
    let mut app = test_app_with_keyboard();
    let mut root = Entity::PLACEHOLDER;
    let mut target = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        root = bevy_ui_foundation::ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 5_000.0))
            .spawn_into(&mut commands, None);
        commands.entity(root).with_children(|parent| {
            target = parent.spawn(Node::default()).id();
        });
    }
    app.world_mut().flush();
    assert_eq!(drag_touch_80(&mut app, root, target), 80.0);
}

#[test]
fn material_button_contests_and_small_tap_still_taps() {
    let mut app = test_app_with_keyboard();
    let activations = Arc::new(AtomicUsize::new(0));
    let (root, button) = spawn_list_with_widget(&mut app, |commands, root, theme| {
        md_filled_button(commands, root, theme, "B")
    });
    {
        let counter = Arc::clone(&activations);
        app.world_mut()
            .entity_mut(button)
            .observe(move |_: On<Activate>| {
                counter.fetch_add(1, Ordering::SeqCst);
            });
        app.world_mut().flush();
    }
    let pointer = touch_pointer(42);
    // 8 px movement: no scroll, the touch still classifies as a tap,
    // and the release still activates (manual Activate trigger, the
    // convention of the other nav tests).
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
        .get::<Md3TouchGestureState>()
        .expect("button touch gesture");
    assert!(gesture.is_tap(), "8 px movement still classifies as a tap");
    trigger_drag_end(&mut app, button, &pointer, -8.0);
    app.world_mut().trigger(Activate { entity: button });
    app.update();
    assert_eq!(
        activations.load(Ordering::SeqCst),
        1,
        "button still activates on the small-move tap"
    );

    // (The large-move contested case lives in its own test below:
    // bevy's ButtonPlugin stops PointerDragEnd propagation at the
    // button, so a second drag in this app would meet the wedged
    // first-drag tracker the watchdog exists for.)
}

#[test]
fn material_button_drag_keeps_slop() {
    let mut app = test_app_with_keyboard();
    let (root, button) = spawn_list_with_widget(&mut app, |commands, root, theme| {
        md_filled_button(commands, root, theme, "B")
    });
    assert_eq!(drag_touch_80(&mut app, root, button), 56.0);
}

#[test]
fn material_list_tile_contests() {
    let mut app = test_app_with_keyboard();
    let theme = current_theme(&app);
    let mut root = Entity::PLACEHOLDER;
    let mut target = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        root = bevy_ui_foundation::ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 5_000.0))
            .spawn_into(&mut commands, None);
        commands.entity(root).with_children(|parent| {
            target = Md3ListItem::<()>::new()
                .headline("Ada Lovelace")
                .spawn(parent, &theme);
        });
    }
    app.world_mut().flush();
    assert_eq!(drag_touch_80(&mut app, root, target), 56.0);
}

#[test]
fn material_chip_contests() {
    let mut app = test_app_with_keyboard();
    let (root, target) = spawn_list_with_widget(&mut app, |commands, root, theme| {
        Md3Chip::new("Calendar", Md3ChipKind::Assist).spawn(commands, root, theme)
    });
    assert_eq!(drag_touch_80(&mut app, root, target), 56.0);
}

#[test]
fn material_switch_owns_its_drag() {
    // The switch's own drag handler (`switch_drag`) owns drags that
    // start on it — the list never scrolls, exactly as before.
    let mut app = test_app_with_keyboard();
    let (root, target) = spawn_list_with_widget(&mut app, |commands, root, theme| {
        Md3Switch::new(false).spawn(commands, root, theme)
    });
    assert_eq!(drag_touch_80(&mut app, root, target), 0.0);
}

#[test]
fn material_segmented_button_contests() {
    let mut app = test_app_with_keyboard();
    let (root, segmented) = spawn_list_with_widget(&mut app, |commands, root, theme| {
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("Day")
            .segment("Week")
            .spawn(commands, root, theme)
    });
    // The tap target is a segment button (carries the touch gesture).
    let target = find_touch_target(&app, segmented).expect("segment button");
    assert_eq!(drag_touch_80(&mut app, root, target), 56.0);
}

#[test]
fn material_text_field_does_not_let_the_list_swipe_for_the_first_pixels() {
    let mut app = test_app_with_keyboard();
    let theme = current_theme(&app);
    let mut root = Entity::PLACEHOLDER;
    let mut target = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        root = bevy_ui_foundation::ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 5_000.0))
            .spawn_into(&mut commands, None);
        commands.entity(root).with_children(|parent| {
            target = Md3TextField::new("Name").spawn(parent, &theme);
        });
    }
    app.world_mut().flush();
    // Text fields listen for press/drag on the field (#380 D), so the
    // list drag keeps the contested excess behaviour.
    assert_eq!(drag_touch_80(&mut app, root, target), 56.0);
}

#[test]
fn material_slider_in_list_owns_its_drag() {
    let mut app = test_app_with_keyboard();
    let (root, target) = spawn_list_with_widget(&mut app, |commands, root, theme| {
        Md3Slider::new().value(0.25).spawn(commands, root, theme)
    });
    assert_eq!(
        drag_touch_80(&mut app, root, target),
        0.0,
        "slider stops the drag before it reaches the list (unchanged)"
    );
}

#[test]
fn tab_in_list_contests_and_strip_drag_keeps_its_slop() {
    // A tab inside a list is tappable content: the list keeps the
    // contested slop exactly as before.
    let mut app = test_app_with_keyboard();
    let theme = current_theme(&app);
    let mut root = Entity::PLACEHOLDER;
    let mut tabs = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        root = bevy_ui_foundation::ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 5_000.0))
            .spawn_into(&mut commands, None);
        commands.entity(root).with_children(|parent| {
            tabs = Md3Tabs::new(["One", "Two", "Three"])
                .scrollable(true)
                .spawn(parent, &theme);
        });
    }
    app.world_mut().flush();
    let _ = tabs;
    let items = tab_items(&mut app);
    // 48, not 56: the strip's press-cancel observer stops the first
    // drag sample before it reaches the list (pre-existing strip
    // behaviour), so the list's acceptance discards samples 2-4
    // (24 px) and applies samples 5-10.
    assert_eq!(drag_touch_80(&mut app, root, items[0].0), 48.0);
}

/// First descendant (BFS) carrying an `Md3TouchGestureState`.
fn find_touch_target(app: &App, root: Entity) -> Option<Entity> {
    let mut queue = vec![root];
    let mut index = 0;
    while index < queue.len() {
        let entity = queue[index];
        index += 1;
        if entity != root
            && app
                .world()
                .entity(entity)
                .contains::<Md3TouchGestureState>()
        {
            return Some(entity);
        }
        queue.extend(children_of(app, entity));
    }
    None
}
