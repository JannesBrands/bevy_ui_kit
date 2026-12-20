//! Motion driver selection, spring descriptions, and physics tolerances.
//!
//! This module is the WP-1 home of the types every animated primitive
//! shares: [`SpringDescription`] (lifted from the scroll layer, where
//! `ScrollSpringDescription` remains as an alias), [`Tolerance`] and the
//! [`Simulation`] trait (lifted from `scroll/physics_primitives`, which
//! re-exports both so existing scroll paths keep working), and
//! [`MotionDriver`], the per-builder choice between Flutter's
//! duration-first timed model and an explicit spring.

use super::curve::EasingCurve;
use super::helpers::sanitize_duration;
use super::spring::{DEFAULT_SPRING_DAMPING, DEFAULT_SPRING_MASS, DEFAULT_SPRING_STIFFNESS};
use std::f32::consts::PI;

/// How close a simulation must come to rest to count as done
/// (Flutter `Tolerance`, `physics/tolerance.dart:9-44`).
///
/// [`Self::DEFAULT`] mirrors Flutter's `Tolerance.defaultTolerance`
/// (`±0.001` on distance, time, and velocity). [`Self::for_dpr`] mirrors
/// the scroll physics factory `ScrollPhysics.toleranceFor`
/// (`widgets/scroll_physics.dart:462-468`): distance `1 / dpr` logical
/// pixels and velocity `1 / (0.050 · dpr)` logical pixels per second, so
/// at DPR `1.0` the fields are `1.0` and `20.0` — the values the scroll
/// simulations historically hardcoded. The `time` field (Flutter
/// `Tolerance.time`, `physics/tolerance.dart:32-37`) stays at the
/// `0.001 s` default for scroll tolerances, as in Flutter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tolerance {
    /// Maximum distance from the rest position that counts as done, in
    /// the simulation's length units (logical pixels for scroll).
    pub distance: f32,
    /// Maximum duration difference that counts as equal, in seconds
    /// (Flutter `Tolerance.time`).
    pub time: f32,
    /// Maximum speed that counts as done, in length units per second
    /// (logical pixels per second for scroll).
    pub velocity: f32,
}

impl Tolerance {
    /// Flutter's `Tolerance.defaultTolerance`: `±0.001` everywhere
    /// (`physics/tolerance.dart:20-23`).
    pub const DEFAULT: Self = Self {
        distance: 1e-3,
        time: 1e-3,
        velocity: 1e-3,
    };

    /// Creates a tolerance from explicit distance and velocity bounds;
    /// `time` takes Flutter's `0.001 s` default (override with
    /// [`Self::with_time`]).
    #[must_use]
    pub const fn new(distance: f32, velocity: f32) -> Self {
        Self {
            distance,
            time: 1e-3,
            velocity,
        }
    }

    /// Overrides the time bound (Flutter `Tolerance.time`).
    #[must_use]
    pub const fn with_time(mut self, time: f32) -> Self {
        self.time = time;
        self
    }

    /// Scroll tolerance for a device pixel ratio (`toleranceFor`,
    /// `widgets/scroll_physics.dart:462-468`): distance `1 / dpr`,
    /// velocity `1 / (0.050 · dpr)`. A non-finite or non-positive `dpr`
    /// falls back to `1.0`.
    #[must_use]
    pub const fn for_dpr(dpr: f32) -> Self {
        let dpr = if dpr.is_finite() && dpr > 0.0 {
            dpr
        } else {
            1.0
        };
        Self {
            distance: 1.0 / dpr,
            time: 1e-3,
            velocity: 1.0 / (0.050 * dpr),
        }
    }

    /// Scroll tolerance for a window scale factor — the found-scroll
    /// name for [`Self::for_dpr`] (`ScrollPhysics.toleranceFor` by
    /// `devicePixelRatio`, `widgets/scroll_physics.dart:462-468`):
    /// distance `1 / scale`, velocity `1 / (0.050 · scale)`. A
    /// non-finite or non-positive scale falls back to `1.0`, so the
    /// DPR-1 values (`1.0` px, `20.0` px/s) are the default when no
    /// scale context exists.
    #[deprecated(note = "use for_dpr, the canonical name; for_scale_factor is the less-used alias")]
    #[must_use]
    pub const fn for_scale_factor(scale_factor: f32) -> Self {
        Self::for_dpr(scale_factor)
    }

    /// Returns `true` when both `distance` and `velocity` are strictly
    /// within this tolerance — the `nearZero` check Flutter's spring
    /// `isDone` performs (`physics/spring_simulation.dart:258-261`).
    #[must_use]
    pub fn is_within(&self, distance: f32, velocity: f32) -> bool {
        distance.abs() < self.distance && velocity.abs() < self.velocity
    }
}

impl Default for Tolerance {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// A one-dimensional trajectory that can be evaluated at any time
/// (Flutter `Simulation`, `physics/simulation.dart:36-60`).
///
/// This is deliberately a flat trait, not a port of Flutter's class
/// hierarchy: the concrete simulations in the scroll layer
/// ([`crate::scroll::FrictionSimulation`],
/// [`crate::scroll::GravitySimulation`],
/// [`crate::scroll::ScrollSpringSimulation`],
/// [`crate::scroll::ClampingScrollSimulation`],
/// [`crate::scroll::BouncingScrollSimulation`]) each keep their own
/// inherent `position_at`/`velocity_at`/`is_done_at` API, and the trait
/// exists so generic wrappers such as
/// [`crate::scroll::ClampedSimulation`] can compose them. Times are in
/// seconds; every implementation clamps negative times to `0.0` and
/// treats non-finite times as `0.0`.
///
/// Since WP-2 the concrete simulations also drive an
/// [`crate::motion::AnimationControllerState`] through the owned
/// [`crate::motion::AnimationSimulation`] adapter
/// (`animate_with`/`animate_back_with_simulation`, Flutter's
/// `animateWith`/`animateBackWith`).
pub trait Simulation {
    /// Position at `time_secs` (`Simulation.x`).
    fn position_at(&self, time_secs: f32) -> f32;
    /// Velocity at `time_secs` (`Simulation.dx`).
    fn velocity_at(&self, time_secs: f32) -> f32;
    /// Whether the simulation has come to rest by `time_secs`
    /// (`Simulation.isDone`).
    fn is_done_at(&self, time_secs: f32) -> bool;

    /// Flutter's `Simulation.x`: alias of [`Simulation::position_at`].
    fn x(&self, time_secs: f32) -> f32 {
        self.position_at(time_secs)
    }

    /// Flutter's `Simulation.dx`: alias of [`Simulation::velocity_at`].
    fn dx(&self, time_secs: f32) -> f32 {
        self.velocity_at(time_secs)
    }
}

/// The kind of analytic solution a spring's constants select
/// (Flutter `SpringType`, `physics/spring_simulation.dart:164-175`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SpringType {
    /// Critically damped: returns to rest without bouncing, fastest.
    CriticallyDamped,
    /// Underdamped: bounces past the rest position while settling.
    UnderDamped,
    /// Overdamped: returns without bouncing, slower than critical.
    OverDamped,
}

/// Spring constants (Flutter `SpringDescription`,
/// `physics/spring_simulation.dart:23-158`).
///
/// This is the motion-layer home of the description the scroll layer
/// historically carried as `ScrollSpringDescription` (kept as an alias
/// of this type): mass `m`, stiffness `k`, and viscous damping `c` drive
/// the analytic solution in [`crate::numeric::spring_solution`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringDescription {
    /// Spring mass (`m`).
    pub mass: f32,
    /// Spring stiffness (`k`).
    pub stiffness: f32,
    /// Viscous damping coefficient (`c`).
    pub damping: f32,
}

impl SpringDescription {
    /// Flutter's default scroll spring: mass `0.5`, stiffness `100.0`,
    /// damping ratio `1.1`, i.e. `c = 1.1 * 2 * sqrt(0.5 * 100) ≈ 15.5563`
    /// (`ScrollPhysics._kDefaultSpring`, `widgets/scroll_physics.dart:434-438`).
    pub const DEFAULT: Self = Self {
        mass: 0.5,
        stiffness: 100.0,
        damping: 15.556_349,
    };

    /// Flutter's fast-deceleration bouncing spring: mass `0.3`, stiffness
    /// `75.0`, damping ratio `1.3`, i.e. `c = 1.3 * 2 * sqrt(0.3 * 75) ≈
    /// 12.3329` (`BouncingScrollPhysics.spring` for
    /// `ScrollDecelerationRate.fast`, `widgets/scroll_physics.dart:940-941`).
    pub const FAST: Self = Self {
        mass: 0.3,
        stiffness: 75.0,
        damping: 12.332_883,
    };

    /// Exponential rubber-band spring for a *stationary* overscroll release
    /// under bouncing scroll physics
    /// (`BouncingScrollPhysics.rubberBandSpring`, `widgets/scroll_physics.dart:795-805`).
    ///
    /// Flutter forces a first-order exponential decay with a `0.07 s`
    /// half-life (`λ = ln(2) / 0.07 ≈ 9.9021 /s`) out of an overdamped
    /// spring with roots `-λ` and `-100000λ`: mass `1.0`, stiffness
    /// `1e5 * λ² ≈ 9_805_163.55`, damping `(1e5 + 1) * λ ≈ 990_220.16`.
    /// A `100 px` overscroll therefore reads back to `≈37.1 px` after
    /// `100 ms` (the default spring reads `≈60.9 px`).
    pub const RUBBER_BAND: Self = Self {
        mass: 1.0,
        stiffness: 9_805_164.0,
        damping: 990_220.2,
    };

    /// Creates a spring from mass, stiffness, and damping
    /// (`SpringDescription`, `physics/spring_simulation.dart:27`).
    #[must_use]
    pub const fn new(mass: f32, stiffness: f32, damping: f32) -> Self {
        Self {
            mass,
            stiffness,
            damping,
        }
    }

    /// Creates a spring from mass, stiffness, and damping ratio
    /// (`SpringDescription.withDampingRatio`,
    /// `physics/spring_simulation.dart:40-44`): `c = ratio * 2 * sqrt(m * k)`.
    ///
    /// Flutter's ratio defaults to `1.0` (critically damped). Hardening
    /// carried over from the scroll layer: non-finite or non-positive
    /// mass/stiffness fall back to the corresponding [`Self::DEFAULT`]
    /// component; a non-finite ratio falls back to Flutter's `1.0`
    /// default (the scroll layer's former `1.1` fallback was a deviation
    /// — `1.1` is the scroll spring's explicitly chosen ratio, not a
    /// generic default).
    #[must_use]
    pub fn with_damping_ratio(mass: f32, stiffness: f32, ratio: f32) -> Self {
        let mass = if mass.is_finite() && mass > 0.0 {
            mass
        } else {
            Self::DEFAULT.mass
        };
        let stiffness = if stiffness.is_finite() && stiffness > 0.0 {
            stiffness
        } else {
            Self::DEFAULT.stiffness
        };
        let ratio = if ratio.is_finite() { ratio } else { 1.0 };
        Self {
            mass,
            stiffness,
            damping: ratio * 2.0 * (mass * stiffness).sqrt(),
        }
    }

    /// Creates a spring from a desired perceptual `duration_secs` and
    /// `bounce` (`SpringDescription.withDurationAndBounce`,
    /// `physics/spring_simulation.dart:70-82`, the same result as
    /// `SwiftUI`'s `spring(duration:bounce:)`):
    ///
    /// * mass is fixed at `1.0`,
    /// * stiffness is `4π² · mass / duration²`,
    /// * the damping ratio is `1 - bounce` for `bounce > 0` and
    ///   `1 / (bounce + 1)` otherwise (`bounce = 0` is critically
    ///   damped, `bounce = 1` is undamped, negative values overdamp),
    ///   giving `damping = ratio · 2 · √(mass · stiffness)`.
    ///
    /// Like Flutter's `Duration`, the duration is rounded to whole
    /// milliseconds before the stiffness is derived
    /// (`duration.inMilliseconds`, `:75`), and [`Self::duration_secs`]
    /// applies the same rounding on the way back out (`:133-137`).
    ///
    /// [`Self::duration_secs`] and [`Self::bounce`] invert this mapping.
    /// A non-finite or non-positive duration falls back to Flutter's
    /// `500 ms` default, while a positive sub-half-millisecond
    /// duration (which would round to `0 ms`) takes the smallest
    /// positive millisecond step; a non-finite bounce falls back to `0.0`, and a
    /// bounce of exactly `-1` (which would divide by zero) falls back to
    /// the critical ratio `1.0`.
    #[must_use]
    pub fn with_duration_and_bounce(duration_secs: f32, bounce: f32) -> Self {
        let duration_secs = if duration_secs.is_finite() && duration_secs > 0.0 {
            // Flutter carries durations as whole milliseconds
            // (`Duration.inMilliseconds`, `physics/spring_simulation.dart:75`).
            // A positive sub-half-millisecond duration rounds to
            // `0.0`; take the smallest positive millisecond step
            // instead of dividing by zero into infinite stiffness.
            let rounded = (duration_secs * 1000.0).round() / 1000.0;
            if rounded > 0.0 { rounded } else { 0.001 }
        } else {
            0.5
        };
        let bounce = if bounce.is_finite() { bounce } else { 0.0 };
        let ratio = if bounce > 0.0 {
            1.0 - bounce
        } else {
            1.0 / (bounce + 1.0)
        };
        let ratio = if ratio.is_finite() { ratio } else { 1.0 };
        let mass = 1.0;
        let stiffness = (4.0 * PI * PI * mass) / (duration_secs * duration_secs);
        Self {
            mass,
            stiffness,
            damping: ratio * 2.0 * (mass * stiffness).sqrt(),
        }
    }

    /// Perceptual duration in seconds (`SpringDescription.duration`,
    /// `physics/spring_simulation.dart:133-137`):
    /// `√(4π² · mass / stiffness)`, rounded to whole milliseconds
    /// exactly like Flutter's `Duration(milliseconds: …)` result.
    /// Returns `0.0` for non-finite or non-positive mass/stiffness.
    #[must_use]
    pub fn duration_secs(&self) -> f32 {
        if self.mass.is_finite()
            && self.mass > 0.0
            && self.stiffness.is_finite()
            && self.stiffness > 0.0
        {
            let secs = (4.0 * PI * PI * self.mass / self.stiffness).sqrt();
            (secs * 1000.0).round() / 1000.0
        } else {
            0.0
        }
    }

    /// Bounce of this spring (`SpringDescription.bounce`,
    /// `physics/spring_simulation.dart:151-154`): `0.0` is critically
    /// damped, values towards `1.0` bounce more, negative values are
    /// overdamped. Derived from [`Self::damping_ratio`]:
    /// `ratio < 1` gives `1 - ratio`, otherwise `1 / ratio - 1`.
    #[must_use]
    pub fn bounce(&self) -> f32 {
        let ratio = self.damping_ratio();
        if ratio < 1.0 {
            1.0 - ratio
        } else {
            (1.0 / ratio) - 1.0
        }
    }

    /// The damping kind these constants select (`SpringType`,
    /// `physics/spring_simulation.dart:164-175,237`), by the sign of
    /// `damping² - 4 · mass · stiffness`.
    #[must_use]
    pub fn spring_type(&self) -> SpringType {
        let discriminant = f32::mul_add(
            -4.0 * self.mass,
            self.stiffness,
            self.damping * self.damping,
        );
        if discriminant > 0.0 {
            SpringType::OverDamped
        } else if discriminant < 0.0 {
            SpringType::UnderDamped
        } else {
            SpringType::CriticallyDamped
        }
    }

    /// Damping ratio `c / (2 * sqrt(m * k))` (`1.0` is critically damped).
    #[must_use]
    pub fn damping_ratio(&self) -> f32 {
        let denom = 2.0 * (self.mass * self.stiffness).sqrt();
        if denom.is_finite() && denom > 0.0 && self.damping.is_finite() {
            self.damping / denom
        } else {
            1.0
        }
    }
}

impl Default for SpringDescription {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Which driver an animated primitive's builder selected (WP-1,
/// ANIM-01): Flutter's implicit animations are duration-first —
///
/// * [`Self::Timed`] is `duration` (required) plus `curve`
///   ([`EasingCurve::Linear`] unless overridden), mirroring Flutter's
///   `Animated*` widgets (`widgets/implicit_animations.dart:284-303`);
/// * [`Self::Spring`] is the explicit physics alternative, carrying the
///   caller's [`SpringDescription`] instead of the foundation's former
///   invented spring defaults.
///
/// Builders take this choice at construction (`new(target, duration_secs)`
/// for timed, `new_spring(target, description)` for spring) rather than
/// defaulting to a spring; this enum is the state-side storage of that
/// choice.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MotionDriver {
    /// Duration-first timed transitions with the given duration (seconds)
    /// and easing curve.
    Timed {
        /// Transition duration in seconds.
        duration_secs: f32,
        /// Easing applied to timed transitions.
        curve: EasingCurve,
    },
    /// Physics spring transitions driven by the given description.
    Spring(SpringDescription),
}

impl MotionDriver {
    /// Legacy spring driver with the primitive
    /// [`super::spring::SpringScalar`] defaults; the hand-built-state
    /// default (see the [`Default`] impl). Const so const constructors
    /// can embed it.
    pub const LEGACY_DEFAULT: Self = Self::Spring(SpringDescription::new(
        DEFAULT_SPRING_MASS,
        DEFAULT_SPRING_STIFFNESS,
        DEFAULT_SPRING_DAMPING,
    ));

    /// Timed driver with the given duration and curve.
    ///
    /// Non-finite and negative durations sanitize to `0.0` (instant),
    /// matching [`crate::motion::TimedCurve::new`].
    #[must_use]
    pub const fn timed(duration_secs: f32, curve: EasingCurve) -> Self {
        Self::Timed {
            duration_secs: sanitize_duration(duration_secs),
            curve,
        }
    }

    /// Spring driver with the given description.
    #[must_use]
    pub const fn spring(description: SpringDescription) -> Self {
        Self::Spring(description)
    }

    /// The timed duration in seconds, or `None` for a spring driver.
    #[must_use]
    pub const fn duration_secs(self) -> Option<f32> {
        match self {
            Self::Timed { duration_secs, .. } => Some(duration_secs),
            Self::Spring(_) => None,
        }
    }

    /// The timed easing curve, or `None` for a spring driver.
    #[must_use]
    pub const fn curve(self) -> Option<EasingCurve> {
        match self {
            Self::Timed { curve, .. } => Some(curve),
            Self::Spring(_) => None,
        }
    }

    /// The spring description, or `None` for a timed driver.
    #[must_use]
    pub const fn spring_description(self) -> Option<SpringDescription> {
        match self {
            Self::Timed { .. } => None,
            Self::Spring(description) => Some(description),
        }
    }

    /// Returns `true` for the timed driver.
    #[must_use]
    pub const fn is_timed(self) -> bool {
        matches!(self, Self::Timed { .. })
    }

    /// Returns `true` for the spring driver.
    #[must_use]
    pub const fn is_spring(self) -> bool {
        matches!(self, Self::Spring(_))
    }

    /// Returns this driver as a timed driver with the given duration,
    /// preserving the curve of a timed driver and using
    /// [`EasingCurve::Linear`] (Flutter's implicit-animation default,
    /// `widgets/implicit_animations.dart:288`) when converting a spring
    /// driver.
    #[must_use]
    pub const fn with_duration(self, duration_secs: f32) -> Self {
        let curve = match self {
            Self::Timed { curve, .. } => curve,
            Self::Spring(_) => EasingCurve::Linear,
        };
        Self::timed(duration_secs, curve)
    }

    /// Returns this driver as a timed driver with the given curve.
    ///
    /// A spring driver converts to timed with its perceptual
    /// [`SpringDescription::duration_secs`] as the duration, so calling
    /// `curve()` on a spring builder switches it to the closest timed
    /// equivalent instead of silently discarding the curve.
    #[must_use]
    pub fn with_curve(self, curve: EasingCurve) -> Self {
        match self {
            Self::Timed { duration_secs, .. } => Self::timed(duration_secs, curve),
            Self::Spring(description) => Self::timed(description.duration_secs(), curve),
        }
    }

    /// Applies this driver's spring description to `spring` (mass,
    /// stiffness, damping), ignoring non-finite or non-positive
    /// mass/stiffness and non-finite damping. Timed drivers leave the
    /// spring untouched. An undamped description (`damping = 0.0`,
    /// Flutter `bounce = 1`) is applied verbatim.
    pub fn apply_spring(self, spring: &mut super::spring::SpringScalar) {
        if let Self::Spring(description) = self {
            if description.mass.is_finite() && description.mass > 0.0 {
                spring.mass = description.mass;
            }
            if description.stiffness.is_finite() && description.stiffness > 0.0 {
                spring.stiffness = description.stiffness;
            }
            if description.damping.is_finite() {
                spring.damping = description.damping;
            }
        }
    }
}

impl Default for MotionDriver {
    /// Legacy state-construction default: a spring with the primitive
    /// [`super::spring::SpringScalar`] defaults. Builders never use this
    /// default — they require an explicit timed or spring choice — but
    /// hand-built states (`…State::default()`, struct-update literals)
    /// keep the pre-WP-1 spring behaviour their setters documented.
    fn default() -> Self {
        Self::LEGACY_DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::{MotionDriver, SpringDescription, SpringType, Tolerance};
    use crate::motion::curve::EasingCurve;
    use crate::motion::spring::SpringScalar;

    #[test]
    fn spring_description_ratios_match_flutter() {
        // `SpringDescription.withDampingRatio(mass: 1, stiffness: 100,
        // ratio: 1.0)` is critically damped with c = 2·√100 = 20
        // (`physics/spring_simulation.dart:40-44`).
        let critical = SpringDescription::with_damping_ratio(1.0, 100.0, 1.0);
        assert!((critical.damping - 20.0).abs() < 1e-6);
        assert_eq!(critical.spring_type(), SpringType::CriticallyDamped);
        assert!((critical.bounce()).abs() < 1e-6);

        // Ratio 0.3 underdamps: c = 0.3 · 2 · 10 = 6, bounce = 1 - 0.3.
        let bouncy = SpringDescription::with_damping_ratio(1.0, 100.0, 0.3);
        assert!((bouncy.damping - 6.0).abs() < 1e-6);
        assert_eq!(bouncy.spring_type(), SpringType::UnderDamped);
        assert!((bouncy.bounce() - 0.7).abs() < 1e-6);

        // The scroll default spring is overdamped (ratio 1.1).
        assert_eq!(
            SpringDescription::DEFAULT.spring_type(),
            SpringType::OverDamped
        );
        assert!((SpringDescription::DEFAULT.damping_ratio() - 1.1).abs() < 1e-6);
    }

    #[test]
    fn spring_description_duration_and_bounce_match_flutter_ms_rounding() {
        // `withDurationAndBounce(duration: 300ms, bounce: 0.3)`:
        // k = 4π²/0.3² ≈ 438.649, ratio = 1 - 0.3 = 0.7,
        // c = 0.7 · 2 · √k ≈ 29.321 (`physics/spring_simulation.dart:70-82`).
        let spring = SpringDescription::with_duration_and_bounce(0.3, 0.3);
        assert!((spring.mass - 1.0).abs() < 1e-6);
        assert!(
            (spring.stiffness - 438.649).abs() < 0.01,
            "{}",
            spring.stiffness
        );
        assert!((spring.damping - 29.321).abs() < 0.01, "{}", spring.damping);
        assert!((spring.bounce() - 0.3).abs() < 1e-6);
        // `duration` round-trips through whole milliseconds (:133-137).
        assert!((spring.duration_secs() - 0.3).abs() < 1e-6);

        // The input duration is millisecond-rounded first (333.3 ms are
        // carried as 333 ms by a Dart `Duration`), so the derived
        // perceptual duration reports 333 ms, not 333.3 ms.
        let rounded = SpringDescription::with_duration_and_bounce(0.3333, 0.0);
        assert!(
            (rounded.duration_secs() - 0.333).abs() < 1e-6,
            "ms-rounded duration: {}",
            rounded.duration_secs()
        );
        // bounce = 0 is critically damped: ratio 1.0 (the discriminant
        // `c² - 4mk` sits at zero within float rounding, so assert the
        // ratio/bounce instead of the exact solution kind).
        assert!((rounded.damping_ratio() - 1.0).abs() < 1e-6);
        assert!(rounded.bounce().abs() < 1e-6);

        // bounce = 1 is undamped; bounce < 0 overdamps
        // (ratio = 1 / (bounce + 1)).
        let undamped = SpringDescription::with_duration_and_bounce(0.5, 1.0);
        assert!(undamped.damping.abs() < 1e-6);
        assert_eq!(undamped.spring_type(), SpringType::UnderDamped);
        let overdamped = SpringDescription::with_duration_and_bounce(0.5, -0.5);
        assert_eq!(overdamped.spring_type(), SpringType::OverDamped);
        assert!((overdamped.bounce() + 0.5).abs() < 1e-6);

        // Invalid input falls back to Flutter's 500 ms default.
        let fallback = SpringDescription::with_duration_and_bounce(0.0, 0.0);
        assert!((fallback.duration_secs() - 0.5).abs() < 1e-6);
    }

    #[test]
    fn spring_with_sub_half_millisecond_duration_stays_finite() {
        let spring = SpringDescription::with_duration_and_bounce(0.0001, 0.0);
        assert!(spring.mass.is_finite() && spring.mass > 0.0);
        assert!(spring.stiffness.is_finite() && spring.stiffness > 0.0);
        assert!(spring.damping.is_finite() && spring.damping >= 0.0);
        assert!((spring.duration_secs() - 0.001).abs() < 1e-6);
    }

    #[test]
    fn tolerance_time_defaults_and_overrides() {
        // Flutter `Tolerance.defaultTolerance` is ±0.001 on all three
        // fields (`physics/tolerance.dart:20-23`).
        assert!((Tolerance::DEFAULT.time - 1e-3).abs() < 1e-9);
        assert!((Tolerance::default().time - 1e-3).abs() < 1e-9);
        assert!((Tolerance::new(1.0, 20.0).time - 1e-3).abs() < 1e-9);
        assert!((Tolerance::for_dpr(2.0).time - 1e-3).abs() < 1e-9);
        let custom = Tolerance::new(1.0, 20.0).with_time(0.25);
        assert_eq!(custom.time, 0.25);
        assert_eq!(custom.distance, 1.0);
        assert_eq!(custom.velocity, 20.0);
        // Structurally, the lifted type still answers the scroll queries.
        assert!(Tolerance::DEFAULT.is_within(0.0005, -0.0005));
    }

    #[test]
    fn motion_driver_selection_and_conversion() {
        let timed = MotionDriver::timed(0.3, EasingCurve::Linear);
        assert!(timed.is_timed());
        assert!(!timed.is_spring());
        assert_eq!(timed.duration_secs(), Some(0.3));
        assert_eq!(timed.curve(), Some(EasingCurve::Linear));
        assert_eq!(timed.spring_description(), None);
        // Duration sanitizes like TimedCurve (negative/NaN → instant).
        assert_eq!(
            MotionDriver::timed(-1.0, EasingCurve::Linear).duration_secs(),
            Some(0.0)
        );

        let spring = MotionDriver::spring(SpringDescription::with_duration_and_bounce(0.4, 0.0));
        assert!(spring.is_spring());
        assert_eq!(spring.duration_secs(), None);
        // curve() on a spring builder converts to the timed equivalent
        // at the spring's perceptual duration (400 ms).
        let converted = spring.with_curve(EasingCurve::EaseIn);
        assert_eq!(converted.duration_secs(), Some(0.4));
        assert_eq!(converted.curve(), Some(EasingCurve::EaseIn));
        // duration() on a spring builder converts to timed-linear.
        let timed_linear = spring.with_duration(0.2);
        assert_eq!(timed_linear.duration_secs(), Some(0.2));
        assert_eq!(timed_linear.curve(), Some(EasingCurve::Linear));

        // apply_spring copies the description verbatim (including an
        // undamped 0.0), and timed drivers leave springs untouched.
        let mut scalar = SpringScalar::new(0.0);
        MotionDriver::spring(SpringDescription::new(0.5, 100.0, 0.0)).apply_spring(&mut scalar);
        assert_eq!(scalar.mass, 0.5);
        assert_eq!(scalar.stiffness, 100.0);
        assert_eq!(scalar.damping, 0.0);
        let mut untouched = SpringScalar::new(0.0);
        timed.apply_spring(&mut untouched);
        assert_eq!(untouched.stiffness, 300.0);

        // The hand-built-state default stays the legacy primitive spring.
        assert!(matches!(MotionDriver::default(), MotionDriver::Spring(_)));
        if let MotionDriver::Spring(description) = MotionDriver::default() {
            assert_eq!(description.mass, 1.0);
            assert_eq!(description.stiffness, 300.0);
            assert_eq!(description.damping, 32.0);
        }
    }
}
