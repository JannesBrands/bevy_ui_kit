//! Flutter `material_ui` 1.12.0 parity tests for the Material Design 3
//! action domain.
//!
//! Every test cites the Flutter `test/` case it ports and runs as a normal
//! test; the suite records the Rust/Flutter parity contract without skips.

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
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::prelude::Text;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use bevy_ui_material::components::actions::Md3ButtonIcon;

use bevy_ui_material::core::events::Md3Toggled;

/// Returns the text-label slot below `root` (on the painted inner
/// surface, md-buttons WP-2).
fn label_child(app: &App, root: Entity) -> Entity {
    children_of(app, common::painted_of(app, root))
        .into_iter()
        .find(|child| {
            app.world().get::<Md3ButtonIcon>(*child).is_none()
                && app.world().get::<Text>(*child).is_some()
        })
        .expect("label child")
}

/// Asserts two corner-radius quadruples within tolerance.
fn assert_radii(actual: [f32; 4], expected: [f32; 4]) {
    for (left, right) in actual.into_iter().zip(expected) {
        assert!(
            (left - right).abs() < 1e-3,
            "expected radii {expected:?}, got {actual:?}"
        );
    }
}

/// Registers a toggle counter on `entity`.
fn count_toggled(app: &mut App, entity: Entity) -> Arc<AtomicUsize> {
    let count = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&count);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |_: On<Md3Toggled>| {
            sink.fetch_add(1, Ordering::SeqCst);
        });
    count
}

/// Returns the current value of a counter.
fn total(count: &Arc<AtomicUsize>) -> usize {
    count.load(Ordering::SeqCst)
}

/// Returns the layout `Display` of `entity`'s own node (re-audit B03:
/// hidden FAB-menu members leave layout with `Display::None`).
fn display_of(app: &App, entity: Entity) -> bevy::ui::Display {
    app.world()
        .entity(entity)
        .get::<bevy::prelude::Node>()
        .expect("node")
        .display
}

#[path = "flutter_parity_actions/common_buttons.rs"]
mod common_buttons;
#[path = "flutter_parity_actions/fabs.rs"]
mod fabs;
#[path = "flutter_parity_actions/icon_buttons.rs"]
mod icon_buttons;
#[path = "flutter_parity_actions/segmented_and_groups.rs"]
mod segmented_and_groups;
