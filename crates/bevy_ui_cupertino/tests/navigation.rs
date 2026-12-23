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
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::ResMut;
use common::shared::{click_tab, tab_item};

use bevy_ui_cupertino::components::navigation::CupertinoTabChanged;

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
