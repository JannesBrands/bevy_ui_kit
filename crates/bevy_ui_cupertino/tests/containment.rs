//! Headless integration tests for the Cupertino containment & lists group:
//! list sections and tiles, form sections and rows, expansion tiles, alert
//! dialogs and dialog actions, action sheets, popup surfaces, and sheets.
//!
//! Everything runs on `MinimalPlugins` without a renderer, window, or asset
//! server. The tests assert the Flutter-derived geometry constants, the
//! semantic colour bindings, the emitted events, and the drag/detent state
//! machines directly on the ECS data.

// Test assertions intentionally use unwrap/expect/panic and exact float
// comparisons against the values the systems under test just wrote.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::cast_precision_loss
)]

use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::math::Vec2;
use bevy::picking::events::Pointer;
use bevy::picking::pointer::{Location, PointerId};
use bevy::ui_widgets::Activate;
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;
use common::spawn_widget;

#[path = "containment/alerts.rs"]
mod alerts;
#[path = "containment/alerts_wp28.rs"]
mod alerts_wp28;
#[path = "containment/alerts_wp29.rs"]
mod alerts_wp29;
#[path = "containment/expansion_tile.rs"]
mod expansion_tile;
#[path = "containment/forms.rs"]
mod forms;
#[path = "containment/list_sections.rs"]
mod list_sections;
#[path = "containment/list_tiles.rs"]
mod list_tiles;
#[path = "containment/sheets.rs"]
mod sheets;

/// Spawns a root node and runs `spawn` for its children, returning the
/// spawned widget entity. The extra `update()` consumes Bevy's first-update
/// zero delta under the zero clock so the first manual `tick` after spawning
/// already advances animations (spawned entry states still read progress
/// exactly 0 here).
fn spawn_in_root(
    app: &mut App,
    spawn: impl FnOnce(&mut Commands, Entity, &CupertinoThemeData) -> Entity,
) -> Entity {
    let entity = spawn_widget(app, spawn);
    app.update();
    entity
}

/// Builds a pointer for direct pointer events.
fn pointer() -> Pointer {
    Pointer::new(
        PointerId::Mouse,
        Location {
            target: NormalizedRenderTarget::None {
                width: 1280,
                height: 720,
            },
            position: Vec2::new(8.0, 8.0),
        },
    )
}

/// Triggers a semantic activation on `entity` and runs one frame.
fn activate(app: &mut App, entity: Entity) {
    app.world_mut().trigger(Activate { entity });
    app.update();
}
