//! Cubic easing helpers for the context-menu animation.
//!
//! Each helper delegates to a canonical foundation `EasingCurve` variant,
//! so the context-menu curves share the foundation control points, period,
//! and clamp and non-finite handling.

// ── Cubic easing helpers ────────────────────────────────────────────────
//
// All four helpers delegate to the canonical foundation
// [`EasingCurve`] variants (identical control points / period,
// identical clamp / non-finite handling in the shared solver).

use bevy_ui_foundation::{DEFAULT_ELASTIC_PERIOD, EasingCurve};

/// `Curves.easeOutBack` = `Cubic(0.175, 0.885, 0.32, 1.275)` (overshoots).
pub(super) fn ease_out_back(t: f32) -> f32 {
    EasingCurve::EaseOutBack.ease(t)
}

/// `Curves.easeInBack` = `Cubic(0.6, -0.28, 0.735, 0.045)` (undershoots).
pub(super) fn ease_in_back(t: f32) -> f32 {
    EasingCurve::EaseInBack.ease(t)
}

/// `Curves.easeOutSine` = `Cubic(0.39, 0.575, 0.565, 1)` (the popup
/// preview growth segment, `cupertino/context_menu.dart:701`).
pub(super) fn ease_out_sine(t: f32) -> f32 {
    EasingCurve::EaseOutSine.ease(t)
}

/// `Curves.elasticIn` with period `0.4`, for the drag spring-back.
///
/// Flutter uses it for the open-menu drag spring-back
/// (`_moveCurvedAnimation`, `cupertino/context_menu.dart:1279`).
/// The offset collapses quickly, then oscillates around home with
/// decaying amplitude.
///
/// Delegates to the foundation `ElasticInCurve(0.4)`
/// (`animation/curves.dart:1341,1350`):
/// `-2^(10(t-1)) * sin(((t-1) - period/4) * 2π / period)`.
pub(super) fn ease_in_elastic(t: f32) -> f32 {
    EasingCurve::elastic_in(DEFAULT_ELASTIC_PERIOD).ease(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cubic_easings_delegate_to_foundation_variants() {
        for t in [0.0, 0.25, 0.5, 0.75, 1.0] {
            assert_eq!(ease_out_back(t), EasingCurve::EaseOutBack.ease(t), "t={t}");
            assert_eq!(ease_in_back(t), EasingCurve::EaseInBack.ease(t), "t={t}");
            assert_eq!(ease_out_sine(t), EasingCurve::EaseOutSine.ease(t), "t={t}");
        }
        // Shared-solver edge behaviour (clamp / non-finite) is unchanged.
        assert_eq!(ease_out_back(-1.0), 0.0);
        assert_eq!(ease_in_back(2.0), 1.0);
        assert_eq!(ease_out_back(f32::NAN), 0.0);
        assert_eq!(ease_in_elastic(0.0), 0.0);
        assert_eq!(ease_in_elastic(1.0), 1.0);
    }

    #[test]
    fn ease_in_elastic_delegates_to_foundation_curve() {
        // CUP-01: the former local formula used `2^(-10t-10)`, which is
        // ≈0 for every `0<t<1`, so the drag spring-back collapsed in one
        // frame instead of overshooting past home. The foundation curve
        // is Flutter's `ElasticInCurve.transformInternal`
        // (`animation/curves.dart:1347-1351`, period 0.4).
        let foundation = EasingCurve::elastic_in(DEFAULT_ELASTIC_PERIOD);
        for t in [0.1, 0.25, 0.5, 0.6, 0.75, 0.8, 0.9, 0.95] {
            assert_eq!(ease_in_elastic(t), foundation.ease(t), "t={t}");
        }
        // Exact midpoint-region values of `-2^(10(t-1)) *
        // sin(((t-1)-0.1) * 2π / 0.4)` at period 0.4: the sine factor is
        // `-1` at t=0.6 (`0.0625`), the curve undershoots to `-0.25` at
        // t=0.8 and crosses zero again at t=0.9.
        assert!((ease_in_elastic(0.6) - 0.0625).abs() < 1e-5);
        assert!((ease_in_elastic(0.8) + 0.25).abs() < 1e-5);
        assert!(ease_in_elastic(0.9).abs() < 1e-5);
        assert_eq!(ease_in_elastic(0.0), 0.0);
        assert_eq!(ease_in_elastic(1.0), 1.0);
    }
}
