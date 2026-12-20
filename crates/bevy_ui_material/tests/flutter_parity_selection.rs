//! Ported Flutter `material_ui` 1.12.0 tests for the Material Design 3
//! selection domain.
//!
//! Each case names the official Flutter test it mirrors in its doc comment.
//! All ported cases are active; the crate now matches the Flutter expectations
//! for the selection domain.
//!
//! The harness is headless: `MinimalPlugins` + [`Md3Plugin`], no renderer,
//! window, or pointer backend.

// Tests assert on exact state and use expect/panic, so the lints below are allowed crate-wide.
#![allow(clippy::expect_used, clippy::panic, clippy::too_many_lines)]

#[allow(
    dead_code,
    missing_docs,
    clippy::expect_used,
    clippy::must_use_candidate,
    clippy::panic,
    clippy::redundant_pub_crate,
    unreachable_pub,
    clippy::unwrap_used
)]
#[path = "common/mod.rs"]
mod common;
use common::children_of;

use bevy::app::App;
use bevy::color::Color;

use bevy::ecs::entity::Entity;

use bevy::ui::{BackgroundColor, BorderColor};

/// Returns every descendant of `entity`.
fn descendants(app: &App, entity: Entity) -> Vec<Entity> {
    let mut found = Vec::new();
    let mut pending = children_of(app, entity);
    while let Some(current) = pending.pop() {
        pending.extend(children_of(app, current));
        found.push(current);
    }
    found
}

/// Returns the solid background colour of `entity`.
fn background(app: &App, entity: Entity) -> Color {
    app.world()
        .entity(entity)
        .get::<BackgroundColor>()
        .expect("background colour")
        .0
}

/// Returns the (uniform) top border colour of `entity`.
fn border(app: &App, entity: Entity) -> Color {
    app.world()
        .entity(entity)
        .get::<BorderColor>()
        .expect("border colour")
        .top
}

#[path = "flutter_parity_selection/checkbox_and_toggles.rs"]
mod checkbox_and_toggles;
#[path = "flutter_parity_selection/chips_and_dropdown.rs"]
mod chips_and_dropdown;
#[path = "flutter_parity_selection/menus.rs"]
mod menus;
#[path = "flutter_parity_selection/pickers.rs"]
mod pickers;
#[path = "flutter_parity_selection/radio.rs"]
mod radio;
#[path = "flutter_parity_selection/sliders.rs"]
mod sliders;
#[path = "flutter_parity_selection/switches.rs"]
mod switches;
