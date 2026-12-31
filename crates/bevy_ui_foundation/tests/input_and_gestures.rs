//! Headless tests for `InkWell` (default 48 dp touch target, hover/pressed
//! state), `GestureDetector` callbacks (tap down/up, double tap, long press,
//! secondary tap, hit-test behavior), `MouseRegion`, `Dismissible`,
//! `OverlayPortal` `Escape` dismissal / `PopScope` / anchor positioning,
//! `Shortcuts` chord dispatch (ancestor fallback, `FocusId` gating), and
//! `Tab` / `Shift+Tab` `FocusScopeState` traversal registered by
//! [`UiFoundationPlugin`].

// Integration tests assert on spawned ECS state: unwraps, expects, and
// assertion failures here are test failures, not production panics.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::str_to_string,
    clippy::doc_markdown,
    clippy::too_many_lines,
    clippy::significant_drop_tightening,
    clippy::assert_is_empty
)]

use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerClick, PointerPress};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::ui::ComputedNode;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;

#[path = "input_and_gestures/dismissible.rs"]
mod dismissible;
#[path = "input_and_gestures/dismissible_drag_start.rs"]
mod dismissible_drag_start;
#[path = "input_and_gestures/focus_dispatch.rs"]
mod focus_dispatch;
#[path = "input_and_gestures/focus_scope.rs"]
mod focus_scope;
#[path = "input_and_gestures/gestures.rs"]
mod gestures;
#[path = "input_and_gestures/gestures_arena.rs"]
mod gestures_arena;
#[path = "input_and_gestures/gestures_drag_directional.rs"]
mod gestures_drag_directional;
#[path = "input_and_gestures/gestures_drag_scale.rs"]
mod gestures_drag_scale;
#[path = "input_and_gestures/gestures_pending.rs"]
mod gestures_pending;
#[path = "input_and_gestures/helpers.rs"]
#[allow(clippy::redundant_pub_crate)]
mod helpers;
#[path = "input_and_gestures/ink_well.rs"]
mod ink_well;
#[path = "input_and_gestures/mouse_region.rs"]
mod mouse_region;
#[path = "input_and_gestures/overlay_entries.rs"]
mod overlay_entries;
#[path = "input_and_gestures/overlay_occlusion_restore.rs"]
mod overlay_occlusion_restore;
#[path = "input_and_gestures/overlay_portal.rs"]
mod overlay_portal;
#[path = "input_and_gestures/overlay_positioning.rs"]
mod overlay_positioning;
#[path = "input_and_gestures/shortcuts.rs"]
mod shortcuts;
#[path = "input_and_gestures/shortcuts_dispatch_order.rs"]
mod shortcuts_dispatch_order;

fn pointer() -> Pointer {
    pointer_at(0.0, 0.0)
}

fn pointer_at(x: f32, y: f32) -> Pointer {
    Pointer::new(
        PointerId::Mouse,
        Location {
            target: NormalizedRenderTarget::None {
                width: 800,
                height: 600,
            },
            position: Vec2::new(x, y),
        },
    )
}

fn hit() -> HitData {
    HitData::new(Entity::PLACEHOLDER, 0.0, None, None)
}

fn click_event(entity: Entity, button: PointerButton, count: u8) -> PointerClick {
    PointerClick {
        entity,
        pointer: pointer(),
        button,
        hit: hit(),
        duration: Duration::from_millis(50),
        count,
    }
}

fn counter() -> Arc<AtomicU32> {
    Arc::new(AtomicU32::new(0))
}

fn count(counter: &Arc<AtomicU32>) -> u32 {
    counter.load(Ordering::SeqCst)
}

fn bump(counter: &Arc<AtomicU32>) {
    counter.fetch_add(1, Ordering::SeqCst);
}

fn press_at(app: &mut App, entity: Entity, x: f32, y: f32) {
    app.world_mut().trigger(PointerPress {
        entity,
        pointer: pointer_at(x, y),
        button: PointerButton::Primary,
        hit: hit(),
        count: 1,
    });
}

// ── Dismissible ────────────────────────────────────────────────────────────

fn set_computed_size(app: &mut App, entity: Entity, size: Vec2) {
    app.world_mut()
        .entity_mut(entity)
        .get_mut::<ComputedNode>()
        .unwrap()
        .size = size;
}
