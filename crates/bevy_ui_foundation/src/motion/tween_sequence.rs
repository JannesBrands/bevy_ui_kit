//! Weighted tween sequences mirroring Flutter's `TweenSequence`
//! (`animation/tween_sequence.dart:45-119`).
//!
//! A [`TweenSequence`] is a stateless evaluator: each item owns a slice of
//! the unit interval proportional to its weight, and evaluating the
//! sequence at `t` delegates to the owning item's tween at the item-local
//! progress.
//!
//! Items are heterogeneous tweens behind the [`Animatable`] trait
//! (Flutter's `Animatable<T>`), so linear, constant, int and curved
//! segments can be mixed in one sequence.
//!
//! Curve chaining (`.chain(CurveTween(...))` in Flutter) is deliberately
//! not modelled: hosts that need a curved segment wrap it in a small
//! `Animatable` implementation of their own or pre-evaluate through
//! [`crate::motion::Tween::evaluate`]-style helpers.

use super::timed::{ColorTween, ConstantTween, IntTween, RectTween, SizeTween, StepTween, Tween};
use bevy::color::Color;
use bevy::math::Vec2;

/// A value-producing interpolation evaluated at linear progress `t`,
/// mirroring Flutter's `Animatable<T>`
/// (`animation/tween.dart:40-71`).
///
/// Implemented for the foundation tween types ([`Tween`], [`ColorTween`],
/// [`IntTween`], [`StepTween`], [`SizeTween`], [`RectTween`], and
/// [`ConstantTween<T>`] for `T: Clone`); hosts may implement it for their
/// own segment tweens.
pub trait Animatable<T> {
    /// Returns the value at linear progress `t` (Flutter's `transform`).
    fn transform(&self, t: f32) -> T;
}

impl Animatable<f32> for Tween {
    fn transform(&self, t: f32) -> f32 {
        // Dereferencing to a value receiver resolves the inherent method.
        (*self).transform(t)
    }
}

impl Animatable<Color> for ColorTween {
    fn transform(&self, t: f32) -> Color {
        (*self).transform(t)
    }
}

impl Animatable<i64> for IntTween {
    fn transform(&self, t: f32) -> i64 {
        (*self).transform(t)
    }
}

impl Animatable<i64> for StepTween {
    fn transform(&self, t: f32) -> i64 {
        (*self).transform(t)
    }
}

impl Animatable<Vec2> for SizeTween {
    fn transform(&self, t: f32) -> Vec2 {
        (*self).transform(t)
    }
}

impl Animatable<(Vec2, Vec2)> for RectTween {
    fn transform(&self, t: f32) -> (Vec2, Vec2) {
        (*self).transform(t)
    }
}

impl<T: Clone> Animatable<T> for ConstantTween<T> {
    fn transform(&self, _t: f32) -> T {
        self.value.clone()
    }
}

/// One weighted segment of a [`TweenSequence`].
///
/// Mirrors Flutter's `TweenSequenceItem`
/// (`animation/tween_sequence.dart:121-150`): the segment's tween produces
/// the sequence value while `t` is inside the interval carved out by
/// `weight`'s share of the total weight.
pub struct TweenSequenceItem<T> {
    /// Share of the sequence duration this segment occupies; only finite
    /// positive weights are kept (see [`TweenSequence::new`]).
    pub weight: f32,
    tween: Box<dyn Animatable<T>>,
}

impl<T> TweenSequenceItem<T> {
    /// Creates an item from a tween and its `weight` (Flutter asserts
    /// `weight > 0.0`; here a non-finite or non-positive weight makes
    /// [`TweenSequence::new`] drop the item).
    #[must_use]
    pub fn new(tween: impl Animatable<T> + 'static, weight: f32) -> Self {
        Self {
            weight,
            tween: Box::new(tween),
        }
    }

    /// Creates a hold segment that yields `value` unchanged (Flutter's
    /// `ConstantTween` item).
    #[must_use]
    pub fn constant(value: T, weight: f32) -> Self
    where
        T: Clone + 'static,
    {
        Self::new(ConstantTween::new(value), weight)
    }

    /// Evaluates this segment's tween at item-local progress `t`.
    fn transform(&self, t: f32) -> T {
        self.tween.transform(t)
    }
}

/// A weighted sequence of tweens evaluated as one interpolation,
/// mirroring Flutter's `TweenSequence<T>`
/// (`animation/tween_sequence.dart:45-102`).
///
/// Intervals are normalized by the total weight, with the last segment's
/// end pinned to exactly `1.0` (Flutter's construction,
/// `animation/tween_sequence.dart:60-68`), so the normalized weights
/// always sum to `1`.
///
/// Evaluation clamps `t` into `0.0..=1.0` and a non-finite `t` evaluates
/// at the start (Flutter asserts the range instead). An empty sequence —
/// no items, or every weight invalid — evaluates to `T::default()` at
/// every progress.
pub struct TweenSequence<T: Default> {
    items: Vec<TweenSequenceItem<T>>,
    intervals: Vec<(f32, f32)>,
    total_weight: f32,
}

impl<T: Default> TweenSequence<T> {
    /// Builds a sequence from weighted items, dropping items whose weight
    /// is not finite and positive.
    #[must_use]
    pub fn new(items: Vec<TweenSequenceItem<T>>) -> Self {
        let items: Vec<TweenSequenceItem<T>> = items
            .into_iter()
            .filter(|item| item.weight.is_finite() && item.weight > 0.0)
            .collect();
        let total_weight: f32 = items.iter().map(|item| item.weight).sum();
        let mut intervals = Vec::with_capacity(items.len());
        let mut start = 0.0_f32;
        let last = items.len().saturating_sub(1);
        for (index, item) in items.iter().enumerate() {
            let end = if index == last || total_weight <= 0.0 {
                1.0
            } else {
                start + item.weight / total_weight
            };
            intervals.push((start, end));
            start = end;
        }
        Self {
            items,
            intervals,
            total_weight,
        }
    }

    /// Number of segments kept after weight filtering.
    #[must_use]
    pub const fn item_count(&self) -> usize {
        self.items.len()
    }

    /// Sum of the kept items' weights (before normalization).
    #[must_use]
    pub const fn total_weight(&self) -> f32 {
        self.total_weight
    }

    /// Normalized `[start, end)` interval of each segment; the lengths
    /// sum to `1.0` and the last interval ends exactly at `1.0`.
    #[must_use]
    pub fn intervals(&self) -> &[(f32, f32)] {
        &self.intervals
    }

    /// Evaluates the sequence at linear progress `t` (Flutter's
    /// `transform`): the segment whose interval contains `t` evaluates
    /// its tween at the item-local progress. `t = 1.0` evaluates the last
    /// segment at `1.0`, exactly as in Flutter.
    #[must_use]
    pub fn transform(&self, t: f32) -> T {
        let Some(first) = self.items.first() else {
            return T::default();
        };
        if !t.is_finite() || t <= 0.0 {
            return first.transform(0.0);
        }
        let Some(last) = self.items.last() else {
            return T::default();
        };
        if t >= 1.0 {
            return last.transform(1.0);
        }
        for (index, &(start, end)) in self.intervals.iter().enumerate() {
            if t >= start
                && t < end
                && let Some(item) = self.items.get(index)
            {
                let local = (t - start) / (end - start);
                return item.transform(local);
            }
        }
        // Unreachable for normalized intervals; keeps float drift safe.
        last.transform(1.0)
    }
}

impl TweenSequence<f32> {
    /// Returns the flipped sequence (Flutter's `FlippedTweenSequence`):
    /// evaluating it at `t` yields `1 - self(1 - t)`, assuming the
    /// sequence values lie in `0.0..=1.0`.
    #[must_use]
    pub const fn flipped(self) -> FlippedTweenSequence {
        FlippedTweenSequence { inner: self }
    }
}

/// A [`TweenSequence<f32>`] flipped both horizontally and vertically.
///
/// Mirrors Flutter's `FlippedTweenSequence`
/// (`animation/tween_sequence.dart:106-119`): `transform(t)` is
/// `1 - sequence(1 - t)`. The sequence values are assumed to lie in
/// `0.0..=1.0`, as in Flutter.
pub struct FlippedTweenSequence {
    inner: TweenSequence<f32>,
}

impl FlippedTweenSequence {
    /// Creates a flipped sequence from weighted items.
    #[must_use]
    pub fn new(items: Vec<TweenSequenceItem<f32>>) -> Self {
        Self {
            inner: TweenSequence::new(items),
        }
    }

    /// Evaluates the flipped sequence at linear progress `t`.
    #[must_use]
    pub fn transform(&self, t: f32) -> f32 {
        1.0 - self.inner.transform(1.0 - t)
    }
}

#[cfg(test)]
mod tests {
    use super::{FlippedTweenSequence, TweenSequence, TweenSequenceItem};
    use crate::motion::timed::{ConstantTween, SizeTween, Tween};
    use bevy::math::Vec2;

    /// Flutter's documented example (`animation/tween_sequence.dart:20-44`)
    /// without the curve chain: 5 → 10 over 40%, hold 10 over 20%, back to
    /// 5 over 40%.
    fn flutter_example() -> TweenSequence<f32> {
        TweenSequence::new(vec![
            TweenSequenceItem::new(Tween::new(5.0, 10.0), 40.0),
            TweenSequenceItem::constant(10.0, 20.0),
            TweenSequenceItem::new(Tween::new(10.0, 5.0), 40.0),
        ])
    }

    #[test]
    fn sequence_weights_normalize_to_one() {
        let sequence = flutter_example();
        assert_eq!(sequence.item_count(), 3);
        assert!((sequence.total_weight() - 100.0).abs() < 1e-5);
        let expected = [(0.0, 0.4), (0.4, 0.6), (0.6, 1.0)];
        assert_eq!(sequence.intervals().len(), expected.len());
        for ((start, end), (exp_start, exp_end)) in sequence.intervals().iter().zip(expected.iter())
        {
            assert!((start - exp_start).abs() < 1e-6, "start {start}");
            assert!((end - exp_end).abs() < 1e-6, "end {end}");
        }
        let length_sum: f32 = sequence
            .intervals()
            .iter()
            .map(|(start, end)| end - start)
            .sum();
        assert!((length_sum - 1.0).abs() < 1e-6, "length sum {length_sum}");
    }

    #[test]
    fn sequence_evaluates_each_segment() {
        let sequence = flutter_example();
        let close = |actual: f32, expected: f32| (actual - expected).abs() < 1e-5;
        assert!(close(sequence.transform(0.0), 5.0), "t=0");
        assert!(
            close(sequence.transform(0.2), 7.5),
            "first segment midpoint"
        );
        assert!(close(sequence.transform(0.5), 10.0), "hold segment");
        assert!(close(sequence.transform(0.8), 7.5), "last segment midpoint");
        assert!(close(sequence.transform(1.0), 5.0), "t=1 last segment end");
    }

    #[test]
    fn flipped_sequence_mirrors_both_axes() {
        let sequence = TweenSequence::new(vec![
            TweenSequenceItem::new(Tween::new(0.0, 0.5), 1.0),
            TweenSequenceItem::constant(0.5, 1.0),
        ]);
        let flipped = FlippedTweenSequence::new(vec![
            TweenSequenceItem::new(Tween::new(0.0, 0.5), 1.0),
            TweenSequenceItem::constant(0.5, 1.0),
        ]);
        // Gold point: flipped(0.25) = 1 - sequence(0.75) = 1 - 0.5.
        assert!((flipped.transform(0.25) - 0.5).abs() < 1e-6);
        for t in [0.0_f32, 0.13, 0.25, 0.5, 0.87, 1.0] {
            let expected = 1.0 - sequence.transform(1.0 - t);
            let actual = flipped.transform(t);
            assert!((actual - expected).abs() < 1e-6, "t={t}");
        }
        // The `flipped()` constructor helper agrees with the type.
        assert!((sequence.flipped().transform(0.25) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn sequence_drops_invalid_weights_and_handles_empty() {
        let sequence: TweenSequence<Vec2> = TweenSequence::new(vec![
            TweenSequenceItem::new(SizeTween::new(Vec2::ZERO, Vec2::ONE), 0.0),
            TweenSequenceItem::new(ConstantTween::new(Vec2::ONE), 2.0),
            TweenSequenceItem::new(SizeTween::new(Vec2::ZERO, Vec2::ONE), f32::NAN),
        ]);
        assert_eq!(sequence.item_count(), 1);
        assert_eq!(sequence.transform(0.5), Vec2::ONE);
        let empty: TweenSequence<f32> = TweenSequence::new(vec![]);
        assert_eq!(empty.transform(0.5), 0.0);
    }

    #[test]
    fn sequence_clamps_out_of_range_progress() {
        let sequence = flutter_example();
        assert!((sequence.transform(-1.0) - 5.0).abs() < 1e-6);
        assert!((sequence.transform(2.0) - 5.0).abs() < 1e-6);
        assert!((sequence.transform(f32::NAN) - 5.0).abs() < 1e-6);
    }
}
