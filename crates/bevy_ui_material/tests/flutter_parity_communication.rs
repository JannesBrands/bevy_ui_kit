//! 1:1 parity port of the Flutter `material_ui` 1.12.0 communication tests.
//!
//! The suite covers badges, linear and circular progress indicators, the
//! Expressive loading indicator, snackbars, and plain or rich tooltips. Every
//! test cites the Flutter test file and behaviour it ports. The documented
//! parity gaps have been closed, so the whole suite runs as normal tests.
//!
//! The harness mirrors `tests/components_communication.rs`: `MinimalPlugins`
//! plus `Md3Plugin`, without a renderer, window, asset server, or GPU.

// Tests assert on exact state and use expect/panic, so the lints below are allowed crate-wide.
#![allow(
    clippy::assert_is_empty,
    clippy::cast_precision_loss,
    clippy::expect_used,
    clippy::module_name_repetitions,
    clippy::panic,
    clippy::similar_names,
    clippy::suboptimal_flops,
    clippy::uninlined_format_args
)]
// Test prose quotes Flutter widget names such as `Badge.count` and
// `LinearProgressIndicator`, which are already written as code spans.
#![allow(clippy::doc_markdown)]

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
use bevy::ecs::entity::Entity;
use bevy::prelude::Visibility;

use bevy_ui_material::components::communication::Md3RefreshArrowNode;

use bevy_ui_material::foundations::elevation::{ElevationLevel, ThemeElevation};

/// Counts the visible arc ticks of a determinate circular indicator.
///
/// Determinate rings paint the real fraction with one tick per `1 / 48` of the
/// sweep (`indicators.rs`, `Md3ProgressArcTick`).
fn visible_arc_ticks(app: &App, ring: Entity) -> usize {
    children_of(app, ring)
        .into_iter()
        .filter(|child| {
            // Ticks only: the refresh ring's arrowhead container is also a
            // ring child with Inherited visibility and must not be counted.
            app.world().get::<Md3RefreshArrowNode>(*child).is_none()
                && app
                    .world()
                    .get::<Visibility>(*child)
                    .is_some_and(|visibility| *visibility == Visibility::Inherited)
        })
        .count()
}

/// Returns the elevation level bound to `entity`.
fn elevation_level(app: &App, entity: Entity) -> ElevationLevel {
    app.world()
        .get::<ThemeElevation>(entity)
        .expect("theme elevation")
        .level
}

#[path = "flutter_parity_communication/badges_and_progress.rs"]
mod badges_and_progress;
#[path = "flutter_parity_communication/snackbars_and_banner.rs"]
mod snackbars_and_banner;
#[path = "flutter_parity_communication/tooltips.rs"]
mod tooltips;
