//! DPR tolerance threading tests (found-scroll-sliver WP-2, S-02).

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

use bevy::math::Vec2;
use bevy::ui::ComputedNode;
use bevy_ui_foundation::ScrollViewState;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::scroll::{
    BouncingScrollSimulation, ClampingScrollSimulation, ScrollSpringDescription,
    ScrollSpringSimulation, Tolerance,
};

use super::common::{scroll_test_app, tick};

#[test]
fn simulation_tolerance_fields_default_and_override() {
    // new() keeps the historical DPR-1 defaults on all three structs.
    let spring = ScrollSpringSimulation::new(ScrollSpringDescription::DEFAULT, 150.0, 100.0, 0.0);
    assert_eq!(spring.tolerance, Tolerance::for_dpr(1.0));
    let clamping = ClampingScrollSimulation::new(0.0, 1_000.0);
    assert_eq!(clamping.tolerance, Tolerance::for_dpr(1.0));
    let bouncing =
        BouncingScrollSimulation::new(80.0, 1_000.0, 0.0, 100.0, ScrollSpringDescription::DEFAULT);
    assert_eq!(bouncing.tolerance, Tolerance::for_dpr(1.0));

    // The spring field drives is_done/position snapping.
    let loose = Tolerance::new(40.0, 1_000.0);
    let spring = spring.with_tolerance(loose);
    assert_eq!(spring.tolerance, loose);
    assert!(spring.is_done_at(0.1));
    assert_eq!(spring.position_at(0.1), 100.0);

    // Bouncing propagates its tolerance to the spring branch
    // (Flutter `simulation..tolerance = tolerance`): an overscroll
    // spring that is 30 px out sits within the loose tolerance and
    // snaps straight to the edge, and the friction branch reports
    // done immediately under a huge velocity tolerance.
    let overscrolled =
        BouncingScrollSimulation::new(150.0, 0.0, 0.0, 100.0, ScrollSpringDescription::DEFAULT)
            .with_tolerance(loose);
    assert_eq!(overscrolled.position_at(0.1), 100.0);
    let fast_friction =
        BouncingScrollSimulation::new(80.0, 1_000.0, 0.0, 100.0, ScrollSpringDescription::DEFAULT)
            .with_tolerance(Tolerance::new(1.0, 2_000.0));
    assert!(
        fast_friction.is_done_at(0.0),
        "1000 px/s < 2000 px/s tolerance"
    );

    // Clamping stores the field but stays duration-based, exactly like
    // Flutter (its tolerance only feeds a debug assert).
    let clamping = clamping.with_tolerance(loose);
    assert_eq!(clamping.tolerance, loose);
    assert!(!clamping.is_done_at(0.1));
    assert!(clamping.is_done_at(clamping.duration()));

    // for_dpr is the DPR-1-defaulted scroll tolerance (S-02):
    // DPR 2 -> 0.5 px / 10 px/s, DPR 3 -> 1/3 px / 6.7 px/s.
    assert_eq!(Tolerance::for_dpr(2.0), Tolerance::new(0.5, 10.0));
    let at_three = Tolerance::for_dpr(3.0);
    assert!((at_three.distance - 1.0 / 3.0).abs() < 1e-6);
    assert!((at_three.velocity - 20.0 / 3.0).abs() < 1e-6);
    assert_eq!(Tolerance::for_dpr(1.0), Tolerance::new(1.0, 20.0));
}

#[test]
fn state_tolerance_follows_the_computed_scale_factor() {
    // S-02: measure_from_computed refreshes the view tolerance from
    // inverse_scale_factor (0.5 == scale factor 2), so ballistic
    // settling uses 0.5 px / 10 px/s instead of the DPR-1 values.
    let mut state = ScrollViewState::default();
    assert_eq!(state.tolerance, Tolerance::for_dpr(1.0));
    state.update_tolerance_for_scale_factor(2.0);
    assert_eq!(state.tolerance, Tolerance::for_dpr(2.0));
    state.update_tolerance_for_scale_factor(0.0);
    assert_eq!(state.tolerance, Tolerance::for_dpr(1.0));

    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical().spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.world_mut().entity_mut(root).insert(ComputedNode {
        size: Vec2::new(800.0, 400.0),
        content_size: Vec2::new(800.0, 2_000.0),
        inverse_scale_factor: 0.5,
        ..ComputedNode::default()
    });
    for _ in 0..10 {
        tick(&mut app, 0.016);
        if app
            .world()
            .entity(root)
            .get::<ScrollViewState>()
            .is_some_and(|state| state.tolerance == Tolerance::for_dpr(2.0))
        {
            break;
        }
    }
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(state.tolerance, Tolerance::for_dpr(2.0));
    assert_eq!(state.viewport_extent, Vec2::new(400.0, 200.0));
    assert_eq!(state.content_extent, Vec2::new(400.0, 1_000.0));
}

#[test]
fn advance_momentum_uses_the_view_tolerance_velocity_gate() {
    // At DPR 3 the simulation gate drops to ~6.7 px/s: a 10 px/s coast
    // that the DPR-1 gate (20 px/s) would stop immediately keeps
    // moving under the tighter tolerance.
    let mut dpr1 = ScrollViewState::default();
    dpr1.set_extents(Vec2::new(0.0, 200.0), Vec2::new(0.0, 5_000.0));
    dpr1.scroll_velocity = Vec2::new(0.0, 10.0);
    let _ = dpr1.advance_momentum(0.1, false);
    assert_eq!(dpr1.scroll_velocity, Vec2::ZERO, "below the DPR-1 gate");

    let mut dpr3 = ScrollViewState::default();
    dpr3.set_extents(Vec2::new(0.0, 200.0), Vec2::new(0.0, 5_000.0));
    dpr3.tolerance = Tolerance::for_dpr(3.0);
    dpr3.scroll_velocity = Vec2::new(0.0, 10.0);
    let _ = dpr3.advance_momentum(0.1, false);
    assert!(dpr3.offset.y > 0.0, "above the DPR-3 gate: coasted");
}
