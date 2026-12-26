//! Portions of this file are a port of androidx graphics-shapes.
//! Copyright The Android Open Source Project, Apache-2.0.
//! See `THIRD_PARTY_NOTICES.md` in the crate root.

use bevy::math::Vec2;
use bevy_ui_foundation::numeric::usize_to_f32;

use super::cubic::Cubic;
use super::feature::Feature;
use super::point::{DISTANCE_EPSILON, positive_modulo};
use super::rounded::RoundedPolygon;

/// A feature with its outline progress (fraction of total length).
#[derive(Debug, Clone)]
pub(super) struct ProgressableFeature {
    pub(super) progress: f32,
    pub(super) feature: Feature,
}

/// One cubic with its outline-progress range and measured length.
#[derive(Debug, Clone, Copy)]
pub(super) struct MeasuredCubic {
    pub(super) cubic: Cubic,
    pub(super) start: f32,
    pub(super) end: f32,
    pub(super) measured_size: f32,
}

impl MeasuredCubic {
    fn new(cubic: Cubic, start: f32, end: f32) -> Self {
        Self {
            cubic,
            start,
            end,
            measured_size: measure_cubic(cubic),
        }
    }

    /// Cuts this cubic at outline progress `cut`, returning the two
    /// halves as measured cubics.
    #[must_use]
    pub(super) fn cut_at_progress(&self, cut: f32) -> (Self, Self) {
        let bounded = cut.clamp(self.start, self.end);
        let outline_size = self.end - self.start;
        let relative = (bounded - self.start) / outline_size;
        let t = find_cut_point(self.cubic, relative * self.measured_size);
        let (c1, c2) = self.cubic.split(t.clamp(0.0, 1.0));
        (
            Self::new(c1, self.start, bounded),
            Self::new(c2, bounded, self.end),
        )
    }
}

/// A polygon measured into cubics with outline-progress ranges, plus its
/// corner features at their midpoint progresses.
#[derive(Debug, Clone)]
pub(super) struct MeasuredPolygon {
    pub(super) features: Vec<ProgressableFeature>,
    cubics: Vec<MeasuredCubic>,
}

impl MeasuredPolygon {
    #[must_use]
    pub(super) fn cubics(&self) -> &[MeasuredCubic] {
        &self.cubics
    }

    #[must_use]
    pub(super) fn measure(polygon: &RoundedPolygon) -> Self {
        let mut cubics: Vec<Cubic> = Vec::new();
        let mut feature_to_cubic: Vec<(Feature, usize)> = Vec::new();
        for feature in polygon.features() {
            for (cubic_index, cubic) in feature.cubics().iter().enumerate() {
                if feature.is_corner() && cubic_index == feature.cubics().len() / 2 {
                    feature_to_cubic.push((feature.clone(), cubics.len()));
                }
                cubics.push(*cubic);
            }
        }
        let mut measures = vec![0.0f32];
        let mut total = 0.0f32;
        for cubic in &cubics {
            total += measure_cubic(*cubic);
            measures.push(total);
        }
        let outline: Vec<f32> = measures.iter().map(|m| m / total).collect();
        let features = feature_to_cubic
            .iter()
            .map(|(feature, ix)| ProgressableFeature {
                progress: positive_modulo(f32::midpoint(outline[*ix], outline[*ix + 1]), 1.0),
                feature: feature.clone(),
            })
            .collect();
        Self::from_parts(features, cubics, outline)
    }

    fn from_parts(
        features: Vec<ProgressableFeature>,
        cubics: Vec<Cubic>,
        outline_progress: Vec<f32>,
    ) -> Self {
        let mut measured: Vec<MeasuredCubic> = Vec::new();
        let mut start = 0.0f32;
        for (index, cubic) in cubics.iter().enumerate() {
            if outline_progress[index + 1] - outline_progress[index] > DISTANCE_EPSILON {
                measured.push(MeasuredCubic::new(
                    *cubic,
                    start,
                    outline_progress[index + 1],
                ));
                start = outline_progress[index + 1];
            }
        }
        if let Some(last) = measured.last_mut() {
            last.end = 1.0;
        }
        Self {
            features,
            cubics: measured,
        }
    }

    /// Rotates the outline so it starts at outline progress `cut`.
    #[must_use]
    pub(super) fn cut_and_shift(&self, cutting_point: f32) -> Self {
        if cutting_point < DISTANCE_EPSILON {
            return self.clone();
        }
        let target_index = self
            .cubics
            .iter()
            .position(|c| cutting_point >= c.start && cutting_point <= c.end)
            .unwrap_or(0);
        let target = &self.cubics[target_index];
        let (b1, b2) = target.cut_at_progress(cutting_point);

        let mut ret_cubics: Vec<Cubic> = vec![b2.cubic];
        for i in 1..self.cubics.len() {
            ret_cubics.push(self.cubics[(i + target_index) % self.cubics.len()].cubic);
        }
        ret_cubics.push(b1.cubic);

        let mut ret_progress: Vec<f32> = Vec::with_capacity(self.cubics.len() + 2);
        for index in 0..self.cubics.len() + 2 {
            ret_progress.push(match index {
                0 => 0.0,
                last if last == self.cubics.len() + 1 => 1.0,
                _ => {
                    let cubic_index = (target_index + index - 1) % self.cubics.len();
                    positive_modulo(self.cubics[cubic_index].end - cutting_point, 1.0)
                }
            });
        }
        let features = self
            .features
            .iter()
            .map(|f| ProgressableFeature {
                progress: positive_modulo(f.progress - cutting_point, 1.0),
                feature: f.feature.clone(),
            })
            .collect();
        Self::from_parts(features, ret_cubics, ret_progress)
    }
}

/// Approximate cubic length: polyline through the points at `t = 1/3,
/// 2/3, 1` (three segments).
#[must_use]
pub(super) fn measure_cubic(cubic: Cubic) -> f32 {
    closest_progress_to(cubic, f32::INFINITY).1
}

/// Parameter at which cumulative measured length `m` is reached.
#[must_use]
pub(super) fn find_cut_point(cubic: Cubic, m: f32) -> f32 {
    closest_progress_to(cubic, m).0
}

fn closest_progress_to(cubic: Cubic, threshold: f32) -> (f32, f32) {
    const SEGMENTS: usize = 3;
    let mut total = 0.0f32;
    let mut remainder = threshold;
    let mut prev: Vec2 = cubic.anchor0();
    for i in 1..=SEGMENTS {
        let progress = usize_to_f32(i) / usize_to_f32(SEGMENTS);
        let point = cubic.point_on_curve(progress);
        let segment = (point - prev).length();
        if segment >= remainder {
            let t = progress - (1.0 - remainder / segment) / usize_to_f32(SEGMENTS);
            return (t, threshold);
        }
        remainder -= segment;
        total += segment;
        prev = point;
    }
    (1.0, total)
}
