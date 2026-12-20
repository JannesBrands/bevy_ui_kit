//! Physics tests, split from `scroll_and_virtual`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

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
use bevy_ui_foundation::ScrollViewState;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::scroll::{
    BouncingScrollSimulation, BoundedFrictionSimulation, ClampedSimulation,
    ClampingScrollSimulation, FrictionSimulation, GravitySimulation, ScrollDecelerationRate,
    ScrollPhysics, ScrollSpringDescription, ScrollSpringSimulation, Simulation, SpringType,
    Tolerance, estimate_pointer_velocity,
};

use super::common::{scroll_test_app, tick};
use super::{
    drag_pointer, spawn_vertical_view, tracker, trigger_drag, trigger_drag_end, trigger_drag_start,
    trigger_press_with, trigger_release_with,
};

#[test]
fn scroll_physics_matches_flutter_policies() {
    assert!(ScrollPhysics::Clamping.allows_user_scrolling());
    assert!(ScrollPhysics::Bouncing.allows_user_scrolling());
    assert!(!ScrollPhysics::NeverScrollable.allows_user_scrolling());

    // shouldAcceptUserOffset: content to reveal, or already moved.
    assert!(!ScrollPhysics::Clamping.should_accept_user_offset(0.0, 0.0, 0.0, false));
    assert!(ScrollPhysics::Clamping.should_accept_user_offset(0.0, 0.0, 100.0, false));
    assert!(ScrollPhysics::Clamping.should_accept_user_offset(50.0, 0.0, 0.0, false));
    assert!(ScrollPhysics::Clamping.should_accept_user_offset(0.0, 0.0, 0.0, true));
    assert!(!ScrollPhysics::NeverScrollable.should_accept_user_offset(0.0, 0.0, 100.0, true));

    // Clamping reports boundary excess; bouncing permits it.
    assert!(
        (ScrollPhysics::Clamping.apply_boundary_conditions(0.0, 0.0, 100.0, 150.0) - 50.0).abs()
            < 1e-3
    );
    assert_eq!(
        ScrollPhysics::Bouncing.apply_boundary_conditions(0.0, 0.0, 100.0, 150.0),
        0.0
    );

    // frictionFactor: 0.52 at rest for normal, 0.26 for fast, quadratic falloff.
    assert!(
        (ScrollPhysics::Bouncing.friction_factor(0.0, ScrollDecelerationRate::Normal) - 0.52).abs()
            < 1e-5
    );
    assert!(
        (ScrollPhysics::Bouncing.friction_factor(0.0, ScrollDecelerationRate::Fast) - 0.26).abs()
            < 1e-5
    );
    assert!(
        (ScrollPhysics::Bouncing.friction_factor(0.5, ScrollDecelerationRate::Normal) - 0.13).abs()
            < 1e-5
    );

    // In-range user offsets pass through; tension past the edge is damped.
    let raw = 200.0;
    assert_eq!(
        ScrollPhysics::Bouncing.apply_physics_to_user_offset(
            50.0,
            0.0,
            100.0,
            400.0,
            raw,
            ScrollDecelerationRate::Normal
        ),
        raw
    );
    let tensioned = ScrollPhysics::Bouncing.apply_physics_to_user_offset(
        120.0,
        0.0,
        100.0,
        400.0,
        -10.0,
        ScrollDecelerationRate::Normal,
    );
    assert!(
        tensioned < 0.0 && tensioned > -10.0,
        "rubber band must shrink the delta, got {tensioned}"
    );

    // The state-level policy uses the same predicate.
    let mut state = ScrollViewState::default();
    assert!(!state.should_accept_user_offset());
    state.set_extents(Vec2::new(0.0, 100.0), Vec2::new(0.0, 300.0));
    assert!(state.should_accept_user_offset());
    state.physics = ScrollPhysics::NeverScrollable;
    assert!(!state.should_accept_user_offset());
}

#[test]
fn hold_pauses_and_resumes_momentum() {
    let mut state = ScrollViewState::default();
    state.set_extents(Vec2::new(0.0, 100.0), Vec2::new(0.0, 1_000.0));
    state.scroll_velocity = Vec2::new(0.0, 600.0);

    let hold = state.hold();
    assert_eq!(state.scroll_velocity, Vec2::ZERO);
    assert_eq!(hold.held_velocity(), Vec2::new(0.0, 600.0));

    // S-18: resume is Flutter's hold-cancel `goBallistic(0)` — the
    // captured velocity is discarded (it only feeds the next drag's
    // carried momentum), it is not restored as a fling.
    state.resume(hold);
    assert_eq!(state.scroll_velocity, Vec2::ZERO);
}

#[test]
fn drag_fling_velocity_is_capped_at_flutter_max_fling_velocity() {
    // A wheel event can no longer seed velocity at all (it applies its delta
    // directly), so the cap is exercised through a drag fling: a manually
    // seeded 25 000 px/s is clamped to kMaxFlingVelocity (8 000 px/s) before
    // the ballistic step.
    let mut state = ScrollViewState::default();
    state.set_extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 10_000.0));
    state.scroll_velocity = Vec2::new(0.0, 25_000.0);

    let _ = state.advance_momentum(0.016, false);

    assert!(
        state.scroll_velocity.length() <= 8_000.0,
        "velocity must be capped at kMaxFlingVelocity, got {}",
        state.scroll_velocity.length()
    );
    assert!(state.scroll_velocity.y > 7_000.0, "the fling still coasts");
    assert!(state.offset.y > 0.0, "the fling moved the view");

    // The hand-seeding helper keeps the same cap for hosts that translate
    // their own drag input into a velocity.
    let mut seeded = ScrollViewState::default();
    seeded.add_wheel_impulse(Vec2::new(0.0, 2_000.0));
    assert!(
        (seeded.scroll_velocity.length() - 8_000.0).abs() < 1e-3,
        "add_wheel_impulse caps at kMaxFlingVelocity, got {}",
        seeded.scroll_velocity.length()
    );
}

// ---------------------------------------------------------------------------
// Flutter ballistic simulations (T056): Android spline + damped springs
// ---------------------------------------------------------------------------

#[test]
fn clamping_scroll_simulation_matches_flutter_android_spline() {
    // Expected values computed from Flutter's ClampingScrollSimulation
    // formulas (friction 0.015, kDecelerationRate = ln0.78/ln0.9 ≈ 2.3582,
    // inflexion 0.35, physicalCoeff ≈ 51890.2017).
    let sim = ClampingScrollSimulation::new(100.0, 1000.0);
    assert!(
        (sim.duration() - 0.458_231).abs() < 0.001,
        "{}",
        sim.duration()
    );
    assert!(
        (sim.distance() - 194.314).abs() < 0.05,
        "{}",
        sim.distance()
    );
    assert!((sim.position_at(0.0) - 100.0).abs() < 1e-4);
    assert!(
        (sim.position_at(0.1) - 185.581).abs() < 0.05,
        "x(0.1) = {}",
        sim.position_at(0.1)
    );
    assert!((sim.velocity_at(0.0) - 1000.0).abs() < 1e-3);
    assert!(
        (sim.velocity_at(sim.duration() / 2.0) - 390.068).abs() < 0.5,
        "dx(D/2) = {}",
        sim.velocity_at(sim.duration() / 2.0)
    );
    assert!(sim.is_done_at(sim.duration()));
    assert!(!sim.is_done_at(0.1));
    assert!(
        (sim.position_at(5.0) - 294.314).abs() < 0.05,
        "position clamps at duration, got {}",
        sim.position_at(5.0)
    );
    assert_eq!(sim.velocity_at(5.0), 0.0);

    let slower = ClampingScrollSimulation::new(0.0, 500.0);
    assert!((slower.duration() - 0.275_071).abs() < 0.001);
    assert!((slower.distance() - 58.322).abs() < 0.02);

    let backward = ClampingScrollSimulation::new(0.0, -1000.0);
    assert!((backward.distance() + 194.314).abs() < 0.05);
    assert!((backward.position_at(5.0) + 194.314).abs() < 0.05);
    assert_eq!(backward.dx(0.0), -1000.0);

    let rest = ClampingScrollSimulation::new(42.0, 0.0);
    assert_eq!(rest.duration(), 0.0);
    assert_eq!(rest.position_at(1.0), 42.0);
}

#[test]
fn scroll_spring_simulation_matches_flutter_default_and_fast_springs() {
    let default = ScrollSpringDescription::DEFAULT;
    assert!((default.mass - 0.5).abs() < 1e-6);
    assert!((default.stiffness - 100.0).abs() < 1e-6);
    assert!((default.damping - 15.556_349).abs() < 1e-4);
    assert!((default.damping_ratio() - 1.1).abs() < 1e-3);

    let fast = ScrollSpringDescription::FAST;
    assert!((fast.mass - 0.3).abs() < 1e-6);
    assert!((fast.stiffness - 75.0).abs() < 1e-6);
    assert!((fast.damping - 12.332_883).abs() < 1e-4);
    assert!((fast.damping_ratio() - 1.3).abs() < 1e-3);
    assert_eq!(
        ScrollSpringDescription::for_deceleration_rate(ScrollDecelerationRate::Normal),
        default
    );
    assert_eq!(
        ScrollSpringDescription::for_deceleration_rate(ScrollDecelerationRate::Fast),
        fast
    );
    assert_eq!(
        ScrollPhysics::Bouncing.spring_description(ScrollDecelerationRate::Fast),
        fast
    );
    assert_eq!(
        ScrollPhysics::Clamping.spring_description(ScrollDecelerationRate::Fast),
        default
    );

    // Overdamped return from 50 px past the edge (values from Flutter's
    // analytic _OverdampedSolution for m=0.5, k=100, c≈15.5563).
    let sim = ScrollSpringSimulation::new(default, 150.0, 100.0, 0.0);
    assert!(
        (sim.position_at(0.1) - 130.437).abs() < 0.05,
        "x(0.1) = {}",
        sim.position_at(0.1)
    );
    assert!(
        (sim.velocity_at(0.2) + 116.21).abs() < 0.5,
        "dx(0.2) = {}",
        sim.velocity_at(0.2)
    );
    assert!(sim.is_done_at(0.6));
    assert_eq!(sim.position_at(0.6), 100.0, "done springs snap to the end");
    // Flutter's ScrollSpringSimulation snaps only x at isDone; the
    // inherited dx stays raw (`physics/spring_simulation.dart:270-280`):
    // at 0.6 s the analytic velocity is ≈ -3.32 px/s (below the 20 px/s
    // tolerance, but not zero).
    let raw_velocity = sim.velocity_at(0.6);
    assert!(
        (raw_velocity + 3.32).abs() < 0.5,
        "raw dx(0.6) = {raw_velocity}"
    );
    assert!(
        raw_velocity.abs() < 20.0,
        "done means below tolerance velocity"
    );
    assert!((sim.x(0.0) - 150.0).abs() < 1e-3, "x(0) = {}", sim.x(0.0));
    assert!(sim.dx(0.0).abs() < 1e-3, "dx(0) = {}", sim.dx(0.0));

    // An outward initial velocity carries the spring further out first,
    // then it returns — the spring is not a monotonic decay.
    let outward = ScrollSpringSimulation::new(default, 120.0, 100.0, 300.0);
    assert!(
        (outward.position_at(0.05) - 123.96).abs() < 0.1,
        "x(0.05) = {}",
        outward.position_at(0.05)
    );
    assert!(outward.position_at(0.05) > 120.0);
    assert!(
        (outward.position_at(0.3) - 103.71).abs() < 0.1,
        "x(0.3) = {}",
        outward.position_at(0.3)
    );

    // Fast spring (m=0.3, k=75, ratio=1.3) settles on its own trajectory.
    let fast_sim = ScrollSpringSimulation::new(fast, 150.0, 100.0, 0.0);
    assert!(
        (fast_sim.position_at(0.1) - 130.04).abs() < 0.05,
        "fast x(0.1) = {}",
        fast_sim.position_at(0.1)
    );

    // An underdamped spring crosses its end position and oscillates.
    let bouncy = ScrollSpringDescription::with_damping_ratio(1.0, 100.0, 0.3);
    let under = ScrollSpringSimulation::new(bouncy, 10.0, 0.0, 0.0);
    let crossed = (0..=300).any(|i| under.position_at(i as f32 * 0.01) < -0.5);
    assert!(crossed, "underdamped spring must overshoot past the end");
    assert!(under.is_done_at(3.0));
}

#[test]
fn bouncing_scroll_simulation_transfers_from_friction_to_spring() {
    // FrictionSimulation(0.135) from 80 at 1000 px/s would end at ~579 px,
    // crossing the 100 px extent at t≈0.02041 s with dx≈959.95 px/s; the
    // default spring then owns the trajectory.
    let sim =
        BouncingScrollSimulation::new(80.0, 1000.0, 0.0, 100.0, ScrollSpringDescription::DEFAULT);
    assert!((sim.position_at(0.0) - 80.0).abs() < 1e-4);
    assert!(
        (sim.position_at(0.01) - 89.901).abs() < 0.05,
        "friction branch x(0.01) = {}",
        sim.position_at(0.01)
    );
    assert!(
        (sim.position_at(0.03) - 107.934).abs() < 0.15,
        "spring branch x(0.03) = {}",
        sim.position_at(0.03)
    );
    assert!(
        (sim.position_at(0.05) - 118.036).abs() < 0.15,
        "spring branch x(0.05) = {}",
        sim.position_at(0.05)
    );
    assert!(
        (sim.velocity_at(0.05) - 336.43).abs() < 3.0,
        "spring branch dx(0.05) = {}",
        sim.velocity_at(0.05)
    );
    assert!(sim.is_done_at(2.0));
    assert_eq!(sim.position_at(2.0), 100.0);

    // Started in overscroll at rest: a pure spring return to the edge.
    let overscrolled =
        BouncingScrollSimulation::new(150.0, 0.0, 0.0, 100.0, ScrollSpringDescription::DEFAULT);
    assert!(
        (overscrolled.position_at(0.1) - 130.437).abs() < 0.05,
        "x(0.1) = {}",
        overscrolled.position_at(0.1)
    );

    // The fast deceleration rate wires its spring + constant deceleration.
    let fast = BouncingScrollSimulation::for_deceleration_rate(
        0.0,
        100.0,
        0.0,
        100.0,
        ScrollDecelerationRate::Fast,
    );
    assert_eq!(fast.spring, ScrollSpringDescription::FAST);
    assert!((fast.constant_deceleration - 1400.0).abs() < 1e-3);
}

#[test]
fn clamping_advance_momentum_lands_on_the_spline_trajectory() {
    // Re-anchoring the clamping simulation every frame lands on the exact
    // one-shot trajectory (Flutter made the simulation ballistic for this).
    let mut state = ScrollViewState::default();
    state.set_extents(Vec2::new(0.0, 200.0), Vec2::new(0.0, 5_000.0));
    state.scroll_velocity = Vec2::new(0.0, 1000.0);

    let _ = state.advance_momentum(0.1, false);
    assert!(
        (state.offset.y - 85.581).abs() < 0.1,
        "step 1 offset {}, expected ~85.58 (one-shot x(0.1))",
        state.offset.y
    );
    assert!(
        (state.scroll_velocity.y - 715.78).abs() < 1.0,
        "step 1 velocity {}",
        state.scroll_velocity.y
    );

    let _ = state.advance_momentum(0.1, false);
    assert!(
        (state.offset.y - 144.064).abs() < 0.2,
        "step 2 offset {} (one-shot x(0.2))",
        state.offset.y
    );

    // Remaining steps settle exactly on the spline's total distance.
    for _ in 0..10 {
        let _ = state.advance_momentum(0.1, false);
    }
    assert!(
        (state.offset.y - 194.314).abs() < 0.1,
        "settled at the spline distance, got {}",
        state.offset.y
    );
    assert_eq!(state.scroll_velocity, Vec2::ZERO);
}

#[test]
fn bouncing_advance_momentum_returns_overscroll_by_spring() {
    let mut state = ScrollViewState::default();
    state.physics = ScrollPhysics::Bouncing;
    state.set_extents(Vec2::new(0.0, 200.0), Vec2::new(0.0, 300.0));
    // 50 px past the trailing edge (max offset 100), released at rest.
    state.offset = Vec2::new(0.0, 150.0);

    let mut last = state.offset.y;
    for _ in 0..14 {
        let _ = state.advance_momentum(0.1, false);
        assert!(
            state.offset.y <= last + 1e-4,
            "the spring return is monotonic, {} -> {}",
            last,
            state.offset.y
        );
        last = state.offset.y;
    }
    assert!(
        (state.offset.y - 100.0).abs() < 0.01,
        "settled exactly on the edge, got {}",
        state.offset.y
    );
    assert_eq!(state.scroll_velocity, Vec2::ZERO);

    // The first step follows Flutter's stationary-release rubber-band
    // spring (exponential decay, half-life 70 ms), not the default spring:
    // 50 px of overscroll reads back to 100 + 50*e^(-ln2/0.07*0.1) ≈ 118.57
    // after 100 ms (the default spring would read ~130.44).
    let mut stepped = ScrollViewState::default();
    stepped.physics = ScrollPhysics::Bouncing;
    stepped.set_extents(Vec2::new(0.0, 200.0), Vec2::new(0.0, 300.0));
    stepped.offset = Vec2::new(0.0, 150.0);
    let _ = stepped.advance_momentum(0.1, false);
    assert!(
        (stepped.offset.y - 118.575).abs() < 0.1,
        "first rubber-band step {}, expected ~118.57",
        stepped.offset.y
    );
    assert!(
        (stepped.scroll_velocity.y + 183.93).abs() < 1.0,
        "rubber-band velocity at 100 ms {}, expected ~-183.93 (-lambda * 18.575)",
        stepped.scroll_velocity.y
    );
}

#[test]
fn apply_user_offset_resists_overscroll_when_bouncing_and_clamps_when_clamping() {
    // Flutter `BouncingScrollPhysics.applyPhysicsToUserOffset`: at 20 px of
    // overscroll in a 400 px viewport, gamma = (1 - 20/400)^2 * 0.52 =
    // 0.4693, and a further 10 px drag moves only 10 * 0.4693 = 4.693 px.
    let mut state = ScrollViewState::default();
    state.physics = ScrollPhysics::Bouncing;
    state.set_extents(Vec2::new(400.0, 400.0), Vec2::new(400.0, 500.0));
    state.offset = Vec2::new(0.0, 120.0); // 20 px past the 100 px maximum.

    let tensioned = state.apply_user_offset(Vec2::new(0.0, 10.0));
    assert!(
        (tensioned.consumed.y - 4.693).abs() < 0.01,
        "tensioning applies gamma-scaled delta, got {}",
        tensioned.consumed.y
    );
    assert!(
        (state.offset.y - 124.693).abs() < 0.01,
        "bouncing permits the out-of-range position, got {}",
        state.offset.y
    );
    assert_eq!(tensioned.overscroll, Vec2::ZERO);

    // Easing back in is resisted less: overscrollPast = 24.693, fraction =
    // (24.693 - 10)/400, gamma = 0.4825, applied = 4.825.
    let easing = state.apply_user_offset(Vec2::new(0.0, -10.0));
    assert!(
        (easing.consumed.y + 4.825).abs() < 0.01,
        "easing back applies 4.825 px, got {}",
        easing.consumed.y
    );

    // Clamping: the same drag at the edge is rejected wholesale and the
    // excess is reported as overscroll.
    let mut clamped = ScrollViewState::default();
    clamped.set_extents(Vec2::new(400.0, 400.0), Vec2::new(400.0, 500.0));
    clamped.offset = Vec2::new(0.0, 100.0);
    let rejected = clamped.apply_user_offset(Vec2::new(0.0, 50.0));
    assert_eq!(rejected.consumed, Vec2::ZERO);
    assert_eq!(rejected.overscroll.y, 50.0);
    assert_eq!(clamped.offset.y, 100.0);

    // In-range drags pass through unchanged on both policies.
    let mut free = ScrollViewState::default();
    free.physics = ScrollPhysics::Bouncing;
    free.set_extents(Vec2::new(400.0, 400.0), Vec2::new(400.0, 500.0));
    free.offset = Vec2::new(0.0, 40.0);
    let passed = free.apply_user_offset(Vec2::new(0.0, 10.0));
    assert_eq!(passed.consumed.y, 10.0);
    assert_eq!(free.offset.y, 50.0);
}

#[test]
fn leading_overscroll_reports_absolute_past_start_excess() {
    // Bouncing: the offset itself sits past the leading edge, so the
    // accessor reports that absolute excess (signed like
    // `ScrollDelta.overscroll`); this is the extent a bound
    // pull-to-refresh control feeds its pull state.
    let mut bouncing = ScrollViewState::default();
    bouncing.physics = ScrollPhysics::Bouncing;
    bouncing.set_extents(Vec2::new(400.0, 400.0), Vec2::new(400.0, 500.0));
    assert_eq!(bouncing.leading_overscroll(), Vec2::ZERO);
    bouncing.offset = Vec2::new(0.0, -37.5);
    assert_eq!(bouncing.leading_overscroll(), Vec2::new(0.0, -37.5));
    // Past the trailing edge is not leading overscroll.
    bouncing.offset = Vec2::new(0.0, 137.5);
    assert_eq!(bouncing.leading_overscroll(), Vec2::ZERO);

    // Clamping: the offset never leaves the legal range, so the leading
    // overscroll stays zero (the rejected excess travels through the
    // Overscroll notification instead).
    let mut clamped = ScrollViewState::default();
    clamped.set_extents(Vec2::new(400.0, 400.0), Vec2::new(400.0, 500.0));
    let _rejected = clamped.apply_user_offset(Vec2::new(0.0, -80.0));
    assert_eq!(clamped.offset.y, 0.0);
    assert_eq!(clamped.leading_overscroll(), Vec2::ZERO);

    // Unmeasured axes report zero even with a preserved initial offset
    // (S-30): no extents, no overscroll claim.
    let mut unmeasured = ScrollViewState::default();
    unmeasured.physics = ScrollPhysics::Bouncing;
    unmeasured.offset = Vec2::new(0.0, -12.0);
    assert_eq!(unmeasured.leading_overscroll(), Vec2::ZERO);
}

#[test]
fn pointer_velocity_estimate_matches_flutter_tracker() {
    // Linear ramp at -1000 px/s: the quadratic LSQ fit is exact.
    let linear: Vec<(f32, Vec2)> = (0..10)
        .map(|i| {
            let t = i as f32 * 0.01;
            (t, Vec2::new(0.0, -1000.0 * t))
        })
        .collect();
    let v = estimate_pointer_velocity(&linear, 0.09);
    assert!(
        (v.y + 1000.0).abs() < 1.0,
        "linear ramp estimates -1000 px/s, got {}",
        v.y
    );

    // Accelerating pointer, y = 5000 t^2: velocity at the newest sample
    // (t = 0.09) is 2 * 5000 * 0.09 = 900 px/s (the degree-2 fit's slope).
    let quadratic: Vec<(f32, Vec2)> = (0..10)
        .map(|i| {
            let t = i as f32 * 0.01;
            (t, Vec2::new(0.0, 5000.0 * t * t))
        })
        .collect();
    let v = estimate_pointer_velocity(&quadratic, 0.09);
    assert!(
        (v.y - 900.0).abs() < 2.0,
        "quadratic ramp estimates 900 px/s at the newest sample, got {}",
        v.y
    );

    // Pointer assumed stopped: newest sample older than 40 ms -> zero.
    assert_eq!(estimate_pointer_velocity(&linear, 0.20), Vec2::ZERO);

    // Fewer than the minimum 3 samples -> zero.
    assert_eq!(estimate_pointer_velocity(&linear[..2], 0.01), Vec2::ZERO);

    // A >40 ms gap breaks the window: only the recent run counts, and its
    // slope is still -1000 px/s.
    let mut gapped: Vec<(f32, Vec2)> = (0..5)
        .map(|i| {
            let t = i as f32 * 0.01;
            (t, Vec2::new(0.0, -1000.0 * t))
        })
        .collect();
    gapped.extend((0..3).map(|i| {
        let t = 0.20 + i as f32 * 0.01;
        (t, Vec2::new(0.0, -1000.0 * t))
    }));
    let v = estimate_pointer_velocity(&gapped, 0.22);
    assert!(
        (v.y + 1000.0).abs() < 1.0,
        "post-gap window still estimates -1000 px/s, got {}",
        v.y
    );
}

#[test]
fn physics_fling_gates_match_flutter() {
    // minFlingVelocity: 50 px/s base, 100 px/s bouncing
    // (`widgets/scroll_physics.dart:492,905`).
    assert_eq!(ScrollPhysics::Clamping.min_fling_velocity(), 50.0);
    assert_eq!(ScrollPhysics::Bouncing.min_fling_velocity(), 100.0);
    assert_eq!(ScrollPhysics::NeverScrollable.min_fling_velocity(), 50.0);

    // maxFlingVelocity: 8000 px/s, except bouncing-fast at 64000 px/s
    // (`widgets/scroll_physics.dart:932-935`).
    assert_eq!(
        ScrollPhysics::Clamping.max_fling_velocity(ScrollDecelerationRate::Normal),
        8_000.0
    );
    assert_eq!(
        ScrollPhysics::Bouncing.max_fling_velocity(ScrollDecelerationRate::Normal),
        8_000.0
    );
    assert_eq!(
        ScrollPhysics::Bouncing.max_fling_velocity(ScrollDecelerationRate::Fast),
        64_000.0
    );

    // carriedMomentum: bouncing only, sign * min(0.000816 * |v|^1.967, 40000).
    assert!(
        (ScrollPhysics::Bouncing.carried_momentum(1000.0) - 649.666).abs() < 0.01,
        "carried(1000) = {}",
        ScrollPhysics::Bouncing.carried_momentum(1000.0)
    );
    assert!((ScrollPhysics::Bouncing.carried_momentum(-1000.0) + 649.666).abs() < 0.01);
    assert_eq!(ScrollPhysics::Clamping.carried_momentum(1000.0), 0.0);
    assert_eq!(ScrollPhysics::Bouncing.carried_momentum(0.0), 0.0);
}

#[test]
fn stationary_bouncing_overscroll_settles_through_sync_without_velocity() {
    // A bouncing view released stationary past its edge has zero velocity
    // but Flutter still runs `goBallistic(0)` — the rubber-band spring.
    // The sync pass must advance that settle even with no momentum seeded:
    // 50 px of overscroll decays past the edge to the 100 px maximum.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 300.0))
            .physics(ScrollPhysics::Bouncing)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .offset = Vec2::new(0.0, 150.0);

    // One 100 ms step on the rubber trajectory: 100 + 50*e^(-9.9021*0.1).
    tick(&mut app, 0.1);
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.offset.y - 118.575).abs() < 0.1,
        "first settle step {}, expected ~118.57",
        state.offset.y
    );

    for _ in 0..10 {
        tick(&mut app, 0.1);
    }
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.offset.y - 100.0).abs() < 0.01,
        "settles exactly on the edge, got {}",
        state.offset.y
    );
    assert_eq!(state.scroll_velocity, Vec2::ZERO);
}

#[test]
fn always_scrollable_and_per_axis_should_accept_user_offset() {
    // Per-axis predicate: a perpendicular offset/range must not count.
    let mut vertical = ScrollViewState::default();
    vertical.set_extents(Vec2::new(0.0, 100.0), Vec2::new(0.0, 100.0));
    vertical.offset = Vec2::new(50.0, 0.0);
    assert!(
        !vertical.should_accept_user_offset(),
        "vertical view answers from Y metrics only"
    );
    vertical.always_scrollable = true;
    assert!(vertical.should_accept_user_offset());
    vertical.always_scrollable = false;
    vertical.offset = Vec2::new(0.0, 10.0);
    assert!(
        vertical.should_accept_user_offset(),
        "non-zero axis offset accepts"
    );

    let mut horizontal = ScrollViewState::default();
    horizontal.axis = ScrollAxis::Horizontal;
    horizontal.set_extents(Vec2::new(100.0, 0.0), Vec2::new(100.0, 0.0));
    horizontal.offset = Vec2::new(0.0, 50.0);
    assert!(
        !horizontal.should_accept_user_offset(),
        "horizontal view answers from X metrics only"
    );

    // Integration: a measured fits-content view rejects the drag…
    let mut app = scroll_test_app();
    let fits = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 200.0),
        false,
    );
    trigger_drag_start(&mut app, fits);
    trigger_drag(&mut app, fits, Vec2::new(0.0, -90.0), Vec2::new(0.0, -90.0));
    app.update();
    assert!(
        !tracker(&app, fits).is_active(),
        "fits-content drag does not hijack the gesture"
    );
    assert_eq!(
        app.world()
            .entity(fits)
            .get::<ScrollViewState>()
            .unwrap()
            .offset,
        Vec2::ZERO
    );

    // …unless always_scrollable is set.
    let always = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 200.0))
            .always_scrollable(true)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    assert!(
        app.world()
            .entity(always)
            .get::<ScrollViewState>()
            .unwrap()
            .always_scrollable
    );
    trigger_drag_start(&mut app, always);
    trigger_drag(
        &mut app,
        always,
        Vec2::new(0.0, -90.0),
        Vec2::new(0.0, -90.0),
    );
    app.update();
    let held = tracker(&app, always);
    assert!(
        held.is_active() && held.is_scrolling(),
        "always-scrollable drag tracks"
    );
    trigger_drag_end(&mut app, always, Vec2::new(0.0, -90.0));
}

#[test]
fn reduced_motion_bouncing_overscroll_snaps_back_on_release() {
    // Unit level: the reduced-motion step snaps straight into range.
    let mut unit = ScrollViewState::default();
    unit.physics = ScrollPhysics::Bouncing;
    unit.set_extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 300.0));
    unit.offset = Vec2::new(0.0, 150.0);
    unit.scroll_velocity = Vec2::new(0.0, 300.0);
    let delta = unit.advance_momentum(0.1, true);
    assert_eq!(unit.offset.y, 100.0);
    assert_eq!(unit.scroll_velocity, Vec2::ZERO);
    assert_eq!(delta.y, -50.0);

    // Integration: held overscroll stays put under reduced motion, then
    // snaps to the edge on release instead of sticking out of range.
    let mut app = scroll_test_app();
    app.insert_resource(UiMotionConfig::new(true));
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 300.0))
            .physics(ScrollPhysics::Bouncing)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .offset = Vec2::new(0.0, 150.0);

    trigger_press_with(&mut app, root, drag_pointer());
    tick(&mut app, 0.1);
    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .offset
            .y,
        150.0,
        "held overscroll does not snap while the press is down"
    );
    trigger_drag_start(&mut app, root);
    trigger_drag_end(&mut app, root, Vec2::new(0.0, -10.0));
    tick(&mut app, 0.1);
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(
        state.offset.y, 100.0,
        "reduced motion snaps the overscroll to the edge on release"
    );
    assert_eq!(state.scroll_velocity, Vec2::ZERO);
    trigger_release_with(&mut app, root, drag_pointer());
}

#[test]
fn spring_description_with_duration_and_bounce_matches_flutter() {
    // Flutter `SpringDescription.withDurationAndBounce`
    // (`physics/spring_simulation.dart:70-82`): mass 1, stiffness
    // 4π²/duration², damping ratio 1-bounce (bounce > 0).
    let spring = ScrollSpringDescription::with_duration_and_bounce(0.3, 0.3);
    assert!((spring.mass - 1.0).abs() < 1e-6);
    assert!(
        (spring.stiffness - 438.649).abs() < 0.01,
        "stiffness {}",
        spring.stiffness
    );
    assert!(
        (spring.damping - 29.322).abs() < 0.01,
        "damping {}",
        spring.damping
    );
    assert!((spring.damping_ratio() - 0.7).abs() < 1e-3);
    // The getters invert the factory (`:133-154`).
    assert!((spring.duration_secs() - 0.3).abs() < 1e-3);
    assert!((spring.bounce() - 0.3).abs() < 1e-3);
    assert_eq!(spring.spring_type(), SpringType::UnderDamped);

    // bounce = 0 is critically damped (ratio 1/(0+1) = 1).
    let critical = ScrollSpringDescription::with_duration_and_bounce(0.5, 0.0);
    assert!((critical.stiffness - 157.914).abs() < 0.01);
    assert!((critical.damping_ratio() - 1.0).abs() < 1e-6);
    assert_eq!(critical.spring_type(), SpringType::CriticallyDamped);
    assert!((critical.bounce()).abs() < 1e-6);

    // Negative bounce overdamps via ratio 1/(bounce+1) = 2.
    let overdamped = ScrollSpringDescription::with_duration_and_bounce(0.5, -0.5);
    assert!((overdamped.damping_ratio() - 2.0).abs() < 1e-6);
    assert_eq!(overdamped.spring_type(), SpringType::OverDamped);
    assert!((overdamped.bounce() + 0.5).abs() < 1e-6);

    // bounce = 1 is undamped: zero damping, bounce getter returns 1.
    let undamped = ScrollSpringDescription::with_duration_and_bounce(0.5, 1.0);
    assert_eq!(undamped.damping, 0.0);
    assert_eq!(undamped.spring_type(), SpringType::UnderDamped);
    assert!((undamped.bounce() - 1.0).abs() < 1e-6);

    // Invalid durations fall back to Flutter's 500 ms default.
    let fallback = ScrollSpringDescription::with_duration_and_bounce(0.0, 0.0);
    assert!((fallback.duration_secs() - 0.5).abs() < 1e-6);
    let nan_fallback = ScrollSpringDescription::with_duration_and_bounce(f32::NAN, f32::NAN);
    assert!((nan_fallback.duration_secs() - 0.5).abs() < 1e-6);
    assert_eq!(nan_fallback.spring_type(), SpringType::CriticallyDamped);

    // Existing springs classify by their discriminant sign.
    assert_eq!(
        ScrollSpringDescription::DEFAULT.spring_type(),
        SpringType::OverDamped
    );
    assert_eq!(
        ScrollSpringDescription::FAST.spring_type(),
        SpringType::OverDamped
    );
    assert_eq!(
        ScrollSpringDescription::with_damping_ratio(1.0, 100.0, 1.0).spring_type(),
        SpringType::CriticallyDamped
    );
    assert_eq!(
        ScrollSpringDescription::with_damping_ratio(1.0, 100.0, 0.3).spring_type(),
        SpringType::UnderDamped
    );
    let sim = ScrollSpringSimulation::new(ScrollSpringDescription::DEFAULT, 150.0, 100.0, 0.0);
    assert_eq!(sim.spring_type(), SpringType::OverDamped);
}

#[test]
fn tolerance_for_dpr_matches_flutter_tolerance_for() {
    // `ScrollPhysics.toleranceFor` (`widgets/scroll_physics.dart:462-468`):
    // distance 1/dpr, velocity 1/(0.050*dpr).
    let at_one = Tolerance::for_dpr(1.0);
    assert!((at_one.distance - 1.0).abs() < 1e-6);
    assert!((at_one.velocity - 20.0).abs() < 1e-6);
    let at_two = Tolerance::for_dpr(2.0);
    assert!((at_two.distance - 0.5).abs() < 1e-6);
    assert!((at_two.velocity - 10.0).abs() < 1e-6);
    // Invalid DPRs fall back to 1.0.
    for dpr in [0.0, -2.0, f32::NAN, f32::INFINITY] {
        assert_eq!(Tolerance::for_dpr(dpr), at_one, "dpr {dpr}");
    }
    // Flutter's `Tolerance.defaultTolerance` is ±0.001 (`physics/tolerance.dart:20-23`).
    assert!((Tolerance::DEFAULT.distance - 1e-3).abs() < 1e-9);
    assert_eq!(Tolerance::default(), Tolerance::DEFAULT);
    assert!(Tolerance::DEFAULT.is_within(0.0005, -0.0005));
    assert!(!Tolerance::DEFAULT.is_within(0.002, 0.0));

    // The tolerance-parameterized spring checks snap the position under
    // a loose tolerance while the velocity stays raw.
    let sim = ScrollSpringSimulation::new(ScrollSpringDescription::DEFAULT, 150.0, 100.0, 0.0);
    let loose = Tolerance::new(40.0, 1_000.0);
    assert!(sim.is_done_at_with_tolerance(0.1, loose));
    assert_eq!(sim.position_at_with_tolerance(0.1, loose), 100.0);
    assert!(
        !sim.is_done_at(0.1),
        "default DPR-1 tolerance is not met yet"
    );
    assert!(
        (sim.position_at(0.1) - 130.437).abs() < 0.05,
        "unsnapped position {}",
        sim.position_at(0.1)
    );
    assert!(
        sim.velocity_at(0.1).abs() > 100.0,
        "velocity stays raw even when a loose tolerance reports done, got {}",
        sim.velocity_at(0.1)
    );
}

#[test]
fn friction_simulation_matches_flutter_formulas() {
    // Flutter `FrictionSimulation(0.135, 80, 1000)`
    // (`physics/friction_simulation.dart:40-58,118-134`).
    let sim = FrictionSimulation::new(0.135, 80.0, 1_000.0);
    assert!((sim.position_at(0.0) - 80.0).abs() < 1e-4);
    assert!((sim.velocity_at(0.0) - 1_000.0).abs() < 1e-3);
    assert!(
        (sim.position_at(0.01) - 89.901).abs() < 0.05,
        "x(0.01) = {}",
        sim.position_at(0.01)
    );
    // finalX = x0 - v0/log(drag) = 80 - 1000/ln(0.135) ≈ 579.38 (`:137-139`).
    assert!(
        (sim.final_x() - 579.38).abs() < 0.05,
        "finalX {}",
        sim.final_x()
    );
    assert_eq!(sim.final_time(), f32::INFINITY);
    // timeAtX (`:147-155`): the start is reached at 0, the 100 px extent
    // at t≈0.02041 (the crossing the bouncing test pins), points behind
    // the start or past finalX are unreachable.
    assert_eq!(sim.time_at_x(80.0), 0.0);
    assert!(
        (sim.time_at_x(100.0) - 0.020_41).abs() < 0.001,
        "timeAtX(100) = {}",
        sim.time_at_x(100.0)
    );
    assert_eq!(sim.time_at_x(0.0), f32::INFINITY);
    assert_eq!(sim.time_at_x(1_000.0), f32::INFINITY);
    assert!(
        (sim.position_at(sim.time_at_x(100.0)) - 100.0).abs() < 0.05,
        "round trip through timeAtX"
    );
    // Default tolerance velocity is 0.001: done once 1000*0.135^t < 0.001.
    assert!(!sim.is_done_at(5.0));
    assert!(sim.is_done_at(10.0));

    // With constant deceleration the final time is Newton's solution of
    // dx(t) = 0 (1000*0.135^t = 1400t at t≈0.351), and past it the
    // position pins to finalX with zero velocity (`:51-57,119-134`).
    let decel = FrictionSimulation::with_constant_deceleration(0.135, 0.0, 1_000.0, 1_400.0);
    assert!(
        (0.3..0.4).contains(&decel.final_time()),
        "final_time {}",
        decel.final_time()
    );
    assert_eq!(decel.position_at(10.0), decel.final_x());
    assert_eq!(decel.velocity_at(10.0), 0.0);
    assert!(decel.is_done_at(10.0));

    // `through` (`:71-86,107-115`): drag solves to exp(-10) here, so
    // finalX = 0 - 1000/-10 = 99-ish travel target, and the tolerance
    // velocity is the end velocity 10.
    let through = FrictionSimulation::through(0.0, 99.0, 1_000.0, 10.0);
    assert!(
        (through.drag - (-10.0f32).exp()).abs() < 1e-7,
        "drag {}",
        through.drag
    );
    assert!((through.tolerance.velocity - 10.0).abs() < 1e-6);
    assert!((through.final_x() - 100.0).abs() < 0.01);
    assert!(!through.is_done_at(0.4));
    assert!(through.is_done_at(0.5), "1000*e^-5 ≈ 6.7 < 10");

    // Invalid drags are inert instead of NaN-poisoned.
    let inert = FrictionSimulation::new(1.0, 42.0, 1_000.0);
    assert_eq!(inert.position_at(1.0), 42.0);
    assert_eq!(inert.velocity_at(1.0), 0.0);
}

#[test]
fn gravity_clamped_and_bounded_simulations_match_flutter() {
    // `GravitySimulation` (`physics/gravity_simulation.dart:84-90`):
    // x(t) = 0.5*a*t² from rest.
    let gravity = GravitySimulation::new(10.0, 0.0, 300.0, 0.0);
    assert!((gravity.position_at(2.0) - 20.0).abs() < 1e-4);
    assert!((gravity.velocity_at(2.0) - 20.0).abs() < 1e-4);
    assert!(!gravity.is_done_at(7.0), "x(7) = 245 < 300");
    assert!(gravity.is_done_at(8.0), "x(8) = 320 >= 300");

    // `ClampedSimulation` (`physics/clamped_simulation.dart:59-65`):
    // outputs clamp, isDone forwards unaffected.
    let clamped = ClampedSimulation::with_limits(gravity, f32::NEG_INFINITY, 100.0, -50.0, 50.0);
    assert!((clamped.position_at(2.0) - 20.0).abs() < 1e-4);
    assert_eq!(clamped.position_at(8.0), 100.0);
    assert_eq!(clamped.velocity_at(8.0), 50.0);
    assert!(
        clamped.is_done_at(8.0),
        "done forwards from the gravity sim"
    );
    let unbounded = ClampedSimulation::new(gravity);
    assert!((unbounded.position_at(8.0) - 320.0).abs() < 1e-3);
    let x_only = ClampedSimulation::new(gravity).with_x_range(0.0, 100.0);
    assert_eq!(x_only.position_at(8.0), 100.0);
    assert!((x_only.velocity_at(8.0) - 80.0).abs() < 1e-3);
    // The trait view agrees with the inherent API.
    let as_trait: &dyn Simulation = &clamped;
    assert_eq!(as_trait.position_at(8.0), 100.0);
    assert!(as_trait.is_done_at(8.0));

    // `BoundedFrictionSimulation` (`physics/friction_simulation.dart:187-196`):
    // position clamped, velocity unbounded, done at the bound.
    let bounded = BoundedFrictionSimulation::with_drag(0.135, 80.0, 1_000.0, 0.0, 100.0);
    assert!(
        (bounded.position_at(0.01) - 89.901).abs() < 0.05,
        "in-range position {}",
        bounded.position_at(0.01)
    );
    assert_eq!(bounded.position_at(1.0), 100.0);
    assert!(
        (bounded.velocity_at(1.0) - 135.0).abs() < 0.5,
        "unbounded velocity {}",
        bounded.velocity_at(1.0)
    );
    assert!(bounded.is_done_at(1.0), "clamped onto the max bound");
}

#[test]
fn bouncing_fling_exactly_at_extent_transfers_to_spring_immediately() {
    // A-09: `FrictionSimulation.timeAtX` returns 0.0 for the start
    // position (`physics/friction_simulation.dart:148-150`), so a fling
    // starting exactly on the trailing extent transfers into the spring
    // at t=0 with the full (capped) friction velocity instead of never
    // transferring. Default spring from 100 towards 100 at 1000 px/s
    // reads ≈122.6 at 100 ms; the friction branch would read ≈163.
    let sim =
        BouncingScrollSimulation::new(100.0, 1_000.0, 0.0, 100.0, ScrollSpringDescription::DEFAULT);
    let position = sim.position_at(0.1);
    assert!(
        (position - 122.6).abs() < 1.0,
        "spring-branch x(0.1) = {position}"
    );
    assert!(position > 100.0 && position < 140.0);

    // Leading edge mirrors the trailing one (S-03): the spring starts
    // at 0 with velocity -1000, so 100 ms in it sits at the mirrored
    // relative displacement of ~-22.6 px (the friction branch would
    // read ≈-63 px).
    let leading =
        BouncingScrollSimulation::new(0.0, -1_000.0, 0.0, 100.0, ScrollSpringDescription::DEFAULT);
    let position = leading.position_at(0.1);
    assert!(
        (position + 22.6).abs() < 1.0,
        "leading spring-branch x(0.1) = {position}"
    );
    assert!(position < 0.0 && position > -140.0);
}

// ---------------------------------------------------------------------------
// found-scroll-sliver WP-1: rubber decision, substepping, extents (S-06/15/26/30)
// ---------------------------------------------------------------------------

#[test]
fn inward_fling_from_overscroll_uses_normal_spring_not_rubber_band() {
    // S-15: the rubber-band decision is taken once from the seeded
    // velocity. A genuine inward fling (500 px/s at 100 px of
    // overscroll) is not stationary, so Flutter keeps the normal
    // spring (`widgets/scroll_physics.dart:882-884`) — the old
    // per-frame heuristic misclassified it as rubber-band.
    let mut state = ScrollViewState::default();
    state.physics = ScrollPhysics::Bouncing;
    state.set_extents(Vec2::new(0.0, 200.0), Vec2::new(0.0, 300.0));
    state.offset = Vec2::new(0.0, 200.0); // 100 px past the 100 px edge.
    state.scroll_velocity = Vec2::new(0.0, -500.0);

    let normal =
        ScrollSpringSimulation::new(ScrollSpringDescription::DEFAULT, 200.0, 100.0, -500.0);
    let _ = state.advance_momentum(0.1, false);
    assert!(
        (state.offset.y - normal.position_at(0.1)).abs() < 0.05,
        "first step {} follows the normal spring {}",
        state.offset.y,
        normal.position_at(0.1)
    );
    let rubber =
        ScrollSpringSimulation::new(ScrollSpringDescription::RUBBER_BAND, 200.0, 100.0, -500.0);
    assert!(
        (state.offset.y - rubber.position_at(0.1)).abs() > 5.0,
        "must not follow the rubber-band spring"
    );

    // The decision sticks for the whole settle: re-anchoring the normal
    // spring lands on the one-shot trajectory at 0.2 s.
    let _ = state.advance_momentum(0.1, false);
    assert!(
        (state.offset.y - normal.position_at(0.2)).abs() < 0.1,
        "second step {} vs one-shot {}",
        state.offset.y,
        normal.position_at(0.2)
    );
}

#[test]
fn advance_substeps_long_frames_instead_of_discarding_time() {
    // S-26: dt = 0.35 s integrates in <=0.1 s substeps (ballistic
    // re-anchoring lands on the one-shot spline), instead of advancing
    // only the first 0.1 s.
    let mut state = ScrollViewState::default();
    state.set_extents(Vec2::new(0.0, 200.0), Vec2::new(0.0, 5_000.0));
    state.scroll_velocity = Vec2::new(0.0, 1_000.0);
    let _ = state.advance_momentum(0.35, false);
    let expected = ClampingScrollSimulation::new(0.0, 1_000.0).position_at(0.35);
    assert!(
        (state.offset.y - expected).abs() < 0.1,
        "0.35 s frame reached {}, one-shot trajectory is {expected}",
        state.offset.y
    );

    // The total cap (0.5 s) still bounds a pathological frame.
    let mut capped = ScrollViewState::default();
    capped.set_extents(Vec2::new(0.0, 200.0), Vec2::new(0.0, 5_000.0));
    capped.scroll_velocity = Vec2::new(0.0, 1_000.0);
    let _ = capped.advance_momentum(2.0, false);
    let expected = ClampingScrollSimulation::new(0.0, 1_000.0).position_at(0.5);
    assert!(
        (capped.offset.y - expected).abs() < 0.1,
        "2 s frame capped at 0.5 s: {} vs {expected}",
        capped.offset.y
    );

    // Programmatic animation substeps the same way.
    let mut animated = ScrollViewState::default();
    animated.set_extents(Vec2::new(0.0, 200.0), Vec2::new(0.0, 5_000.0));
    animated.animate_to(Vec2::new(0.0, 1_000.0), 1.0, EasingCurve::Linear);
    let _ = animated.advance_animation(0.35, false);
    assert!(
        (animated.offset.y - 350.0).abs() < 0.1,
        "animation after 0.35 s frame is at {}, expected 350",
        animated.offset.y
    );
}

#[test]
fn infinite_extent_one_axis_leaves_the_other_axis_untouched() {
    // S-06: componentwise sanitizing — an infinite horizontal content
    // extent is a legal unbounded max on that axis and must not zero
    // (or clamp) the vertical axis.
    let mut state = ScrollViewState::default();
    state.axis = ScrollAxis::Horizontal;
    state.set_extents(Vec2::new(100.0, 200.0), Vec2::new(f32::INFINITY, 300.0));
    assert_eq!(state.content_extent.x, f32::INFINITY);
    assert_eq!(state.max_offset().x, f32::INFINITY);

    state.offset = Vec2::new(500.0, 150.0);
    state.clamp_offset();
    assert_eq!(state.offset.x, 500.0, "unbounded axis is never clamped");
    assert_eq!(state.offset.y, 100.0, "finite axis clamps to its max");

    // Thumb fraction on the infinite axis floors at 5% instead of 100%.
    let (fraction, _) = state.thumb_fraction_and_offset();
    assert!((fraction - 0.05).abs() < 1e-6, "fraction {fraction}");

    // A NaN component collapses only its own axis.
    let mut nan = ScrollViewState::default();
    nan.set_extents(Vec2::new(100.0, 200.0), Vec2::new(f32::NAN, 300.0));
    assert_eq!(nan.content_extent.x, 0.0);
    assert_eq!(nan.content_extent.y, 300.0);
}

#[test]
fn partial_extents_preserve_the_initial_offset_on_the_unmeasured_axis() {
    // S-30: only the viewport is known, the content extent is not —
    // clamping against a zero content would reset the initial offset.
    let mut state = ScrollViewState::default();
    state.set_extents(Vec2::new(0.0, 200.0), Vec2::new(0.0, 0.0));
    assert!(
        state.has_measured_extents(),
        "any-extent wrapper stays true"
    );
    state.offset = Vec2::new(0.0, 250.0);
    state.clamp_offset();
    assert_eq!(state.offset.y, 250.0, "unmeasured content must not clamp");

    // Once the content extent arrives, the same offset clamps.
    state.set_extents(Vec2::new(0.0, 200.0), Vec2::new(0.0, 300.0));
    assert_eq!(state.offset.y, 100.0);
}
