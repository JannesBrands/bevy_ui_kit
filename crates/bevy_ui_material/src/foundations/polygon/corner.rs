//! Portions of this file are a port of androidx graphics-shapes.
//! Copyright The Android Open Source Project, Apache-2.0.
//! See `THIRD_PARTY_NOTICES.md` in the crate root.

use bevy::math::Vec2;

use super::cubic::Cubic;
use super::point::{DISTANCE_EPSILON, direction, interpolate_point, rotate90};

/// Corner rounding parameters: a radius (`0` is a sharp corner) and a
/// smoothing amount in `0..=1` extending the round arc into flanking
/// curves toward the adjacent edges.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CornerRounding {
    /// Radius of the rounding circle.
    pub radius: f32,
    /// Flanking-curve smoothing in `0..=1`.
    pub smoothing: f32,
}

impl CornerRounding {
    /// Sharp, unrounded corner.
    pub const UNROUNDED: Self = Self {
        radius: 0.0,
        smoothing: 0.0,
    };

    /// Rounding with no smoothing.
    #[must_use]
    pub const fn new(radius: f32) -> Self {
        Self {
            radius,
            smoothing: 0.0,
        }
    }

    /// Rounding with flanking-curve smoothing.
    #[must_use]
    pub const fn with_smoothing(radius: f32, smoothing: f32) -> Self {
        Self { radius, smoothing }
    }
}

/// One vertex being rounded: precomputes how much of each adjacent side
/// the rounding (and smoothing) needs to cut.
#[derive(Debug, Clone, Copy)]
pub(super) struct RoundedCorner {
    p0: Vec2,
    p1: Vec2,
    p2: Vec2,
    d1: Vec2,
    d2: Vec2,
    corner_radius: f32,
    smoothing: f32,
    pub(super) expected_round_cut: f32,
}

impl RoundedCorner {
    pub(super) fn new(previous: Vec2, point: Vec2, next: Vec2, rounding: CornerRounding) -> Self {
        let to_prev = previous - point;
        let to_next = next - point;
        let d_prev = to_prev.length();
        let d_next = to_next.length();
        if d_prev > 0.0 && d_next > 0.0 {
            let d1 = to_prev / d_prev;
            let d2 = to_next / d_next;
            let cos_angle = d1.dot(d2);
            let sin_angle = cos_angle.mul_add(-cos_angle, 1.0).max(0.0).sqrt();
            let expected_round_cut = if sin_angle > 1e-3 {
                rounding.radius * (cos_angle + 1.0) / sin_angle
            } else {
                0.0
            };
            Self {
                p0: previous,
                p1: point,
                p2: next,
                d1,
                d2,
                corner_radius: rounding.radius,
                smoothing: rounding.smoothing,
                expected_round_cut,
            }
        } else {
            Self {
                p0: previous,
                p1: point,
                p2: next,
                d1: Vec2::ZERO,
                d2: Vec2::ZERO,
                corner_radius: 0.0,
                smoothing: 0.0,
                expected_round_cut: 0.0,
            }
        }
    }

    /// Cut needed with smoothing: `(1 + smoothing) * expected_round_cut`.
    pub(super) fn expected_cut(self) -> f32 {
        (1.0 + self.smoothing) * self.expected_round_cut
    }

    /// Corner curves for the allowed cuts on each side.
    pub(super) fn cubics(self, allowed_cut0: f32, allowed_cut1: f32) -> Vec<Cubic> {
        let allowed_cut = allowed_cut0.min(allowed_cut1);
        if self.expected_round_cut < DISTANCE_EPSILON
            || allowed_cut < DISTANCE_EPSILON
            || self.corner_radius < DISTANCE_EPSILON
        {
            return vec![Cubic::straight_line(
                self.p1.x, self.p1.y, self.p1.x, self.p1.y,
            )];
        }
        let actual_round_cut = allowed_cut.min(self.expected_round_cut);
        let smoothing0 = self.actual_smoothing(allowed_cut0);
        let smoothing1 = self.actual_smoothing(allowed_cut1);
        let actual_r = self.corner_radius * actual_round_cut / self.expected_round_cut;
        let center_distance = actual_r.hypot(actual_round_cut);
        let center = self.p1 + direction((self.d1 + self.d2) * 0.5) * center_distance;
        let intersection0 = self.p1 + self.d1 * actual_round_cut;
        let intersection2 = self.p1 + self.d2 * actual_round_cut;
        let flanking0 = self.flanking_curve(
            actual_round_cut,
            smoothing0,
            self.p0,
            intersection0,
            intersection2,
            center,
            actual_r,
        );
        let flanking2 = self
            .flanking_curve(
                actual_round_cut,
                smoothing1,
                self.p2,
                intersection2,
                intersection0,
                center,
                actual_r,
            )
            .reverse();
        vec![
            flanking0,
            Cubic::circular_arc(
                center.x,
                center.y,
                flanking0.anchor1().x,
                flanking0.anchor1().y,
                flanking2.anchor0().x,
                flanking2.anchor0().y,
            ),
            flanking2,
        ]
    }

    fn actual_smoothing(self, allowed_cut: f32) -> f32 {
        if allowed_cut > self.expected_cut() {
            self.smoothing
        } else if allowed_cut > self.expected_round_cut {
            self.smoothing * (allowed_cut - self.expected_round_cut)
                / (self.expected_cut() - self.expected_round_cut)
        } else {
            0.0
        }
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors the upstream flanking-curve inputs one to one"
    )]
    fn flanking_curve(
        self,
        actual_round_cut: f32,
        smoothing: f32,
        side_start: Vec2,
        circle_intersection: Vec2,
        other_intersection: Vec2,
        center: Vec2,
        actual_r: f32,
    ) -> Cubic {
        let side_direction = direction(side_start - self.p1);
        let curve_start = self.p1 + side_direction * actual_round_cut * (1.0 + smoothing);
        let mid = interpolate_point(
            circle_intersection,
            (circle_intersection + other_intersection) * 0.5,
            smoothing,
        );
        let curve_end = center + direction(mid - center) * actual_r;
        let circle_tangent = rotate90(curve_end - center);
        let anchor_end = line_intersection(side_start, side_direction, curve_end, circle_tangent)
            .unwrap_or(circle_intersection);
        let anchor_start = (curve_start + anchor_end * 2.0) / 3.0;
        Cubic::new(
            curve_start.x,
            curve_start.y,
            anchor_start.x,
            anchor_start.y,
            anchor_end.x,
            anchor_end.y,
            curve_end.x,
            curve_end.y,
        )
    }
}

fn line_intersection(p0: Vec2, d0: Vec2, p1: Vec2, d1: Vec2) -> Option<Vec2> {
    let rotated_d1 = rotate90(d1);
    let den = d0.dot(rotated_d1);
    if den.abs() < DISTANCE_EPSILON {
        return None;
    }
    let num = (p1 - p0).dot(rotated_d1);
    if den.abs() < DISTANCE_EPSILON * num.abs() {
        return None;
    }
    Some(p0 + d0 * (num / den))
}
