//! Headless integration tests for the Cupertino selection and control widgets.
//!
//! The suite runs on `MinimalPlugins` plus the Cupertino foundations and
//! [`CupertinoSelectionPlugin`] without a renderer, window, or asset server.
//! Pointer, keyboard, and semantic activation events are triggered directly on
//! the ECS, and every assertion reads state after the deferred commands have
//! been flushed, so the tests do not depend on frame timing or wall-clock time.

#![allow(clippy::module_name_repetitions)]
// Test assertions intentionally use unwrap/expect/panic and exact float
// comparisons against the values the systems under test just wrote.
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use common::shared::hit_data;
use std::sync::{Arc, Mutex};

use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::observer::On;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput, NativeKey};
use bevy::math::Vec2;
use bevy::picking::events::{Pointer, PointerDrag, PointerPress, PointerRelease};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::prelude::EntityEvent;
use bevy::ui_widgets::Activate;

use bevy_ui_cupertino::components::selection::CupertinoControlPart;

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;

#[path = "selection/checkbox.rs"]
mod checkbox;
#[path = "selection/disabled_tab_stops.rs"]
mod disabled_tab_stops;
#[path = "selection/focus_halo_geometry.rs"]
mod focus_halo_geometry;
#[path = "selection/helpers.rs"]
#[allow(clippy::redundant_pub_crate)]
mod helpers;
#[path = "selection/idle.rs"]
mod idle;
#[path = "selection/menu_anchor.rs"]
mod menu_anchor;
#[path = "selection/radio.rs"]
mod radio;
#[path = "selection/runtime_sync.rs"]
mod runtime_sync;
#[path = "selection/segmented.rs"]
mod segmented;
#[path = "selection/segmented_wp10.rs"]
mod segmented_wp10;
#[path = "selection/segmented_wp28.rs"]
mod segmented_wp28;
#[path = "selection/segmented_wp29.rs"]
mod segmented_wp29;
#[path = "selection/slider.rs"]
mod slider;
#[path = "selection/slider_gestures.rs"]
mod slider_gestures;
#[path = "selection/slider_parity.rs"]
mod slider_parity;
#[path = "selection/slider_rtl.rs"]
mod slider_rtl;
#[path = "selection/switch.rs"]
mod switch;
#[path = "selection/switch_arena.rs"]
mod switch_arena;
#[path = "selection/switch_wp31.rs"]
mod switch_wp31;
#[path = "selection/tap_slop.rs"]
#[allow(
    clippy::redundant_pub_crate,
    reason = "helpers shared with tap_slop_button"
)]
mod tap_slop;
#[path = "selection/tap_slop_button.rs"]
mod tap_slop_button;
#[path = "selection/touch_hover.rs"]
mod touch_hover;
#[path = "selection/wp28_1_directional.rs"]
mod wp28_1_directional;

// ── Harness ───────────────────────────────────────────────────────────

/// Finds the descendant of `root` carrying `part` (breadth-first, so
/// direct children win; the switch thumb lives under the track clip
/// node, one level down).
/// The centred label child of a classic segmented segment (the
/// segment container's only child).
#[allow(
    clippy::expect_used,
    reason = "test helper: a spawned classic segment always has its label child"
)]
fn segment_label(app: &App, segment: Entity) -> Entity {
    app.world()
        .entity(segment)
        .get::<Children>()
        .expect("segment children")
        .first()
        .copied()
        .expect("segment label child")
}

fn child_with(app: &App, root: Entity, part: CupertinoControlPart) -> Entity {
    let mut frontier = vec![root];
    while let Some(entity) = frontier.first().copied() {
        frontier.remove(0);
        let Some(children) = app.world().entity(entity).get::<Children>() else {
            continue;
        };
        for child in children.iter().copied() {
            if app
                .world()
                .entity(child)
                .get::<CupertinoControlPart>()
                .is_some_and(|candidate| *candidate == part)
            {
                return child;
            }
            frontier.push(child);
        }
    }
    panic!("descendant carrying the requested part")
}

/// Builds a pointer at `x` on the logical 1280x720 surface.
fn pointer_at(x: f32) -> Pointer {
    Pointer::new(
        PointerId::Mouse,
        Location {
            target: NormalizedRenderTarget::None {
                width: 1280,
                height: 720,
            },
            position: Vec2::new(x, 8.0),
        },
    )
}

/// Triggers a primary pointer press at `x`.
fn press(app: &mut App, entity: Entity, x: f32) {
    app.world_mut().trigger(PointerPress {
        entity,
        pointer: pointer_at(x),
        button: PointerButton::Primary,
        hit: hit_data(),
        count: 1,
    });
    app.update();
}

/// Triggers a primary pointer drag with the pointer at `x`.
fn drag_at(app: &mut App, entity: Entity, x: f32, delta_x: f32) {
    app.world_mut().trigger(PointerDrag {
        entity,
        pointer: pointer_at(x),
        button: PointerButton::Primary,
        distance: Vec2::new(delta_x, 0.0),
        delta: Vec2::new(delta_x, 0.0),
    });
    app.update();
}

/// Triggers a primary pointer drag from the default pointer position.
fn drag(app: &mut App, entity: Entity, delta_x: f32) {
    drag_at(app, entity, 8.0, delta_x);
}

/// Triggers a primary pointer release.
fn release(app: &mut App, entity: Entity) {
    release_at(app, entity, 8.0);
}

/// Triggers a primary pointer release at `x`.
fn release_at(app: &mut App, entity: Entity, x: f32) {
    app.world_mut().trigger(PointerRelease {
        entity,
        pointer: pointer_at(x),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    app.update();
}

/// Triggers the semantic activation event.
fn activate(app: &mut App, entity: Entity) {
    app.world_mut().trigger(Activate { entity });
    app.update();
}

/// Writes one keyboard press message and advances the app.
fn key(app: &mut App, key_code: KeyCode) {
    app.world_mut()
        .write_message(KeyboardInput {
            key_code,
            logical_key: Key::Unidentified(NativeKey::Unidentified),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        })
        .expect("the selection plugin registers keyboard messages");
    app.update();
}

/// Observes `Event` on `entity` and returns the shared collector.
fn collect<Event>(app: &mut App, entity: Entity) -> Arc<Mutex<Vec<Event>>>
where
    Event: EntityEvent + Clone,
{
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |event: On<Event>| {
            sink.lock().expect("event sink").push((*event).clone());
        });
    events
}

/// Copies the collected events out of the shared sink.
fn collected<Event: Clone>(events: &Arc<Mutex<Vec<Event>>>) -> Vec<Event> {
    events.lock().expect("event sink").clone()
}
