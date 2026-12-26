//! Portions of this file are a port of androidx graphics-shapes.
//! Copyright The Android Open Source Project, Apache-2.0.
//! See `THIRD_PARTY_NOTICES.md` in the crate root.

use bevy::math::Vec2;

/// Distance below which two points count as the same when building shapes.
pub(super) const DISTANCE_EPSILON: f32 = 1e-4;

/// Angle/progress below which two values count as the same in matching.
pub(super) const ANGLE_EPSILON: f32 = 1e-6;

/// Unit vector in the direction of `p` (`Vec2::ZERO` for a zero vector).
#[must_use]
pub(super) fn direction(p: Vec2) -> Vec2 {
    let d = p.length();
    if d > 0.0 { p / d } else { Vec2::ZERO }
}

#[must_use]
pub(super) fn rotate90(p: Vec2) -> Vec2 {
    Vec2::new(-p.y, p.x)
}

/// Whether turning from `a` to `b` is clockwise (in y-down coordinates).
#[must_use]
pub(super) fn clockwise(a: Vec2, b: Vec2) -> bool {
    a.y.mul_add(-b.x, a.x * b.y) > 0.0
}

/// Whether the corner at `current` is convex.
#[must_use]
pub(super) fn convex(previous: Vec2, current: Vec2, next: Vec2) -> bool {
    clockwise(current - previous, next - current)
}

#[must_use]
pub(super) const fn interpolate(start: f32, stop: f32, fraction: f32) -> f32 {
    (1.0 - fraction).mul_add(start, fraction * stop)
}

#[must_use]
pub(super) const fn interpolate_point(start: Vec2, stop: Vec2, fraction: f32) -> Vec2 {
    Vec2::new(
        interpolate(start.x, stop.x, fraction),
        interpolate(start.y, stop.y, fraction),
    )
}

/// `num % modulus`, always in `[0, modulus)` for a positive modulus.
#[must_use]
pub(super) fn positive_modulo(num: f32, modulus: f32) -> f32 {
    ((num % modulus) + modulus) % modulus
}
