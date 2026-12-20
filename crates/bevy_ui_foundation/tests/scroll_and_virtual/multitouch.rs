//! WP-29-1 multi-touch drag strategy tests (found-scroll-sliver
//! SCROLL-05): Flutter reference values from
//! `packages/flutter/test/gestures/drag_test.dart` (sum/latest pointer
//! and average-boundaryPointer deltas) and
//! `packages/flutter/test/widgets/scroll_behavior_test.dart`, plus
//! per-pointer release and fling behavior.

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
use bevy::math::Vec2;
use bevy::picking::backend::HitData;
use bevy::picking::events::Pointer;
use bevy::picking::events::{PointerDrag, PointerDragEnd, PointerDragStart};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy_ui_foundation::ScrollViewState;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::scroll::{
    MultitouchDragStrategy, ScrollAxis, ScrollConfig, ScrollDragDevices,
};

use super::common::{scroll_test_app, tick};
use super::tracker;

fn touch_pointer(id: u64) -> Pointer {
    Pointer::new(
        PointerId::Touch(id),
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

fn trigger_start_with(app: &mut App, entity: Entity, pointer: Pointer) {
    app.world_mut().trigger(PointerDragStart {
        entity,
        pointer,
        button: PointerButton::Primary,
        hit: drag_hit(),
    });
}

fn trigger_drag_with(app: &mut App, entity: Entity, pointer: Pointer, distance: Vec2, delta: Vec2) {
    app.world_mut().trigger(PointerDrag {
        entity,
        pointer,
        button: PointerButton::Primary,
        distance,
        delta,
    });
}

fn trigger_end_with(app: &mut App, entity: Entity, pointer: Pointer, distance: Vec2) {
    app.world_mut().trigger(PointerDragEnd {
        entity,
        pointer,
        button: PointerButton::Primary,
        distance,
    });
}

fn strategy_config(strategy: MultitouchDragStrategy) -> ScrollConfig {
    ScrollConfig {
        multitouch_drag_strategy: strategy,
        drag_devices: ScrollDragDevices::TOUCH,
        // Zero touch slops make the recognizer deltas directly
        // comparable with Flutter's `drag_test.dart` reference values.
        touch_hit_slop_px: Some(0.0),
        touch_pan_slop_px: Some(0.0),
        ..ScrollConfig::default()
    }
}

fn spawn_strategy_view(
    app: &mut App,
    strategy: MultitouchDragStrategy,
    axis: ScrollAxis,
) -> Entity {
    let mut commands = app.world_mut().commands();
    let entity = ScrollView::new(axis)
        .extents(Vec2::new(400.0, 400.0), Vec2::new(5_000.0, 5_000.0))
        .show_scrollbar(false)
        .scroll_config(strategy_config(strategy))
        .spawn_into(&mut commands, None);
    app.world_mut().flush();
    entity
}

fn offset_y(app: &App, root: Entity) -> f32 {
    app.world()
        .entity(root)
        .get::<ScrollViewState>()
        .unwrap()
        .offset
        .y
}

fn offset_x(app: &App, root: Entity) -> f32 {
    app.world()
        .entity(root)
        .get::<ScrollViewState>()
        .unwrap()
        .offset
        .x
}

#[test]
fn latest_pointer_tracks_newest_and_falls_back_to_first_accepted() {
    // Flutter `MultitouchDragStrategy.latestPointer`
    // (`gestures/drag_test.dart:717-850`): the latest accepted pointer
    // drives; when it lifts the first accepted remaining pointer
    // resumes; the drag ends only when the last pointer lifts.
    let mut app = scroll_test_app();
    let root = spawn_strategy_view(
        &mut app,
        MultitouchDragStrategy::LatestPointer,
        ScrollAxis::Vertical,
    );
    let first = touch_pointer(5);
    let second = touch_pointer(6);

    trigger_start_with(&mut app, root, first.clone());
    app.update();
    trigger_drag_with(
        &mut app,
        root,
        first.clone(),
        Vec2::new(0.0, -30.0),
        Vec2::new(0.0, -30.0),
    );
    app.update();
    assert_eq!(offset_y(&app, root), 30.0);

    // Second pointer becomes the latest accepted pointer.
    trigger_start_with(&mut app, root, second.clone());
    app.update();
    trigger_drag_with(
        &mut app,
        root,
        first.clone(),
        Vec2::new(0.0, -70.0),
        Vec2::new(0.0, -40.0),
    );
    app.update();
    assert_eq!(
        offset_y(&app, root),
        30.0,
        "movement of the non-latest pointer is ignored"
    );
    trigger_drag_with(
        &mut app,
        root,
        second.clone(),
        Vec2::new(0.0, -50.0),
        Vec2::new(0.0, -50.0),
    );
    app.update();
    assert_eq!(offset_y(&app, root), 80.0);
    assert_eq!(tracker(&app, root).pointer_id(), PointerId::Touch(6));

    // Latest pointer lifts: the first accepted remaining pointer
    // resumes, and the drag stays active.
    trigger_end_with(&mut app, root, second, Vec2::new(0.0, -50.0));
    app.update();
    let held = tracker(&app, root);
    assert!(held.is_active(), "drag survives a non-last pointer release");
    assert_eq!(held.pointer_id(), PointerId::Touch(5));

    trigger_drag_with(
        &mut app,
        root,
        first.clone(),
        Vec2::new(0.0, -90.0),
        Vec2::new(0.0, -20.0),
    );
    app.update();
    assert_eq!(offset_y(&app, root), 100.0);
    trigger_end_with(&mut app, root, first, Vec2::new(0.0, -90.0));
    app.update();
    assert!(!tracker(&app, root).is_active());
}

#[test]
fn sum_all_pointers_adds_every_pointer_delta_until_last_release() {
    // Flutter `MultitouchDragStrategy.sumAllPointers`
    // (`gestures/drag_test.dart:497-560`): all accepted pointers add
    // their deltas; each release removes only that pointer.
    let mut app = scroll_test_app();
    let root = spawn_strategy_view(
        &mut app,
        MultitouchDragStrategy::SumAllPointers,
        ScrollAxis::Vertical,
    );
    let first = touch_pointer(5);
    let second = touch_pointer(6);

    trigger_start_with(&mut app, root, first.clone());
    app.update();
    trigger_drag_with(
        &mut app,
        root,
        first.clone(),
        Vec2::new(0.0, -30.0),
        Vec2::new(0.0, -30.0),
    );
    app.update();
    assert_eq!(offset_y(&app, root), 30.0);

    trigger_start_with(&mut app, root, second.clone());
    app.update();
    trigger_drag_with(
        &mut app,
        root,
        second.clone(),
        Vec2::new(0.0, -50.0),
        Vec2::new(0.0, -50.0),
    );
    app.update();
    assert_eq!(offset_y(&app, root), 80.0, "deltas sum across pointers");

    app.update();
    trigger_drag_with(
        &mut app,
        root,
        first.clone(),
        Vec2::new(0.0, -40.0),
        Vec2::new(0.0, -10.0),
    );
    app.update();
    assert_eq!(offset_y(&app, root), 90.0);

    trigger_end_with(&mut app, root, first, Vec2::new(0.0, -40.0));
    app.update();
    assert!(
        tracker(&app, root).is_active(),
        "first release keeps the drag"
    );
    assert_eq!(offset_y(&app, root), 90.0);

    trigger_drag_with(
        &mut app,
        root,
        second.clone(),
        Vec2::new(0.0, -70.0),
        Vec2::new(0.0, -20.0),
    );
    app.update();
    assert_eq!(offset_y(&app, root), 110.0);
    trigger_end_with(&mut app, root, second, Vec2::new(0.0, -70.0));
    app.update();
    assert!(!tracker(&app, root).is_active());
}

#[test]
fn average_boundary_pointers_matches_flutter_vertical_reference() {
    // Flutter `Vertical drag with multiple pointers -
    // averageBoundaryPointers` (`gestures/drag_test.dart:1017-1180`),
    // pointer deltas negated so the down-growing view scrolls forward:
    // (100, 10, -100, -10) in the first frame, then (10, -10, 0, 0)
    // after the frame boundary clears `_moveDeltaBeforeFrame`.
    let mut app = scroll_test_app();
    let root = spawn_strategy_view(
        &mut app,
        MultitouchDragStrategy::AverageBoundaryPointers,
        ScrollAxis::Vertical,
    );
    let p5 = touch_pointer(5);
    let p6 = touch_pointer(6);
    let p7 = touch_pointer(7);
    let p8 = touch_pointer(8);

    trigger_start_with(&mut app, root, p5.clone());
    app.update();
    trigger_drag_with(
        &mut app,
        root,
        p5.clone(),
        Vec2::new(0.0, -100.0),
        Vec2::new(0.0, -100.0),
    );
    app.update();
    assert_eq!(offset_y(&app, root), 100.0);

    trigger_start_with(&mut app, root, p6.clone());
    app.update();
    trigger_drag_with(
        &mut app,
        root,
        p6.clone(),
        Vec2::new(0.0, -110.0),
        Vec2::new(0.0, -110.0),
    );
    app.update();
    assert_eq!(offset_y(&app, root), 110.0, "boundary pointer leads by 10");

    trigger_start_with(&mut app, root, p7.clone());
    app.update();
    trigger_drag_with(
        &mut app,
        root,
        p7.clone(),
        Vec2::new(0.0, 100.0),
        Vec2::new(0.0, 100.0),
    );
    app.update();
    assert_eq!(
        offset_y(&app, root),
        10.0,
        "opposite boundary contributes -100"
    );

    trigger_start_with(&mut app, root, p8.clone());
    app.update();
    trigger_drag_with(
        &mut app,
        root,
        p8.clone(),
        Vec2::new(0.0, 110.0),
        Vec2::new(0.0, 110.0),
    );
    app.update();
    assert_eq!(offset_y(&app, root), 0.0, "opposite boundary leads by 10");

    // New frame: the batch clears, so the first delta passes through.
    tick(&mut app, 0.01);
    trigger_drag_with(
        &mut app,
        root,
        p6.clone(),
        Vec2::new(0.0, -10.0),
        Vec2::new(0.0, -10.0),
    );
    app.update();
    assert_eq!(offset_y(&app, root), 10.0);
    trigger_drag_with(
        &mut app,
        root,
        p8.clone(),
        Vec2::new(0.0, 10.0),
        Vec2::new(0.0, 10.0),
    );
    app.update();
    assert_eq!(offset_y(&app, root), 0.0);
    trigger_drag_with(
        &mut app,
        root,
        p5.clone(),
        Vec2::new(0.0, -10.0),
        Vec2::new(0.0, -10.0),
    );
    app.update();
    assert_eq!(
        offset_y(&app, root),
        0.0,
        "ties at the boundary contribute zero"
    );
    trigger_drag_with(
        &mut app,
        root,
        p7.clone(),
        Vec2::new(0.0, 10.0),
        Vec2::new(0.0, 10.0),
    );
    app.update();
    assert_eq!(offset_y(&app, root), 0.0);

    // Releasing one pointer keeps the drag alive; the last release ends it.
    trigger_end_with(&mut app, root, p5, Vec2::new(0.0, -10.0));
    app.update();
    assert!(tracker(&app, root).is_active());
    trigger_end_with(&mut app, root, p6, Vec2::new(0.0, -10.0));
    app.update();
    trigger_end_with(&mut app, root, p7, Vec2::new(0.0, 10.0));
    app.update();
    assert!(tracker(&app, root).is_active());
    trigger_end_with(&mut app, root, p8, Vec2::new(0.0, 10.0));
    app.update();
    assert!(!tracker(&app, root).is_active());
}

#[test]
fn average_boundary_pointers_pans_average_all_accepted_pointers() {
    // Flutter `Pan drag with multiple pointers -
    // averageBoundaryPointers` (`gestures/drag_test.dart:1182-1320`),
    // starting deltas (100, 5, -68.333...): pointer positions negated
    // so the `Both` view scrolls positively.
    let mut app = scroll_test_app();
    let root = spawn_strategy_view(
        &mut app,
        MultitouchDragStrategy::AverageBoundaryPointers,
        ScrollAxis::Both,
    );
    let p5 = touch_pointer(5);
    let p6 = touch_pointer(6);
    let p7 = touch_pointer(7);

    trigger_start_with(&mut app, root, p5.clone());
    app.update();
    trigger_drag_with(
        &mut app,
        root,
        p5.clone(),
        Vec2::new(-100.0, -100.0),
        Vec2::new(-100.0, -100.0),
    );
    app.update();
    assert_eq!(offset_x(&app, root), 100.0);
    assert_eq!(offset_y(&app, root), 100.0);

    trigger_start_with(&mut app, root, p6.clone());
    app.update();
    trigger_drag_with(
        &mut app,
        root,
        p6.clone(),
        Vec2::new(-110.0, -110.0),
        Vec2::new(-110.0, -110.0),
    );
    app.update();
    assert_eq!(offset_x(&app, root), 105.0, "average delta 5");
    assert_eq!(offset_y(&app, root), 105.0);

    trigger_start_with(&mut app, root, p7.clone());
    app.update();
    trigger_drag_with(
        &mut app,
        root,
        p7.clone(),
        Vec2::new(100.0, 100.0),
        Vec2::new(100.0, 100.0),
    );
    app.update();
    // Average of (-100, -110, +100) is -110/3; the delta from the
    // previous average (-105) is +68.333 in pointer space, so the
    // scroll offset lands at 105 - 68.333 = 110/3.
    let expected = 110.0 / 3.0;
    assert!(
        (offset_x(&app, root) - expected).abs() < 1e-3,
        "got {}",
        offset_x(&app, root)
    );
    assert!(
        (offset_y(&app, root) - expected).abs() < 1e-3,
        "got {}",
        offset_y(&app, root)
    );
}

#[test]
fn final_release_seeds_fling_from_the_last_released_pointer() {
    // Per-pointer velocity trackers: an earlier pointer release leaves
    // the drag active without seeding a fling; the last pointer's
    // samples produce the release velocity.
    let mut app = scroll_test_app();
    let root = spawn_strategy_view(
        &mut app,
        MultitouchDragStrategy::SumAllPointers,
        ScrollAxis::Vertical,
    );
    let first = touch_pointer(5);
    let second = touch_pointer(6);

    trigger_start_with(&mut app, root, first.clone());
    app.update();
    tick(&mut app, 0.01);
    trigger_drag_with(
        &mut app,
        root,
        first.clone(),
        Vec2::new(0.0, -10.0),
        Vec2::new(0.0, -10.0),
    );
    app.update();
    tick(&mut app, 0.01);
    trigger_drag_with(
        &mut app,
        root,
        first.clone(),
        Vec2::new(0.0, -20.0),
        Vec2::new(0.0, -10.0),
    );
    app.update();

    trigger_start_with(&mut app, root, second.clone());
    app.update();
    tick(&mut app, 0.01);
    trigger_drag_with(
        &mut app,
        root,
        second.clone(),
        Vec2::new(0.0, -5.0),
        Vec2::new(0.0, -5.0),
    );
    app.update();
    tick(&mut app, 0.01);
    trigger_drag_with(
        &mut app,
        root,
        second.clone(),
        Vec2::new(0.0, -10.0),
        Vec2::new(0.0, -5.0),
    );
    app.update();

    trigger_end_with(&mut app, root, first, Vec2::new(0.0, -20.0));
    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(
        state.scroll_velocity,
        Vec2::ZERO,
        "earlier release seeds nothing"
    );
    assert!(tracker(&app, root).is_active());

    trigger_end_with(&mut app, root, second, Vec2::new(0.0, -10.0));
    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.scroll_velocity.y - 500.0).abs() < 1.0,
        "last pointer's -5 px / 10 ms fling seeds +500 px/s, got {}",
        state.scroll_velocity.y
    );
    assert!(!tracker(&app, root).is_active());
}
