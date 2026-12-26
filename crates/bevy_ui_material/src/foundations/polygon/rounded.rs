//! Portions of this file are a port of androidx graphics-shapes.
//! Copyright The Android Open Source Project, Apache-2.0.
//! See `THIRD_PARTY_NOTICES.md` in the crate root.

use std::f32::consts::PI;

use bevy::math::Vec2;
use bevy_ui_foundation::numeric::usize_to_f32;

use super::corner::{CornerRounding, RoundedCorner};
use super::cubic::Cubic;
use super::feature::Feature;
use super::point::convex;

/// A closed shape made of corner and edge features, flattened into a
/// single loop of cubics for drawing and measuring.
#[derive(Debug, Clone, PartialEq)]
pub struct RoundedPolygon {
    features: Vec<Feature>,
    center: Vec2,
    cubics: Vec<Cubic>,
}

impl RoundedPolygon {
    /// Builds from explicit features and a centre.
    #[must_use]
    pub fn from_features(features: Vec<Feature>, center: Vec2) -> Self {
        let cubics = flatten_cubics(&features, center);
        Self {
            features,
            center,
            cubics,
        }
    }

    /// Builds from vertices, rounding each vertex by `rounding` (or the
    /// matching entry of `per_vertex_rounding`).
    #[must_use]
    pub fn from_vertices(
        vertices: &[Vec2],
        rounding: CornerRounding,
        per_vertex_rounding: Option<&[CornerRounding]>,
        center: Option<Vec2>,
    ) -> Self {
        let n = vertices.len();
        let rounding_at = |i: usize| per_vertex_rounding.map_or(rounding, |list| list[i]);
        let corners: Vec<RoundedCorner> = (0..n)
            .map(|i| {
                RoundedCorner::new(
                    vertices[(i + n - 1) % n],
                    vertices[i],
                    vertices[(i + 1) % n],
                    rounding_at(i),
                )
            })
            .collect();
        // Per side (corner i to corner i+1): how much of the expected
        // round cut and smoothing cut fits.
        let mut cut_adjusts = Vec::with_capacity(n);
        for i in 0..n {
            let expected_round_cut =
                corners[i].expected_round_cut + corners[(i + 1) % n].expected_round_cut;
            let expected_cut = corners[i].expected_cut() + corners[(i + 1) % n].expected_cut();
            let side_size = (vertices[i] - vertices[(i + 1) % n]).length();
            cut_adjusts.push(if expected_round_cut > side_size {
                (side_size / expected_round_cut, 0.0)
            } else if expected_cut > side_size {
                (
                    1.0,
                    (side_size - expected_round_cut) / (expected_cut - expected_round_cut),
                )
            } else {
                (1.0, 1.0)
            });
        }
        let corner_cubics: Vec<Vec<Cubic>> = (0..n)
            .map(|i| {
                let mut allowed = [0.0; 2];
                for (delta, slot) in allowed.iter_mut().enumerate() {
                    let (round_ratio, cut_ratio) = cut_adjusts[(i + n - 1 + delta) % n];
                    let corner = corners[i];
                    *slot = corner.expected_round_cut.mul_add(
                        round_ratio,
                        (corner.expected_cut() - corner.expected_round_cut) * cut_ratio,
                    );
                }
                corners[i].cubics(allowed[0], allowed[1])
            })
            .collect();

        let mut features = Vec::with_capacity(2 * n);
        for i in 0..n {
            features.push(Feature::Corner {
                convex: convex(
                    vertices[(i + n - 1) % n],
                    vertices[i],
                    vertices[(i + 1) % n],
                ),
                cubics: corner_cubics[i].clone(),
            });
            let from = corner_cubics[i].last().map_or(vertices[i], |c| c.anchor1());
            let to = corner_cubics[(i + 1) % n]
                .first()
                .map_or(vertices[(i + 1) % n], |c| c.anchor0());
            features.push(Feature::Edge {
                cubics: vec![Cubic::straight_line(from.x, from.y, to.x, to.y)],
            });
        }
        let center =
            center.unwrap_or_else(|| vertices.iter().sum::<Vec2>() / usize_to_f32(vertices.len()));
        Self::from_features(features, center)
    }

    /// Regular polygon: `num_vertices` vertices on a circle of `radius`.
    #[must_use]
    pub fn from_num_vertices(
        num_vertices: usize,
        radius: f32,
        center: Vec2,
        rounding: CornerRounding,
        per_vertex_rounding: Option<&[CornerRounding]>,
    ) -> Self {
        let vertices: Vec<Vec2> = (0..num_vertices)
            .map(|i| {
                let angle = PI / usize_to_f32(num_vertices) * 2.0 * usize_to_f32(i);
                Vec2::new(angle.cos(), angle.sin()) * radius + center
            })
            .collect();
        Self::from_vertices(&vertices, rounding, per_vertex_rounding, Some(center))
    }

    /// Star polygon alternating outer and inner radii.
    #[must_use]
    pub fn star(
        num_vertices_per_radius: usize,
        radius: f32,
        inner_radius: f32,
        rounding: CornerRounding,
        center: Vec2,
    ) -> Self {
        let mut vertices = Vec::with_capacity(2 * num_vertices_per_radius);
        for i in 0..num_vertices_per_radius {
            let outer_angle = PI / usize_to_f32(num_vertices_per_radius) * 2.0 * usize_to_f32(i);
            vertices.push(Vec2::new(outer_angle.cos(), outer_angle.sin()) * radius + center);
            let inner_angle = PI / usize_to_f32(num_vertices_per_radius) * usize_to_f32(2 * i + 1);
            vertices.push(Vec2::new(inner_angle.cos(), inner_angle.sin()) * inner_radius + center);
        }
        Self::from_vertices(&vertices, rounding, None, Some(center))
    }

    /// Circle approximated by a rounded regular polygon.
    #[must_use]
    pub fn circle(num_vertices: usize, radius: f32, center: Vec2) -> Self {
        let theta = PI / usize_to_f32(num_vertices);
        let polygon_radius = radius / theta.cos();
        Self::from_num_vertices(
            num_vertices,
            polygon_radius,
            center,
            CornerRounding::new(radius),
            None,
        )
    }

    /// Corner and edge features in outline order.
    #[must_use]
    pub fn features(&self) -> &[Feature] {
        &self.features
    }

    /// Flattened closed loop of cubics.
    #[must_use]
    pub fn cubics(&self) -> &[Cubic] {
        &self.cubics
    }

    /// Shape centre.
    #[must_use]
    pub const fn center(&self) -> Vec2 {
        self.center
    }

    /// Applies `f` to all points and the centre.
    #[must_use]
    pub fn transformed(&self, f: impl Fn(Vec2) -> Vec2) -> Self {
        let features: Vec<Feature> = self
            .features
            .iter()
            .map(|feat| feat.transformed(&f))
            .collect();
        Self::from_features(features, f(self.center))
    }

    /// Moves and rescales the shape into the `(0,0)..(1,1)` square,
    /// centred when the bounds are not square.
    #[must_use]
    pub fn normalized(&self) -> Self {
        let bounds = self.calculate_bounds();
        let width = bounds[2] - bounds[0];
        let height = bounds[3] - bounds[1];
        let side = width.max(height);
        let offset = Vec2::new(
            (side - width).mul_add(0.5, -bounds[0]),
            (side - height).mul_add(0.5, -bounds[1]),
        );
        self.transformed(|p| (p + offset) / side)
    }

    /// Approximate bounds `[left, top, right, bottom]` over all anchors
    /// and control points of all cubics.
    #[must_use]
    pub fn calculate_bounds(&self) -> [f32; 4] {
        let mut bounds = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        if self.cubics.is_empty() {
            return [self.center.x, self.center.y, self.center.x, self.center.y];
        }
        for cubic in &self.cubics {
            let b = cubic.bounds_approx();
            bounds[0] = bounds[0].min(b[0]);
            bounds[1] = bounds[1].min(b[1]);
            bounds[2] = bounds[2].max(b[2]);
            bounds[3] = bounds[3].max(b[3]);
        }
        bounds
    }

    /// Square bounds that hold the shape at any rotation, from the
    /// furthest anchor/midpoint distance from the centre.
    #[must_use]
    pub fn calculate_max_bounds(&self) -> [f32; 4] {
        let mut max_dist_sq = 0.0f32;
        for cubic in &self.cubics {
            let anchor_d = (cubic.anchor0() - self.center).length_squared();
            let mid = cubic.point_on_curve(0.5);
            let mid_d = (mid - self.center).length_squared();
            max_dist_sq = max_dist_sq.max(anchor_d.max(mid_d));
        }
        let d = max_dist_sq.sqrt();
        [
            self.center.x - d,
            self.center.y - d,
            self.center.x + d,
            self.center.y + d,
        ]
    }
}

/// Flattens features into the closed cubic loop: a three-cubic first
/// corner is split at its middle so the loop starts mid-corner, and
/// zero-length curves are dropped (the previous curve absorbs their
/// endpoint).
fn flatten_cubics(features: &[Feature], center: Vec2) -> Vec<Cubic> {
    let (split_start, split_end) = if let Some(first) = features.first()
        && first.cubics().len() == 3
    {
        let (start, end) = first.cubics()[1].split(0.5);
        (
            Some(vec![first.cubics()[0], start]),
            Some(vec![end, first.cubics()[2]]),
        )
    } else {
        (None, None)
    };

    let mut out: Vec<Cubic> = Vec::new();
    let mut first_cubic: Option<Cubic> = None;
    let mut last_cubic: Option<Cubic> = None;
    for i in 0..=features.len() {
        let feature_cubics: &[Cubic] = if i == 0 && split_end.is_some() {
            split_end.as_deref().unwrap_or(&[])
        } else if i == features.len() {
            match &split_start {
                Some(v) => v.as_slice(),
                None => break,
            }
        } else {
            features[i].cubics()
        };
        for &cubic in feature_cubics {
            if !cubic.zero_length() {
                if let Some(last) = last_cubic.take() {
                    out.push(last);
                }
                last_cubic = Some(cubic);
                if first_cubic.is_none() {
                    first_cubic = Some(cubic);
                }
            } else if let Some(mut last) = last_cubic {
                last.points[6] = cubic.points[6];
                last.points[7] = cubic.points[7];
                last_cubic = Some(last);
            }
        }
    }
    match (last_cubic, first_cubic) {
        (Some(last), Some(first)) => {
            out.push(Cubic::new(
                last.points[0],
                last.points[1],
                last.points[2],
                last.points[3],
                last.points[4],
                last.points[5],
                first.points[0],
                first.points[1],
            ));
            out
        }
        _ => vec![Cubic::new(
            center.x, center.y, center.x, center.y, center.x, center.y, center.x, center.y,
        )],
    }
}
