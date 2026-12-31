//! Deterministic runtime tests for the Communication components (Rust side).
//!
//! The suite runs on `MinimalPlugins` plus [`Md3Plugin`] without a renderer,
//! window, or asset server. Time is driven exclusively through
//! [`TimeUpdateStrategy::ManualDuration`]: every `app.update()` advances the
//! real/virtual clock by exactly the requested duration, so the animation
//! systems in [`bevy_ui_material::components::communication`] see reproducible
//! frame deltas instead of the wall clock.
//!
//! Expectations come from the Material 3 specification
//! (<https://m3.material.io/components>) and from the local Flutter SDK
//! (a local Flutter SDK checkout, `packages/flutter/lib/src/material/`).
//! Each assertion group names its source in a comment.

// Tests assert on exact state and use expect/panic, so the lints below are allowed crate-wide.
#![allow(
    clippy::cast_precision_loss,
    clippy::expect_used,
    clippy::needless_collect,
    clippy::panic,
    clippy::too_many_lines
)]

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
use common::{
    click_pointer as common_click_pointer, current_theme, observe_activate, observe_dismissed, px,
};

use bevy_ui_material::Md3CircularArcPaint;

use std::time::Duration;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::prelude::{BackgroundColor, Node};
use bevy::time::TimeUpdateStrategy;

use bevy_ui_material::components::communication::indicators::Md3ProgressWaveDot;

use bevy_ui_material::components::communication::{Md3Snackbar, Md3SnackbarQueue};

use bevy_ui_material::{SemanticToken, ThemeTextColor};

/// Tolerance for accumulated `f32` clock rounding.
const EPS: f32 = 1e-4;

/// Simulates a full click with every intermediate frame at zero duration,
/// so a click can never disturb the animation assertions around it (the
/// suite's `pump` semantics). The pointer sequence itself is the canonical
/// `common::click_pointer`.
fn click_pointer(app: &mut App, entity: Entity) {
    app.world_mut()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    common_click_pointer(app, entity);
}

/// Pushes `snackbar` onto the shared queue and returns its id.
fn push(app: &mut App, snackbar: Md3Snackbar) -> u64 {
    app.world_mut()
        .resource_mut::<Md3SnackbarQueue>()
        .push(snackbar)
}

/// Returns the arc paints of a circular ring in spawn order (the
/// inactive-track layer first when present, then the primary arc layer).
///
/// The ring paints each span as one continuous shader layer, so tests
/// read the painted start/sweep/caps from [`Md3CircularArcPaint`] instead
/// of counting tick nodes.
fn arc_paints(app: &App, ring: Entity) -> Vec<Md3CircularArcPaint> {
    app.world()
        .get::<Children>(ring)
        .into_iter()
        .flatten()
        .filter_map(|child| app.world().get::<Md3CircularArcPaint>(*child).copied())
        .collect()
}

/// Returns the primary arc layer's sweep in radians (the last paint).
fn arc_sweep(app: &App, ring: Entity) -> f32 {
    arc_paints(app, ring)
        .last()
        .map_or(0.0, |paint| paint.sweep_radians)
}

/// Returns `(left, top, width, height)` of the wavy head dot below `track`.
fn wave_head_dot_geometry(app: &mut App, track: Entity) -> Option<(f32, f32, f32, f32)> {
    let world = app.world_mut();
    let mut query = world.query::<(&ChildOf, &Md3ProgressWaveDot, &Node)>();
    query.iter(world).find_map(|(child, dot, node)| {
        (child.0 == track && dot.is_head_dot).then_some((
            px(node.left),
            px(node.top),
            px(node.width),
            px(node.height),
        ))
    })
}

/// Counts the regular (non-head) wavy dots below `track` painted active.
fn active_wave_dot_count(app: &mut App, track: Entity) -> usize {
    let primary = current_theme(app).color_scheme().primary;
    let world = app.world_mut();
    let mut query = world.query::<(&ChildOf, &Md3ProgressWaveDot, &BackgroundColor)>();
    query
        .iter(world)
        .filter(|(child, dot, background)| {
            child.0 == track && !dot.is_head_dot && background.0 == primary
        })
        .count()
}

/// Returns the first text entity whose theme token is `token`.
fn text_with_token(app: &mut App, token: SemanticToken) -> Entity {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &ThemeTextColor)>();
    query
        .iter(world)
        .find_map(|(entity, marker)| (marker.0 == token).then_some(entity))
        .expect("themed text")
}

#[path = "runtime_communication/badges_and_avatars.rs"]
mod badges_and_avatars;
#[path = "runtime_communication/banners.rs"]
mod banners;
#[path = "runtime_communication/circular_progress.rs"]
mod circular_progress;
#[path = "runtime_communication/idle_change_marks.rs"]
mod idle_change_marks;
#[path = "runtime_communication/linear_progress.rs"]
mod linear_progress;
#[path = "runtime_communication/loading_indicators.rs"]
mod loading_indicators;
#[path = "runtime_communication/refresh_idle.rs"]
mod refresh_idle;
#[path = "runtime_communication/refresh_indicator.rs"]
mod refresh_indicator;
#[path = "runtime_communication/snackbar_content.rs"]
mod snackbar_content;
#[path = "runtime_communication/snackbar_parity.rs"]
mod snackbar_parity;
#[path = "runtime_communication/snackbars.rs"]
mod snackbars;
#[path = "runtime_communication/snackbars_messenger.rs"]
mod snackbars_messenger;
#[path = "runtime_communication/tooltip_modes.rs"]
mod tooltip_modes;
#[path = "runtime_communication/tooltips.rs"]
mod tooltips;
#[path = "runtime_communication/wavy_progress.rs"]
mod wavy_progress;
