//! Easing curves for timed animations: the `EasingCurve` enum mirrors
//! Flutter's `Curves` and evaluates them in closed form.

use std::cmp::Ordering;

use crate::numeric::{cubic_bezier_ease, fraction_or, positive_or, u32_to_f32};

/// Easing curve applied to timed (non-spring) animations.
///
/// Mirrors Flutter's [`Curves`](https://api.flutter.dev/flutter/animation/Curves-class.html)
/// constants and Material Design 3 motion easings. Timed animations are evaluated in closed
/// form (`curve.ease(progress)`), so their trajectory is frame-rate independent —
/// unlike the semi-implicit Euler spring.
///
/// The enum stays `Copy` (downstream state structs such as
/// `Md3ExpansionTileState` derive `Copy` over [`crate::motion::TimedCurve`]),
/// so the composite Flutter curve types are flattened instead of boxed:
/// [`Self::Interval`] and [`Self::Flipped`] carry the inner curve as
/// cubic-bezier control points `[x1, y1, x2, y2]`, and [`Self::Split`] carries
/// both segment curves the same way.
///
/// Use [`Self::interval`], [`Self::split`], and [`Self::flipped`] to build
/// composites from any cubic-representable curve, or the `try_*` constructors
/// ([`Self::try_interval`], [`Self::try_split`], [`Self::try_flipped`]) when a
/// `None` is preferable to the legacy silent linear fallback.
///
/// Bounce, elastic, and [`Self::SawTooth`] curves are modelled directly as
/// stateless variants; only `CatmullRomCurve` remains unmodelled, because its
/// control points would break the `Copy` invariant.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[non_exhaustive]
pub enum EasingCurve {
    /// Constant velocity (`Curves.linear`).
    #[default]
    Linear,
    /// Slow start, fast end (`Curves.easeIn`, cubic-bezier(0.42, 0, 1, 1)).
    EaseIn,
    /// Fast start, slow end (`Curves.easeOut`, cubic-bezier(0, 0, 0.58, 1)).
    EaseOut,
    /// Slow start and end (`Curves.easeInOut`, cubic-bezier(0.42, 0, 0.58, 1)).
    EaseInOut,
    /// Material Design 3 "emphasized" easing (cubic-bezier(0.2, 0, 0, 1)).
    ///
    /// Despite the name this is the M3 *standard* easing, not Flutter's
    /// `Curves.easeInOutCubicEmphasized`. Kept for source compatibility with
    /// existing callers; prefer [`Self::EmphasizedCubic`] for the Flutter
    /// three-point curve of that name.
    Emphasized,
    /// CSS `ease` (`Curves.ease`, cubic-bezier(0.25, 0.1, 0.25, 1)).
    Ease,
    /// Material "legacy" easing (`Curves.fastOutSlowIn`, cubic-bezier(0.4, 0, 0.2, 1)).
    FastOutSlowIn,
    /// Starts quickly, slows down, ends quickly (`Curves.slowMiddle`, (0.15, 0.85, 0.85, 0.15)).
    SlowMiddle,
    /// Fast start, single overshoot (`Curves.easeOutBack`, (0.175, 0.885, 0.32, 1.275)).
    EaseOutBack,
    /// Slow start, single undershoot (`Curves.easeInBack`, (0.6, -0.28, 0.735, 0.045)).
    EaseInBack,
    /// Slow start/end with undershoot and overshoot (`Curves.easeInOutBack`, (0.68, -0.55, 0.265, 1.55)).
    EaseInOutBack,
    /// Cubic-bezier(0.645, 0.045, 0.355, 1) (`Curves.easeInOutCubic`).
    EaseInOutCubic,
    /// Cubic-bezier(0.77, 0, 0.175, 1) (`Curves.easeInOutQuart`).
    EaseInOutQuart,
    /// Cubic-bezier(0.86, 0, 0.07, 1) (`Curves.easeInOutQuint`).
    EaseInOutQuint,
    /// Cubic-bezier(1, 0, 0, 1) (`Curves.easeInOutExpo`).
    EaseInOutExpo,
    /// Cubic-bezier(0.785, 0.135, 0.15, 0.86) (`Curves.easeInOutCirc`).
    EaseInOutCirc,
    /// Cubic-bezier(0.445, 0.05, 0.55, 0.95) (`Curves.easeInOutSine`).
    EaseInOutSine,
    /// Cubic-bezier(0.455, 0.03, 0.515, 0.955) (`Curves.easeInOutQuad`).
    EaseInOutQuad,
    /// Cubic-bezier(0.215, 0.61, 0.355, 1) (`Curves.easeOutCubic`).
    EaseOutCubic,
    /// Cubic-bezier(0.165, 0.84, 0.44, 1) (`Curves.easeOutQuart`).
    EaseOutQuart,
    /// Cubic-bezier(0.23, 1, 0.32, 1) (`Curves.easeOutQuint`).
    EaseOutQuint,
    /// Cubic-bezier(0.19, 1, 0.22, 1) (`Curves.easeOutExpo`).
    EaseOutExpo,
    /// Cubic-bezier(0.075, 0.82, 0.165, 1) (`Curves.easeOutCirc`).
    EaseOutCirc,
    /// Cubic-bezier(0.39, 0.575, 0.565, 1) (`Curves.easeOutSine`).
    EaseOutSine,
    /// Cubic-bezier(0.25, 0.46, 0.45, 0.94) (`Curves.easeOutQuad`).
    EaseOutQuad,
    /// Cubic-bezier(0.55, 0.055, 0.675, 0.19) (`Curves.easeInCubic`).
    EaseInCubic,
    /// Cubic-bezier(0.895, 0.03, 0.685, 0.22) (`Curves.easeInQuart`).
    EaseInQuart,
    /// Cubic-bezier(0.755, 0.05, 0.855, 0.06) (`Curves.easeInQuint`).
    EaseInQuint,
    /// Cubic-bezier(0.95, 0.05, 0.795, 0.035) (`Curves.easeInExpo`).
    EaseInExpo,
    /// Cubic-bezier(0.6, 0.04, 0.98, 0.335) (`Curves.easeInCirc`).
    EaseInCirc,
    /// Cubic-bezier(0.47, 0, 0.745, 0.715) (`Curves.easeInSine`).
    EaseInSine,
    /// Cubic-bezier(0.55, 0.085, 0.68, 0.53) (`Curves.easeInQuad`).
    EaseInQuad,
    /// Cubic-bezier(0.35, 0.91, 0.33, 0.97) (`Curves.linearToEaseOut`).
    LinearToEaseOut,
    /// Cubic-bezier(0.67, 0.03, 0.65, 0.09) (`Curves.easeInToLinear`).
    EaseInToLinear,
    /// Cubic-bezier(0.18, 1, 0.04, 1) (`Curves.fastLinearToSlowEaseIn`).
    FastLinearToSlowEaseIn,
    /// Fast start, decelerating finish (`Curves.decelerate`): `1 - (1 - t)^2`,
    /// evaluated directly instead of through the cubic-bezier solver.
    Decelerate,
    /// Arbitrary cubic-bezier curve (Flutter's `Cubic(x1, y1, x2, y2)`).
    ///
    /// Points are `[x1, y1, x2, y2]`; `y` values outside `0.0..=1.0` overshoot,
    /// exactly like Flutter.
    Cubic([f32; 4]),
    /// Flutter's `Interval(begin, end, curve: inner)`.
    ///
    /// The inner curve is flattened to cubic-bezier control points
    /// `[x1, y1, x2, y2]` (see the enum-level note); build via
    /// [`Self::interval`].
    Interval {
        /// Progress below which the value stays `0.0`.
        begin: f32,
        /// Progress above which the value stays `1.0`.
        end: f32,
        /// Inner cubic-bezier control points `[x1, y1, x2, y2]`.
        inner: [f32; 4],
    },
    /// Flutter's `FlippedCurve(inner)`: `1 - inner(1 - t)`.
    ///
    /// The inner curve is flattened to cubic-bezier control points
    /// `[x1, y1, x2, y2]`; build via [`Self::flipped`].
    Flipped([f32; 4]),
    /// Flutter's `Split(split, beginCurve:, endCurve:)`, both segment curves
    /// flattened to cubic-bezier control points.
    Split {
        /// Progress value separating the two segment curves.
        split: f32,
        /// Cubic-bezier control points of the curve used before `split`.
        begin_curve: [f32; 4],
        /// Cubic-bezier control points of the curve used after `split`.
        end_curve: [f32; 4],
    },
    /// Flutter's `ThresholdCurve`: `0.0` below the threshold, `1.0` at/above it.
    ///
    /// The threshold is clamped into `0.0..=1.0` (a non-finite threshold
    /// becomes `0.0`): a threshold above `1.0` therefore never yields `1.0`
    /// for `t < 1.0` (it behaves exactly like `Threshold(1.0)`), and a
    /// threshold at or below `0.0` yields `1.0` for every `t`.
    ///
    /// That includes `t = 0.0`, a deliberate hardening deviation from
    /// Flutter's endpoint guard that existing `Threshold(0.0)` consumers
    /// (the md3 snackbar reverse curve) rely on.
    Threshold(f32),
    /// Flutter's `ThreePointCubic`: two cubic segments sharing `midpoint`.
    ThreePointCubic {
        /// First control point of the first segment, `(x, y)`.
        a1: [f32; 2],
        /// Second control point of the first segment, `(x, y)`.
        b1: [f32; 2],
        /// Shared middle point the curve passes through, `(x, y)`.
        midpoint: [f32; 2],
        /// First control point of the second segment, `(x, y)`.
        a2: [f32; 2],
        /// Second control point of the second segment, `(x, y)`.
        b2: [f32; 2],
    },
    /// Flutter's `Curves.easeInOutCubicEmphasized` (three-point cubic through
    /// `(0.166666, 0.4)`). This is the curve the name "emphasized" refers to in
    /// Flutter; [`Self::Emphasized`] is the different M3 standard easing.
    EmphasizedCubic,
    /// Flutter's `Curves.fastEaseInToSlowEaseOut` (Cupertino page-transition
    /// three-point cubic through `(0.198, 0.541)`).
    FastEaseInToSlowEaseOut,
    /// Flutter's `Curves.bounceOut` (`_BounceOutCurve`, `animation/curves.dart`).
    BounceOut,
    /// Flutter's `Curves.bounceIn` (`_BounceInCurve`): `1 - bounceOut(1 - t)`.
    BounceIn,
    /// Flutter's `Curves.bounceInOut` (`_BounceInOutCurve`).
    BounceInOut,
    /// Flutter's `Curves.elasticOut` (`ElasticOutCurve(period)`, default
    /// period [`DEFAULT_ELASTIC_PERIOD`]); build via [`Self::elastic_out`].
    ElasticOut {
        /// Oscillation period in progress units (Flutter's `period`).
        period: f32,
    },
    /// Flutter's `Curves.elasticIn` (`ElasticInCurve(period)`); build via
    /// [`Self::elastic_in`].
    ElasticIn {
        /// Oscillation period in progress units (Flutter's `period`).
        period: f32,
    },
    /// Flutter's `Curves.elasticInOut` (`ElasticInOutCurve(period)`); build
    /// via [`Self::elastic_in_out`].
    ElasticInOut {
        /// Oscillation period in progress units (Flutter's `period`).
        period: f32,
    },
    /// Flutter's `SawTooth(count)`: rises linearly from `0.0` to `1.0` and
    /// falls back to `0.0` discontinuously, `count` times over the unit
    /// interval; build via [`Self::saw_tooth`].
    SawTooth {
        /// Number of teeth over the unit interval (Flutter's `count`).
        count: u32,
    },
}

/// Default oscillation period of Flutter's elastic curves
/// (`ElasticOutCurve([period = 0.4])`, `animation/curves.dart:1365-1391`).
pub const DEFAULT_ELASTIC_PERIOD: f32 = 0.4;

/// Control points of Flutter's `Curves.easeInOutCubicEmphasized`.
const EASE_IN_OUT_CUBIC_EMPHASIZED: ([f32; 2], [f32; 2], [f32; 2], [f32; 2], [f32; 2]) = (
    [0.05, 0.0],
    [0.133_333, 0.06],
    [0.166_666, 0.4],
    [0.208_333, 0.82],
    [0.25, 1.0],
);

/// Control points of Flutter's `Curves.fastEaseInToSlowEaseOut`.
const FAST_EASE_IN_TO_SLOW_EASE_OUT: ([f32; 2], [f32; 2], [f32; 2], [f32; 2], [f32; 2]) = (
    [0.056, 0.024],
    [0.108, 0.3085],
    [0.198, 0.541],
    [0.3655, 1.0],
    [0.5465, 0.989],
);

impl EasingCurve {
    /// Creates an arbitrary cubic-bezier curve from control points `[x1, y1, x2, y2]`.
    #[must_use]
    pub const fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32) -> Self {
        Self::Cubic([x1, y1, x2, y2])
    }

    /// Creates a Flutter `ElasticOutCurve(period)`.
    ///
    /// A non-finite or non-positive `period` falls back to
    /// [`DEFAULT_ELASTIC_PERIOD`] (Flutter's default `0.4`).
    #[must_use]
    pub const fn elastic_out(period: f32) -> Self {
        Self::ElasticOut {
            period: sanitize_elastic_period(period),
        }
    }

    /// Creates a Flutter `ElasticInCurve(period)`; see [`Self::elastic_out`]
    /// for the period fallback.
    #[must_use]
    pub const fn elastic_in(period: f32) -> Self {
        Self::ElasticIn {
            period: sanitize_elastic_period(period),
        }
    }

    /// Creates a Flutter `ElasticInOutCurve(period)`; see
    /// [`Self::elastic_out`] for the period fallback.
    #[must_use]
    pub const fn elastic_in_out(period: f32) -> Self {
        Self::ElasticInOut {
            period: sanitize_elastic_period(period),
        }
    }

    /// Creates a Flutter `SawTooth(count)`.
    ///
    /// A `count` of `0` is treated as `1` at evaluation time.
    #[must_use]
    pub const fn saw_tooth(count: u32) -> Self {
        Self::SawTooth { count }
    }

    /// Creates a Flutter `Interval(begin, end, curve: inner)`.
    ///
    /// A non-cubic `inner` (three-point/split/threshold/bounce/elastic/
    /// sawtooth) cannot be flattened to control points and falls back to
    /// linear — silently, apart from a `debug_assert`. Prefer
    /// [`Self::try_interval`], which returns `None` instead; see the
    /// enum-level note.
    #[deprecated(note = "use try_interval; interval falls back to linear for non-cubic inners")]
    #[must_use]
    pub const fn interval(begin: f32, end: f32, inner: Self) -> Self {
        debug_assert!(
            inner.flattenable_cubic_points().is_some(),
            "EasingCurve::interval with a non-cubic inner falls back to linear; use try_interval"
        );
        let points = match inner.cubic_points() {
            Some(points) => points,
            None => [0.0, 0.0, 1.0, 1.0],
        };
        Self::Interval {
            begin,
            end,
            inner: points,
        }
    }

    /// Creates a Flutter `Interval(begin, end, curve: inner)` when `inner`
    /// is a single cubic curve, or returns `None` when it cannot be
    /// flattened without loss (split/threshold/three-point/bounce/elastic/
    /// sawtooth inners, and nested [`Self::Interval`]s whose own range the
    /// flattened representation would drop).
    #[must_use]
    pub const fn try_interval(begin: f32, end: f32, inner: Self) -> Option<Self> {
        match inner.flattenable_cubic_points() {
            Some(points) => Some(Self::Interval {
                begin,
                end,
                inner: points,
            }),
            None => None,
        }
    }

    /// Creates a Flutter `Split(split, beginCurve:, endCurve:)`.
    ///
    /// A non-cubic segment curve falls back to a cubic approximation
    /// (linear for the begin segment, `easeOutCubic` for the end segment) —
    /// silently, apart from a `debug_assert`. Prefer [`Self::try_split`],
    /// which returns `None` instead.
    #[deprecated(note = "use try_split; non-cubic segments fall back to cubic approximations")]
    #[must_use]
    pub const fn split(split: f32, begin_curve: Self, end_curve: Self) -> Self {
        debug_assert!(
            begin_curve.flattenable_cubic_points().is_some()
                && end_curve.flattenable_cubic_points().is_some(),
            "EasingCurve::split with a non-cubic segment falls back to a cubic approximation; use try_split"
        );
        Self::Split {
            split,
            begin_curve: match begin_curve.cubic_points() {
                Some(points) => points,
                None => [0.0, 0.0, 1.0, 1.0],
            },
            end_curve: match end_curve.cubic_points() {
                Some(points) => points,
                None => [0.215, 0.61, 0.355, 1.0],
            },
        }
    }

    /// Creates a Flutter `Split(split, beginCurve:, endCurve:)` when both
    /// segment curves are single cubic curves, or returns `None` when
    /// either cannot be flattened without loss (see [`Self::try_interval`]
    /// for which curves those are).
    #[must_use]
    pub const fn try_split(split: f32, begin_curve: Self, end_curve: Self) -> Option<Self> {
        match (
            begin_curve.flattenable_cubic_points(),
            end_curve.flattenable_cubic_points(),
        ) {
            (Some(begin_curve), Some(end_curve)) => Some(Self::Split {
                split,
                begin_curve,
                end_curve,
            }),
            _ => None,
        }
    }

    /// Returns Flutter's `FlippedCurve(self)`: `1 - self(1 - t)`.
    ///
    /// Exact for cubic-representable curves, [`Self::Interval`], and
    /// three-point curves (the two segments swap with mirrored points).
    ///
    /// A [`Self::Split`]/[`Self::Threshold`] has no flattened equivalent and
    /// falls back to flipping its cubic approximation (linear / the identity
    /// cubic); compose those manually via [`Self::Cubic`] instead.
    #[deprecated(note = "use try_flipped; Split/Threshold fall back to a cubic approximation")]
    #[must_use]
    pub fn flipped(self) -> Self {
        match self {
            Self::ThreePointCubic {
                a1,
                b1,
                midpoint,
                a2,
                b2,
            } => Self::ThreePointCubic {
                a1: [1.0 - b2[0], 1.0 - b2[1]],
                b1: [1.0 - a2[0], 1.0 - a2[1]],
                midpoint: [1.0 - midpoint[0], 1.0 - midpoint[1]],
                a2: [1.0 - b1[0], 1.0 - b1[1]],
                b2: [1.0 - a1[0], 1.0 - a1[1]],
            },
            Self::EmphasizedCubic => {
                let (a1, b1, midpoint, a2, b2) = EASE_IN_OUT_CUBIC_EMPHASIZED;
                Self::ThreePointCubic {
                    a1: [1.0 - b2[0], 1.0 - b2[1]],
                    b1: [1.0 - a2[0], 1.0 - a2[1]],
                    midpoint: [1.0 - midpoint[0], 1.0 - midpoint[1]],
                    a2: [1.0 - b1[0], 1.0 - b1[1]],
                    b2: [1.0 - a1[0], 1.0 - a1[1]],
                }
            }
            Self::FastEaseInToSlowEaseOut => {
                let (a1, b1, midpoint, a2, b2) = FAST_EASE_IN_TO_SLOW_EASE_OUT;
                Self::ThreePointCubic {
                    a1: [1.0 - b2[0], 1.0 - b2[1]],
                    b1: [1.0 - a2[0], 1.0 - a2[1]],
                    midpoint: [1.0 - midpoint[0], 1.0 - midpoint[1]],
                    a2: [1.0 - b1[0], 1.0 - b1[1]],
                    b2: [1.0 - a1[0], 1.0 - a1[1]],
                }
            }
            Self::Interval { begin, end, inner } => Self::Interval {
                begin: 1.0 - end,
                end: 1.0 - begin,
                inner: flip_cubic_points(inner),
            },
            Self::Flipped(points) => Self::Cubic(points),
            // Bounce/elastic partners flip onto each other exactly (with
            // `s = period / 4` the sine terms match); the InOut forms and
            // the sawtooth are symmetric under flipping. The sawtooth
            // agrees with its true flip everywhere except exactly on its
            // teeth, where the flip is `1.0` instead of `0.0`.
            Self::BounceOut => Self::BounceIn,
            Self::BounceIn => Self::BounceOut,
            Self::BounceInOut => Self::BounceInOut,
            Self::ElasticOut { period } => Self::ElasticIn { period },
            Self::ElasticIn { period } => Self::ElasticOut { period },
            Self::ElasticInOut { period } => Self::ElasticInOut { period },
            Self::SawTooth { count } => Self::SawTooth { count },
            other => other
                .cubic_points()
                .map_or(Self::Flipped([0.0, 0.0, 1.0, 1.0]), Self::Flipped),
        }
    }

    /// Returns Flutter's `FlippedCurve(self)` when an exact flattened
    /// equivalent exists, or `None` for [`Self::Split`] and
    /// [`Self::Threshold`], whose flip cannot be represented without
    /// boxing the inner curve (see [`Self::flipped`] for the legacy
    /// fallback those two take). Bounce/elastic/sawtooth curves flip onto
    /// their partner variants (see [`Self::flipped`]).
    #[must_use]
    #[allow(
        deprecated,
        reason = "try_flipped rejects Split/Threshold above, so flipped is exact for the rest"
    )]
    pub fn try_flipped(self) -> Option<Self> {
        match self {
            Self::Split { .. } | Self::Threshold(_) => None,
            other => Some(other.flipped()),
        }
    }

    /// Control points for flattening this curve into a composite, or
    /// `None` when flattening would lose information: everything
    /// [`Self::cubic_points`] rejects, plus nested [`Self::Interval`]s
    /// (their own `begin`/`end` range would be dropped).
    const fn flattenable_cubic_points(self) -> Option<[f32; 4]> {
        match self {
            Self::Interval { .. } => None,
            other => other.cubic_points(),
        }
    }

    /// Cubic-bezier control points `[x1, y1, x2, y2]` when this curve is a
    /// single cubic (including [`Self::Decelerate`], whose quadratic
    /// `1 - (1 - t)^2` has the exact cubic representation used here, and
    /// [`Self::Flipped`]/[`Self::Interval`], reported as their resulting
    /// cubic). `None` for curves that are not a single cubic (for example
    /// split, threshold, three-point, bounce, elastic, or sawtooth).
    #[must_use]
    pub const fn cubic_points(self) -> Option<[f32; 4]> {
        Some(match self {
            Self::Linear => [0.0, 0.0, 1.0, 1.0],
            Self::EaseIn => [0.42, 0.0, 1.0, 1.0],
            Self::EaseOut => [0.0, 0.0, 0.58, 1.0],
            Self::EaseInOut => [0.42, 0.0, 0.58, 1.0],
            Self::Emphasized => [0.2, 0.0, 0.0, 1.0],
            Self::Ease => [0.25, 0.1, 0.25, 1.0],
            Self::FastOutSlowIn => [0.4, 0.0, 0.2, 1.0],
            Self::SlowMiddle => [0.15, 0.85, 0.85, 0.15],
            Self::EaseOutBack => [0.175, 0.885, 0.32, 1.275],
            Self::EaseInBack => [0.6, -0.28, 0.735, 0.045],
            Self::EaseInOutBack => [0.68, -0.55, 0.265, 1.55],
            Self::EaseInOutCubic => [0.645, 0.045, 0.355, 1.0],
            Self::EaseInOutQuart => [0.77, 0.0, 0.175, 1.0],
            Self::EaseInOutQuint => [0.86, 0.0, 0.07, 1.0],
            Self::EaseInOutExpo => [1.0, 0.0, 0.0, 1.0],
            Self::EaseInOutCirc => [0.785, 0.135, 0.15, 0.86],
            Self::EaseInOutSine => [0.445, 0.05, 0.55, 0.95],
            Self::EaseInOutQuad => [0.455, 0.03, 0.515, 0.955],
            Self::EaseOutCubic => [0.215, 0.61, 0.355, 1.0],
            Self::EaseOutQuart => [0.165, 0.84, 0.44, 1.0],
            Self::EaseOutQuint => [0.23, 1.0, 0.32, 1.0],
            Self::EaseOutExpo => [0.19, 1.0, 0.22, 1.0],
            Self::EaseOutCirc => [0.075, 0.82, 0.165, 1.0],
            Self::EaseOutSine => [0.39, 0.575, 0.565, 1.0],
            Self::EaseOutQuad => [0.25, 0.46, 0.45, 0.94],
            Self::EaseInCubic => [0.55, 0.055, 0.675, 0.19],
            Self::EaseInQuart => [0.895, 0.03, 0.685, 0.22],
            Self::EaseInQuint => [0.755, 0.05, 0.855, 0.06],
            Self::EaseInExpo => [0.95, 0.05, 0.795, 0.035],
            Self::EaseInCirc => [0.6, 0.04, 0.98, 0.335],
            Self::EaseInSine => [0.47, 0.0, 0.745, 0.715],
            Self::EaseInQuad => [0.55, 0.085, 0.68, 0.53],
            Self::LinearToEaseOut => [0.35, 0.91, 0.33, 0.97],
            Self::EaseInToLinear => [0.67, 0.03, 0.65, 0.09],
            Self::FastLinearToSlowEaseIn => [0.18, 1.0, 0.04, 1.0],
            // Exact cubic representation of 1 - (1 - t)^2 (x stays linear).
            Self::Decelerate => [1.0 / 3.0, 2.0 / 3.0, 2.0 / 3.0, 1.0],
            Self::Cubic(points) => points,
            Self::Interval { inner, .. } => inner,
            Self::Flipped(points) => flip_cubic_points(points),
            Self::Split { .. }
            | Self::Threshold(_)
            | Self::ThreePointCubic { .. }
            | Self::EmphasizedCubic
            | Self::FastEaseInToSlowEaseOut
            | Self::BounceOut
            | Self::BounceIn
            | Self::BounceInOut
            | Self::ElasticOut { .. }
            | Self::ElasticIn { .. }
            | Self::ElasticInOut { .. }
            | Self::SawTooth { .. } => return None,
        })
    }

    /// Cubic-bezier control points `(x1, y1, x2, y2)`.
    ///
    /// Kept from the original API: for curves with no single-cubic form
    /// this returns the linear points `(0, 0, 1, 1)` as a placeholder.
    /// Use [`Self::ease`] for evaluation and [`Self::cubic_points`] to
    /// test representability.
    #[deprecated(note = "use cubic_points; non-cubic curves return the linear placeholder")]
    #[must_use]
    #[allow(
        clippy::tuple_array_conversions,
        reason = "const fn cannot call the non-const array-to-tuple Into conversion"
    )]
    pub const fn control_points(self) -> (f32, f32, f32, f32) {
        match self.cubic_points() {
            Some([x1, y1, x2, y2]) => (x1, y1, x2, y2),
            None => (0.0, 0.0, 1.0, 1.0),
        }
    }

    /// Maps linear progress `t` in `0.0..=1.0` to eased progress.
    ///
    /// Non-finite input maps to `0.0`; the endpoints are exact (`ease(0) == 0`,
    /// `ease(1) == 1`) for every curve except [`Self::Threshold`] with a
    /// threshold at or below `0.0`, which yields `1.0` at `t = 0.0` by design
    /// (see the variant docs).
    ///
    /// The bounce/elastic/sawtooth variants return exact endpoints like
    /// Flutter's `Curve.transform` guard even where their raw formulas would
    /// not.
    ///
    /// Overshooting/undershooting curves (`EaseOutBack`, `EaseInBack`, …)
    /// leave `0.0..=1.0` mid-flight, matching Flutter; consumers that need a
    /// clamped range clamp the result themselves (as `UiOpacity` writes
    /// already do).
    #[must_use]
    pub fn ease(self, t: f32) -> f32 {
        if !t.is_finite() {
            return 0.0;
        }
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::Decelerate => {
                let inverted = 1.0 - t;
                inverted.mul_add(-inverted, 1.0)
            }
            Self::Cubic(points) => cubic_bezier_ease(points[0], points[1], points[2], points[3], t),
            Self::Interval { begin, end, inner } => {
                if end.partial_cmp(&begin) != Some(Ordering::Greater) {
                    return if t < begin { 0.0 } else { 1.0 };
                }
                let local = ((t - begin) / (end - begin)).clamp(0.0, 1.0);
                if local <= 0.0 {
                    return 0.0;
                }
                if local >= 1.0 {
                    return 1.0;
                }
                cubic_bezier_ease(inner[0], inner[1], inner[2], inner[3], local)
            }
            Self::Flipped(points) => {
                1.0 - cubic_bezier_ease(points[0], points[1], points[2], points[3], 1.0 - t)
            }
            Self::Split {
                split,
                begin_curve,
                end_curve,
            } => ease_split(split, begin_curve, end_curve, t),
            Self::Threshold(threshold) => {
                let threshold = fraction_or(threshold, 0.0);
                if t < threshold { 0.0 } else { 1.0 }
            }
            Self::ThreePointCubic {
                a1,
                b1,
                midpoint,
                a2,
                b2,
            } => three_point_cubic_ease(a1, b1, midpoint, a2, b2, t),
            Self::EmphasizedCubic => {
                let (a1, b1, midpoint, a2, b2) = EASE_IN_OUT_CUBIC_EMPHASIZED;
                three_point_cubic_ease(a1, b1, midpoint, a2, b2, t)
            }
            Self::FastEaseInToSlowEaseOut => {
                let (a1, b1, midpoint, a2, b2) = FAST_EASE_IN_TO_SLOW_EASE_OUT;
                three_point_cubic_ease(a1, b1, midpoint, a2, b2, t)
            }
            Self::BounceOut => bounce_out(t),
            Self::BounceIn => 1.0 - bounce_out(1.0 - t),
            Self::BounceInOut => {
                if t < 0.5 {
                    (1.0 - bounce_out(t.mul_add(-2.0, 1.0))) * 0.5
                } else {
                    bounce_out(t.mul_add(2.0, -1.0)).mul_add(0.5, 0.5)
                }
            }
            Self::ElasticOut { period } => elastic_out(t, sanitize_elastic_period(period)),
            Self::ElasticIn { period } => elastic_in(t, sanitize_elastic_period(period)),
            Self::ElasticInOut { period } => elastic_in_out(t, sanitize_elastic_period(period)),
            Self::SawTooth { count } => saw_tooth(t, count),
            _ => {
                let [x1, y1, x2, y2] = self.cubic_points().unwrap_or([0.0, 0.0, 1.0, 1.0]);
                cubic_bezier_ease(x1, y1, x2, y2, t)
            }
        }
    }
}

/// Evaluates a [`EasingCurve::Split`] at `t` (already clamped to `0.0..=1.0`).
fn ease_split(split: f32, begin_curve: [f32; 4], end_curve: [f32; 4], t: f32) -> f32 {
    if t <= 0.0 || t >= 1.0 {
        return t;
    }
    let split = if split.is_nan() {
        0.5
    } else {
        split.clamp(0.0, 1.0)
    };
    if split <= 0.0 {
        return cubic_bezier_ease(end_curve[0], end_curve[1], end_curve[2], end_curve[3], t);
    }
    if split >= 1.0 {
        return cubic_bezier_ease(
            begin_curve[0],
            begin_curve[1],
            begin_curve[2],
            begin_curve[3],
            t,
        );
    }
    if t.total_cmp(&split) == Ordering::Equal {
        return split;
    }
    if t < split {
        let transformed = cubic_bezier_ease(
            begin_curve[0],
            begin_curve[1],
            begin_curve[2],
            begin_curve[3],
            t / split,
        );
        transformed * split
    } else {
        let transformed = cubic_bezier_ease(
            end_curve[0],
            end_curve[1],
            end_curve[2],
            end_curve[3],
            (t - split) / (1.0 - split),
        );
        f32::mul_add(1.0 - split, transformed, split)
    }
}

/// Mirrors cubic-bezier control points: the flipped curve's points.
const fn flip_cubic_points(points: [f32; 4]) -> [f32; 4] {
    [
        1.0 - points[2],
        1.0 - points[3],
        1.0 - points[0],
        1.0 - points[1],
    ]
}

/// Evaluates a Flutter `ThreePointCubic` at `t` (already clamped to `0.0..=1.0`).
fn three_point_cubic_ease(
    a1: [f32; 2],
    b1: [f32; 2],
    midpoint: [f32; 2],
    a2: [f32; 2],
    b2: [f32; 2],
    t: f32,
) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    // Port of ThreePointCubic.transformInternal.
    let first_curve = t < midpoint[0];
    let (scale_x, scale_y) = if first_curve {
        midpoint.into()
    } else {
        (1.0 - midpoint[0], 1.0 - midpoint[1])
    };
    if scale_x.partial_cmp(&0.0) != Some(Ordering::Greater)
        || scale_y.partial_cmp(&0.0) != Some(Ordering::Greater)
    {
        // Degenerate midpoint on an edge: no segment to evaluate.
        return t;
    }
    if first_curve {
        cubic_bezier_ease(
            a1[0] / scale_x,
            a1[1] / scale_y,
            b1[0] / scale_x,
            b1[1] / scale_y,
            t / scale_x,
        ) * scale_y
    } else {
        cubic_bezier_ease(
            (a2[0] - midpoint[0]) / scale_x,
            (a2[1] - midpoint[1]) / scale_y,
            (b2[0] - midpoint[0]) / scale_x,
            (b2[1] - midpoint[1]) / scale_y,
            (t - midpoint[0]) / scale_x,
        )
        .mul_add(scale_y, midpoint[1])
    }
}

/// Falls back to [`DEFAULT_ELASTIC_PERIOD`] for a non-finite or
/// non-positive elastic period (Flutter asserts `period > 0`).
const fn sanitize_elastic_period(period: f32) -> f32 {
    positive_or(period, DEFAULT_ELASTIC_PERIOD)
}

/// Flutter's `_bounce` (`animation/curves.dart:1273-1288`); `t` is already
/// clamped to `0.0..=1.0`, and the endpoints return exactly.
fn bounce_out(t: f32) -> f32 {
    if t <= 0.0 || t >= 1.0 {
        return t;
    }
    if t < 1.0 / 2.75 {
        7.5625 * t * t
    } else if t < 2.0 / 2.75 {
        let shifted = t - 1.5 / 2.75;
        (7.5625 * shifted).mul_add(shifted, 0.75)
    } else if t < 2.5 / 2.75 {
        let shifted = t - 2.25 / 2.75;
        (7.5625 * shifted).mul_add(shifted, 0.9375)
    } else {
        let shifted = t - 2.625 / 2.75;
        (7.5625 * shifted).mul_add(shifted, 0.984_375)
    }
}

/// Flutter's `ElasticOutCurve.transformInternal`
/// (`animation/curves.dart:1375-1385`), with exact endpoints like
/// Flutter's `Curve.transform` guard.
fn elastic_out(t: f32, period: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let s = period / 4.0;
    (-10.0 * t)
        .exp2()
        .mul_add((((t - s) * std::f32::consts::TAU) / period).sin(), 1.0)
}

/// Flutter's `ElasticInCurve.transformInternal`
/// (`animation/curves.dart:1351-1360`), with exact endpoints.
fn elastic_in(t: f32, period: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let s = period / 4.0;
    let shifted_t = t - 1.0;
    -(10.0 * shifted_t).exp2() * (((shifted_t - s) * std::f32::consts::TAU) / period).sin()
}

/// Flutter's `ElasticInOutCurve.transformInternal`
/// (`animation/curves.dart:1406-1418`), with exact endpoints.
fn elastic_in_out(t: f32, period: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let s = period / 4.0;
    let shifted_t = t.mul_add(2.0, -1.0);
    if shifted_t < 0.0 {
        -0.5 * (10.0 * shifted_t).exp2()
            * (((shifted_t - s) * std::f32::consts::TAU) / period).sin()
    } else {
        (0.5 * (-10.0 * shifted_t).exp2()).mul_add(
            (((shifted_t - s) * std::f32::consts::TAU) / period).sin(),
            1.0,
        )
    }
}

/// Flutter's `SawTooth.transformInternal` (`animation/curves.dart:139-143`):
/// `fract(t * count)`, with the endpoint guard at `t = 1.0` (the raw
/// formula would give `0.0` there) and a `count` of `0` treated as `1`.
fn saw_tooth(t: f32, count: u32) -> f32 {
    if t >= 1.0 {
        return 1.0;
    }
    let scaled = t * u32_to_f32(count.max(1));
    scaled - scaled.trunc()
}

#[cfg(test)]
mod tests {
    use super::{DEFAULT_ELASTIC_PERIOD, EasingCurve};

    fn assert_close(actual: f32, expected: f32, tolerance: f32, label: &str) {
        assert!(
            (actual - expected).abs() <= tolerance,
            "{label}: expected {expected}, got {actual}"
        );
    }

    #[test]
    fn bounce_out_matches_flutter_segments() {
        // Gold values from Flutter's `_bounce` (`animation/curves.dart:1273-1288`):
        // segment boundaries land on 1.0, mid-segment points are exact
        // binary fractions of the 7.5625 parabola.
        let curve = EasingCurve::BounceOut;
        assert_close(curve.ease(0.0), 0.0, 1e-6, "bounceOut(0)");
        assert_close(curve.ease(1.0), 1.0, 1e-6, "bounceOut(1)");
        assert_close(curve.ease(1.0 / 2.75), 1.0, 1e-5, "bounceOut(seg1 end)");
        assert_close(curve.ease(0.25), 0.472_656_25, 1e-6, "bounceOut(0.25)");
        assert_close(curve.ease(0.5), 0.765_625, 1e-6, "bounceOut(0.5)");
        assert_close(curve.ease(2.0 / 2.75), 1.0, 1e-5, "bounceOut(seg2 end)");
        assert_close(curve.ease(0.8), 0.94, 1e-6, "bounceOut(0.8)");
        assert_close(curve.ease(2.5 / 2.75), 1.0, 1e-5, "bounceOut(seg3 end)");
        assert_close(curve.ease(0.95), 0.984_531_2, 1e-5, "bounceOut(0.95)");
    }

    #[test]
    fn bounce_in_and_in_out_match_flutter() {
        // bounceIn(t) = 1 - bounceOut(1 - t); bounceInOut mirrors at 0.5.
        assert_close(
            EasingCurve::BounceIn.ease(0.5),
            0.234_375,
            1e-6,
            "bounceIn(0.5)",
        );
        assert_close(EasingCurve::BounceIn.ease(0.0), 0.0, 1e-6, "bounceIn(0)");
        assert_close(EasingCurve::BounceIn.ease(1.0), 1.0, 1e-6, "bounceIn(1)");
        assert_close(
            EasingCurve::BounceInOut.ease(0.25),
            0.117_187_5,
            1e-6,
            "bounceInOut(0.25)",
        );
        assert_close(
            EasingCurve::BounceInOut.ease(0.5),
            0.5,
            1e-6,
            "bounceInOut(0.5)",
        );
        assert_close(
            EasingCurve::BounceInOut.ease(0.75),
            0.882_812_5,
            1e-6,
            "bounceInOut(0.75)",
        );
    }

    #[test]
    fn elastic_curves_match_flutter_formulas() {
        // Period 0.4 (Flutter default): s = 0.1, angular factor 2π/0.4.
        // elasticOut peaks at t = 0.1/0.3/0.5 (sin = 0 → 1.0), overshoots
        // to 1.25 at t = 0.2 and undershoots to 0.9375 at t = 0.4.
        let out = EasingCurve::elastic_out(DEFAULT_ELASTIC_PERIOD);
        assert_close(out.ease(0.0), 0.0, 1e-6, "elasticOut(0)");
        assert_close(out.ease(0.1), 1.0, 1e-5, "elasticOut(0.1)");
        assert_close(out.ease(0.2), 1.25, 1e-5, "elasticOut(0.2)");
        assert_close(out.ease(0.3), 1.0, 1e-5, "elasticOut(0.3)");
        assert_close(out.ease(0.4), 0.937_5, 1e-5, "elasticOut(0.4)");
        assert_close(out.ease(0.5), 1.0, 1e-5, "elasticOut(0.5)");
        assert_close(out.ease(1.0), 1.0, 1e-6, "elasticOut(1) exact endpoint");

        // elasticIn: zero-crossings at t = 0.9, undershoot -0.25 at t = 0.8.
        let inward = EasingCurve::elastic_in(DEFAULT_ELASTIC_PERIOD);
        assert_close(inward.ease(0.0), 0.0, 1e-6, "elasticIn(0) exact endpoint");
        assert_close(inward.ease(0.8), -0.25, 1e-5, "elasticIn(0.8)");
        assert_close(inward.ease(0.9), 0.0, 1e-5, "elasticIn(0.9)");
        assert_close(inward.ease(1.0), 1.0, 1e-6, "elasticIn(1)");

        // elasticInOut: symmetric overshoot pair around the midpoint.
        let in_out = EasingCurve::elastic_in_out(DEFAULT_ELASTIC_PERIOD);
        assert_close(in_out.ease(0.2), -0.007_812_5, 1e-5, "elasticInOut(0.2)");
        assert_close(in_out.ease(0.5), 0.5, 1e-5, "elasticInOut(0.5)");
        assert_close(in_out.ease(0.8), 1.007_812_5, 1e-5, "elasticInOut(0.8)");
        assert_close(in_out.ease(1.0), 1.0, 1e-6, "elasticInOut(1)");

        // A custom period rescales the phase: period 0.2 peaks at t = 0.1.
        let fast = EasingCurve::elastic_out(0.2);
        assert_close(fast.ease(0.1), 1.5, 1e-5, "elasticOut(0.2 period)(0.1)");

        // Invalid periods fall back to the Flutter default.
        assert_eq!(
            EasingCurve::elastic_out(0.0),
            EasingCurve::elastic_out(DEFAULT_ELASTIC_PERIOD)
        );
        assert_eq!(
            EasingCurve::elastic_in(f32::NAN),
            EasingCurve::elastic_in(DEFAULT_ELASTIC_PERIOD)
        );
    }

    #[test]
    fn saw_tooth_matches_flutter_teeth() {
        // SawTooth(count) = fract(t * count) (`animation/curves.dart:139-143`),
        // with Flutter's endpoint guard at t = 1.
        let curve = EasingCurve::saw_tooth(3);
        assert_close(curve.ease(0.0), 0.0, 1e-6, "sawtooth(0)");
        assert_close(curve.ease(0.25), 0.75, 1e-6, "sawtooth(0.25)");
        assert_close(curve.ease(1.0 / 3.0), 0.0, 1e-5, "sawtooth tooth 1");
        assert_close(curve.ease(0.5), 0.5, 1e-6, "sawtooth(0.5)");
        assert_close(curve.ease(2.0 / 3.0), 0.0, 1e-5, "sawtooth tooth 2");
        assert_close(curve.ease(0.999), 0.997, 1e-5, "sawtooth(0.999)");
        assert_close(curve.ease(1.0), 1.0, 1e-6, "sawtooth(1) endpoint guard");
        assert_eq!(EasingCurve::saw_tooth(0).ease(0.25), 0.25);
    }

    #[test]
    fn flipped_partners_mirror_exactly() {
        // flipped() swaps bounce/elastic partners; the InOut forms are
        // symmetric. Compare against the defining identity 1 - c(1 - t).
        let samples = [0.05_f32, 0.2, 0.37, 0.5, 0.63, 0.8, 0.95];
        for curve in [
            EasingCurve::BounceOut,
            EasingCurve::BounceIn,
            EasingCurve::BounceInOut,
            EasingCurve::elastic_out(DEFAULT_ELASTIC_PERIOD),
            EasingCurve::elastic_in(DEFAULT_ELASTIC_PERIOD),
            EasingCurve::elastic_in_out(DEFAULT_ELASTIC_PERIOD),
        ] {
            let flipped = curve.try_flipped().unwrap_or(curve);
            for t in samples {
                assert_close(
                    flipped.ease(t),
                    1.0 - curve.ease(1.0 - t),
                    1e-5,
                    "flipped identity",
                );
            }
        }
        // The sawtooth flips onto itself away from its teeth.
        let saw = EasingCurve::saw_tooth(3);
        assert_close(
            saw.try_flipped().unwrap_or(saw).ease(0.25),
            1.0 - saw.ease(0.75),
            1e-6,
            "sawtooth flipped(0.25)",
        );
    }

    #[test]
    fn try_constructors_reject_non_cubic_inners() {
        // Threshold inner cannot flatten: None (the legacy constructors
        // fall back instead — see below).
        assert_eq!(
            EasingCurve::try_interval(0.0, 1.0, EasingCurve::Threshold(0.5)),
            None
        );
        assert_eq!(
            EasingCurve::try_split(0.5, EasingCurve::Linear, EasingCurve::BounceOut),
            None
        );
        assert_eq!(EasingCurve::Threshold(0.5).try_flipped(), None);
        assert!(
            EasingCurve::try_split(0.5, EasingCurve::Linear, EasingCurve::EaseOutCubic).is_some()
        );
        assert!(EasingCurve::try_interval(0.25, 0.75, EasingCurve::Linear).is_some());
        assert!(
            EasingCurve::try_interval(
                0.0,
                1.0,
                EasingCurve::Interval {
                    begin: 0.0,
                    end: 0.5,
                    inner: [0.0, 0.0, 1.0, 1.0],
                }
            )
            .is_none()
        );
        assert_eq!(
            EasingCurve::elastic_out(DEFAULT_ELASTIC_PERIOD).try_flipped(),
            Some(EasingCurve::elastic_in(DEFAULT_ELASTIC_PERIOD))
        );
        assert_eq!(
            EasingCurve::BounceOut.try_flipped(),
            Some(EasingCurve::BounceIn)
        );
        // New variants have no single-cubic representation.
        assert_eq!(EasingCurve::BounceOut.cubic_points(), None);
        assert_eq!(EasingCurve::saw_tooth(2).cubic_points(), None);
        assert_eq!(
            EasingCurve::elastic_in(DEFAULT_ELASTIC_PERIOD).cubic_points(),
            None
        );
    }

    #[test]
    fn split_curve_with_nan_split_does_not_return_nan() {
        let curve = EasingCurve::Split {
            split: f32::NAN,
            begin_curve: [0.0, 0.0, 1.0, 1.0],
            end_curve: [0.0, 0.0, 1.0, 1.0],
        };
        let value = curve.ease(0.5);
        assert!(value.is_finite(), "expected finite value, got {value}");
        assert_close(value, 0.5, 1e-6, "NaN split falls back to the midpoint");
        for t in [0.25_f32, 0.75] {
            assert!(curve.ease(t).is_finite(), "finite at t={t}");
        }
    }

    #[test]
    #[allow(
        deprecated,
        reason = "pinning the deprecated legacy constructors' cubic-inner behaviour for one minor"
    )]
    fn legacy_interval_with_cubic_inner_still_works() {
        // Legacy constructors keep working for cubic-representable inners;
        // the non-cubic fallback they retain is guarded by a debug_assert
        // (and covered by try_* returning None above), so it must not be
        // exercised in a debug test build.
        let legacy = EasingCurve::interval(0.0, 1.0, EasingCurve::Linear);
        assert_close(legacy.ease(0.5), 0.5, 1e-6, "legacy interval linear");
        let split = EasingCurve::split(0.5, EasingCurve::Linear, EasingCurve::EaseOutCubic);
        assert_close(split.ease(0.25), 0.25, 1e-5, "legacy split begin");
    }
}
