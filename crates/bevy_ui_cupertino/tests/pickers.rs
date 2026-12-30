//! Headless integration tests for the Cupertino pickers.
//!
//! Runs on `MinimalPlugins` plus the Cupertino foundations and picker plugins -
//! no renderer, window, asset server, or pointer backend. Wheel input is either
//! exercised through the public state machine or by triggering the same pointer
//! events the picking backend would send.

// Test assertions intentionally use unwrap/expect/panic and exact float
// comparisons against the values the systems under test just wrote.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use common::shared::hit_data;
use std::time::Duration;

use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput, NativeKey};
use bevy::input_focus::FocusedInput;
use bevy::math::Vec2;
use bevy::picking::events::{Pointer, PointerDrag, PointerDragStart, PointerPress};
use bevy::picking::pointer::{Location, PointerButton, PointerId};

use bevy_ui_cupertino::components::pickers::CupertinoPicker;
use bevy_ui_foundation::scroll::{FixedExtentSnap, ScrollViewState};

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;
use common::{root, theme, tick};

#[path = "pickers/date_picker.rs"]
#[allow(clippy::redundant_pub_crate)]
mod date_picker;
#[path = "pickers/date_picker_bounds.rs"]
mod date_picker_bounds;
#[path = "pickers/date_picker_sizing.rs"]
mod date_picker_sizing;
#[path = "pickers/date_picker_wp29.rs"]
mod date_picker_wp29;
#[path = "pickers/date_picker_wp4.rs"]
mod date_picker_wp4;
#[path = "pickers/helpers.rs"]
#[allow(clippy::redundant_pub_crate)]
mod helpers;
#[path = "pickers/timer_label_geometry.rs"]
mod timer_label_geometry;
#[path = "pickers/timer_picker.rs"]
mod timer_picker;
#[path = "pickers/wheel_and_picker.rs"]
mod wheel_and_picker;
#[path = "pickers/wheel_and_picker_wp30.rs"]
mod wheel_and_picker_wp30;
#[path = "pickers/wheel_font_idle.rs"]
mod wheel_font_idle;

/// Spawns a picker and settles the command queue.
fn spawn_picker(app: &mut App, picker: &CupertinoPicker) -> Entity {
    let parent = root(app);
    let theme = theme(app);
    let entity = {
        let mut commands = app.world_mut().commands();
        picker.spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();
    entity
}

/// A pointer at the origin of a headless 800x600 target.
fn pointer() -> Pointer {
    Pointer::new(
        PointerId::Mouse,
        Location {
            target: NormalizedRenderTarget::None {
                width: 800,
                height: 600,
            },
            position: Vec2::ZERO,
        },
    )
}

/// Triggers one focused key press on `entity` (the event the focused-input
/// dispatch sends to the focused wheel root).
fn press_key(app: &mut App, entity: Entity, key_code: KeyCode) {
    app.world_mut().trigger(FocusedInput::new(
        entity,
        KeyboardInput {
            key_code,
            logical_key: Key::Unidentified(NativeKey::Unidentified),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        },
        Entity::PLACEHOLDER,
    ));
}

/// Ticks at 50 ms until timed wheel scrolls (300 ms tap/keyboard, 200 ms
/// programmatic column scrolls) have settled.
fn settle(app: &mut App) {
    for _ in 0..12 {
        tick(app, Duration::from_millis(50));
    }
}

/// Triggers a primary-button drag on `entity`.
///
/// Since WP-3 drags run through the foundation scroll observers,
/// which require the picking backend's press -> drag-start -> drag
/// sequence (a bare `PointerDrag` is ignored, like the real backend
/// never sending one without a press). A second `drag` with the same
/// pointer finalizes the previous drag inside the start observer.
fn drag(app: &mut App, entity: Entity, delta: Vec2) {
    let pointer = pointer();
    app.world_mut().trigger(PointerPress {
        entity,
        pointer: pointer.clone(),
        button: PointerButton::Primary,
        hit: hit_data(),
        count: 1,
    });
    app.world_mut().trigger(PointerDragStart {
        entity,
        pointer: pointer.clone(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    app.world_mut().trigger(PointerDrag {
        entity,
        pointer,
        button: PointerButton::Primary,
        distance: delta,
        delta,
    });
}

/// Jumps a spawned wheel to `index` through the foundation
/// controller (`FixedExtentSnap::jump_to_item`, WP-3/C28).
fn jump_wheel_to(app: &mut App, entity: Entity, index: i64) {
    let mut query = app
        .world_mut()
        .query::<(&mut ScrollViewState, &FixedExtentSnap)>();
    let (mut state, snap) = query
        .get_mut(app.world_mut(), entity)
        .expect("wheel scroll state + snap");
    let _ = snap.jump_to_item(&mut state, index);
}
