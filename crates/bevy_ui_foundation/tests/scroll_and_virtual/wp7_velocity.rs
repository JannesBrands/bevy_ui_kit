//! WP-7 `VelocityEstimate` tests (G-15/G-20-lite).
//!
//! Flutter references: `gestures/velocity_tracker.dart:87-111`
//! (`VelocityEstimate` fields), `:179-255` (`getVelocityEstimate`:
//! 100 ms horizon, 40 ms stop gap, minimum 3 samples, singular fit →
//! zero velocity with offset preserved), `:348-356` (iOS weights
//! 0.6/0.35/0.05), `:421-429` (macOS weights 0.15/0.65/0.2);
//! `gestures/lsq_solver.dart:185-202` (R² confidence).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_precision_loss,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::excessive_precision,
    clippy::doc_markdown,
    clippy::too_many_lines
)]

use std::time::Duration;

use bevy::math::Vec2;
use bevy_ui_foundation::input::VelocityTrackerKind;
use bevy_ui_foundation::scroll::{
    VelocityEstimate, estimate_pointer_velocity, estimate_velocity_with_kind,
};

fn assert_near(actual: f32, expected: f32, tolerance: f32) {
    assert!(
        (actual - expected).abs() < tolerance,
        "{actual} vs expected {expected}"
    );
}

#[test]
fn least_squares_estimate_carries_offset_duration_confidence() {
    // Perfectly linear 1000 px/s track, sampled every 16 ms (inside the
    // 40 ms stop gap the window walk breaks on).
    let samples = [
        (0.0, Vec2::new(0.0, 0.0)),
        (0.016, Vec2::new(16.0, 0.0)),
        (0.032, Vec2::new(32.0, 0.0)),
        (0.048, Vec2::new(48.0, 0.0)),
        (0.064, Vec2::new(64.0, 0.0)),
    ];
    let estimate = estimate_velocity_with_kind(&samples, 0.064, VelocityTrackerKind::LeastSquares);
    assert_near(estimate.velocity.x, 1000.0, 1.0);
    assert_eq!(estimate.velocity.y, 0.0);
    assert_eq!(estimate.offset, Vec2::new(64.0, 0.0));
    assert_near(estimate.duration.as_secs_f32(), 0.064, 0.001);
    assert_near(estimate.confidence, 1.0, 0.01);
    // The legacy Vec2 wrapper still returns just the velocity.
    assert_near(estimate_pointer_velocity(&samples, 0.064).x, 1000.0, 1.0);
}

#[test]
fn singular_fit_falls_back_to_zero_velocity_with_offset_preserved() {
    // All samples share one timestamp: the quadratic system is singular.
    // Flutter discards the fit (zero velocity) but keeps the window
    // offset (`gestures/velocity_tracker.dart:241-255`).
    let samples = [
        (0.0, Vec2::new(0.0, 0.0)),
        (0.0, Vec2::new(50.0, 0.0)),
        (0.0, Vec2::new(100.0, 0.0)),
    ];
    let estimate = estimate_velocity_with_kind(&samples, 0.0, VelocityTrackerKind::LeastSquares);
    assert_eq!(estimate.velocity, Vec2::ZERO);
    assert_eq!(estimate.offset, Vec2::new(100.0, 0.0));
    assert_eq!(estimate.duration, Duration::ZERO);
    assert_eq!(estimate.confidence, 1.0);
}

#[test]
fn too_few_samples_and_stopped_pointer_estimates() {
    // Fewer than the minimum 3 samples: zero velocity, window preserved.
    let samples = [(0.0, Vec2::new(0.0, 0.0)), (0.02, Vec2::new(40.0, 0.0))];
    let estimate = estimate_velocity_with_kind(&samples, 0.02, VelocityTrackerKind::LeastSquares);
    assert_eq!(estimate.velocity, Vec2::ZERO);
    assert_eq!(estimate.offset, Vec2::new(40.0, 0.0));
    assert_near(estimate.duration.as_secs_f32(), 0.02, 0.001);
    assert_eq!(estimate.confidence, 1.0);

    // Newest sample 100 ms old (> 40 ms stop gap): pointer assumed
    // stopped — zero velocity *and* zero offset.
    let linear = [
        (0.0, Vec2::new(0.0, 0.0)),
        (0.1, Vec2::new(100.0, 0.0)),
        (0.2, Vec2::new(200.0, 0.0)),
    ];
    let stopped = estimate_velocity_with_kind(&linear, 0.3, VelocityTrackerKind::LeastSquares);
    assert_eq!(stopped.velocity, Vec2::ZERO);
    assert_eq!(stopped.offset, Vec2::ZERO);
    assert_eq!(stopped.duration, Duration::ZERO);
    assert_eq!(stopped.confidence, 1.0);

    // No samples at all: the all-zero estimate (Flutter returns null).
    assert_eq!(
        estimate_velocity_with_kind(&[], 0.0, VelocityTrackerKind::LeastSquares),
        VelocityEstimate::ZERO
    );
}

#[test]
fn weighted_trackers_match_flutter_segment_weights() {
    // Segment velocities (oldest → newest): 10000, 1000, 100 px/s.
    let samples = [
        (0.0, Vec2::new(0.0, 0.0)),
        (0.1, Vec2::new(1000.0, 0.0)),
        (0.2, Vec2::new(1100.0, 0.0)),
        (0.3, Vec2::new(1110.0, 0.0)),
    ];
    // iOS: _previousVelocityAt(-2)*0.6 + (-1)*0.35 + (0)*0.05
    //    = 10000*0.6 + 1000*0.35 + 100*0.05 = 6355.
    let ios = estimate_velocity_with_kind(&samples, 0.3, VelocityTrackerKind::IosScrollView);
    assert_near(ios.velocity.x, 6355.0, 0.5);
    assert_eq!(ios.offset, Vec2::new(1110.0, 0.0));
    assert_near(ios.duration.as_secs_f32(), 0.3, 0.001);
    assert_eq!(ios.confidence, 1.0);

    // macOS: 10000*0.15 + 1000*0.65 + 100*0.2 = 2170.
    let macos = estimate_velocity_with_kind(&samples, 0.3, VelocityTrackerKind::MacOsScrollView);
    assert_near(macos.velocity.x, 2170.0, 0.5);
    assert_eq!(macos.offset, Vec2::new(1110.0, 0.0));
}
