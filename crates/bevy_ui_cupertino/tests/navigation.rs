//! Headless integration tests for the Cupertino navigation group.
//!
//! The suite covers the navigation bar (geometry, hairline, slots, large-title
//! variant), the tab bar (geometry, tint, switching, disabled behaviour), the
//! tab scaffold (visible-tab switching) and the page scaffold. Everything runs
//! on `MinimalPlugins` without a renderer, window, or asset server.

#![allow(clippy::module_name_repetitions)]
// Test assertions intentionally use unwrap/expect/panic and exact float
// comparisons against the values the systems under test just wrote.
#![allow(clippy::expect_used, clippy::float_cmp, clippy::float_cmp_const)]

use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::ResMut;
use bevy::math::Vec2;
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerClick};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use std::time::Duration;

use bevy_ui_cupertino::components::navigation::{CupertinoTabChanged, CupertinoTabItemMarker};

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;

#[path = "navigation/backdrop_blur.rs"]
mod backdrop_blur;
#[path = "navigation/navigation_bar.rs"]
mod navigation_bar;
#[path = "navigation/navigator.rs"]
mod navigator;
#[path = "navigation/safe_area.rs"]
mod safe_area;
#[path = "navigation/scaffolds.rs"]
mod scaffolds;
#[path = "navigation/tab_bar.rs"]
mod tab_bar;

/// Returns the interactive entity of the tab at `index`.
fn tab_item(app: &mut App, index: usize) -> Entity {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &CupertinoTabItemMarker)>();
    query
        .iter(world)
        .find_map(|(entity, marker)| (marker.index == index).then_some(entity))
        .expect("tab item")
}

/// Triggers a primary pointer click on `item` (the hit entity), letting the
/// event propagate to the `TabList` root exactly as the picking backend
/// would deliver it, then flushes and advances the app.
fn click_tab(app: &mut App, item: Entity) {
    app.world_mut().trigger(PointerClick {
        entity: item,
        pointer: Pointer::new(
            PointerId::Mouse,
            Location {
                target: NormalizedRenderTarget::None {
                    width: 1280,
                    height: 720,
                },
                position: Vec2::ZERO,
            },
        ),
        button: PointerButton::Primary,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
        duration: Duration::from_millis(10),
        count: 1,
    });
    app.world_mut().flush();
    app.update();
}

/// Semantic tab events observed by the tests.
#[derive(Resource, Default)]
struct TabEvents {
    changes: Vec<(Entity, usize)>,
}

/// Registers a global observer that records [`CupertinoTabChanged`].
fn track_tab_events(app: &mut App) {
    app.init_resource::<TabEvents>();
    app.add_observer(
        |event: On<CupertinoTabChanged>, mut events: ResMut<TabEvents>| {
            events.changes.push((event.entity, event.index));
        },
    );
}
