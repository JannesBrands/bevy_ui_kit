//! #390 Dismissible drag-start behaviour tests, split from
//! `dismissible` for the per-file loc limit.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::str_to_string,
    clippy::doc_markdown,
    clippy::too_many_lines,
    clippy::significant_drop_tightening,
    clippy::assert_is_empty
)]

use bevy::ecs::observer::On;
use bevy::math::Vec2;
use bevy_ui_foundation::input::{
    Dismissible, DismissiblePhase, DismissibleState, DragStartBehavior,
};
use bevy_ui_foundation::prelude::*;
use std::sync::Arc;

use super::common::gesture_test_app;
use super::dismissible::{begin_touch_drag, drag_by_touch, end_drag, spawn_dismissible};
use super::{bump, counter, set_computed_size};

// --- #390: uncontested rows follow the finger; contested discard pending ---

#[test]
fn dismissible_alone_applies_full_travel_touch() {
    // Alone over plain content the row's drag recognizer is alone in
    // the arena: one 80 px touch move applies 80 px, and ten 8 px
    // moves apply 80 px (no slop discarded).
    let mut app = gesture_test_app();
    let dismissed = counter();
    let row = spawn_dismissible(&mut app, &dismissed);
    app.update();

    begin_touch_drag(&mut app, row);
    drag_by_touch(&mut app, row, Vec2::new(80.0, 0.0));
    let state = app.world().entity(row).get::<DismissibleState>().unwrap();
    assert_eq!(state.phase, DismissiblePhase::Dragging);
    assert_eq!(
        state.offset,
        Vec2::new(80.0, 0.0),
        "full first-sample travel"
    );
    end_drag(&mut app, row, Vec2::new(80.0, 0.0));
}

#[test]
fn dismissible_contested_by_click_observer_discards_pending() {
    // A host click observer on the row contests the drag: the
    // acceptance sample (80 px in one move) applies nothing; only
    // the following increment moves the row.
    let mut app = gesture_test_app();
    let dismissed = counter();
    let row = spawn_dismissible(&mut app, &dismissed);
    app.world_mut()
        .entity_mut(row)
        .observe(|_: On<bevy::picking::events::PointerClick>| {});
    app.world_mut().flush();
    app.update();

    begin_touch_drag(&mut app, row);
    drag_by_touch(&mut app, row, Vec2::new(80.0, 0.0));
    let state = app.world().entity(row).get::<DismissibleState>().unwrap();
    assert_eq!(state.phase, DismissiblePhase::Dragging);
    assert_eq!(
        state.offset,
        Vec2::ZERO,
        "acceptance sample discards pending travel (#390)"
    );
    drag_by_touch(&mut app, row, Vec2::new(160.0, 0.0));
    let state = app.world().entity(row).get::<DismissibleState>().unwrap();
    assert_eq!(
        state.offset,
        Vec2::new(80.0, 0.0),
        "post-acceptance increments apply"
    );
    end_drag(&mut app, row, Vec2::new(160.0, 0.0));
}

#[test]
fn dismissible_in_vertical_list_contests_horizontal_drag() {
    // Inside a vertical scroll view the perpendicular scroll
    // recognizer competes (#390 scan): ten 8 px horizontal moves
    // discard the pending 24 px at acceptance and apply 56 px; the
    // list itself does not scroll horizontally.
    let mut app = gesture_test_app();
    let dismissed = counter();
    let list = {
        let mut commands = app.world_mut().commands();
        let list = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 5_000.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        list
    };
    let row = {
        let mut commands = app.world_mut().commands();
        let counter = Arc::clone(&dismissed);
        let row = Dismissible::new()
            .on_dismissed(move |_, _| bump(&counter))
            .spawn_into(&mut commands, Some(list));
        app.world_mut().flush();
        row
    };
    set_computed_size(&mut app, row, Vec2::new(300.0, 80.0));
    app.update();

    begin_touch_drag(&mut app, row);
    let mut travelled = 0.0;
    for _ in 0..10 {
        travelled += 8.0;
        drag_by_touch(&mut app, row, Vec2::new(travelled, 0.0));
    }
    let state = app.world().entity(row).get::<DismissibleState>().unwrap();
    assert_eq!(
        state.offset,
        Vec2::new(56.0, 0.0),
        "contested by the enclosing list: pending 24 discarded at acceptance"
    );
    assert_eq!(
        app.world()
            .entity(list)
            .get::<bevy_ui_foundation::ScrollViewState>()
            .unwrap()
            .offset
            .y,
        0.0,
        "vertical list does not scroll on horizontal travel"
    );
    end_drag(&mut app, row, Vec2::new(80.0, 0.0));
}

#[test]
fn dismissible_down_behavior_replays_pending_when_contested() {
    // `DragStartBehavior::Down` keeps replaying the full pending
    // travel at acceptance even when contested (#390 scope guard).
    let mut app = gesture_test_app();
    let dismissed = counter();
    let row = {
        let mut commands = app.world_mut().commands();
        let counter = Arc::clone(&dismissed);
        let entity = Dismissible::new()
            .drag_start_behavior(DragStartBehavior::Down)
            .on_dismissed(move |_, _| bump(&counter))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        app.world_mut()
            .entity_mut(entity)
            .observe(|_: On<bevy::picking::events::PointerClick>| {});
        app.world_mut().flush();
        set_computed_size(&mut app, entity, Vec2::new(300.0, 80.0));
        entity
    };
    // Builder default direction is horizontal (startToEnd+endToStart).
    app.update();

    begin_touch_drag(&mut app, row);
    drag_by_touch(&mut app, row, Vec2::new(80.0, 0.0));
    let state = app.world().entity(row).get::<DismissibleState>().unwrap();
    assert_eq!(
        state.offset,
        Vec2::new(80.0, 0.0),
        "down replays the full pending travel at acceptance"
    );
    end_drag(&mut app, row, Vec2::new(80.0, 0.0));
}

#[test]
fn dismissible_threshold_is_strict_on_applied_offset() {
    // With contested discard the finger must travel slop + threshold
    // + epsilon to dismiss; exactly at the applied threshold does
    // not count (strict >, Flutter `dismissible.dart:445`).
    let mut app = gesture_test_app();
    let dismissed = counter();
    let row = spawn_dismissible(&mut app, &dismissed);
    app.world_mut()
        .entity_mut(row)
        .observe(|_: On<bevy::picking::events::PointerClick>| {});
    app.world_mut().flush();
    app.update();

    begin_touch_drag(&mut app, row);
    // Acceptance sample (80 discarded), then increments to exactly
    // 40 % of the 300 px extent: finger travel 80 + 120 = 200.
    drag_by_touch(&mut app, row, Vec2::new(80.0, 0.0));
    drag_by_touch(&mut app, row, Vec2::new(200.0, 0.0));
    let state = app.world().entity(row).get::<DismissibleState>().unwrap();
    assert_eq!(state.offset, Vec2::new(120.0, 0.0));
    assert!(!state.reached, "exactly at threshold is not reached");
    drag_by_touch(&mut app, row, Vec2::new(201.0, 0.0));
    let state = app.world().entity(row).get::<DismissibleState>().unwrap();
    assert_eq!(state.offset, Vec2::new(121.0, 0.0));
    assert!(state.reached, "past threshold is reached");
    end_drag(&mut app, row, Vec2::new(201.0, 0.0));
}
