//! Portions of this file are a port of androidx graphics-shapes.
//! Copyright The Android Open Source Project, Apache-2.0.
//! See `THIRD_PARTY_NOTICES.md` in the crate root.

use bevy::math::Vec2;

use super::point::{DISTANCE_EPSILON, direction, interpolate, rotate90};

/// One cubic Bézier curve: anchor, control, control, anchor points,
/// stored as eight `f32` values `[x0, y0, cx0, cy0, cx1, cy1, x1, y1]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Cubic {
    /// The eight point values.
    pub points: [f32; 8],
}

impl Cubic {
    /// Creates a cubic from its eight point values.
    #[must_use]
    pub(crate) const fn new(
        anchor0_x: f32,
        anchor0_y: f32,
        control0_x: f32,
        control0_y: f32,
        control1_x: f32,
        control1_y: f32,
        anchor1_x: f32,
        anchor1_y: f32,
    ) -> Self {
        Self {
            points: [
                anchor0_x, anchor0_y, control0_x, control0_y, control1_x, control1_y, anchor1_x,
                anchor1_y,
            ],
        }
    }

    /// First anchor point.
    #[must_use]
    pub(crate) const fn anchor0(self) -> Vec2 {
        Vec2::new(self.points[0], self.points[1])
    }

    /// First control point.
    #[must_use]
    pub(crate) const fn control0(self) -> Vec2 {
        Vec2::new(self.points[2], self.points[3])
    }

    /// Second control point.
    #[must_use]
    pub(crate) const fn control1(self) -> Vec2 {
        Vec2::new(self.points[4], self.points[5])
    }

    /// Second anchor point.
    #[must_use]
    pub(crate) const fn anchor1(self) -> Vec2 {
        Vec2::new(self.points[6], self.points[7])
    }

    /// Point on the curve at parameter `t`.
    #[must_use]
    pub(crate) const fn point_on_curve(self, t: f32) -> Vec2 {
        let u = 1.0 - t;
        Vec2::new(
            self.points[6].mul_add(
                t * t * t,
                self.points[4].mul_add(
                    3.0 * t * t * u,
                    self.points[2].mul_add(3.0 * t * u * u, self.points[0] * (u * u * u)),
                ),
            ),
            self.points[7].mul_add(
                t * t * t,
                self.points[5].mul_add(
                    3.0 * t * t * u,
                    self.points[3].mul_add(3.0 * t * u * u, self.points[1] * (u * u * u)),
                ),
            ),
        )
    }

    /// Whether both anchors coincide (within epsilon).
    #[must_use]
    pub(crate) const fn zero_length(self) -> bool {
        (self.points[0] - self.points[6]).abs() < DISTANCE_EPSILON
            && (self.points[1] - self.points[7]).abs() < DISTANCE_EPSILON
    }

    /// Splits the curve at parameter `t` (de Casteljau).
    #[must_use]
    pub(crate) fn split(self, t: f32) -> (Self, Self) {
        let u = 1.0 - t;
        let on_curve = self.point_on_curve(t);
        let p = self.points;
        (
            Self::new(
                p[0],
                p[1],
                p[0].mul_add(u, p[2] * t),
                p[1].mul_add(u, p[3] * t),
                p[4].mul_add(t * t, p[2].mul_add(2.0 * u * t, p[0] * (u * u))),
                p[5].mul_add(t * t, p[3].mul_add(2.0 * u * t, p[1] * (u * u))),
                on_curve.x,
                on_curve.y,
            ),
            Self::new(
                on_curve.x,
                on_curve.y,
                p[6].mul_add(t * t, p[4].mul_add(2.0 * u * t, p[2] * (u * u))),
                p[7].mul_add(t * t, p[5].mul_add(2.0 * u * t, p[3] * (u * u))),
                p[4].mul_add(u, p[6] * t),
                p[5].mul_add(u, p[7] * t),
                p[6],
                p[7],
            ),
        )
    }

    /// The same curve traversed backwards.
    #[must_use]
    pub(crate) const fn reverse(self) -> Self {
        let p = self.points;
        Self::new(p[6], p[7], p[4], p[5], p[2], p[3], p[0], p[1])
    }

    #[cfg(test)]
    /// Linear interpolation of every point value.
    /// Pointwise linear interpolation toward `other`.
    #[must_use]
    pub(crate) const fn interpolate(self, other: Self, progress: f32) -> Self {
        let mut points = [0.0; 8];
        let mut i = 0;
        while i < 8 {
            points[i] = interpolate(self.points[i], other.points[i], progress);
            i += 1;
        }
        Self { points }
    }

    /// Applies `f` to all four points.
    #[must_use]
    pub(crate) fn transformed(self, f: impl Fn(Vec2) -> Vec2) -> Self {
        let pts = [
            f(self.anchor0()),
            f(self.control0()),
            f(self.control1()),
            f(self.anchor1()),
        ];
        Self::new(
            pts[0].x, pts[0].y, pts[1].x, pts[1].y, pts[2].x, pts[2].y, pts[3].x, pts[3].y,
        )
    }

    /// Approximate bounds `[left, top, right, bottom]` over all anchors
    /// and control points.
    #[must_use]
    pub(crate) fn bounds_approx(self) -> [f32; 4] {
        let xs = [
            self.points[0],
            self.points[2],
            self.points[4],
            self.points[6],
        ];
        let ys = [
            self.points[1],
            self.points[3],
            self.points[5],
            self.points[7],
        ];
        [
            xs.iter().copied().fold(f32::MAX, f32::min),
            ys.iter().copied().fold(f32::MAX, f32::min),
            xs.iter().copied().fold(f32::MIN, f32::max),
            ys.iter().copied().fold(f32::MIN, f32::max),
        ]
    }

    /// Straight line from `(x0, y0)` to `(x1, y1)` as a cubic.
    #[must_use]
    pub(crate) fn straight_line(x0: f32, y0: f32, x1: f32, y1: f32) -> Self {
        Self::new(
            x0,
            y0,
            interpolate(x0, x1, 1.0 / 3.0),
            interpolate(y0, y1, 1.0 / 3.0),
            interpolate(x0, x1, 2.0 / 3.0),
            interpolate(y0, y1, 2.0 / 3.0),
            x1,
            y1,
        )
    }

    /// Cubic approximating the smaller circular arc around `(center_x,
    /// center_y)` from `(x0, y0)` to `(x1, y1)`.
    #[must_use]
    pub(crate) fn circular_arc(
        center_x: f32,
        center_y: f32,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
    ) -> Self {
        let p0d = direction(Vec2::new(x0 - center_x, y0 - center_y));
        let p1d = direction(Vec2::new(x1 - center_x, y1 - center_y));
        let rotated_p0 = rotate90(p0d);
        let rotated_p1 = rotate90(p1d);
        let clockwise = rotated_p0
            .y
            .mul_add(y1 - center_y, rotated_p0.x * (x1 - center_x))
            >= 0.0;
        let cosa = p0d.dot(p1d);
        if cosa > 0.999 {
            return Self::straight_line(x0, y0, x1, y1);
        }
        let radius = (x0 - center_x).hypot(y0 - center_y);
        let k = radius * 4.0 / 3.0
            * ((2.0 * (1.0 - cosa)).sqrt() - cosa.mul_add(-cosa, 1.0).max(0.0).sqrt())
            / (1.0 - cosa)
            * if clockwise { 1.0 } else { -1.0 };
        Self::new(
            x0,
            y0,
            rotated_p0.x.mul_add(k, x0),
            rotated_p0.y.mul_add(k, y0),
            rotated_p1.x.mul_add(-k, x1),
            rotated_p1.y.mul_add(-k, y1),
            x1,
            y1,
        )
    }
}
