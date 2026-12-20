//! Headless integration tests for the eight Material Design 3 action
//! components.
//!
//! The tests run on `MinimalPlugins` + [`Md3Plugin`] without a renderer,
//! window, or asset server. They cover spawning, every variant/size, semantic
//! activation/toggle/selection events, disabled behaviour, and the 48 dp touch
//! target.

// Tests assert on exact state and use expect/panic, so the lints below are allowed crate-wide.
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines,
    clippy::unwrap_used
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

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::prelude::{Node, Val};

use bevy_ui_material::core::a11y::MIN_TOUCH_TARGET_DP;
use bevy_ui_material::core::events::{Activate, Md3Toggled};

/// Counts semantic events observed on one entity.
#[derive(Debug, Clone, Default)]
struct EventCounter {
    count: Arc<AtomicUsize>,
}

impl EventCounter {
    fn new() -> Self {
        Self::default()
    }

    fn get(&self) -> usize {
        self.count.load(Ordering::SeqCst)
    }

    fn observe_toggled(&self, app: &mut App, entity: Entity) {
        let count = Arc::clone(&self.count);
        app.world_mut()
            .entity_mut(entity)
            .observe(move |_: On<Md3Toggled>| {
                count.fetch_add(1, Ordering::SeqCst);
            });
    }

    fn observe_activated(&self, app: &mut App, entity: Entity) {
        let count = Arc::clone(&self.count);
        app.world_mut()
            .entity_mut(entity)
            .observe(move |_: On<Activate>| {
                count.fetch_add(1, Ordering::SeqCst);
            });
    }
}

/// Returns the explicit or minimum extent of a node along one axis.
const fn effective_extent(explicit: Val, minimum: Val) -> f32 {
    let explicit = match explicit {
        Val::Px(value) => value,
        _ => 0.0,
    };
    let minimum = match minimum {
        Val::Px(value) => value,
        _ => 0.0,
    };
    if minimum > explicit {
        minimum
    } else {
        explicit
    }
}

/// Asserts that a common button (or FAB) paints at `painted_height` while
/// its pickable root reserves the 48 dp tap-target footprint (md-buttons
/// WP-2: outer footprint node plus centred painted surface).
///
/// Flutter paints the `Material` at the `minimumSize` height and pads the
/// tap target outside it (`button_style_button.dart` › `_InputPadding`), so
/// the painted height is the tier token — never clamped up to 48 dp — while
/// the outer node's footprint stays at least the minimum target, with the
/// painted surface centred inside the floored pick rect (never margin,
/// never a padding inset baked from the painted minimum).
fn assert_painted_height_with_tap_target_footprint(app: &App, entity: Entity, painted_height: f32) {
    let painted = common::painted_of(app, entity);
    let node = app
        .world()
        .entity(painted)
        .get::<Node>()
        .expect("painted action node");
    assert!(
        node.height == Val::Auto || node.height == Val::Px(painted_height),
        "entity {entity:?} height must be Auto (min_height floors it) or tight, got {:?}",
        node.height
    );
    assert_eq!(
        node.min_height,
        Val::Px(painted_height),
        "entity {entity:?} painted min_height must equal the painted height"
    );
    assert_eq!(
        node.margin,
        bevy::ui::UiRect::ZERO,
        "entity {entity:?} painted surface must not reserve tap-target margin"
    );
    let outer = app
        .world()
        .entity(entity)
        .get::<Node>()
        .expect("action root node");
    let footprint = effective_extent(outer.height, outer.min_height);
    assert!(
        footprint >= MIN_TOUCH_TARGET_DP,
        "entity {entity:?} tap-target footprint {footprint} is below {MIN_TOUCH_TARGET_DP}"
    );
    // The painted surface is centred in the floored footprint by layout
    // alignment, not by a padding inset derived from the painted
    // minimum (re-audit B01): the outer node carries no padding, so a
    // painted surface that outgrows its minimum (long label, larger
    // text scale) grows the footprint around its actual size instead
    // of inflating it by a stale inset.
    assert_eq!(
        outer.padding,
        bevy::ui::UiRect::ZERO,
        "entity {entity:?} outer footprint node must centre, not pad"
    );
    assert_eq!(
        outer.align_items,
        bevy::ui::AlignItems::Center,
        "entity {entity:?} outer footprint node centres on the cross axis"
    );
    assert_eq!(
        outer.justify_content,
        bevy::ui::JustifyContent::Center,
        "entity {entity:?} outer footprint node centres on the main axis"
    );
}

/// Asserts that an entity satisfies the MD3 minimum touch target.
///
/// The footprint is the painted extent plus the symmetric tap-target
/// margins (Flutter's `_InputPadding` grows the layout box, not the
/// painted surface).
fn assert_min_target(app: &App, entity: Entity, minimum: f32) {
    let node = app
        .world()
        .entity(entity)
        .get::<Node>()
        .expect("action node");
    let px = |value: Val| match value {
        Val::Px(px) => px,
        _ => 0.0,
    };
    // Negative margins (segment touch targets overflowing their pill) do
    // not shrink the footprint below the painted extent.
    let width = effective_extent(node.width, node.min_width)
        + px(node.margin.left).max(0.0)
        + px(node.margin.right).max(0.0);
    let height = effective_extent(node.height, node.min_height)
        + px(node.margin.top).max(0.0)
        + px(node.margin.bottom).max(0.0);
    assert!(
        width >= minimum && height >= minimum,
        "entity {entity:?} hit target {width}x{height} is below {minimum}"
    );
}

#[path = "components_actions/common_buttons.rs"]
mod common_buttons;
#[path = "components_actions/fabs.rs"]
mod fabs;
#[path = "components_actions/groups_and_segmented.rs"]
mod groups_and_segmented;
#[path = "components_actions/icon_buttons.rs"]
mod icon_buttons;
