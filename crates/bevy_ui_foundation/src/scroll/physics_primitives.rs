//! Standalone physics simulations: tolerance, friction, gravity, and clamped compositions.
//!
//! These are the reusable one-dimensional building blocks behind the scroll
//! ballistic simulations in [`super::simulations`] (Flutter `src/physics/`):
//! [`Tolerance`], [`FrictionSimulation`], [`BoundedFrictionSimulation`],
//! [`GravitySimulation`], and the generic [`ClampedSimulation`] wrapper over
//! the flat [`Simulation`] trait. They are design-system agnostic and carry
//! no Bevy ECS state; callers evaluate them at any time.

use super::simulations::{
    BouncingScrollSimulation, ClampingScrollSimulation, ScrollSpringSimulation,
};
use std::cmp::Ordering;

/// The [`Simulation`] trait lives in the motion layer since WP-1
/// (WP-2 lifts its driver use onto `AnimationControllerState`); this
/// re-export keeps the scroll paths working.
pub use crate::motion::driver::Simulation;

/// The owned [`AnimationSimulation`] adapter (WP-2, ANIM-04) that
/// lets these scroll simulations drive an
/// `AnimationControllerState` via `animate_with` /
/// `animate_back_with_simulation`; re-exported here so the
/// simulation types and their controller adapter stay discoverable
/// from the same module.
pub use crate::motion::AnimationSimulation;
/// [`Tolerance`] lives in the motion layer since WP-1 (ANIM-16) and is
/// re-exported here so every `scroll::physics_primitives::Tolerance`
/// (and `crate::scroll::Tolerance`) path keeps working.
pub use crate::motion::driver::Tolerance;

/// Sanitizes a simulation time: non-finite maps to `0.0`, negative to `0.0`.
const fn simulation_time(time_secs: f32) -> f32 {
    if time_secs.is_finite() {
        time_secs.max(0.0)
    } else {
        0.0
    }
}

/// Fluid-drag trajectory (Flutter `FrictionSimulation`,
/// `physics/friction_simulation.dart:35-165`).
///
/// Models a particle slowed by drag coefficient `drag` (a unitless
/// factor `< 1`, applied as `drag^t`), optionally with a constant
/// deceleration opposing the initial velocity. The simulation is done
/// when the speed drops below [`Tolerance::velocity`]; past
/// [`Self::final_time`] the position pins to [`Self::final_x`] and the
/// velocity is `0`, exactly as Flutter's `x`/`dx` behave.
///
/// Hardening: a drag that is non-finite, `<= 0`, or exactly `1` (whose
/// logarithm is `0`), or a non-finite position/velocity, makes the
/// simulation inert — [`Self::position_at`] stays at the start position
/// and [`Self::velocity_at`] reports `0` — instead of propagating `NaN`s.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrictionSimulation {
    /// Fluid drag coefficient (`_drag`, `cₓ`); Flutter's iOS scroll
    /// friction uses `0.135`.
    pub drag: f32,
    /// Position at `t = 0` (`_x`), in logical pixels.
    pub position: f32,
    /// Velocity at `t = 0` (`_v`), in logical pixels per second.
    pub velocity: f32,
    /// Constant deceleration magnitude in `px/s²`
    /// (`constantDeceleration`); the signed value applied to the
    /// trajectory is this magnitude times the initial velocity's sign,
    /// as Flutter stores it (`_constantDeceleration`, `:50`).
    pub constant_deceleration: f32,
    /// Speed below which [`Self::is_done_at`] reports done
    /// ([`Tolerance::DEFAULT`] unless overridden).
    pub tolerance: Tolerance,
}

#[allow(
    clippy::same_name_method,
    reason = "inherent position_at/velocity_at/is_done_at/x/dx are the public Flutter-name API; the Simulation trait forwards to them"
)]
impl FrictionSimulation {
    /// Creates a friction simulation with no constant deceleration and
    /// Flutter's default tolerance (`±0.001`).
    #[must_use]
    pub const fn new(drag: f32, position: f32, velocity: f32) -> Self {
        Self {
            drag,
            position,
            velocity,
            constant_deceleration: 0.0,
            tolerance: Tolerance::DEFAULT,
        }
    }

    /// Creates a friction simulation with a constant deceleration
    /// magnitude (applied against the initial velocity's direction).
    #[must_use]
    pub const fn with_constant_deceleration(
        drag: f32,
        position: f32,
        velocity: f32,
        constant_deceleration: f32,
    ) -> Self {
        Self {
            constant_deceleration,
            ..Self::new(drag, position, velocity)
        }
    }

    /// Overrides the done tolerance (`Simulation.tolerance`).
    #[must_use]
    pub const fn with_tolerance(mut self, tolerance: Tolerance) -> Self {
        self.tolerance = tolerance;
        self
    }

    /// Creates the friction simulation passing through the given
    /// start/end positions and velocities (`FrictionSimulation.through`,
    /// `physics/friction_simulation.dart:71-86`): the drag coefficient is
    /// solved as `exp((v0 - v1) / (x0 - x1))` (`_dragFor`, `:107-115`)
    /// and the tolerance velocity is `|end_velocity|`, so the simulation
    /// is done exactly when it decays to the end velocity.
    ///
    /// Flutter asserts the velocities share a sign, `|v0| >= |v1|`, and
    /// the travel direction matches `v0`'s sign. Those preconditions are
    /// not enforced here (no panics in release paths); violating them —
    /// including equal start/end positions — yields a drag of `NaN` for
    /// a zero span or a trajectory that may not pass through the end
    /// point.
    #[must_use]
    pub fn through(
        start_position: f32,
        end_position: f32,
        start_velocity: f32,
        end_velocity: f32,
    ) -> Self {
        Self {
            drag: Self::drag_for(start_position, end_position, start_velocity, end_velocity),
            position: start_position,
            velocity: start_velocity,
            constant_deceleration: 0.0,
            tolerance: Tolerance::new(Tolerance::DEFAULT.distance, end_velocity.abs()),
        }
    }

    /// Drag coefficient for [`Self::through`]
    /// (`exp((v0 - v1) / (x0 - x1))`, `physics/friction_simulation.dart:107-115`).
    fn drag_for(
        start_position: f32,
        end_position: f32,
        start_velocity: f32,
        end_velocity: f32,
    ) -> f32 {
        let span = start_position - end_position;
        if span.is_finite() && span != 0.0 && start_velocity.is_finite() && end_velocity.is_finite()
        {
            ((start_velocity - end_velocity) / span).exp()
        } else {
            f32::NAN
        }
    }

    /// Signed constant deceleration along the initial velocity
    /// (`_constantDeceleration = constantDeceleration * velocity.sign`).
    fn signed_constant_deceleration(&self) -> f32 {
        let magnitude = if self.constant_deceleration.is_finite() {
            self.constant_deceleration.max(0.0)
        } else {
            0.0
        };
        if self.velocity.is_finite() {
            magnitude * self.velocity.signum()
        } else {
            0.0
        }
    }

    /// Whether the drag/position/velocity inputs admit the formula.
    fn is_usable(&self) -> bool {
        self.drag.is_finite()
            && self.drag > 0.0
            && self.drag.total_cmp(&1.0) != Ordering::Equal
            && self.position.is_finite()
            && self.velocity.is_finite()
    }

    /// Friction position without the final-time guard
    /// (`x(t) = x0 + v·drag^t/log(drag) - v/log(drag) - c·t²/2`).
    fn raw_position_at(&self, t: f32) -> f32 {
        let drag_log = self.drag.ln();
        let c = self.signed_constant_deceleration();
        ((c / 2.0) * t).mul_add(
            -t,
            self.position + self.velocity * self.drag.powf(t) / drag_log - self.velocity / drag_log,
        )
    }

    /// Friction velocity without the final-time guard
    /// (`dx(t) = v·drag^t - c·t`).
    fn raw_velocity_at(&self, t: f32) -> f32 {
        self.signed_constant_deceleration()
            .mul_add(-t, self.velocity * self.drag.powf(t))
    }

    /// Derivative of [`Self::raw_velocity_at`], for Newton's method.
    fn raw_velocity_derivative_at(&self, t: f32) -> f32 {
        (self.velocity * self.drag.powf(t))
            .mul_add(self.drag.ln(), -self.signed_constant_deceleration())
    }

    /// Position with Flutter's `x` final-time guard, for `timeAtX`'s
    /// Newton iteration (which may probe negative guesses, as Flutter's
    /// unclamped `x` does).
    fn newton_position_at(&self, t: f32) -> f32 {
        if t > self.final_time() {
            self.final_x()
        } else {
            self.raw_position_at(t)
        }
    }

    /// Velocity with Flutter's `dx` final-time guard, for Newton's method.
    fn newton_velocity_at(&self, t: f32) -> f32 {
        if t > self.final_time() {
            0.0
        } else {
            self.raw_velocity_at(t)
        }
    }

    /// Time at which the friction velocity reaches zero.
    ///
    /// With a constant deceleration this is Newton's method from `0`
    /// (10 iterations), exactly as Flutter computes `_finalTime`
    /// (`physics/friction_simulation.dart:51-57`).
    ///
    /// Documented difference (A-26, false positive): without a constant
    /// deceleration Flutter's Newton iteration still terminates after its
    /// fixed 10 steps at a finite approximation (~5 s for typical drags)
    /// and then pins `x` to `finalX`. Here the final time is `∞`, so the
    /// position decays asymptotically towards `finalX` without ever
    /// pinning — a deviation of roughly `2e-5 · |v|` pixels, which is
    /// not visible in any pixel-rendered UI.
    #[must_use]
    pub fn final_time(&self) -> f32 {
        if !self.is_usable() || self.signed_constant_deceleration() == 0.0 {
            return f32::INFINITY;
        }
        let mut guess = 0.0_f32;
        for _ in 0..10 {
            let df = self.raw_velocity_derivative_at(guess);
            if !df.is_finite() || df == 0.0 {
                break;
            }
            guess -= self.raw_velocity_at(guess) / df;
            if !guess.is_finite() {
                break;
            }
        }
        guess
    }

    /// The position the trajectory ends at (`finalX`,
    /// `physics/friction_simulation.dart:137-142`): the asymptote
    /// `position - velocity / log(drag)` without constant deceleration,
    /// otherwise the position at [`Self::final_time`].
    #[must_use]
    pub fn final_x(&self) -> f32 {
        if !self.is_usable() {
            return self.position;
        }
        if self.signed_constant_deceleration() == 0.0 {
            self.position - self.velocity / self.drag.ln()
        } else {
            self.raw_position_at(self.final_time())
        }
    }

    /// Time at which the trajectory reaches `target`
    /// (`FrictionSimulation.timeAtX`, `physics/friction_simulation.dart:147-155`):
    /// `0.0` when `target` is the start position, `∞` when it is never
    /// reached, otherwise Newton's method from `0` (10 iterations).
    #[must_use]
    pub fn time_at_x(&self, target: f32) -> f32 {
        if !self.is_usable() || !target.is_finite() {
            return f32::INFINITY;
        }
        if target.total_cmp(&self.position) == Ordering::Equal {
            return 0.0;
        }
        let final_x = self.final_x();
        if self.velocity == 0.0
            || (self.velocity > 0.0 && (target < self.position || target > final_x))
            || (self.velocity < 0.0 && (target > self.position || target < final_x))
        {
            return f32::INFINITY;
        }
        let mut guess = 0.0_f32;
        for _ in 0..10 {
            let dx = self.newton_velocity_at(guess);
            if !dx.is_finite() || dx == 0.0 {
                break;
            }
            guess -= (self.newton_position_at(guess) - target) / dx;
            if !guess.is_finite() {
                break;
            }
        }
        guess
    }

    /// Position at `time_secs`; `finalX` past [`Self::final_time`]
    /// (Flutter `x`, `physics/friction_simulation.dart:118-126`).
    #[must_use]
    pub fn position_at(&self, time_secs: f32) -> f32 {
        if !self.is_usable() {
            return self.position;
        }
        let t = simulation_time(time_secs);
        if t > self.final_time() {
            self.final_x()
        } else {
            self.raw_position_at(t)
        }
    }

    /// Velocity at `time_secs`; `0` past [`Self::final_time`]
    /// (Flutter `dx`, `physics/friction_simulation.dart:129-134`).
    #[must_use]
    pub fn velocity_at(&self, time_secs: f32) -> f32 {
        if !self.is_usable() {
            return 0.0;
        }
        let t = simulation_time(time_secs);
        if t > self.final_time() {
            0.0
        } else {
            self.raw_velocity_at(t)
        }
    }

    /// Whether the speed at `time_secs` has decayed below
    /// [`Tolerance::velocity`] (Flutter `isDone`, `:158-160`).
    #[must_use]
    pub fn is_done_at(&self, time_secs: f32) -> bool {
        self.velocity_at(time_secs).abs() < self.tolerance.velocity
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

/// A [`FrictionSimulation`] whose position is clamped to a range
/// (Flutter `BoundedFrictionSimulation`,
/// `physics/friction_simulation.dart:172-201`).
///
/// Only the position is clamped; the velocity keeps reporting the
/// unbounded friction velocity, and `is_done_at` additionally fires
/// once the clamped position rests within tolerance of either bound.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundedFrictionSimulation {
    /// The underlying friction trajectory.
    pub friction: FrictionSimulation,
    /// Minimum position the reported position is clamped to.
    pub min_x: f32,
    /// Maximum position the reported position is clamped to.
    pub max_x: f32,
}

#[allow(
    clippy::same_name_method,
    reason = "inherent position_at/velocity_at/is_done_at/x/dx are the public Flutter-name API; the Simulation trait forwards to them"
)]
impl BoundedFrictionSimulation {
    /// Bounds an existing friction simulation to `min_x..=max_x`.
    #[must_use]
    pub const fn new(friction: FrictionSimulation, min_x: f32, max_x: f32) -> Self {
        Self {
            friction,
            min_x,
            max_x,
        }
    }

    /// Creates a bounded friction simulation from raw drag parameters.
    #[must_use]
    pub const fn with_drag(
        drag: f32,
        position: f32,
        velocity: f32,
        min_x: f32,
        max_x: f32,
    ) -> Self {
        Self::new(
            FrictionSimulation::new(drag, position, velocity),
            min_x,
            max_x,
        )
    }

    /// Position at `time_secs`, clamped to `min_x..=max_x`
    /// (Flutter `BoundedFrictionSimulation.x`, `:187-189`).
    #[must_use]
    pub fn position_at(&self, time_secs: f32) -> f32 {
        clamp_simulation_value(self.friction.position_at(time_secs), self.min_x, self.max_x)
    }

    /// Unbounded friction velocity at `time_secs` (Flutter inherits `dx`).
    #[must_use]
    pub fn velocity_at(&self, time_secs: f32) -> f32 {
        self.friction.velocity_at(time_secs)
    }

    /// Whether the friction is done or the clamped position rests
    /// within tolerance of a bound (Flutter `isDone`, `:192-196`).
    #[must_use]
    pub fn is_done_at(&self, time_secs: f32) -> bool {
        let position = self.position_at(time_secs);
        self.friction.is_done_at(time_secs)
            || (position - self.min_x).abs() < self.friction.tolerance.distance
            || (position - self.max_x).abs() < self.friction.tolerance.distance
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

/// Constant-acceleration trajectory (Flutter `GravitySimulation`,
/// `physics/gravity_simulation.dart:56-94`).
///
/// `x(t) = position + velocity·t + ½·acceleration·t²` and
/// `dx(t) = velocity + acceleration·t`; the simulation is done once
/// `|x(t)|` reaches `end_distance` (the initial position is measured
/// from the same origin, so it may be approached from either side).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GravitySimulation {
    /// Constant acceleration in length units per second squared.
    pub acceleration: f32,
    /// Position at `t = 0` (Flutter's `distance` argument).
    pub position: f32,
    /// Distance magnitude from the origin at which the simulation is
    /// done; must be non-negative in Flutter's assert.
    pub end_distance: f32,
    /// Velocity at `t = 0`, in length units per second.
    pub velocity: f32,
}

#[allow(
    clippy::same_name_method,
    reason = "inherent position_at/velocity_at/is_done_at/x/dx are the public Flutter-name API; the Simulation trait forwards to them"
)]
impl GravitySimulation {
    /// Creates a gravity simulation (Flutter's argument order:
    /// acceleration, distance, end distance, velocity).
    #[must_use]
    pub const fn new(acceleration: f32, position: f32, end_distance: f32, velocity: f32) -> Self {
        Self {
            acceleration,
            position,
            end_distance,
            velocity,
        }
    }

    /// Position at `time_secs` (`x(t)`, `physics/gravity_simulation.dart:84`).
    #[must_use]
    pub fn position_at(&self, time_secs: f32) -> f32 {
        let t = simulation_time(time_secs);
        (0.5 * self.acceleration * t).mul_add(t, self.velocity.mul_add(t, self.position))
    }

    /// Velocity at `time_secs` (`dx(t)`, `physics/gravity_simulation.dart:87`).
    #[must_use]
    pub const fn velocity_at(&self, time_secs: f32) -> f32 {
        simulation_time(time_secs).mul_add(self.acceleration, self.velocity)
    }

    /// Whether `|x(time_secs)|` has reached `end_distance`
    /// (`physics/gravity_simulation.dart:90`).
    #[must_use]
    pub fn is_done_at(&self, time_secs: f32) -> bool {
        self.position_at(time_secs).abs() >= self.end_distance
    }

    /// Flutter's `Simulation.x`: alias of [`Self::position_at`].
    #[must_use]
    pub fn x(&self, time_secs: f32) -> f32 {
        self.position_at(time_secs)
    }

    /// Flutter's `Simulation.dx`: alias of [`Self::velocity_at`].
    #[must_use]
    pub const fn dx(&self, time_secs: f32) -> f32 {
        self.velocity_at(time_secs)
    }
}

/// Clamps a value into `min..=max`, tolerating inverted or `NaN` bounds
/// (inverted bounds are swapped; a `NaN` lower bound becomes `-∞` and a
/// `NaN` upper bound `+∞`) instead of panicking like [`f32::clamp`].
fn clamp_simulation_value(value: f32, min: f32, max: f32) -> f32 {
    let min = if min.is_nan() { f32::NEG_INFINITY } else { min };
    let max = if max.is_nan() { f32::INFINITY } else { max };
    if min <= max {
        value.clamp(min, max)
    } else {
        value.clamp(max, min)
    }
}

/// Applies position/velocity limits to another simulation
/// (Flutter `ClampedSimulation`, `physics/clamped_simulation.dart:28-70`).
///
/// Only the outputs are clamped: while a value is pinned at a bound its
/// reported rate no longer matches the other channel's derivative, and
/// `is_done_at` forwards to the wrapped simulation unaffected — all
/// exactly as Flutter documents the type (`:13-27`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClampedSimulation<S> {
    /// The wrapped simulation.
    pub simulation: S,
    /// Minimum reported position (`xMin`, default `-∞`).
    pub x_min: f32,
    /// Maximum reported position (`xMax`, default `+∞`).
    pub x_max: f32,
    /// Minimum reported velocity (`dxMin`, default `-∞`).
    pub dx_min: f32,
    /// Maximum reported velocity (`dxMax`, default `+∞`).
    pub dx_max: f32,
}

impl<S> ClampedSimulation<S> {
    /// Wraps `simulation` with unbounded outputs (Flutter's defaults).
    #[must_use]
    pub const fn new(simulation: S) -> Self {
        Self {
            simulation,
            x_min: f32::NEG_INFINITY,
            x_max: f32::INFINITY,
            dx_min: f32::NEG_INFINITY,
            dx_max: f32::INFINITY,
        }
    }

    /// Wraps `simulation` with explicit position and velocity limits.
    #[must_use]
    pub const fn with_limits(
        simulation: S,
        x_min: f32,
        x_max: f32,
        dx_min: f32,
        dx_max: f32,
    ) -> Self {
        Self {
            simulation,
            x_min,
            x_max,
            dx_min,
            dx_max,
        }
    }

    /// Limits only the reported position to `min..=max`.
    #[must_use]
    pub const fn with_x_range(mut self, min: f32, max: f32) -> Self {
        self.x_min = min;
        self.x_max = max;
        self
    }

    /// Limits only the reported velocity to `min..=max`.
    #[must_use]
    pub const fn with_dx_range(mut self, min: f32, max: f32) -> Self {
        self.dx_min = min;
        self.dx_max = max;
        self
    }
}

#[allow(
    clippy::same_name_method,
    reason = "inherent position_at/velocity_at/is_done_at/x/dx are the public Flutter-name API; the Simulation trait forwards to them"
)]
impl<S: Simulation> ClampedSimulation<S> {
    /// Position at `time_secs`, clamped to `x_min..=x_max`.
    #[must_use]
    pub fn position_at(&self, time_secs: f32) -> f32 {
        clamp_simulation_value(
            self.simulation.position_at(time_secs),
            self.x_min,
            self.x_max,
        )
    }

    /// Velocity at `time_secs`, clamped to `dx_min..=dx_max`.
    #[must_use]
    pub fn velocity_at(&self, time_secs: f32) -> f32 {
        clamp_simulation_value(
            self.simulation.velocity_at(time_secs),
            self.dx_min,
            self.dx_max,
        )
    }

    /// Forwards to the wrapped simulation's `is_done_at`, unaffected by
    /// clamping (Flutter `ClampedSimulation.isDone`).
    #[must_use]
    pub fn is_done_at(&self, time_secs: f32) -> bool {
        self.simulation.is_done_at(time_secs)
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

impl Simulation for FrictionSimulation {
    fn position_at(&self, time_secs: f32) -> f32 {
        Self::position_at(self, time_secs)
    }

    fn velocity_at(&self, time_secs: f32) -> f32 {
        Self::velocity_at(self, time_secs)
    }

    fn is_done_at(&self, time_secs: f32) -> bool {
        Self::is_done_at(self, time_secs)
    }
}

impl Simulation for BoundedFrictionSimulation {
    fn position_at(&self, time_secs: f32) -> f32 {
        Self::position_at(self, time_secs)
    }

    fn velocity_at(&self, time_secs: f32) -> f32 {
        Self::velocity_at(self, time_secs)
    }

    fn is_done_at(&self, time_secs: f32) -> bool {
        Self::is_done_at(self, time_secs)
    }
}

impl Simulation for GravitySimulation {
    fn position_at(&self, time_secs: f32) -> f32 {
        Self::position_at(self, time_secs)
    }

    fn velocity_at(&self, time_secs: f32) -> f32 {
        Self::velocity_at(self, time_secs)
    }

    fn is_done_at(&self, time_secs: f32) -> bool {
        Self::is_done_at(self, time_secs)
    }
}

impl Simulation for ScrollSpringSimulation {
    fn position_at(&self, time_secs: f32) -> f32 {
        Self::position_at(self, time_secs)
    }

    fn velocity_at(&self, time_secs: f32) -> f32 {
        Self::velocity_at(self, time_secs)
    }

    fn is_done_at(&self, time_secs: f32) -> bool {
        Self::is_done_at(self, time_secs)
    }
}

impl Simulation for ClampingScrollSimulation {
    fn position_at(&self, time_secs: f32) -> f32 {
        Self::position_at(self, time_secs)
    }

    fn velocity_at(&self, time_secs: f32) -> f32 {
        Self::velocity_at(self, time_secs)
    }

    fn is_done_at(&self, time_secs: f32) -> bool {
        Self::is_done_at(self, time_secs)
    }
}

impl Simulation for BouncingScrollSimulation {
    fn position_at(&self, time_secs: f32) -> f32 {
        Self::position_at(self, time_secs)
    }

    fn velocity_at(&self, time_secs: f32) -> f32 {
        Self::velocity_at(self, time_secs)
    }

    fn is_done_at(&self, time_secs: f32) -> bool {
        Self::is_done_at(self, time_secs)
    }
}

impl<S: Simulation> Simulation for ClampedSimulation<S> {
    fn position_at(&self, time_secs: f32) -> f32 {
        Self::position_at(self, time_secs)
    }

    fn velocity_at(&self, time_secs: f32) -> f32 {
        Self::velocity_at(self, time_secs)
    }

    fn is_done_at(&self, time_secs: f32) -> bool {
        Self::is_done_at(self, time_secs)
    }
}
