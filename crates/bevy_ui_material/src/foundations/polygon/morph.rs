//! Portions of this file are a port of androidx graphics-shapes.
//! Copyright The Android Open Source Project, Apache-2.0.
//! See `THIRD_PARTY_NOTICES.md` in the crate root.

use super::cubic::Cubic;
use super::mapping::feature_mapper;
use super::measure::MeasuredPolygon;
use super::point::{ANGLE_EPSILON, positive_modulo};
use super::rounded::RoundedPolygon;

/// A morph between two rounded polygons: matched cubic pairs cut so
/// both outlines correspond pair by pair. Interpolating a pair at any
/// progress (including outside `0..=1`) gives the morphed outline.
#[derive(Debug, Clone)]
pub(crate) struct Morph {
    pairs: Vec<(Cubic, Cubic)>,
}

impl Morph {
    /// Matches the two polygons' cubics pair by pair.
    #[must_use]
    pub(crate) fn new(start: &RoundedPolygon, end: &RoundedPolygon) -> Self {
        Self {
            pairs: match_polygons(start, end),
        }
    }

    /// Matched `(start, end)` cubic pairs.
    #[must_use]
    pub(crate) fn pairs(&self) -> &[(Cubic, Cubic)] {
        &self.pairs
    }

    #[cfg(test)]
    /// Interpolated cubics at `progress`, closed into a loop.
    #[must_use]
    pub(crate) fn as_cubics(&self, progress: f32) -> Vec<Cubic> {
        let mut out: Vec<Cubic> = Vec::with_capacity(self.pairs.len());
        let mut first: Option<Cubic> = None;
        let mut last: Option<Cubic> = None;
        for &(a, b) in &self.pairs {
            let cubic = a.interpolate(b, progress);
            if first.is_none() {
                first = Some(cubic);
            }
            if let Some(prev) = last.take() {
                out.push(prev);
            }
            last = Some(cubic);
        }
        if let (Some(last), Some(first)) = (last, first) {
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
        }
        out
    }
}

fn match_polygons(p1: &RoundedPolygon, p2: &RoundedPolygon) -> Vec<(Cubic, Cubic)> {
    let measured1 = MeasuredPolygon::measure(p1);
    let measured2 = MeasuredPolygon::measure(p2);
    let mapper = feature_mapper(&measured1.features, &measured2.features);
    let cut_point = mapper.map(0.0);
    let bs1 = &measured1;
    let bs2 = measured2.cut_and_shift(cut_point);

    let mut ret: Vec<(Cubic, Cubic)> = Vec::new();
    let bs1_cubics: Vec<_> = bs1.cubics().to_vec();
    let bs2_cubics: Vec<_> = bs2.cubics().to_vec();
    let mut cur1 = bs1_cubics.first().copied();
    let mut cur2 = bs2_cubics.first().copied();
    let mut next1 = 1usize;
    let mut next2 = 1usize;
    while let (Some(m1), Some(m2)) = (cur1, cur2) {
        let b1a = if next1 == bs1_cubics.len() {
            1.0
        } else {
            m1.end
        };
        let b2a = if next2 == bs2_cubics.len() {
            1.0
        } else {
            mapper.map_back(positive_modulo(m2.end + cut_point, 1.0))
        };
        let minb = b1a.min(b2a);

        let (seg1, new1) = if b1a > minb + ANGLE_EPSILON {
            let (cut_first, cut_rest) = m1.cut_at_progress(minb);
            (cut_first, Some(cut_rest))
        } else {
            let next = bs1_cubics.get(next1).copied();
            next1 += 1;
            (m1, next)
        };
        let (seg2, new2) = if b2a > minb + ANGLE_EPSILON {
            let seg_cut = positive_modulo(mapper.map(minb) - cut_point, 1.0);
            let (cut_first, cut_rest) = m2.cut_at_progress(seg_cut);
            (cut_first, Some(cut_rest))
        } else {
            let next = bs2_cubics.get(next2).copied();
            next2 += 1;
            (m2, next)
        };
        ret.push((seg1.cubic, seg2.cubic));
        cur1 = new1;
        cur2 = new2;
    }
    debug_assert!(cur1.is_none() && cur2.is_none());
    ret
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::foundations::polygon::shapes::loading_shapes;

    #[test]
    fn morph_cubics_match_reference() {
        let text = include_str!("../../../tests/fixtures/loading_morph_cubics.json");
        let numbers: Vec<f32> = text
            .split(|c: char| !(c.is_ascii_digit() || c == '-' || c == '.' || c == 'e'))
            .filter(|s| !s.is_empty() && *s != "-")
            .filter_map(|s| s.parse::<f32>().ok())
            .collect();
        // Skip factor + 7 counts.
        let values = &numbers[8..];
        let expected_counts = [58usize, 28, 22, 44, 48, 24, 48];
        let shapes = loading_shapes();
        assert_eq!(shapes.len(), 7);
        let mut cursor = 0usize;
        let mut max_diff = 0.0f32;
        let mut max_where = String::new();
        for (morph_index, _) in expected_counts.iter().enumerate() {
            let start = shapes[morph_index].clone();
            let end = shapes[(morph_index + 1) % 7].clone();
            let morph = Morph::new(&start, &end);
            assert_eq!(
                morph.as_cubics(0.0).len(),
                expected_counts[morph_index],
                "morph {morph_index} cubic count"
            );
            for progress in [0.0f32, 0.5, 1.0] {
                for (cubic_index, cubic) in morph.as_cubics(progress).iter().enumerate() {
                    for (value_index, value) in cubic.points.iter().enumerate() {
                        let expected = values[cursor];
                        cursor += 1;
                        let diff = (value - expected).abs();
                        if diff > max_diff {
                            max_diff = diff;
                            max_where = format!(
                                "morph {morph_index} progress {progress} cubic {cubic_index} \
                                 value {value_index}: got {value}, expected {expected}"
                            );
                        }
                    }
                }
            }
        }
        assert_eq!(cursor, values.len(), "fixture fully consumed");
        assert!(max_diff <= 1e-3, "max diff {max_diff} at {max_where}");
    }
}
