//! Headless integration tests for the Cupertino action widgets.
//!
//! The suite runs on `MinimalPlugins` plus [`CupertinoFoundationsPlugin`] and
//! [`CupertinoActionsPlugin`] without a renderer, window, or asset server.
//! Gesture events are triggered directly on the spawned surfaces: the gesture
//! recognizer itself lives in `bevy_ui_foundation` and is tested there, while
//! these tests cover the Cupertino observers, geometry, colour bindings, and
//! the press-fade state machine.
//!
//! Time never comes from the wall clock: the app installs
//! `TimeUpdateStrategy::ManualDuration(Duration::ZERO)` and [`tick`] advances
//! exactly one fixed step per frame, so opacity assertions are frame-step based
//! and repeatable in any test order.

// Test assertions intentionally use unwrap/expect/panic and exact float
// comparisons against the values the systems under test just wrote.
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::cast_precision_loss
)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::prelude::Vec2;

use bevy_ui_cupertino::components::actions::{
    CupertinoActivated, CupertinoContextMenu, CupertinoContextMenuPhase,
};
use bevy_ui_cupertino::foundation::{GestureLongPressed, GestureTapDown, GestureTapUp};

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;
use common::{menu_state, theme, tick};

#[path = "actions/button.rs"]
mod button;
#[path = "actions/button_focus.rs"]
mod button_focus;
#[path = "actions/button_live_scale.rs"]
mod button_live_scale;
#[path = "actions/button_pointer_scale.rs"]
mod button_pointer_scale;
#[path = "actions/button_solve.rs"]
mod button_solve;
#[path = "actions/button_wp27.rs"]
mod button_wp27;
#[path = "actions/context_menu.rs"]
mod context_menu;
#[path = "actions/context_menu_content.rs"]
mod context_menu_content;
#[path = "actions/context_menu_gestures.rs"]
mod context_menu_gestures;
#[path = "actions/context_menu_idle.rs"]
mod context_menu_idle;
#[path = "actions/drag_slop.rs"]
mod drag_slop;
#[path = "actions/helpers.rs"]
#[allow(clippy::redundant_pub_crate)]
mod helpers;

/// Spawns a context menu under `parent`.
fn spawn_menu(app: &mut App, parent: Entity, menu: CupertinoContextMenu) -> Entity {
    let theme = theme(app);
    let mut commands = app.world_mut().commands();
    menu.spawn(&mut commands, parent, &theme)
}

/// Observes every [`CupertinoActivated`] event in the world.
fn observe_activations(app: &mut App) -> Arc<Mutex<Vec<Entity>>> {
    let log = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&log);
    app.world_mut()
        .add_observer(move |event: On<CupertinoActivated>| {
            sink.lock().expect("activation log").push(event.entity);
        });
    log
}

/// Triggers a primary pointer press on `entity`.
fn tap_down(app: &mut App, entity: Entity) {
    app.world_mut().trigger(GestureTapDown {
        entity,
        position: Vec2::ZERO,
    });
}

/// Triggers a primary pointer release on `entity`.
fn tap_up(app: &mut App, entity: Entity) {
    app.world_mut().trigger(GestureTapUp {
        entity,
        position: Vec2::ZERO,
    });
}

/// Opens `menu` on a long press and drains the full staged timeline.
fn open_menu_fully(app: &mut App, menu: Entity) {
    app.world_mut().trigger(GestureLongPressed { entity: menu });
    app.update();
    for _ in 0..12 {
        tick(app, Duration::from_millis(100));
    }
    assert_eq!(
        menu_state(app, menu).phase(),
        CupertinoContextMenuPhase::Open,
        "menu fully open"
    );
}
