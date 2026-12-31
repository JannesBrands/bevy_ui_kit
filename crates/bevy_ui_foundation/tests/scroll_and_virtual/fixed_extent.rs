//! Fixed-extent snap tests (cupertino-components WP-2): Flutter
//! `FixedExtentScrollPhysics` geometry, friction projection, looping
//! representatives, and the `VirtualListView` representative mapping.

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
use bevy::math::Vec2;
use bevy::ui::{ComputedNode, ScrollPosition};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::scroll::ScrollPhysics;
use bevy_ui_foundation::{FixedExtentSnap, ScrollViewState, VirtualListItemPosition};
use std::sync::{Arc, Mutex};

use super::common::{scroll_test_app, tick};
use super::{
    drag_pointer, send_wheel, trigger_drag, trigger_drag_end, trigger_drag_start,
    trigger_press_with,
};

/// Item extent used across the pure-geometry tests (the Cupertino
/// picker's 32 dp rows in `cupertino/picker.dart` defaults).
const EXTENT: f32 = 32.0;

#[test]
fn fixed_extent_geometry_rounds_clamps_and_wraps() {
    // Flutter `_getItemFromOffset`: round(offset / itemExtent), ties
    // away from zero (`widgets/list_wheel_scroll_view.dart:370-378`).
    let bounded = FixedExtentSnap::bounded(EXTENT, 10);
    assert!((bounded.fractional_index(80.0) - 2.5).abs() < 1e-3);
    assert_eq!(bounded.logical_index_for_offset(80.0), 3);
    assert_eq!(bounded.logical_index_for_offset(-80.0), -3);
    assert_eq!(bounded.logical_index_for_offset(100.0), 3);

    // Bounded representatives clamp into 0..count.
    assert_eq!(bounded.selected_index(1_000.0), Some(9));
    assert_eq!(bounded.selected_index(-1_000.0), Some(0));
    assert_eq!(bounded.representative_index(-5), Some(0));
    assert_eq!(bounded.representative_index(12), Some(9));

    // Looping representatives wrap modulo the count, including at
    // negative logical indices (the wheel slot-pool mapping).
    let looping = FixedExtentSnap::bounded(EXTENT, 10).with_looping(true);
    assert_eq!(looping.selected_index(-EXTENT), Some(9));
    assert_eq!(looping.selected_index(-320.0), Some(0));
    assert_eq!(looping.selected_index(352.0), Some(1));
    assert_eq!(looping.representative_index(-1), Some(9));
    assert_eq!(looping.representative_index(-11), Some(9));

    // Unbounded indices keep their sign and magnitude (`total_count:
    // None` never materializes a range).
    let unbounded = FixedExtentSnap::new(EXTENT);
    assert_eq!(unbounded.selected_index(-1_024.0), Some(-32));
    assert_eq!(unbounded.selected_index(160_000.0), Some(5_000));

    // An empty wheel never selects; an invalid extent disables the
    // offset geometry but not the pure index representative.
    assert_eq!(
        FixedExtentSnap::bounded(EXTENT, 0).selected_index(64.0),
        None
    );
    assert_eq!(
        FixedExtentSnap::bounded(EXTENT, 0).representative_index(5),
        None
    );
    let inert = FixedExtentSnap::new(0.0);
    assert_eq!(inert.selected_index(64.0), None);
    assert_eq!(inert.logical_index_for_offset(64.0), 0);
    assert_eq!(inert.representative_index(-3), Some(-3));

    // Pixel forms.
    assert!((bounded.offset_for_index(-3) + 96.0).abs() < 1e-3);
    assert!((looping.normalized_offset(-EXTENT) - 288.0).abs() < 1e-3);
    assert!((bounded.normalized_offset(1_000.0) - 288.0).abs() < 1e-3);
    assert!((bounded.normalized_offset(-5.0)).abs() < 1e-3);
    assert!((looping.normalized_offset(-5.0) - 315.0).abs() < 1e-3);

    // Nearest representative (looping only): whole-lap shifts, ties
    // away from the current lap.
    assert_eq!(looping.nearest_representative_index(0, -9), -10);
    assert_eq!(looping.nearest_representative_index(1, 9), 11);
    assert_eq!(looping.nearest_representative_index(0, 5), 10);
    assert_eq!(looping.nearest_representative_index(0, -5), -10);
    assert_eq!(bounded.nearest_representative_index(0, -9), 0);
    assert!((looping.nearest_representative_offset(0.0, -288.0) + 320.0).abs() < 1e-3);
    assert!(looping.nearest_representative_offset(320.0, 0.0).abs() < 1e-3);
}

#[test]
fn fixed_extent_projection_uses_ios_friction_final_x() {
    let snap = FixedExtentSnap::bounded(EXTENT, 100);
    // `finalX = position - velocity / ln(0.135)`:
    // 600 / 2.00248 ≈ 299.63 px of travel.
    assert!((snap.projected_offset(0.0, 600.0) - 299.63).abs() < 0.05);
    assert!((snap.projected_offset(100.0, -600.0) + 199.63).abs() < 0.05);
    assert!((snap.projected_offset(100.0, 0.0) - 100.0).abs() < 1e-3);
    assert!((snap.projected_offset(100.0, f32::NAN) - 100.0).abs() < 1e-3);

    // Velocity thresholds: below the DPR-1 tolerance velocity
    // (20 px/s) the projection barely moves the landing; a real fling
    // carries several items (600 px/s ≈ 9.4 rows of 32 px).
    assert!((snap.ballistic_target_offset(100.0, f32::INFINITY, 10.0) - 96.0).abs() < 1e-3);
    assert!((snap.ballistic_target_offset(100.0, f32::INFINITY, -10.0) - 96.0).abs() < 1e-3);
    assert!((snap.ballistic_target_offset(100.0, f32::INFINITY, 200.0) - 192.0).abs() < 1e-3);
    assert!((snap.ballistic_target_offset(100.0, f32::INFINITY, -200.0)).abs() < 1e-3);
    assert!((snap.ballistic_target_offset(100.0, f32::INFINITY, 600.0) - 384.0).abs() < 1e-3);

    // Bounded targets clip to the last item (max range 288 for 10 rows).
    let ten = FixedExtentSnap::bounded(EXTENT, 10);
    assert!((ten.ballistic_target_offset(100.0, 288.0, 600.0) - 288.0).abs() < 1e-3);
    assert_eq!(ten.ballistic_target_index(10.0, 288.0, -600.0), Some(0));

    // Looping targets re-base onto the lap nearest the release offset:
    // a backward fling from just below item 0 settles on item 0 of the
    // previous lap (representative 0, logical -10 seen from offset 304
    // is logical +10 → pixel 320).
    let looping = FixedExtentSnap::bounded(EXTENT, 10).with_looping(true);
    assert_eq!(
        looping.ballistic_target_index(-16.0, 288.0, -600.0),
        Some(0)
    );
    assert_eq!(
        looping.ballistic_target_index(304.0, 288.0, -600.0),
        Some(10)
    );
    assert_eq!(looping.selected_index(320.0), Some(0));
}

#[test]
fn fixed_extent_defers_scenarios_one_and_two_to_parent_ballistics() {
    // Flutter `FixedExtentScrollPhysics` scenarios 1-2
    // (`widgets/list_wheel_scroll_view.dart:509-529`).
    let snap = FixedExtentSnap::bounded(EXTENT, 10);
    assert!(snap.defers_to_parent_ballistics(-10.0, 288.0, -100.0));
    assert!(snap.defers_to_parent_ballistics(-10.0, 288.0, 0.0));
    assert!(snap.defers_to_parent_ballistics(288.0, 288.0, 0.0));
    assert!(snap.defers_to_parent_ballistics(300.0, 288.0, 100.0));
    // Interior release whose friction projection overshoots the range.
    assert!(snap.defers_to_parent_ballistics(100.0, 288.0, 600.0));
    assert!(snap.defers_to_parent_ballistics(200.0, 288.0, -600.0));
    // Interior release landing inside the range snaps normally.
    assert!(!snap.defers_to_parent_ballistics(100.0, 288.0, 100.0));
    assert!(!snap.defers_to_parent_ballistics(100.0, 288.0, -100.0));
    // Moving back into range from overscroll is not deferred when the
    // projection lands inside the range (a 600 px/s return from
    // −10 px projects past the far edge and defers via scenario 2).
    assert!(!snap.defers_to_parent_ballistics(-10.0, 288.0, 100.0));
    assert!(snap.defers_to_parent_ballistics(-10.0, 288.0, 600.0));

    // Looping and unbounded ranges never defer.
    let looping = FixedExtentSnap::bounded(EXTENT, 10).with_looping(true);
    assert!(!looping.defers_to_parent_ballistics(400.0, 288.0, 600.0));
    let unbounded = FixedExtentSnap::new(EXTENT);
    assert!(!unbounded.defers_to_parent_ballistics(100.0, f32::INFINITY, 600.0));

    // Disabled policies never defer (geometry stays pure regardless).
    assert!(
        !FixedExtentSnap::bounded(EXTENT, 10)
            .with_enabled(false)
            .defers_to_parent_ballistics(-10.0, 288.0, -100.0)
    );
}

#[test]
fn fixed_extent_step_springs_back_to_the_current_item() {
    // Scenario 4: settling item == current item → spring
    // (`widgets/list_wheel_scroll_view.dart:553-561`).
    let mut snap = FixedExtentSnap::bounded(EXTENT, 10);
    // First frame only records the movement (still dragging).
    assert!((snap.step(0.016, 100.0, 288.0, false) - 100.0).abs() < 1e-3);
    assert_eq!(snap.snapping_target(), None);
    // First unchanged frame starts the spring immediately and is
    // already moving within the same call (no idle delay).
    let next = snap.step(0.016, 100.0, 288.0, false);
    assert_eq!(snap.snapping_target(), Some(96.0));
    assert!(next < 100.0 && next > 96.0, "spring step = {next}");

    let mut offset = next;
    for _ in 0..120 {
        if snap.snapping_target().is_none() {
            break;
        }
        offset = snap.step(0.05, offset, 288.0, false);
    }
    assert_eq!(snap.snapping_target(), None);
    assert!(
        (offset - 96.0).abs() < 1e-3,
        "settled on item 3, got {offset}"
    );
}

#[test]
fn fixed_extent_step_friction_lands_exactly_on_the_settling_item() {
    // Scenario 5: exact-landing `FrictionSimulation.through`
    // (`widgets/list_wheel_scroll_view.dart:566-571`): from 100 px at
    // 600 px/s the landing projects to 399.6 px → item 12 (384 px).
    let mut snap = FixedExtentSnap::bounded(EXTENT, 100);
    let next = snap.step_with_velocity(0.016, 100.0, 3_168.0, 600.0, false);
    assert_eq!(snap.snapping_target(), Some(384.0));
    assert!(
        (next - 109.4).abs() < 1.0,
        "friction-through step at 16 ms = {next}"
    );

    let mut offset = next;
    for _ in 0..200 {
        if snap.snapping_target().is_none() {
            break;
        }
        offset = snap.step(0.05, offset, 3_168.0, false);
    }
    assert_eq!(snap.snapping_target(), None);
    assert!(
        (offset - 384.0).abs() < 1e-3,
        "landed on item 12, got {offset}"
    );
    assert_eq!(snap.selected_index(offset), Some(12));
}

#[test]
fn fixed_extent_step_defers_reduced_motion_and_initial_item() {
    // Scenario 2 in the pure step: projecting past the range leaves the
    // offset untouched for the parent ballistics.
    let mut snap = FixedExtentSnap::bounded(EXTENT, 10);
    let next = snap.step_with_velocity(0.016, 100.0, 288.0, 600.0, false);
    assert!((next - 100.0).abs() < 1e-3);
    assert_eq!(snap.snapping_target(), None);

    // Reduced motion jumps straight to the settling item.
    let mut snap = FixedExtentSnap::bounded(EXTENT, 100);
    let next = snap.step_with_velocity(0.016, 100.0, 3_168.0, 600.0, true);
    assert!((next - 384.0).abs() < 1e-3);
    assert_eq!(snap.snapping_target(), None);

    // Disabled policies never move the offset (but stay readable).
    let mut snap = FixedExtentSnap::bounded(EXTENT, 10).with_enabled(false);
    assert!((snap.step(0.016, 100.0, 288.0, false) - 100.0).abs() < 1e-3);
    assert_eq!(snap.selected_index(100.0), Some(3));

    // Pending initial items apply on the first step, clamped when
    // bounded and lap-relative when looping (Flutter
    // `FixedExtentScrollController.initialItem`).
    let mut snap = FixedExtentSnap::bounded(EXTENT, 10).with_initial_item(3);
    assert!((snap.step(0.016, 0.0, 288.0, false) - 96.0).abs() < 1e-3);
    let mut snap = FixedExtentSnap::bounded(EXTENT, 10)
        .with_looping(true)
        .with_initial_item(-1);
    assert!((snap.step(0.016, 288.0, 288.0, false) - 288.0).abs() < 1e-3);
    let mut snap = FixedExtentSnap::bounded(EXTENT, 10).with_initial_item(99);
    assert!((snap.step(0.016, 0.0, 288.0, false) - 288.0).abs() < 1e-3);
}

#[test]
fn fixed_extent_controller_jumps_and_animates_by_item() {
    // Flutter `FixedExtentScrollController.jumpToItem`/`animateToItem`
    // (`widgets/list_wheel_scroll_view.dart:278-303`) over
    // `ScrollViewState::jump_to`/`animate_to`.
    let mut state = ScrollViewState::default();
    state.set_extents(Vec2::new(200.0, 216.0), Vec2::new(200.0, 504.0));
    let snap = FixedExtentSnap::bounded(EXTENT, 10);

    let applied = snap.jump_to_item(&mut state, 3);
    assert_eq!(applied, Vec2::new(0.0, 96.0));
    assert_eq!(snap.selected_item(&state), Some(3));
    assert_eq!(snap.jump_to_item(&mut state, 99), Vec2::new(0.0, 288.0));
    assert_eq!(snap.jump_to_item(&mut state, -5), Vec2::ZERO);

    // Looping jumps land on the canonical representative (inside the
    // finite spacer): item -1 is item 9 at 288 px, item 2 is 64 px.
    let looping = FixedExtentSnap::bounded(EXTENT, 10).with_looping(true);
    let _ = looping.jump_to_item(&mut state, 9);
    assert_eq!(looping.jump_to_item(&mut state, -1), Vec2::new(0.0, 288.0));
    assert_eq!(looping.jump_to_item(&mut state, 2), Vec2::new(0.0, 64.0));
    assert_eq!(looping.selected_item(&state), Some(2));

    // Looping animations take the short way: from item 9 the target
    // item 2 re-bases onto the next lap (384 px, representative 2).
    // Bouncing physics lets the driven animation travel one lap past
    // the finite spacer max, like the wheel's unwrapped flight.
    state.physics = ScrollPhysics::Bouncing;
    let _ = looping.jump_to_item(&mut state, 9);
    let target = looping.animate_to_item(&mut state, 2, 0.2, EasingCurve::Linear);
    assert_eq!(target, Vec2::new(0.0, 384.0));
    let _ = state.advance_animation(0.2, false);
    assert_eq!(looping.selected_item(&state), Some(2));

    // Animated form drives the state's animation to the item offset.
    let _ = snap.jump_to_item(&mut state, 3);
    let target = snap.animate_to_item(&mut state, 2, 0.2, EasingCurve::Linear);
    assert_eq!(target, Vec2::new(0.0, 64.0));
    assert!(state.is_animating());
    let _ = state.advance_animation(0.2, false);
    assert_eq!(state.offset, Vec2::new(0.0, 64.0));

    // An inert policy never teleports the state.
    let inert = FixedExtentSnap::new(0.0);
    let before = state.offset;
    assert_eq!(inert.jump_to_item(&mut state, 7), before);
    assert_eq!(state.offset, before);
}

#[test]
fn fixed_extent_index_offset_rebases_the_pixel_origin() {
    // CUP-04: a logical column whose indices start at `range_start`
    // millions of rows before the spawn selection (the date picker's
    // medium column) pivots the pixel origin onto the selection, so
    // the spawn offset is `0` px — not ≈140M px where `f32` spacing
    // (16 px) would swallow half an item.
    let pivot = 4_400_000_i64;
    let unbounded = FixedExtentSnap::new(EXTENT).with_index_offset(pivot);
    assert_eq!(unbounded.offset_for_index(pivot), 0.0);
    assert_eq!(unbounded.offset_for_index(pivot + 3), 96.0);
    assert_eq!(unbounded.offset_for_index(pivot - 2), -64.0);
    assert_eq!(unbounded.selected_index(0.0), Some(pivot));
    assert_eq!(unbounded.selected_index(96.0), Some(pivot + 3));
    assert_eq!(unbounded.selected_index(-64.0), Some(pivot - 2));
    assert_eq!(unbounded.logical_index_for_offset(0.0), pivot);
    // One pixel step from the pivot still resolves exactly: the
    // rebased offsets never reach the magnitudes where `f32`
    // spacing quarters an item (`(pivot as f32) * EXTENT` would sit
    // at ≈140M px with 16 px spacing).
    assert_eq!(
        (unbounded.offset_for_index(pivot + 1) - unbounded.offset_for_index(pivot)),
        EXTENT
    );

    // Bounded + pivoted: representatives still clamp in logical
    // space, pixels shift by the pivot, jumps land rebased.
    let bounded = FixedExtentSnap::bounded(EXTENT, 10).with_index_offset(5);
    assert_eq!(bounded.offset_for_index(0), -160.0);
    assert_eq!(bounded.offset_for_index(9), 128.0);
    assert_eq!(bounded.selected_index(-160.0), Some(0));
    assert_eq!(bounded.selected_index(0.0), Some(5));
    assert_eq!(bounded.selected_index(1_000.0), Some(9));
    assert_eq!(bounded.selected_index(-1_000.0), Some(0));
    assert_eq!(bounded.normalized_offset(1_000.0), 128.0);
    assert_eq!(bounded.normalized_offset(-1_000.0), -160.0);
    let mut state = ScrollViewState::default();
    state.set_extents(Vec2::new(200.0, 216.0), Vec2::new(200.0, 504.0));
    assert_eq!(bounded.jump_to_item(&mut state, 7), Vec2::new(0.0, 64.0));
    assert_eq!(bounded.selected_item(&state), Some(7));

    // Settle from a rebased pixel offset snaps in logical space.
    let mut pivoted = FixedExtentSnap::bounded(EXTENT, 10).with_index_offset(5);
    let _ = pivoted.step(0.016, 10.0, 128.0, false);
    let next = pivoted.step(0.016, 10.0, 128.0, false);
    assert_eq!(pivoted.snapping_target(), Some(0.0));
    assert!((0.0..=10.0).contains(&next), "rebased spring step = {next}");
}

#[test]
fn fixed_extent_viewport_extent_comes_from_computed_node() {
    // C25 basis: the drum height is the parent-constrained extent read
    // from `ComputedNode` (physical px × inverse scale), not a fixed
    // `visible_items * extent` product.
    let computed = ComputedNode {
        size: Vec2::new(300.0, 216.0),
        content_size: Vec2::new(300.0, 216.0),
        inverse_scale_factor: 0.5,
        ..ComputedNode::default()
    };
    assert!(
        (FixedExtentSnap::viewport_extent_from_computed(&computed, ScrollAxis::Vertical) - 108.0)
            .abs()
            < 1e-3
    );
    assert!(
        (FixedExtentSnap::viewport_extent_from_computed(&computed, ScrollAxis::Horizontal) - 150.0)
            .abs()
            < 1e-3
    );
    let unmeasured = ComputedNode {
        inverse_scale_factor: 0.0,
        ..ComputedNode::default()
    };
    assert!(
        FixedExtentSnap::viewport_extent_from_computed(&unmeasured, ScrollAxis::Vertical).abs()
            < 1e-3
    );
}

#[test]
fn scroll_view_settles_on_items_after_a_wheel_notch() {
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        // Content 504 − viewport 216 = 288 = (10 − 1) × 32: the last
        // item's offset is exactly reachable.
        let entity = ScrollView::vertical()
            .extents(Vec2::new(200.0, 216.0), Vec2::new(200.0, 504.0))
            .fixed_extent_snap(FixedExtentSnap::bounded(EXTENT, 10))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    assert!(app.world().entity(root).contains::<FixedExtentSnap>());

    // One wheel notch = 53 px (Flutter Linux embedder), landing
    // between items 1 and 2; the snap then settles on item 2 (64 px).
    send_wheel(&mut app, -1.0);
    for _ in 0..40 {
        tick(&mut app, 0.1);
    }
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.offset.y - 64.0).abs() < 1e-2,
        "settled on item 2, got {}",
        state.offset.y
    );
    let position = app.world().entity(root).get::<ScrollPosition>().unwrap();
    assert!((position.y - 64.0).abs() < 1e-2);
    let snap = app.world().entity(root).get::<FixedExtentSnap>().unwrap();
    assert_eq!(snap.selected_index(state.offset.y), Some(2));
    assert_eq!(snap.snapping_target(), None);
}

#[test]
fn scroll_view_fixed_extent_snap_does_not_fight_an_active_drag() {
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::horizontal()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(1_500.0, 200.0))
            .offset(Vec2::new(250.0, 0.0))
            .fixed_extent_snap(FixedExtentSnap::bounded(300.0, 5))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    trigger_press_with(&mut app, root, drag_pointer());
    trigger_drag_start(&mut app, root);
    for step in 1..=9 {
        tick(&mut app, 0.01);
        trigger_drag(
            &mut app,
            root,
            Vec2::new(-10.0 * step as f32, 0.0),
            Vec2::new(-10.0, 0.0),
        );
        app.update();
    }
    let offset_x = |app: &App| {
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .offset
            .x
    };
    // 250 + 90 px travel applied in full (uncontested, #380) = 340, applied
    // through `apply_user_offset` by the drag observers.
    assert!(
        (offset_x(&app) - 340.0).abs() < 1e-3,
        "got {}",
        offset_x(&app)
    );

    // The drag is still active with a stopped offset: the snap must
    // not start fighting the pointer.
    for _ in 0..3 {
        tick(&mut app, 0.1);
    }
    assert_eq!(offset_x(&app), 340.0, "no snap while the drag is active");
    assert_eq!(
        app.world()
            .entity(root)
            .get::<FixedExtentSnap>()
            .unwrap()
            .snapping_target(),
        None
    );

    // Stationary release: the nearest item (300) is snapped to once
    // the drag activity has ended.
    trigger_drag_end(&mut app, root, Vec2::new(-90.0, 0.0));
    for _ in 0..30 {
        tick(&mut app, 0.1);
    }
    assert!(
        (offset_x(&app) - 300.0).abs() < 0.01,
        "snaps to item 1 (300 px) after release, got {}",
        offset_x(&app)
    );
    let snap = app.world().entity(root).get::<FixedExtentSnap>().unwrap();
    assert_eq!(snap.selected_index(offset_x(&app)), Some(1));
}

#[test]
fn virtual_list_builds_looping_representatives_at_negative_logical_indices() {
    let mut app = scroll_test_app();
    let built = Arc::new(Mutex::new(Vec::new()));
    let list_entity = {
        let built = Arc::clone(&built);
        let mut commands = app.world_mut().commands();
        let entity = VirtualListView::new(10, EXTENT, 96.0, move |index, commands, parent| {
            built.lock().unwrap().push(index);
            UiText::new(format!("Item {index}")).spawn_into(commands, Some(parent))
        })
        .index_offset(-3)
        .looping(true)
        .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();

    // Window: viewport 96 px = 3 rows, cache overscan 3 rows/side,
    // clamped at content start → content positions 0..6 build
    // representatives (p − 3) mod 10 = 7, 8, 9, 0, 1, 2.
    let mut recorded = built.lock().unwrap().clone();
    recorded.sort_unstable();
    assert_eq!(recorded, vec![0, 1, 2, 7, 8, 9], "build-fn representatives");

    let state = app
        .world()
        .entity(list_entity)
        .get::<bevy_ui_foundation::VirtualListState>()
        .unwrap();
    assert_eq!(state.index_offset, -3);
    assert!(state.looping);
    assert_eq!(state.logical_index(0), -3);
    assert_eq!(state.representative_index(0), Some(7));
    assert_eq!(state.representative_index(3), Some(0));
    assert!(state.materialized.len() <= 6, "window stays bounded");

    // Placement still uses the content position; the row carries its
    // logical + representative mapping.
    let first = state.materialized[&0];
    let position = app
        .world()
        .entity(first)
        .get::<VirtualListItemPosition>()
        .unwrap();
    assert_eq!(position.index, 0);
    assert_eq!(position.logical_index, -3);
    assert_eq!(position.representative_index, 7);
    let fourth = state.materialized[&3];
    let position4 = app
        .world()
        .entity(fourth)
        .get::<VirtualListItemPosition>()
        .unwrap();
    assert_eq!(position4.logical_index, 0);
    assert_eq!(position4.representative_index, 0);
}

#[test]
fn virtual_list_unbounded_snap_materializes_only_the_window() {
    // `total_count: None` on the snap policy: indices are unbounded
    // (the build factory generates labels on demand), while the
    // materialized entity count stays at window + overscan even for a
    // huge spacer — no Vec of items is ever built.
    let mut app = scroll_test_app();
    let builds = Arc::new(Mutex::new(0usize));
    let list_entity = {
        let builds = Arc::clone(&builds);
        let mut commands = app.world_mut().commands();
        let entity = VirtualListView::new(100_000, EXTENT, 96.0, move |index, commands, parent| {
            *builds.lock().unwrap() += 1;
            UiText::new(format!("Row {index}")).spawn_into(commands, Some(parent))
        })
        .fixed_extent_snap(FixedExtentSnap::new(EXTENT))
        .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();

    let snap = app
        .world()
        .entity(list_entity)
        .get::<FixedExtentSnap>()
        .unwrap();
    assert_eq!(snap.total_count, None);
    assert_eq!(snap.selected_index(EXTENT * 5_000.0), Some(5_000));
    assert_eq!(snap.selected_index(-EXTENT * 7.0), Some(-7));

    let state = app
        .world()
        .entity(list_entity)
        .get::<bevy_ui_foundation::VirtualListState>()
        .unwrap();
    assert!(
        state.materialized.len() <= 9,
        "window + overscan only, got {}",
        state.materialized.len()
    );
    assert!(
        *builds.lock().unwrap() <= 9,
        "build factory ran {} times for 100k rows",
        builds.lock().unwrap()
    );
}
