//! Portions of this file are a port of androidx graphics-shapes.
//! Copyright The Android Open Source Project, Apache-2.0.
//! See `THIRD_PARTY_NOTICES.md` in the crate root.

use super::measure::ProgressableFeature;
use super::point::{DISTANCE_EPSILON, positive_modulo};

/// Whether `progress` lies in the (possibly wrapping) range
/// `from..=to` on the `[0, 1)` circle.
#[must_use]
pub(super) fn progress_in_range(progress: f32, from: f32, to: f32) -> bool {
    if to >= from {
        progress >= from && progress <= to
    } else {
        progress >= from || progress <= to
    }
}

/// Circular distance between two progress values.
#[must_use]
pub(super) fn progress_distance(p1: f32, p2: f32) -> f32 {
    let d = (p1 - p2).abs();
    d.min(1.0 - d)
}

fn linear_map(xs: &[f32], ys: &[f32], x: f32) -> f32 {
    let x = positive_modulo(x, 1.0);
    let n = xs.len();
    let start_index = (0..n)
        .find(|&i| progress_in_range(x, xs[i], xs[(i + 1) % n]))
        .unwrap_or(0);
    let end_index = (start_index + 1) % n;
    let size_x = positive_modulo(xs[end_index] - xs[start_index], 1.0);
    let size_y = positive_modulo(ys[end_index] - ys[start_index], 1.0);
    let position = if size_x < 0.001 {
        0.5
    } else {
        positive_modulo(x - xs[start_index], 1.0) / size_x
    };
    positive_modulo(size_y.mul_add(position, ys[start_index]), 1.0)
}

/// Piecewise-linear wrapping map between two progress spaces, built
/// from representative point pairs.
#[derive(Debug, Clone)]
pub(super) struct DoubleMapper {
    source: Vec<f32>,
    target: Vec<f32>,
}

impl DoubleMapper {
    #[must_use]
    pub(super) fn new(mappings: &[(f32, f32)]) -> Self {
        Self {
            source: mappings.iter().map(|m| m.0).collect(),
            target: mappings.iter().map(|m| m.1).collect(),
        }
    }

    #[must_use]
    pub(super) fn map(&self, x: f32) -> f32 {
        linear_map(&self.source, &self.target, x)
    }

    #[must_use]
    pub(super) fn map_back(&self, x: f32) -> f32 {
        linear_map(&self.target, &self.source, x)
    }
}

/// Maps corner features of two shapes to each other: greedily pairs the
/// closest representative points of the same convexity without crossings.
#[must_use]
pub(super) fn feature_mapper(
    features1: &[ProgressableFeature],
    features2: &[ProgressableFeature],
) -> DoubleMapper {
    let corners1: Vec<&ProgressableFeature> =
        features1.iter().filter(|f| f.feature.is_corner()).collect();
    let corners2: Vec<&ProgressableFeature> =
        features2.iter().filter(|f| f.feature.is_corner()).collect();

    let mut pairs: Vec<(f32, usize, usize)> = Vec::new();
    for (i, f1) in corners1.iter().enumerate() {
        for (j, f2) in corners2.iter().enumerate() {
            let d = feature_dist_squared(f1, f2);
            if d < f32::MAX {
                pairs.push((d, i, j));
            }
        }
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));

    if pairs.is_empty() {
        return DoubleMapper::new(&[(0.0, 0.0), (0.5, 0.5)]);
    }
    if pairs.len() == 1 {
        let (_, i, j) = pairs[0];
        let f1 = corners1[i].progress;
        let f2 = corners2[j].progress;
        return DoubleMapper::new(&[(f1, f2), ((f1 + 0.5) % 1.0, (f2 + 0.5) % 1.0)]);
    }

    let mut helper = MappingHelper::default();
    for &(_, i, j) in &pairs {
        helper.add_mapping(corners1[i].progress, corners2[j].progress, i, j);
    }
    DoubleMapper::new(&helper.mapping)
}

fn feature_dist_squared(a: &ProgressableFeature, b: &ProgressableFeature) -> f32 {
    // Corners match only corners of the same convexity.
    if a.feature.is_convex() != b.feature.is_convex() {
        return f32::MAX;
    }
    (a.feature.representative_point() - b.feature.representative_point()).length_squared()
}

#[derive(Default)]
struct MappingHelper {
    mapping: Vec<(f32, f32)>,
    used1: Vec<usize>,
    used2: Vec<usize>,
}

impl MappingHelper {
    fn add_mapping(&mut self, p1: f32, p2: f32, i1: usize, i2: usize) {
        if self.used1.contains(&i1) || self.used2.contains(&i2) {
            return;
        }
        let insertion = self.mapping.partition_point(|m| m.0 <= p1);
        let n = self.mapping.len();
        if n >= 1 {
            let before = self.mapping[(insertion + n - 1) % n];
            let after = self.mapping[insertion % n];
            if progress_distance(p1, before.0) < DISTANCE_EPSILON
                || progress_distance(p1, after.0) < DISTANCE_EPSILON
                || progress_distance(p2, before.1) < DISTANCE_EPSILON
                || progress_distance(p2, after.1) < DISTANCE_EPSILON
            {
                return;
            }
            if n > 1 && !progress_in_range(p2, before.1, after.1) {
                return;
            }
        }
        self.mapping.insert(insertion, (p1, p2));
        self.used1.push(i1);
        self.used2.push(i2);
    }
}
