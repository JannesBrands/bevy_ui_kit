//! Shared fixed-capacity pointer sample history for gesture recognizers
//! (INT-02; Flutter `VelocityTracker`, `gestures/velocity_tracker.dart`:
//! least-squares estimate over at most 20 samples).
//!
//! Long-press and scale recognizers previously used two-sample finite
//! differences; this history feeds the same
//! [`crate::scroll::estimate_velocity_with_kind`] least-squares
//! estimator drag recognizers use (`VelocityTrackerKind::LeastSquares`).

use super::gesture_types::VelocityTrackerKind;
use crate::scroll::estimate_velocity_with_kind;
use bevy::math::Vec2;

/// Flutter `VelocityTracker` history cap (`_historySize = 20`,
/// `gestures/velocity_tracker.dart`).
pub(super) const GESTURE_VELOCITY_HISTORY_SIZE: usize = 20;

/// Fixed-capacity ring of `(time_secs, position)` samples, oldest first.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct GestureVelocityHistory {
    /// Sample storage; only `0..len` is valid.
    samples: [(f32, Vec2); GESTURE_VELOCITY_HISTORY_SIZE],
    /// Number of valid samples (`<= GESTURE_VELOCITY_HISTORY_SIZE`).
    len: usize,
}

impl Default for GestureVelocityHistory {
    fn default() -> Self {
        Self::new()
    }
}

impl GestureVelocityHistory {
    /// Creates an empty history.
    #[must_use]
    pub(super) const fn new() -> Self {
        Self {
            samples: [(0.0, Vec2::ZERO); GESTURE_VELOCITY_HISTORY_SIZE],
            len: 0,
        }
    }

    /// Clears all retained samples.
    pub(super) const fn clear(&mut self) {
        self.len = 0;
    }

    /// Appends one sample, dropping the oldest when the 20-sample cap
    /// is reached. Non-finite times/positions are ignored.
    #[allow(
        clippy::cast_possible_truncation,
        reason = "gesture timestamps are elapsed seconds in a small UI session; the estimator itself operates on f32 sample times"
    )]
    pub(super) fn push(&mut self, time_secs: f64, position: Vec2) {
        if !time_secs.is_finite() || !position.is_finite() {
            return;
        }
        let sample = (time_secs as f32, position);
        if self.len < GESTURE_VELOCITY_HISTORY_SIZE {
            self.samples[self.len] = sample;
            self.len += 1;
            return;
        }
        for index in 1..GESTURE_VELOCITY_HISTORY_SIZE {
            self.samples[index - 1] = self.samples[index];
        }
        self.samples[GESTURE_VELOCITY_HISTORY_SIZE - 1] = sample;
    }

    /// Least-squares velocity at `now_secs` (`VelocityTrackerKind::
    /// LeastSquares`), zero with fewer than the estimator's minimum
    /// samples or after a stop gap, matching Flutter's
    /// `VelocityTracker.getVelocityEstimate()`.
    #[allow(
        clippy::cast_possible_truncation,
        reason = "matches the f32 sample timestamps stored by push"
    )]
    #[must_use]
    pub(super) fn estimate(&self, now_secs: f64) -> Vec2 {
        let now = if now_secs.is_finite() {
            now_secs as f32
        } else {
            f32::NAN
        };
        estimate_velocity_with_kind(
            &self.samples[..self.len],
            now,
            VelocityTrackerKind::LeastSquares,
        )
        .velocity
    }
}

#[cfg(test)]
mod tests {
    use super::GestureVelocityHistory;
    use bevy::math::Vec2;

    #[test]
    #[allow(
        clippy::cast_possible_truncation,
        reason = "test sample indices are tiny values converted to f32"
    )]
    fn history_caps_at_twenty_and_uses_least_squares() {
        let mut history = GestureVelocityHistory::new();
        // Linear motion x = 100*t over three samples inside the
        // 100 ms LSQ horizon: derivative is 100 px/s.
        history.push(0.0, Vec2::new(0.0, 0.0));
        history.push(0.04, Vec2::new(4.0, 0.0));
        history.push(0.08, Vec2::new(8.0, 0.0));
        assert!((history.estimate(0.08).x - 100.0).abs() < 0.01);
        // Fewer than three samples -> LSQ zero (unchanged drag tracker
        // semantics; the previous two-sample shortcut is gone).
        let mut two = GestureVelocityHistory::new();
        two.push(0.0, Vec2::ZERO);
        two.push(0.04, Vec2::new(4.0, 0.0));
        assert_eq!(two.estimate(0.04), Vec2::ZERO);
        // History cap: push 25 samples, the oldest five are evicted but
        // the newest three still estimate the same slope.
        for index in 0..25 {
            let t = f64::from(index) * 0.01;
            history.push(t, Vec2::new(100.0 * t as f32, 0.0));
        }
        assert!((history.estimate(0.24).x - 100.0).abs() < 0.5);
        history.clear();
        assert_eq!(history.estimate(1.0), Vec2::ZERO);
    }
}
