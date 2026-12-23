//! Helper functions that several modules of this test binary use.

#![allow(clippy::expect_used, reason = "test code")]

use super::hit;
use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input::{ButtonInput, ButtonState};
use bevy::math::Vec2;
use bevy::picking::events::{
    Pointer, PointerDrag, PointerDragEnd, PointerDragStart, PointerPress, PointerRelease,
};
use bevy::picking::pointer::{Location, PointerButton, PointerId};

pub(crate) fn pointer_with_id(id: PointerId, x: f32, y: f32) -> Pointer {
    Pointer::new(
        id,
        Location {
            target: NormalizedRenderTarget::None {
                width: 800,
                height: 600,
            },
            position: Vec2::new(x, y),
        },
    )
}

pub(crate) fn updates(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

/// Writes one `KeyboardInput` message (the message-only delivery shape:
/// no `ButtonInput` press edge accompanies it).
pub(crate) fn write_key(app: &mut App, key_code: KeyCode, logical_key: Key, state: ButtonState) {
    app.world_mut().write_message(KeyboardInput {
        key_code,
        logical_key,
        state,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    });
}

pub(crate) fn press(app: &mut App, entity: Entity, id: PointerId, x: f32, y: f32) {
    app.world_mut().trigger(PointerPress {
        entity,
        pointer: pointer_with_id(id, x, y),
        button: PointerButton::Primary,
        hit: hit(),
        count: 1,
    });
}

/// One `PointerDrag` sample: press origin is `(100, 100)`, so `distance`
/// is the offset from it and `delta` the step since the previous sample.
pub(crate) fn drag(app: &mut App, entity: Entity, id: PointerId, distance: Vec2, delta: Vec2) {
    app.world_mut().trigger(PointerDrag {
        entity,
        pointer: pointer_with_id(id, 100.0 + distance.x, 100.0 + distance.y),
        button: PointerButton::Primary,
        distance,
        delta,
    });
}

pub(crate) fn drag_start(app: &mut App, entity: Entity, id: PointerId, x: f32, y: f32) {
    app.world_mut().trigger(PointerDragStart {
        entity,
        pointer: pointer_with_id(id, x, y),
        button: PointerButton::Primary,
        hit: hit(),
    });
}

pub(crate) fn drag_end(app: &mut App, entity: Entity, id: PointerId, distance: Vec2) {
    app.world_mut().trigger(PointerDragEnd {
        entity,
        pointer: pointer_with_id(id, 100.0 + distance.x, 100.0 + distance.y),
        button: PointerButton::Primary,
        distance,
    });
}

pub(crate) fn release(app: &mut App, entity: Entity, id: PointerId, x: f32, y: f32) {
    app.world_mut().trigger(PointerRelease {
        entity,
        pointer: pointer_with_id(id, x, y),
        button: PointerButton::Primary,
        hit: hit(),
    });
}

/// Releases every key in `keys` and clears their press edges, so the next
/// `tap_chord` is a fresh press.
pub(crate) fn release_keys(app: &mut App, keys: &[KeyCode]) {
    let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    for key in keys {
        keyboard.release(*key);
        keyboard.clear_just_pressed(*key);
    }
}
