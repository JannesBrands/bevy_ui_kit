//! Material Design 3 motion tokens: easing curves, durations, and springs.
//!
//! The duration/easing pairs stay available for cross-platform parity, while
//! the Expressive and Standard spring presets describe motion as physics
//! (stiffness and damping ratio). [`MotionTokens::effective_secs`] implements
//! the Reduced Motion rule as an instant (zero-duration) collapse, matching
//! Flutter's `MediaQuery.disableAnimations`.
//!
//! [`EasingToken`] holds the six official Material Design 3 curves plus
//! Flutter's `Easing.linear` and the three deprecated Material 2 `legacy`
//! aliases, so every curve named by `material/motion.dart` is available.
//!
//! [`EasingToken::EmphasizedCubic`] is Material's `ThreePointCubic`
//! (`Curves.easeInOutCubicEmphasized`): an accelerating first segment and a
//! decelerating second segment that meet at `(0.166666, 0.4)`. It therefore
//! cannot be described by a single `[x1, y1, x2, y2]` set; use
//! [`EasingToken::geometry`] when the full definition is needed.
//!
//! # Naming vs. foundation `EasingCurve`
//!
//! The word "emphasized" is shifted by one between the two enums — this
//! collision previously hid behind the old `EasingToken::Emphasized` name:
//!
//! | MD3 `EasingToken` | Foundation `EasingCurve` | Curve |
//! |-------------------|--------------------------|-------|
//! | `EmphasizedCubic` | `EmphasizedCubic` | Flutter three-point cubic through `(0.166666, 0.4)` |
//! | `Standard` | `Emphasized` | `cubic-bezier(0.2, 0.0, 0.0, 1.0)` (M3 standard) |
//! | `Legacy` | `FastOutSlowIn` | `cubic-bezier(0.4, 0.0, 0.2, 1.0)` |
//! | `Linear` | `Linear` | `cubic-bezier(0.0, 0.0, 1.0, 1.0)` |
//!
//! `EmphasizedDecelerate`/`EmphasizedAccelerate` are the two segments of
//! the three-point cubic and have no single-curve foundation equivalent;
//! `LegacyAccelerate`/`LegacyDecelerate` and `StandardDecelerate`/
//! `StandardAccelerate` likewise map only to `EasingCurve::Cubic([...])`.

use crate::u32_to_f32;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// Control points of Flutter's `Curves.fastOutSlowIn`
/// (`cubic-bezier(0.4, 0.0, 0.2, 1.0)`, `material/motion.dart`).
///
/// This is the single source for the curve Flutter's `Material` widget uses
/// for shape, colour, elevation, and palette animations; the M3
/// [`EasingToken::Legacy`] token describes the same cubic. Effect runtimes
/// that sample Flutter's curve directly alias this constant instead of
/// repeating the literal.
pub const FAST_OUT_SLOW_IN: [f32; 4] = [0.4, 0.0, 0.2, 1.0];

/// Control points of Flutter's `Curves.ease` / CSS `ease`
/// (`cubic-bezier(0.25, 0.1, 0.25, 1.0)`).
///
/// Single source for the literal formerly repeated at picker, tab, and
/// ripple call sites; foundation equivalent:
/// `EasingCurve::Ease.cubic_points() == Some(EASE)`.
pub const EASE: [f32; 4] = [0.25, 0.1, 0.25, 1.0];

/// A Material easing curve.
///
/// The first six variants are the official Material Design 3 tokens; the
/// remaining four mirror Flutter's `Easing.linear` and the deprecated Material 2
/// `Easing.legacy*` aliases so every curve named by
/// `flutter/lib/src/material/motion.dart` has an equivalent.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum EasingToken {
    /// Emphasized cubic, Material's `ThreePointCubic`
    /// (`Curves.easeInOutCubicEmphasized`); foundation
    /// `EasingCurve::EmphasizedCubic`. Not to be confused with foundation
    /// `EasingCurve::Emphasized`, which is this enum's [`Self::Standard`]
    /// (see the module-level mapping table).
    #[default]
    EmphasizedCubic,
    /// Emphasized decelerate, `cubic-bezier(0.05, 0.7, 0.1, 1.0)`.
    EmphasizedDecelerate,
    /// Emphasized accelerate, `cubic-bezier(0.3, 0.0, 0.8, 0.15)`.
    EmphasizedAccelerate,
    /// Standard, `cubic-bezier(0.2, 0.0, 0.0, 1.0)`.
    Standard,
    /// Standard decelerate, `cubic-bezier(0.0, 0.0, 0.0, 1.0)`.
    StandardDecelerate,
    /// Standard accelerate, `cubic-bezier(0.3, 0.0, 1.0, 1.0)`.
    StandardAccelerate,
    /// Linear, `cubic-bezier(0.0, 0.0, 1.0, 1.0)`.
    Linear,
    /// Deprecated Material 2 legacy curve, `cubic-bezier(0.4, 0.0, 0.2, 1.0)`.
    Legacy,
    /// Deprecated Material 2 legacy accelerate, `cubic-bezier(0.4, 0.0, 1.0, 1.0)`.
    LegacyAccelerate,
    /// Deprecated Material 2 legacy decelerate, `cubic-bezier(0.0, 0.0, 0.2, 1.0)`.
    LegacyDecelerate,
}

/// The cubic geometry of an [`EasingToken`].
///
/// A token is either one cubic bezier ([`Self::second`] is `None`) or
/// Material's `ThreePointCubic`, two cubic segments that meet at
/// [`Self::midpoint`]. Control points are normalised per segment, so a segment
/// maps its local `0.0..=1.0` progress onto the full curve range.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct EasingGeometry {
    /// First cubic segment as `[x1, y1, x2, y2]`.
    pub first: [f32; 4],
    /// Second cubic segment as `[x1, y1, x2, y2]` for a `ThreePointCubic`.
    pub second: Option<[f32; 4]>,
    /// Point where the two segments meet, as `[x, y]`.
    ///
    /// Ignored for single-cubic tokens.
    pub midpoint: [f32; 2],
}

impl EasingGeometry {
    /// Builds a single-cubic geometry.
    const fn cubic(control_points: [f32; 4]) -> Self {
        Self {
            first: control_points,
            second: None,
            midpoint: [1.0, 1.0],
        }
    }

    /// Builds a `ThreePointCubic` geometry from its two normalised segments.
    const fn three_point(first: [f32; 4], second: [f32; 4], midpoint: [f32; 2]) -> Self {
        Self {
            first,
            second: Some(second),
            midpoint,
        }
    }
}

impl EasingToken {
    /// Every easing curve in stable order.
    pub const ALL: [Self; 10] = [
        Self::EmphasizedCubic,
        Self::EmphasizedDecelerate,
        Self::EmphasizedAccelerate,
        Self::Standard,
        Self::StandardDecelerate,
        Self::StandardAccelerate,
        Self::Linear,
        Self::Legacy,
        Self::LegacyAccelerate,
        Self::LegacyDecelerate,
    ];

    /// Returns the cubic geometry used to evaluate this curve.
    ///
    /// Material's `EmphasizedCubic` curve is a `ThreePointCubic` whose segments meet
    /// at `(0.166666, 0.4)`. Its first segment is the Emphasized Accelerate
    /// cubic and its second segment the Emphasized Decelerate cubic, each
    /// normalised to a `0.0..=1.0` local range.
    #[must_use]
    pub const fn geometry(self) -> EasingGeometry {
        match self {
            Self::EmphasizedCubic => EasingGeometry::three_point(
                [0.3, 0.0, 0.8, 0.15],
                [0.05, 0.7, 0.1, 1.0],
                [0.166_666, 0.4],
            ),
            Self::EmphasizedDecelerate => EasingGeometry::cubic([0.05, 0.7, 0.1, 1.0]),
            Self::EmphasizedAccelerate => EasingGeometry::cubic([0.3, 0.0, 0.8, 0.15]),
            Self::Standard => EasingGeometry::cubic([0.2, 0.0, 0.0, 1.0]),
            Self::StandardDecelerate => EasingGeometry::cubic([0.0, 0.0, 0.0, 1.0]),
            Self::StandardAccelerate => EasingGeometry::cubic([0.3, 0.0, 1.0, 1.0]),
            Self::Linear => EasingGeometry::cubic([0.0, 0.0, 1.0, 1.0]),
            Self::Legacy => EasingGeometry::cubic(FAST_OUT_SLOW_IN),
            Self::LegacyAccelerate => EasingGeometry::cubic([0.4, 0.0, 1.0, 1.0]),
            Self::LegacyDecelerate => EasingGeometry::cubic([0.0, 0.0, 0.2, 1.0]),
        }
    }

    /// Returns the single-segment control points `[x1, y1, x2, y2]`.
    ///
    /// [`Self::EmphasizedCubic`] is a two-segment `ThreePointCubic`, which one
    /// four-element set cannot describe, so this returns `None` for it. Use
    /// [`Self::geometry`] when the full curve definition is required.
    #[must_use]
    pub const fn control_points(self) -> Option<[f32; 4]> {
        match self.geometry() {
            EasingGeometry {
                first,
                second: None,
                ..
            } => Some(first),
            _ => None,
        }
    }

    /// Samples the easing curve at normalized time `t` in `0.0..=1.0`.
    ///
    /// Values outside the range are clamped. The result is the eased progress
    /// and is not guaranteed to be monotonic for overshooting curves.
    #[must_use]
    pub fn sample(self, t: f32) -> f32 {
        let progress = t.clamp(0.0, 1.0);
        if progress.to_bits() == 0.0f32.to_bits() || progress.to_bits() == 1.0f32.to_bits() {
            return progress;
        }

        let geometry = self.geometry();
        let [midpoint_x, midpoint_y] = geometry.midpoint;
        let (control_points, offset_x, offset_y, scale_x, scale_y) = match geometry.second {
            Some(second) if progress >= midpoint_x => (
                second,
                midpoint_x,
                midpoint_y,
                1.0 - midpoint_x,
                1.0 - midpoint_y,
            ),
            Some(_) => (geometry.first, 0.0, 0.0, midpoint_x, midpoint_y),
            None => (geometry.first, 0.0, 0.0, 1.0, 1.0),
        };

        let scaled = ((progress - offset_x) / scale_x).clamp(0.0, 1.0);
        let [x1, y1, x2, y2] = control_points;
        bevy_ui_foundation::numeric::cubic_bezier_ease(x1, y1, x2, y2, scaled)
            .mul_add(scale_y, offset_y)
    }
}

/// Samples an arbitrary single-cubic easing curve at normalized time `t`.
///
/// `control_points` are the `[x1, y1, x2, y2]` control points of a cubic bezier
/// with endpoints `(0, 0)` and `(1, 1)` — the same notation as CSS
/// `cubic-bezier(...)` and Flutter's `Cubic`. Use this for curves that are not
/// Material easing tokens, for example Flutter's `Curves.fastOutSlowIn`
/// (`[0.4, 0.0, 0.2, 1.0]`), which `Material` uses for its elevation
/// animations.
///
/// `t` is clamped to `0.0..=1.0`; the endpoints map to `0.0` and `1.0`.
#[must_use]
pub fn sample_cubic(control_points: [f32; 4], t: f32) -> f32 {
    let [x1, y1, x2, y2] = control_points;
    bevy_ui_foundation::numeric::cubic_bezier_ease(x1, y1, x2, y2, t.clamp(0.0, 1.0))
}

/// One of the 16 Material Design 3 duration tokens.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum DurationToken {
    /// `50 ms`.
    Short1,
    /// `100 ms`.
    #[default]
    Short2,
    /// `150 ms`.
    Short3,
    /// `200 ms`.
    Short4,
    /// `250 ms`.
    Medium1,
    /// `300 ms`.
    Medium2,
    /// `350 ms`.
    Medium3,
    /// `400 ms`.
    Medium4,
    /// `450 ms`.
    Long1,
    /// `500 ms`.
    Long2,
    /// `550 ms`.
    Long3,
    /// `600 ms`.
    Long4,
    /// `700 ms`.
    ExtraLong1,
    /// `800 ms`.
    ExtraLong2,
    /// `900 ms`.
    ExtraLong3,
    /// `1000 ms`.
    ExtraLong4,
}

impl DurationToken {
    /// Every duration in ascending order.
    pub const ALL: [Self; 16] = [
        Self::Short1,
        Self::Short2,
        Self::Short3,
        Self::Short4,
        Self::Medium1,
        Self::Medium2,
        Self::Medium3,
        Self::Medium4,
        Self::Long1,
        Self::Long2,
        Self::Long3,
        Self::Long4,
        Self::ExtraLong1,
        Self::ExtraLong2,
        Self::ExtraLong3,
        Self::ExtraLong4,
    ];

    /// Returns the duration in milliseconds.
    #[must_use]
    pub const fn millis(self) -> u32 {
        match self {
            Self::Short1 => 50,
            Self::Short2 => 100,
            Self::Short3 => 150,
            Self::Short4 => 200,
            Self::Medium1 => 250,
            Self::Medium2 => 300,
            Self::Medium3 => 350,
            Self::Medium4 => 400,
            Self::Long1 => 450,
            Self::Long2 => 500,
            Self::Long3 => 550,
            Self::Long4 => 600,
            Self::ExtraLong1 => 700,
            Self::ExtraLong2 => 800,
            Self::ExtraLong3 => 900,
            Self::ExtraLong4 => 1000,
        }
    }

    /// Returns the duration in seconds, suitable for frame-based timers.
    #[must_use]
    pub const fn as_secs_f32(self) -> f32 {
        u32_to_f32(self.millis()) / 1000.0
    }
}

/// A Material Expressive or Standard spring preset.
///
/// `stiffness` is measured with a unit mass and `damping` is the dimensionless
/// damping ratio; values below `1.0` overshoot.
///
/// Material groups the springs into two motion schemes: the **Standard**
/// scheme eases into place with minimal bounce (spatial damping `0.9`) and the
/// **Expressive** scheme overshoots for hero moments. Both schemes share the
/// same effects springs, which never overshoot.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum SpringPreset {
    /// Expressive small spatial changes (switch thumb, icon, chip).
    FastSpatial,
    /// Expressive most position, size, corner, and shape-morph changes.
    #[default]
    DefaultSpatial,
    /// Expressive full-screen or large container movements.
    SlowSpatial,
    /// Small color and opacity changes (shared by both schemes).
    FastEffects,
    /// Most color and opacity changes (shared by both schemes).
    DefaultEffects,
    /// Large fades and scrims (shared by both schemes).
    SlowEffects,
    /// Standard small spatial changes: stiffness `1400`, damping ratio `0.9`.
    StandardFastSpatial,
    /// Standard most spatial changes: stiffness `700`, damping ratio `0.9`.
    StandardDefaultSpatial,
    /// Standard large spatial movements: stiffness `300`, damping ratio `0.9`.
    StandardSlowSpatial,
}

impl SpringPreset {
    /// Every preset in stable order.
    pub const ALL: [Self; 9] = [
        Self::FastSpatial,
        Self::DefaultSpatial,
        Self::SlowSpatial,
        Self::FastEffects,
        Self::DefaultEffects,
        Self::SlowEffects,
        Self::StandardFastSpatial,
        Self::StandardDefaultSpatial,
        Self::StandardSlowSpatial,
    ];

    /// Returns the spring stiffness for a unit mass.
    #[must_use]
    pub const fn stiffness(self) -> f32 {
        match self {
            Self::FastSpatial | Self::SlowEffects => 800.0,
            Self::DefaultSpatial => 380.0,
            Self::SlowSpatial => 200.0,
            Self::FastEffects => 3800.0,
            Self::DefaultEffects => 1600.0,
            Self::StandardFastSpatial => 1400.0,
            Self::StandardDefaultSpatial => 700.0,
            Self::StandardSlowSpatial => 300.0,
        }
    }

    /// Returns the dimensionless damping ratio.
    #[must_use]
    pub const fn damping(self) -> f32 {
        match self {
            Self::FastSpatial => 0.6,
            Self::DefaultSpatial | Self::SlowSpatial => 0.8,
            Self::StandardFastSpatial
            | Self::StandardDefaultSpatial
            | Self::StandardSlowSpatial => 0.9,
            Self::FastEffects | Self::DefaultEffects | Self::SlowEffects => 1.0,
        }
    }

    /// Returns `true` for spatial presets, which may overshoot.
    #[must_use]
    pub const fn is_spatial(self) -> bool {
        matches!(
            self,
            Self::FastSpatial
                | Self::DefaultSpatial
                | Self::SlowSpatial
                | Self::StandardFastSpatial
                | Self::StandardDefaultSpatial
                | Self::StandardSlowSpatial
        )
    }

    /// Returns `true` for the Standard motion scheme presets.
    ///
    /// The effects springs are shared between both schemes, so they report
    /// `false` here; use [`Self::is_spatial`] together with this method to
    /// distinguish the Standard spatial springs from the Expressive ones.
    #[must_use]
    pub const fn is_standard(self) -> bool {
        matches!(
            self,
            Self::StandardFastSpatial | Self::StandardDefaultSpatial | Self::StandardSlowSpatial
        )
    }
}

/// Duration scale applied under Reduced Motion (5% of the token).
///
/// Md3 mirrors Flutter's `Normal` reduced-motion behavior: animations
/// still run through their state machines, twenty times faster,
/// instead of snapping. The foundation-wide alternative (`Preserve`,
/// animations keep running unchanged) is a `bevy_ui_foundation`
/// concern and deliberately not modelled here, so Cupertino stays
/// untouched by this Md3-local choice.
pub const REDUCED_MOTION_SCALE: f32 = 0.05;

/// Scales a raw duration in seconds by [`REDUCED_MOTION_SCALE`] for
/// Reduced Motion (non-finite inputs collapse to `0.0`).
pub(crate) const fn reduced_secs(secs: f32) -> f32 {
    if secs.is_finite() {
        secs * REDUCED_MOTION_SCALE
    } else {
        0.0
    }
}

/// Namespace for the Material Design 3 motion token helpers.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct MotionTokens;

impl MotionTokens {
    /// Creates the (zero-sized) token helper.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// Resolves a duration in seconds under the Reduced Motion preference.
    ///
    /// When `reduced_motion` is `true`, the token's seconds scale by
    /// [`REDUCED_MOTION_SCALE`] (5%): transitions still play through the
    /// same state machines, just twenty times faster — Flutter's
    /// `Normal` reduced-motion behavior instead of an instant snap.
    /// Otherwise the token's seconds pass through unchanged
    /// ([`DurationToken::as_secs_f32`]). The foundation-wide
    /// `Preserve` alternative (animations keep running) lives in
    /// `bevy_ui_foundation`'s motion config, not here.
    #[must_use]
    pub const fn effective_secs(token: DurationToken, reduced_motion: bool) -> f32 {
        if reduced_motion {
            reduced_secs(token.as_secs_f32())
        } else {
            token.as_secs_f32()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        DurationToken, EasingToken, FAST_OUT_SLOW_IN, MotionTokens, SpringPreset, sample_cubic,
    };

    #[test]
    fn every_curve_hits_both_endpoints() {
        for easing in EasingToken::ALL {
            assert_eq!(easing.sample(0.0), 0.0);
            assert_eq!(easing.sample(1.0), 1.0);
            assert_eq!(easing.sample(-1.0), 0.0);
            assert_eq!(easing.sample(2.0), 1.0);
        }
    }

    #[test]
    fn sample_stays_in_range_and_advances() {
        for easing in EasingToken::ALL {
            let quarter = easing.sample(0.25);
            let three_quarters = easing.sample(0.75);
            assert!((0.0..=1.0).contains(&quarter));
            assert!((0.0..=1.0).contains(&three_quarters));
            assert!(three_quarters > quarter);
        }
    }

    #[test]
    fn standard_decelerate_eases_out() {
        assert!(EasingToken::StandardDecelerate.sample(0.5) > 0.5);
    }

    #[test]
    fn arbitrary_cubics_reproduce_flutters_fast_out_slow_in() {
        // Flutter's `Curves.fastOutSlowIn` is `Cubic(0.4, 0.0, 0.2, 1.0)`.

        assert_eq!(sample_cubic(FAST_OUT_SLOW_IN, 0.0), 0.0);
        assert_eq!(sample_cubic(FAST_OUT_SLOW_IN, 1.0), 1.0);
        assert_eq!(sample_cubic(FAST_OUT_SLOW_IN, -1.0), 0.0);
        assert_eq!(sample_cubic(FAST_OUT_SLOW_IN, 2.0), 1.0);

        // The curve front-loads progress, but less aggressively than the M3
        // Standard token.
        let half = sample_cubic(FAST_OUT_SLOW_IN, 0.5);
        assert!((0.70..0.85).contains(&half), "{half}");
        assert!(half < EasingToken::Standard.sample(0.5));
        assert!(sample_cubic(FAST_OUT_SLOW_IN, 0.25) < half);
        assert!(sample_cubic(FAST_OUT_SLOW_IN, 0.75) > half);
    }

    #[test]
    fn durations_match_m3_and_convert_to_seconds() {
        assert_eq!(DurationToken::ALL.len(), 16);
        assert_eq!(DurationToken::Short1.millis(), 50);
        assert_eq!(DurationToken::ExtraLong4.millis(), 1000);
        assert_eq!(DurationToken::Medium2.as_secs_f32(), 0.3);
    }

    #[test]
    fn effective_secs_scales_to_five_percent_under_reduced_motion() {
        for token in DurationToken::ALL {
            // Reduced Motion scales every token to 5% (Flutter `Normal`
            // behavior) instead of snapping to zero.
            assert_eq!(
                MotionTokens::effective_secs(token, true),
                token.as_secs_f32() * super::REDUCED_MOTION_SCALE
            );
            // Without Reduced Motion the token's own seconds pass through.
            assert_eq!(
                MotionTokens::effective_secs(token, false),
                token.as_secs_f32()
            );
            assert!(MotionTokens::effective_secs(token, false) > 0.0);
        }
        assert_eq!(
            MotionTokens::effective_secs(DurationToken::Medium2, false),
            0.3
        );
        assert_eq!(
            MotionTokens::effective_secs(DurationToken::Short2, true),
            DurationToken::Short2.as_secs_f32() * super::REDUCED_MOTION_SCALE
        );
    }

    #[test]
    fn expressive_springs_use_the_published_parameters() {
        assert_eq!(SpringPreset::FastSpatial.stiffness(), 800.0);
        assert_eq!(SpringPreset::FastSpatial.damping(), 0.6);
        assert_eq!(SpringPreset::DefaultSpatial.stiffness(), 380.0);
        assert_eq!(SpringPreset::SlowSpatial.stiffness(), 200.0);
        assert_eq!(SpringPreset::FastEffects.damping(), 1.0);
        assert_eq!(SpringPreset::ALL.len(), 9);
    }

    #[test]
    fn standard_springs_use_the_published_parameters() {
        assert_eq!(SpringPreset::StandardFastSpatial.stiffness(), 1400.0);
        assert_eq!(SpringPreset::StandardDefaultSpatial.stiffness(), 700.0);
        assert_eq!(SpringPreset::StandardSlowSpatial.stiffness(), 300.0);
        assert_eq!(SpringPreset::StandardFastSpatial.damping(), 0.9);
        assert_eq!(SpringPreset::StandardSlowSpatial.damping(), 0.9);
        assert!(SpringPreset::StandardDefaultSpatial.is_spatial());
        assert!(SpringPreset::StandardDefaultSpatial.is_standard());
        assert!(!SpringPreset::DefaultSpatial.is_standard());
        assert!(!SpringPreset::DefaultEffects.is_spatial());
    }

    #[test]
    fn linear_and_legacy_aliases_match_flutter() {
        assert_eq!(
            EasingToken::Linear.control_points(),
            Some([0.0, 0.0, 1.0, 1.0])
        );
        assert!((EasingToken::Linear.sample(0.37) - 0.37).abs() < 1.0e-4);
        assert_eq!(
            EasingToken::Legacy.control_points(),
            Some([0.4, 0.0, 0.2, 1.0])
        );
        assert_eq!(
            EasingToken::LegacyAccelerate.control_points(),
            Some([0.4, 0.0, 1.0, 1.0])
        );
        assert_eq!(
            EasingToken::LegacyDecelerate.control_points(),
            Some([0.0, 0.0, 0.2, 1.0])
        );
        assert_eq!(EasingToken::ALL.len(), 10);
    }

    #[test]
    fn emphasized_cubic_is_a_two_segment_three_point_cubic() {
        assert_eq!(EasingToken::EmphasizedCubic.control_points(), None);
        let geometry = EasingToken::EmphasizedCubic.geometry();
        assert_eq!(geometry.first, [0.3, 0.0, 0.8, 0.15]);
        assert_eq!(geometry.second, Some([0.05, 0.7, 0.1, 1.0]));
        assert!((geometry.midpoint[0] - 0.166_666).abs() < 1.0e-6);
        assert!((geometry.midpoint[1] - 0.4).abs() < 1.0e-6);

        // The curve passes through the shared midpoint.
        let at_midpoint = EasingToken::EmphasizedCubic.sample(geometry.midpoint[0]);
        assert!(
            (at_midpoint - geometry.midpoint[1]).abs() < 1.0e-3,
            "{at_midpoint}"
        );

        // It is the M3 Emphasized curve, not the old M2 `legacy` bezier:
        // the accelerating half stays below the argument curve early on and
        // the decelerating half ends above it.
        assert!(EasingToken::EmphasizedCubic.sample(0.1) < 0.1);
        assert!(EasingToken::EmphasizedCubic.sample(0.9) > 0.9);
    }
}
