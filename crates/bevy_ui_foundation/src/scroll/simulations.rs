//! Ballistic scroll simulations: spring, clamping, and bouncing.

use super::physics::ScrollDecelerationRate;
use super::physics_primitives::{FrictionSimulation, Tolerance};
use crate::numeric::spring_solution;

/// Spring constants for [`ScrollSpringSimulation`] — alias of the
/// motion-layer [`SpringDescription`]
/// (Flutter `SpringDescription`, `physics/spring_simulation.dart:23-158`).
/// WP-1 lifted the type out of the scroll layer (ANIM-16); this alias
/// keeps every scroll path (`ScrollSpringDescription::DEFAULT`,
/// `::with_damping_ratio`, …) working unchanged.
pub use crate::motion::driver::SpringDescription as ScrollSpringDescription;
use crate::motion::driver::SpringDescription;
pub use crate::motion::driver::SpringType;

impl SpringDescription {
    /// Spring for a [`ScrollDecelerationRate`]: [`Self::FAST`] for
    /// [`ScrollDecelerationRate::Fast`], [`Self::DEFAULT`] otherwise.
    #[must_use]
    pub const fn for_deceleration_rate(rate: ScrollDecelerationRate) -> Self {
        match rate {
            ScrollDecelerationRate::Normal => Self::DEFAULT,
            ScrollDecelerationRate::Fast => Self::FAST,
        }
    }
}

/// Analytic damped-spring trajectory
/// (Flutter `ScrollSpringSimulation`, `physics/spring_simulation.dart:204-266,282-396`).
///
/// Pure and testable: [`Self::position_at`]/[`Self::velocity_at`] (also
/// exposed under Flutter's names [`Self::x`]/[`Self::dx`]) evaluate the exact
/// solution for the spring's damping class (over-, under-, or critically
/// damped) at `time_secs`. Once the trajectory is within tolerance of the end
/// position at rest ([`Self::is_done_at`]), the position snaps exactly to
/// `end` (Flutter `ScrollSpringSimulation.x`,
/// `physics/spring_simulation.dart:279`); the velocity stays raw, as
/// Flutter's inherited `dx` does (`:270-280`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollSpringSimulation {
    /// Spring constants driving the trajectory.
    pub spring: ScrollSpringDescription,
    /// Position at `t = 0`, in logical pixels.
    pub start: f32,
    /// Rest position the spring settles at, in logical pixels.
    pub end: f32,
    /// Initial velocity at `t = 0`, in logical pixels per second.
    pub velocity: f32,
    /// Done tolerance (`Simulation.tolerance`,
    /// `physics/spring_simulation.dart:225`); [`Self::new`] defaults to
    /// the DPR-1 scroll tolerance (`Tolerance::for_dpr(1.0)`), and
    /// [`Self::with_tolerance`] overrides it (found-scroll-sliver WP-2).
    pub tolerance: Tolerance,
}

#[allow(
    clippy::same_name_method,
    reason = "inherent position_at/velocity_at/is_done_at/x/dx are the public Flutter-name API; the Simulation trait forwards to them"
)]
impl ScrollSpringSimulation {
    /// Creates a spring simulation from `start` towards `end` with the given
    /// initial velocity.
    #[must_use]
    pub const fn new(spring: ScrollSpringDescription, start: f32, end: f32, velocity: f32) -> Self {
        Self {
            spring,
            start,
            end,
            velocity,
            tolerance: Tolerance::for_dpr(1.0),
        }
    }

    /// Overrides the done tolerance (`Simulation.tolerance`).
    #[must_use]
    pub const fn with_tolerance(mut self, tolerance: Tolerance) -> Self {
        self.tolerance = tolerance;
        self
    }

    /// Exact (displacement-from-`end`, velocity) pair at `t`, before the
    /// done-snapping of [`Self::position_at`]. Delegates to the shared
    /// [`spring_solution`] core (`physics/spring_simulation.dart:284-396`).
    fn raw_solution(&self, time_secs: f32) -> (f32, f32) {
        spring_solution(
            self.spring.mass,
            self.spring.stiffness,
            self.spring.damping,
            self.start - self.end,
            self.velocity,
            time_secs,
        )
    }

    /// The damping kind of this simulation's spring
    /// ([`ScrollSpringDescription::spring_type`]).
    #[must_use]
    pub fn spring_type(&self) -> SpringType {
        self.spring.spring_type()
    }
    /// Returns `true` when the trajectory is within `tolerance` of `end`
    /// at rest (Flutter `SpringSimulation.isDone`,
    /// `physics/spring_simulation.dart:258-261`).
    #[must_use]
    pub fn is_done_at_with_tolerance(&self, time_secs: f32, tolerance: Tolerance) -> bool {
        let (x, dx) = self.raw_solution(time_secs);
        tolerance.is_within(x, dx)
    }

    /// Returns `true` when the trajectory is within [`Self::tolerance`]
    /// of `end` at rest (displacement below `1 px` and speed below
    /// `20 px/s` under the DPR-1 default `Tolerance::for_dpr(1.0)`,
    /// Flutter `ScrollPhysics.toleranceFor`,
    /// `widgets/scroll_physics.dart:462-468`, propagated by the scroll
    /// state from the window scale factor).
    #[must_use]
    pub fn is_done_at(&self, time_secs: f32) -> bool {
        self.is_done_at_with_tolerance(time_secs, self.tolerance)
    }

    /// Position at `time_secs` under `tolerance`; exactly `end` once the
    /// trajectory is done within that tolerance (Flutter
    /// `ScrollSpringSimulation.x`, `physics/spring_simulation.dart:279`).
    #[must_use]
    pub fn position_at_with_tolerance(&self, time_secs: f32, tolerance: Tolerance) -> f32 {
        if self.is_done_at_with_tolerance(time_secs, tolerance) {
            self.end
        } else {
            self.end + self.raw_solution(time_secs).0
        }
    }

    /// Position at `time_secs`; exactly `end` once [`Self::is_done_at`]
    /// (Flutter `ScrollSpringSimulation.x` snaps, `:279`).
    #[must_use]
    pub fn position_at(&self, time_secs: f32) -> f32 {
        self.position_at_with_tolerance(time_secs, self.tolerance)
    }

    /// Velocity at `time_secs`, returned raw (never snapped).
    ///
    /// Flutter's `ScrollSpringSimulation` overrides only `x` to snap at
    /// `isDone` (`physics/spring_simulation.dart:270-280`); the inherited
    /// `dx` keeps reporting the analytic velocity, which is merely
    /// *below* the tolerance velocity once done. Callers that need a
    /// hard stop check [`Self::is_done_at`] themselves (the scroll
    /// momentum advance does).
    #[must_use]
    pub fn velocity_at(&self, time_secs: f32) -> f32 {
        self.raw_solution(time_secs).1
    }

    /// Flutter's `Simulation.x`: alias of [`Self::position_at`].
    #[must_use]
    pub fn x(&self, time_secs: f32) -> f32 {
        self.position_at(time_secs)
    }

    /// Flutter's `Simulation.dx`: alias of [`Self::velocity_at`].
    #[must_use]
    pub fn dx(&self, time_secs: f32) -> f32 {
        self.velocity_at(time_secs)
    }
}

/// Android spline ballistic trajectory
/// (Flutter `ClampingScrollSimulation`, `widgets/scroll_simulation.dart:164-266`).
///
/// Faithful port of Flutter's ballistic reformulation of Android's
/// `SplineOverScroller`: for any initial velocity it travels the same total
/// distance as Android, but the deceleration depends only on the current
/// velocity, so the simulation can be restarted mid-flight from the current
/// position/velocity (which is how [`super::state::ScrollViewState::advance_momentum`]
/// steps it frame by frame) and still land on the same trajectory.
/// `x(t) = position + distance * (1 - (1 - t/D)^kDec)`,
/// `dx(t) = velocity * (1 - t/D)^(kDec - 1)` with `t/D` clamped to `0..=1`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClampingScrollSimulation {
    /// Position at `t = 0`, in logical pixels.
    pub position: f32,
    /// Velocity at `t = 0`, in logical pixels per second.
    pub velocity: f32,
    /// Spline friction (`mFlingFriction`); Flutter's default is `0.015`.
    pub friction: f32,
    /// Done tolerance (`Simulation.tolerance`,
    /// `widgets/scroll_simulation.dart:170`); [`Self::new`] defaults to
    /// `Tolerance::for_dpr(1.0)`. Flutter's clamping simulation only
    /// consults it in a debug assert (`:245`), so `is_done_at` stays
    /// duration-based and the field is carried for API parity
    /// (found-scroll-sliver WP-2).
    pub tolerance: Tolerance,
}

/// Android `DECELERATION_RATE`: `ln(0.78) / ln(0.9)` (`scroll_simulation.dart:201`).
const CLAMPING_DECELERATION_RATE: f32 = 2.358_201_8;

/// Android `INFLEXION` (`scroll_simulation.dart:204`).
const CLAMPING_INFLEXION: f32 = 0.35;

/// Android `mPhysicalCoeff`: `9.80665 * 39.37 * 160.0 * 0.84`
/// (`scroll_simulation.dart:208-215`; `≈ 51890.2017`).
const CLAMPING_PHYSICAL_COEFF: f32 = 9.80665 * 39.37 * 160.0 * 0.84;

#[allow(
    clippy::same_name_method,
    reason = "inherent position_at/velocity_at/is_done_at/x/dx are the public Flutter-name API; the Simulation trait forwards to them"
)]
impl ClampingScrollSimulation {
    /// Flutter's default spline friction (`ClampingScrollSimulation.friction`).
    pub const DEFAULT_FRICTION: f32 = 0.015;

    /// Creates a spline simulation with Flutter's default friction.
    #[must_use]
    pub const fn new(position: f32, velocity: f32) -> Self {
        Self {
            position,
            velocity,
            friction: Self::DEFAULT_FRICTION,
            tolerance: Tolerance::for_dpr(1.0),
        }
    }

    /// Creates a spline simulation with an explicit friction coefficient.
    #[must_use]
    pub const fn with_friction(position: f32, velocity: f32, friction: f32) -> Self {
        Self {
            position,
            velocity,
            friction,
            tolerance: Tolerance::for_dpr(1.0),
        }
    }

    /// Overrides the stored tolerance (`Simulation.tolerance`; inert
    /// for this simulation, see the field docs).
    #[must_use]
    pub const fn with_tolerance(mut self, tolerance: Tolerance) -> Self {
        self.tolerance = tolerance;
        self
    }

    /// Total duration in seconds (`_flingDuration`): finishes slightly sooner
    /// than Android so the travelled distance matches Android exactly.
    #[must_use]
    pub fn duration(&self) -> f32 {
        if !self.velocity.is_finite()
            || self.velocity == 0.0
            || !self.friction.is_finite()
            || self.friction <= 0.0
        {
            return 0.0;
        }
        let reference_velocity = self.friction * CLAMPING_PHYSICAL_COEFF / CLAMPING_INFLEXION;
        let android_duration = (self.velocity.abs() / reference_velocity)
            .powf(1.0 / (CLAMPING_DECELERATION_RATE - 1.0));
        let duration = CLAMPING_DECELERATION_RATE * CLAMPING_INFLEXION * android_duration;
        if duration.is_finite() && duration > 0.0 {
            duration
        } else {
            0.0
        }
    }

    /// Total signed distance travelled (`_flingDistance`):
    /// `velocity * duration / kDecelerationRate`.
    #[must_use]
    pub fn distance(&self) -> f32 {
        let duration = self.duration();
        if duration <= 0.0 {
            0.0
        } else {
            self.velocity * duration / CLAMPING_DECELERATION_RATE
        }
    }

    /// Position at `time_secs`, with the normalized time clamped to `0..=1`.
    #[must_use]
    pub fn position_at(&self, time_secs: f32) -> f32 {
        let duration = self.duration();
        if duration <= 0.0 {
            return self.position;
        }
        let t = if time_secs.is_finite() {
            (time_secs / duration).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.distance().mul_add(
            1.0 - (1.0 - t).powf(CLAMPING_DECELERATION_RATE),
            self.position,
        )
    }

    /// Velocity at `time_secs`: `velocity * (1 - t/D)^(kDec - 1)`.
    #[must_use]
    pub fn velocity_at(&self, time_secs: f32) -> f32 {
        let duration = self.duration();
        if duration <= 0.0 {
            return 0.0;
        }
        let t = if time_secs.is_finite() {
            (time_secs / duration).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.velocity * (1.0 - t).powf(CLAMPING_DECELERATION_RATE - 1.0)
    }

    /// Flutter's `Simulation.x`: alias of [`Self::position_at`].
    #[must_use]
    pub fn x(&self, time_secs: f32) -> f32 {
        self.position_at(time_secs)
    }

    /// Flutter's `Simulation.dx`: alias of [`Self::velocity_at`].
    #[must_use]
    pub fn dx(&self, time_secs: f32) -> f32 {
        self.velocity_at(time_secs)
    }

    /// Returns `true` once `time_secs` reaches [`Self::duration`].
    #[must_use]
    pub fn is_done_at(&self, time_secs: f32) -> bool {
        time_secs.is_finite() && time_secs >= self.duration()
    }
}

/// iOS-style ballistic trajectory
/// (Flutter `BouncingScrollSimulation`, `widgets/scroll_simulation.dart:18-132`).
///
/// In range the particle coasts on `FrictionSimulation(0.135, ...)`
/// (optionally with the fast rate's constant deceleration); the moment that
/// friction trajectory would cross an extent, the simulation hands over —
/// at the crossing time and with the friction velocity there, capped at
/// [`Self::MAX_SPRING_TRANSFER_VELOCITY`] — to a [`ScrollSpringSimulation`]
/// anchored at that extent. Started out of range, it is a spring simulation
/// towards the nearest extent from the start.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BouncingScrollSimulation {
    /// Position at `t = 0`, in logical pixels.
    pub position: f32,
    /// Velocity at `t = 0`, in logical pixels per second.
    pub velocity: f32,
    /// Leading (minimum) extent the spring returns to.
    pub leading_extent: f32,
    /// Trailing (maximum) extent the spring returns to.
    pub trailing_extent: f32,
    /// Spring used past an extent.
    pub spring: ScrollSpringDescription,
    /// Constant deceleration magnitude in `px/s²` (`1400` for
    /// [`ScrollDecelerationRate::Fast`], `0` otherwise, as in
    /// `BouncingScrollPhysics.createBallisticSimulation`).
    pub constant_deceleration: f32,
    /// Done tolerance (`Simulation.tolerance`,
    /// `widgets/scroll_simulation.dart:41`); [`Self::new`] defaults to
    /// `Tolerance::for_dpr(1.0)`. The tolerance propagates to both
    /// sub-simulations (friction leg and transfer/overscroll springs),
    /// exactly as Flutter assigns `simulation..tolerance = tolerance`
    /// (`:116`; found-scroll-sliver WP-2).
    pub tolerance: Tolerance,
}

#[allow(
    clippy::same_name_method,
    reason = "inherent position_at/velocity_at/is_done_at/x/dx are the public Flutter-name API; the Simulation trait forwards to them"
)]
impl BouncingScrollSimulation {
    /// Maximum velocity transferred from friction into an overscroll spring
    /// (`BouncingScrollSimulation.maxSpringTransferVelocity`).
    pub const MAX_SPRING_TRANSFER_VELOCITY: f32 = 5000.0;

    /// iOS friction drag coefficient (`FrictionSimulation(0.135, ...)`).
    const FRICTION_DRAG: f32 = 0.135;

    /// Creates a bouncing simulation with no constant deceleration.
    #[must_use]
    pub const fn new(
        position: f32,
        velocity: f32,
        leading_extent: f32,
        trailing_extent: f32,
        spring: ScrollSpringDescription,
    ) -> Self {
        Self {
            position,
            velocity,
            leading_extent,
            trailing_extent,
            spring,
            constant_deceleration: 0.0,
            tolerance: Tolerance::for_dpr(1.0),
        }
    }

    /// Overrides the done tolerance, propagated to the friction leg and
    /// every spring this simulation hands over to.
    #[must_use]
    pub const fn with_tolerance(mut self, tolerance: Tolerance) -> Self {
        self.tolerance = tolerance;
        self
    }

    /// Creates a bouncing simulation for a [`ScrollDecelerationRate`]:
    /// the rate's spring, plus `1400 px/s²` constant deceleration for
    /// [`ScrollDecelerationRate::Fast`].
    #[must_use]
    pub const fn for_deceleration_rate(
        position: f32,
        velocity: f32,
        leading_extent: f32,
        trailing_extent: f32,
        rate: ScrollDecelerationRate,
    ) -> Self {
        Self {
            spring: ScrollSpringDescription::for_deceleration_rate(rate),
            constant_deceleration: match rate {
                ScrollDecelerationRate::Normal => 0.0,
                ScrollDecelerationRate::Fast => 1400.0,
            },
            ..Self::new(
                position,
                velocity,
                leading_extent,
                trailing_extent,
                ScrollSpringDescription::DEFAULT,
            )
        }
    }

    /// The in-range friction leg as a standalone [`FrictionSimulation`]
    /// (`FrictionSimulation(0.135, ...)`, `widgets/scroll_physics.dart`
    /// fast/normal bouncing creation), so the bouncing trajectory and the
    /// public friction simulation share one implementation.
    const fn friction_simulation(&self) -> FrictionSimulation {
        // Flutter propagates the bouncing tolerance onto its friction
        // simulation (`simulation..tolerance = tolerance`).
        FrictionSimulation::with_constant_deceleration(
            Self::FRICTION_DRAG,
            self.position,
            self.velocity,
            self.constant_deceleration,
        )
        .with_tolerance(self.tolerance)
    }

    /// Position the friction trajectory asymptotically ends at (`finalX`).
    fn friction_final_x(&self) -> f32 {
        self.friction_simulation().final_x()
    }

    /// Friction position at `t` (clamped to `finalX` past the final time).
    fn friction_x(&self, t: f32) -> f32 {
        self.friction_simulation().position_at(t)
    }

    /// Friction velocity at `t` (`0` past the final time).
    fn friction_dx(&self, t: f32) -> f32 {
        self.friction_simulation().velocity_at(t)
    }

    /// Time at which the friction trajectory reaches `target`
    /// (`FrictionSimulation.timeAtX`, Newton from `0`, 10 iterations), or
    /// infinity when it never does. A `target` exactly at the start
    /// position is reached at `t = 0` (Flutter `timeAtX`,
    /// `physics/friction_simulation.dart:148-150`), so a fling starting
    /// exactly on an extent transfers into the spring immediately.
    fn friction_time_at_x(&self, target: f32) -> f32 {
        self.friction_simulation().time_at_x(target)
    }

    /// Spring anchored at `extent` receiving the friction velocity there,
    /// capped exactly as Flutter caps it (`min(dx, maxSpringTransferVelocity)`).
    fn transfer_spring(&self, extent: f32, spring_time: f32) -> ScrollSpringSimulation {
        let transferred = self
            .friction_dx(spring_time)
            .min(Self::MAX_SPRING_TRANSFER_VELOCITY);
        ScrollSpringSimulation::new(self.spring, extent, extent, transferred)
            .with_tolerance(self.tolerance)
    }

    /// `(spring_time, extent)` at which the in-range friction trajectory
    /// crosses an extent, if it ever does.
    fn spring_transfer(&self) -> Option<(f32, f32)> {
        let final_x = self.friction_final_x();
        if self.velocity > 0.0 && final_x > self.trailing_extent {
            let t = self.friction_time_at_x(self.trailing_extent);
            t.is_finite().then_some((t, self.trailing_extent))
        } else if self.velocity < 0.0 && final_x < self.leading_extent {
            let t = self.friction_time_at_x(self.leading_extent);
            t.is_finite().then_some((t, self.leading_extent))
        } else {
            None
        }
    }

    /// Position at `time_secs`.
    #[must_use]
    pub fn position_at(&self, time_secs: f32) -> f32 {
        let t = if time_secs.is_finite() {
            time_secs.max(0.0)
        } else {
            0.0
        };
        if self.position < self.leading_extent {
            return ScrollSpringSimulation::new(
                self.spring,
                self.position,
                self.leading_extent,
                self.velocity,
            )
            .with_tolerance(self.tolerance)
            .position_at(t);
        }
        if self.position > self.trailing_extent {
            return ScrollSpringSimulation::new(
                self.spring,
                self.position,
                self.trailing_extent,
                self.velocity,
            )
            .with_tolerance(self.tolerance)
            .position_at(t);
        }
        match self.spring_transfer() {
            Some((spring_time, extent)) if t > spring_time => self
                .transfer_spring(extent, spring_time)
                .position_at(t - spring_time),
            _ => self.friction_x(t),
        }
    }

    /// Velocity at `time_secs`.
    #[must_use]
    pub fn velocity_at(&self, time_secs: f32) -> f32 {
        let t = if time_secs.is_finite() {
            time_secs.max(0.0)
        } else {
            0.0
        };
        if self.position < self.leading_extent {
            return ScrollSpringSimulation::new(
                self.spring,
                self.position,
                self.leading_extent,
                self.velocity,
            )
            .with_tolerance(self.tolerance)
            .velocity_at(t);
        }
        if self.position > self.trailing_extent {
            return ScrollSpringSimulation::new(
                self.spring,
                self.position,
                self.trailing_extent,
                self.velocity,
            )
            .with_tolerance(self.tolerance)
            .velocity_at(t);
        }
        match self.spring_transfer() {
            Some((spring_time, extent)) if t > spring_time => self
                .transfer_spring(extent, spring_time)
                .velocity_at(t - spring_time),
            _ => self.friction_dx(t),
        }
    }

    /// Flutter's `Simulation.x`: alias of [`Self::position_at`].
    #[must_use]
    pub fn x(&self, time_secs: f32) -> f32 {
        self.position_at(time_secs)
    }

    /// Flutter's `Simulation.dx`: alias of [`Self::velocity_at`].
    #[must_use]
    pub fn dx(&self, time_secs: f32) -> f32 {
        self.velocity_at(time_secs)
    }

    /// Returns `true` when the active branch (friction or spring) is done.
    #[must_use]
    pub fn is_done_at(&self, time_secs: f32) -> bool {
        let t = if time_secs.is_finite() {
            time_secs.max(0.0)
        } else {
            0.0
        };
        if self.position < self.leading_extent {
            return ScrollSpringSimulation::new(
                self.spring,
                self.position,
                self.leading_extent,
                self.velocity,
            )
            .with_tolerance(self.tolerance)
            .is_done_at(t);
        }
        if self.position > self.trailing_extent {
            return ScrollSpringSimulation::new(
                self.spring,
                self.position,
                self.trailing_extent,
                self.velocity,
            )
            .with_tolerance(self.tolerance)
            .is_done_at(t);
        }
        match self.spring_transfer() {
            Some((spring_time, extent)) if t > spring_time => self
                .transfer_spring(extent, spring_time)
                .is_done_at(t - spring_time),
            _ => self.friction_dx(t).abs() < self.tolerance.velocity,
        }
    }
}

/// Applies rubber-band friction to `abs_delta` past `extent_outside`.
///
/// Direct port of `BouncingScrollPhysics._applyFriction`.
pub(super) fn apply_bouncing_friction(extent_outside: f32, abs_delta: f32, gamma: f32) -> f32 {
    let mut total = 0.0;
    let mut abs_delta = abs_delta;
    if extent_outside > 0.0 {
        let delta_to_limit = extent_outside / gamma;
        if abs_delta < delta_to_limit {
            return abs_delta * gamma;
        }
        total += extent_outside;
        abs_delta -= delta_to_limit;
    }
    total + abs_delta
}
