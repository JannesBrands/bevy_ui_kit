//! WP-23-9/CUP-05 (= SCROLL-03) scrollbar drag-physics tests, split
//! from `feedback.rs` for the 1,000-line limit.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use std::time::Duration;

use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerDrag, PointerDragEnd, PointerDragStart};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy_ui_cupertino::components::feedback::{CupertinoScrollbar, CupertinoScrollbarThumb};
use bevy_ui_cupertino::foundation::ScrollViewState;
use bevy_ui_foundation::{ScrollConfig, ScrollPlatform};

use super::EPS;
use super::common::{component_of, single, spawn_widget, text_inputs_test_app, tick};

// ---------------------------------------------------------------------------
// WP-23-9/CUP-05 (= SCROLL-03): Cupertino thumb drag on foundation physics.
// Flutter routes the thumb drag through `position.drag`
// (`widgets/scrollbar.dart:1811`), applies boundary conditions with a
// desktop-only clamp (`:1746-1768`), and seeds a release fling on
// iOS/Android only (`:1895-1898`). The native Bevy thumb wrote the
// clamped `ScrollPosition` directly — no rubber-band, no fling.
// ---------------------------------------------------------------------------

fn cupertino_drag_pointer() -> Pointer {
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

fn cupertino_drag_hit() -> HitData {
    HitData::new(Entity::PLACEHOLDER, 0.0, None, None)
}

fn command_thumb_drag_start(app: &mut App, thumb: Entity) {
    app.world_mut().commands().trigger(PointerDragStart {
        entity: thumb,
        pointer: cupertino_drag_pointer(),
        button: PointerButton::Primary,
        hit: cupertino_drag_hit(),
    });
    app.world_mut().flush();
}

fn command_thumb_drag(app: &mut App, thumb: Entity, distance: Vec2) {
    app.world_mut().commands().trigger(PointerDrag {
        entity: thumb,
        pointer: cupertino_drag_pointer(),
        button: PointerButton::Primary,
        distance,
        delta: Vec2::ZERO,
    });
    app.world_mut().flush();
}

fn command_thumb_drag_end(app: &mut App, thumb: Entity, distance: Vec2) {
    app.world_mut().commands().trigger(PointerDragEnd {
        entity: thumb,
        pointer: cupertino_drag_pointer(),
        button: PointerButton::Primary,
        distance,
    });
    app.world_mut().flush();
}

fn cupertino_offset(app: &App, root: Entity) -> Vec2 {
    component_of::<ScrollViewState>(app, root).offset
}

/// Spawns a Cupertino-owned vertical bar (viewport 200 dp, content
/// 1200 dp) under the given platform config and settles one frame so
/// the config's physics materializes onto the scroll state.
fn spawn_cupertino_drag_view(app: &mut App, platform: ScrollPlatform) -> (Entity, Entity) {
    let root = spawn_widget(app, |commands, parent, _theme| {
        CupertinoScrollbar::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 1_200.0))
            .spawn(commands, parent)
    });
    app.world_mut()
        .entity_mut(root)
        .insert(ScrollConfig::platform(platform));
    app.update();
    let thumb = single::<CupertinoScrollbarThumb>(app);
    (root, thumb)
}

#[test]
fn cupertino_thumb_drag_moves_by_painted_ratio_and_seeds_fling() {
    // Flutter `getTrackToScroll` (`widgets/scrollbar.dart:674-679`):
    // viewport 200, content 1200, traversable 194 (200 − 2×3 margins),
    // painted thumb floored at the 36 dp minimum, so the ratio is
    // 1000 / (194 − 36) ≈ 6.329 — a 10 dp thumb drag moves ≈63.29 dp.
    let mut app = text_inputs_test_app();
    let (root, thumb) = spawn_cupertino_drag_view(&mut app, ScrollPlatform::Ios);

    command_thumb_drag_start(&mut app, thumb);
    command_thumb_drag(&mut app, thumb, Vec2::new(0.0, 10.0));
    let offset = cupertino_offset(&app, root).y;
    assert!(
        (offset - 63.291_1).abs() < 0.01,
        "first drag step at the painted-thumb ratio, got {offset}"
    );
    tick(&mut app, Duration::from_millis(10));
    command_thumb_drag(&mut app, thumb, Vec2::new(0.0, 20.0));
    tick(&mut app, Duration::from_millis(10));
    command_thumb_drag(&mut app, thumb, Vec2::new(0.0, 30.0));
    let offset = cupertino_offset(&app, root).y;
    assert!(
        (offset - 189.873_4).abs() < 0.01,
        "third drag step, got {offset}"
    );

    // iOS release seeds a fling (`widgets/scrollbar.dart:1895-1898`).
    command_thumb_drag_end(&mut app, thumb, Vec2::new(0.0, 30.0));
    let velocity = component_of::<ScrollViewState>(&app, root)
        .scroll_velocity
        .y;
    assert!(velocity > 1000.0, "release seeds a fling, got {velocity}");
    tick(&mut app, Duration::from_millis(100));
    assert!(
        cupertino_offset(&app, root).y > 189.873_4,
        "the seeded coast keeps moving after release, got {}",
        cupertino_offset(&app, root).y
    );
}

#[test]
fn cupertino_ios_thumb_drag_rubber_bands_past_the_edge() {
    // Flutter `:1746-1768`: mobile platforms may drag into overscroll
    // when the physics allow it — iOS bouncing rubber-bands through
    // `apply_user_offset` instead of the native clamped write (offset
    // stays strictly negative but resisted below the raw −190 target).
    let mut app = text_inputs_test_app();
    let (root, thumb) = spawn_cupertino_drag_view(&mut app, ScrollPlatform::Ios);

    command_thumb_drag_start(&mut app, thumb);
    command_thumb_drag(&mut app, thumb, Vec2::new(0.0, -10.0));
    tick(&mut app, Duration::from_millis(10));
    command_thumb_drag(&mut app, thumb, Vec2::new(0.0, -20.0));
    tick(&mut app, Duration::from_millis(10));
    command_thumb_drag(&mut app, thumb, Vec2::new(0.0, -30.0));
    let offset = cupertino_offset(&app, root).y;
    assert!(
        offset < -1.0 && offset > -190.0,
        "iOS thumb drag rubber-bands past the start edge (resisted), got {offset}"
    );

    command_thumb_drag_end(&mut app, thumb, Vec2::new(0.0, -30.0));
    let velocity = component_of::<ScrollViewState>(&app, root)
        .scroll_velocity
        .y;
    assert!(
        velocity < -100.0,
        "iOS overscroll release flings back, got {velocity}"
    );
}

#[test]
fn cupertino_desktop_thumb_drag_clamps_and_releases_without_fling() {
    // Flutter `:1755-1768` + `:1895-1898`: desktop platforms clamp the
    // drag target into the legal range and release at velocity zero —
    // even under bouncing physics (the macOS preset), the thumb never
    // rubber-bands and nothing coasts after the release.
    let mut app = text_inputs_test_app();
    let (root, thumb) = spawn_cupertino_drag_view(&mut app, ScrollPlatform::MacOs);

    command_thumb_drag_start(&mut app, thumb);
    command_thumb_drag(&mut app, thumb, Vec2::new(0.0, -30.0));
    assert_eq!(
        cupertino_offset(&app, root).y,
        0.0,
        "desktop drag never overscrolls"
    );
    tick(&mut app, Duration::from_millis(10));
    command_thumb_drag(&mut app, thumb, Vec2::new(0.0, 30.0));
    let offset = cupertino_offset(&app, root).y;
    assert!(
        (offset - 189.873_4).abs() < 0.01,
        "in-range desktop drag still moves at the painted ratio, got {offset}"
    );
    tick(&mut app, Duration::from_millis(10));
    command_thumb_drag_end(&mut app, thumb, Vec2::new(0.0, 30.0));
    let velocity = component_of::<ScrollViewState>(&app, root)
        .scroll_velocity
        .y;
    assert_eq!(velocity, 0.0, "desktop thumb release seeds no fling");
    tick(&mut app, Duration::from_millis(100));
    assert!(
        (cupertino_offset(&app, root).y - offset).abs() < EPS,
        "no coast after a desktop release"
    );
}

#[test]
fn cupertino_horizontal_thumb_drag_moves_x_by_painted_ratio() {
    // Horizontal twin of the painted-ratio rule: a 10 dp horizontal
    // thumb drag moves the x offset by the same 1000/158 ratio.
    let mut app = text_inputs_test_app();
    let root = spawn_widget(&mut app, |commands, parent, _theme| {
        CupertinoScrollbar::horizontal()
            .extents(Vec2::new(200.0, 300.0), Vec2::new(1_200.0, 300.0))
            .spawn(commands, parent)
    });
    app.world_mut()
        .entity_mut(root)
        .insert(ScrollConfig::platform(ScrollPlatform::Ios));
    app.update();
    let thumb = single::<CupertinoScrollbarThumb>(&mut app);

    command_thumb_drag_start(&mut app, thumb);
    command_thumb_drag(&mut app, thumb, Vec2::new(10.0, 0.0));
    let offset = cupertino_offset(&app, root);
    assert!(
        (offset.x - 63.291_1).abs() < 0.01,
        "horizontal drag moves x at the painted ratio, got {}",
        offset.x
    );
    assert_eq!(offset.y, 0.0, "horizontal drag leaves y untouched");
    command_thumb_drag_end(&mut app, thumb, Vec2::new(10.0, 0.0));
}
