//! Headless tests for `ScrollView` clamping/nested consumption, cross-axis
//! clipping, automatic `ComputedNode` extent measurement, Flutter-desktop
//! wheel speed (`53 px` per line notch), ballistic momentum, and
//! `VirtualListView` wheel scrolling with deterministic `index * extent` row
//! positioning (`< 40` active items for 1,000 rows).
//!
//! The second half pins the Flutter scrollbar contract (hidden at rest, fade-in
//! only when hovering the painted scrollbar strip — or scrolling — 600 ms idle
//! hold, fade-out, 8 dp thickness growing to 12 dp only when hovered with a
//! visible track, reduced motion snapping) and the `PageView`/`PageScrollPhysics`
//! page-snap primitives.

// Integration tests assert on spawned ECS state: unwraps, expects, and
// assertion failures here are test failures, not production panics.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_precision_loss,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::excessive_precision,
    clippy::suboptimal_flops,
    clippy::doc_markdown,
    clippy::field_reassign_with_default,
    clippy::items_after_statements,
    clippy::explicit_iter_loop,
    clippy::too_many_lines,
    clippy::redundant_clone,
    clippy::assert_is_empty
)]

use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::query::With;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::input::touch::TouchPhase;
use bevy::math::Vec2;
use bevy::picking::backend::HitData;
use bevy::picking::events::Pointer;
use bevy::picking::events::{
    PointerDrag, PointerDragEnd, PointerDragStart, PointerPress, PointerRelease,
};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::ui::RelativeCursorPosition;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::scroll::{ScrollDragTracker, ScrollbarVisibility};

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;

#[path = "scroll_and_virtual/axis_direction.rs"]
mod axis_direction;
#[path = "scroll_and_virtual/bouncing_render.rs"]
mod bouncing_render;
#[path = "scroll_and_virtual/collapse_link.rs"]
mod collapse_link;
#[path = "scroll_and_virtual/config.rs"]
mod config;
#[path = "scroll_and_virtual/core.rs"]
mod core;
#[path = "scroll_and_virtual/drag_fling.rs"]
mod drag_fling;
#[path = "scroll_and_virtual/drag_slop.rs"]
mod drag_slop;
#[path = "scroll_and_virtual/drag_touch.rs"]
mod drag_touch;
#[path = "scroll_and_virtual/fixed_extent.rs"]
mod fixed_extent;
#[path = "scroll_and_virtual/helpers.rs"]
#[allow(clippy::redundant_pub_crate)]
mod helpers;
#[path = "scroll_and_virtual/idle_writes.rs"]
mod idle_writes;
#[path = "scroll_and_virtual/metrics_notifications.rs"]
mod metrics_notifications;
#[path = "scroll_and_virtual/min_anchor_two_dim.rs"]
mod min_anchor_two_dim;
#[path = "scroll_and_virtual/multitouch.rs"]
mod multitouch;
#[path = "scroll_and_virtual/overscroll_indicator.rs"]
mod overscroll_indicator;
#[path = "scroll_and_virtual/page_snap.rs"]
mod page_snap;
#[path = "scroll_and_virtual/physics.rs"]
mod physics;
#[path = "scroll_and_virtual/registry_idle.rs"]
mod registry_idle;
#[path = "scroll_and_virtual/scrollbar_appearance.rs"]
mod scrollbar_appearance;
#[path = "scroll_and_virtual/scrollbar_visibility.rs"]
mod scrollbar_visibility;
#[path = "scroll_and_virtual/sliver.rs"]
mod sliver;
#[path = "scroll_and_virtual/sliver_centered.rs"]
mod sliver_centered;
#[path = "scroll_and_virtual/sliver_followups.rs"]
mod sliver_followups;
#[path = "scroll_and_virtual/sliver_persistent_options.rs"]
mod sliver_persistent_options;
#[path = "scroll_and_virtual/tolerance.rs"]
mod tolerance;
#[path = "scroll_and_virtual/two_dimensional_viewport.rs"]
mod two_dimensional_viewport;
#[path = "scroll_and_virtual/variable_and_lazy_grid.rs"]
mod variable_and_lazy_grid;
#[path = "scroll_and_virtual/virtual_list.rs"]
mod virtual_list;
#[path = "scroll_and_virtual/wheel.rs"]
mod wheel;
#[path = "scroll_and_virtual/wp24_scroll_configuration.rs"]
mod wp24_scroll_configuration;
#[path = "scroll_and_virtual/wp5_nested.rs"]
mod wp5_nested;
#[path = "scroll_and_virtual/wp6_control.rs"]
mod wp6_control;
#[path = "scroll_and_virtual/wp7_a11y_keyboard.rs"]
mod wp7_a11y_keyboard;
#[path = "scroll_and_virtual/wp7_slop.rs"]
mod wp7_slop;
#[path = "scroll_and_virtual/wp7_velocity.rs"]
mod wp7_velocity;
#[path = "scroll_and_virtual/wp8_virtual.rs"]
mod wp8_virtual;
#[path = "scroll_and_virtual/wp9_scrollbar.rs"]
mod wp9_scrollbar;

/// Places the cursor over `entity` at a centre-origin normalized position
/// (`-0.5..=0.5` per axis, like Bevy's `ui_focus_system` produces).
fn hover_at(app: &mut App, entity: Entity, normalized: Vec2) {
    app.world_mut()
        .entity_mut(entity)
        .insert(RelativeCursorPosition {
            cursor_over: true,
            normalized: Some(normalized),
        });
}

/// Hovers the scrollbar strip: `1 %` from the right edge (and bottom), inside
/// the resting `8 px` strip for the viewport widths these tests pin
/// (`200..=400 px`). This is the position Flutter's `handleHover` reacts to;
/// hovering the viewport content no longer counts.
fn hover(app: &mut App, entity: Entity) {
    hover_at(app, entity, Vec2::new(0.49, 0.49));
}

fn unhover(app: &mut App, entity: Entity) {
    app.world_mut()
        .entity_mut(entity)
        .insert(RelativeCursorPosition {
            cursor_over: false,
            normalized: None,
        });
}

/// Returns `(track, thumb)` for the scrollbar spawned under `root`.
fn scrollbar_nodes(app: &mut App, root: Entity) -> (Entity, Entity) {
    let mut tracks = app
        .world_mut()
        .query_filtered::<(Entity, &ChildOf), With<bevy_ui_foundation::ScrollViewScrollbarTrack>>();
    let track = tracks
        .iter(app.world())
        .find_map(|(entity, child_of)| (child_of.parent() == root).then_some(entity))
        .expect("scrollbar track child of the scroll view");
    let children = app
        .world()
        .entity(track)
        .get::<Children>()
        .expect("track has children");
    let thumb = children
        .iter()
        .find(|child| {
            app.world()
                .entity(**child)
                .contains::<bevy_ui_foundation::ScrollViewScrollbarThumb>()
        })
        .expect("native thumb child of the track");
    (track, *thumb)
}

fn visibility(app: &App, track: Entity) -> ScrollbarVisibility {
    *app.world()
        .entity(track)
        .get::<ScrollbarVisibility>()
        .expect("scrollbar visibility state")
}

fn send_wheel(app: &mut App, lines: f32) {
    app.world_mut().write_message(MouseWheel {
        unit: MouseScrollUnit::Line,
        x: 0.0,
        y: lines,
        window: Entity::PLACEHOLDER,
        phase: TouchPhase::Moved,
    });
}

/// Spawns a vertical view with pinned extents and returns its entity.
fn spawn_vertical_view(app: &mut App, viewport: Vec2, content: Vec2, bar: bool) -> Entity {
    let mut commands = app.world_mut().commands();
    let entity = ScrollView::vertical()
        .extents(viewport, content)
        .show_scrollbar(bar)
        .spawn_into(&mut commands, None);
    app.world_mut().flush();
    entity
}

// ---------------------------------------------------------------------------
// Drag scrolling, fling seeding, and Flutter drag-recognizer gates
// (added with the scroll-parity rework: wheel line step 90 -> 53 px, the
// previously dead drag/ballistic path wired to real `PointerDrag` input,
// simulation tolerance gate 50 -> 20 px/s, stationary bouncing overscroll
// on the rubber-band spring).
// ---------------------------------------------------------------------------

fn drag_pointer() -> Pointer {
    Pointer::new(
        PointerId::Mouse,
        Location {
            target: NormalizedRenderTarget::None {
                width: 800,
                height: 600,
            },
            position: Vec2::new(100.0, 100.0),
        },
    )
}

fn drag_hit() -> HitData {
    HitData::new(Entity::PLACEHOLDER, 0.0, None, None)
}

fn trigger_drag_start(app: &mut App, entity: Entity) {
    app.world_mut().trigger(PointerDragStart {
        entity,
        pointer: drag_pointer(),
        button: PointerButton::Primary,
        hit: drag_hit(),
    });
}

fn trigger_drag(app: &mut App, entity: Entity, distance: Vec2, delta: Vec2) {
    app.world_mut().trigger(PointerDrag {
        entity,
        pointer: drag_pointer(),
        button: PointerButton::Primary,
        distance,
        delta,
    });
}

fn trigger_drag_end(app: &mut App, entity: Entity, distance: Vec2) {
    app.world_mut().trigger(PointerDragEnd {
        entity,
        pointer: drag_pointer(),
        button: PointerButton::Primary,
        distance,
    });
}

/// Backend-style drag delivery: queue the event on the hovered entity through
/// `Commands` (exactly how `bevy_picking`'s `pointer_events` dispatches per
/// hovered entity in `PreUpdate`) and flush, so propagation to ancestors runs
/// through the real `PointerTraversal` path instead of a direct root trigger.
fn command_drag_start(app: &mut App, entity: Entity) {
    app.world_mut().commands().trigger(PointerDragStart {
        entity,
        pointer: drag_pointer(),
        button: PointerButton::Primary,
        hit: drag_hit(),
    });
    app.world_mut().flush();
}

fn command_trigger_drag(app: &mut App, entity: Entity, distance: Vec2, delta: Vec2) {
    app.world_mut().commands().trigger(PointerDrag {
        entity,
        pointer: drag_pointer(),
        button: PointerButton::Primary,
        distance,
        delta,
    });
    app.world_mut().flush();
}

fn command_drag_end(app: &mut App, entity: Entity, distance: Vec2) {
    app.world_mut().commands().trigger(PointerDragEnd {
        entity,
        pointer: drag_pointer(),
        button: PointerButton::Primary,
        distance,
    });
    app.world_mut().flush();
}

fn command_trigger_press(app: &mut App, entity: Entity, pointer: Pointer) {
    app.world_mut().commands().trigger(PointerPress {
        entity,
        pointer,
        button: PointerButton::Primary,
        hit: drag_hit(),
        count: 1,
    });
    app.world_mut().flush();
}
fn touch_pointer_at(id: u64, position: Vec2) -> Pointer {
    Pointer::new(
        PointerId::Touch(id),
        Location {
            target: NormalizedRenderTarget::None {
                width: 800,
                height: 600,
            },
            position,
        },
    )
}
/// Backend-style delivery (commands + flush) so propagation from the
/// press target up to the scroll root runs like `bevy_picking`.
fn command_drag_start_with(app: &mut App, entity: Entity, pointer: Pointer) {
    app.world_mut().commands().trigger(PointerDragStart {
        entity,
        pointer,
        button: PointerButton::Primary,
        hit: drag_hit(),
    });
    app.world_mut().flush();
}

fn command_trigger_drag_with(
    app: &mut App,
    entity: Entity,
    pointer: Pointer,
    distance: Vec2,
    delta: Vec2,
) {
    app.world_mut().commands().trigger(PointerDrag {
        entity,
        pointer,
        button: PointerButton::Primary,
        distance,
        delta,
    });
    app.world_mut().flush();
}

fn command_drag_end_with(app: &mut App, entity: Entity, pointer: Pointer, distance: Vec2) {
    app.world_mut().commands().trigger(PointerDragEnd {
        entity,
        pointer,
        button: PointerButton::Primary,
        distance,
    });
    app.world_mut().flush();
}

fn trigger_press_with(app: &mut App, entity: Entity, pointer: Pointer) {
    app.world_mut().trigger(PointerPress {
        entity,
        pointer,
        button: PointerButton::Primary,
        hit: drag_hit(),
        count: 1,
    });
}

fn trigger_release_with(app: &mut App, entity: Entity, pointer: Pointer) {
    app.world_mut().trigger(PointerRelease {
        entity,
        pointer,
        button: PointerButton::Primary,
        hit: drag_hit(),
    });
}

fn tracker(app: &App, root: Entity) -> ScrollDragTracker {
    app.world()
        .entity(root)
        .get::<ScrollDragTracker>()
        .expect("scroll drag tracker")
        .clone()
}
