//! Run storage and stepping for [`AnimationControllerState`].
//!
//! [`ControllerSimulation`] is the simulation a controller is currently
//! evaluating. [`AnimationSimulation`] adapts the scroll layer's physics
//! simulations so friction, gravity or spring trajectories can drive a
//! controller.

use super::super::spring::{ReducedMotionStyle, SpringScalar, SpringSimulation};
use super::super::timed::TimedCurve;
use super::state::{AnimationControllerState, AnimationDirection, AnimationStatus, clamp_bounded};
use crate::numeric::{finite_or, lerp, u32_to_f32};
use crate::scroll::{
    BouncingScrollSimulation, BoundedFrictionSimulation, ClampedSimulation,
    ClampingScrollSimulation, FrictionSimulation, GravitySimulation, Simulation,
};
use std::cmp::Ordering;

/// The simulation a controller is currently evaluating.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum ControllerSimulation {
    /// Closed-form timed interpolation (Flutter's
    /// `_InterpolationSimulation`, `animation/animation_controller.dart:967-995`).
    Timed(TimedCurve),
    /// Periodic sweep (Flutter's `_RepeatingSimulation`,
    /// `animation/animation_controller.dart:998-1054`).
    Repeat {
        /// Sweep minimum (the lower bound at `repeat` call time).
        min: f32,
        /// Sweep maximum (the upper bound at `repeat` call time).
        max: f32,
        /// Period of one sweep in seconds.
        period_secs: f32,
        /// Whether sweeps alternate direction.
        reverse: bool,
        /// Total number of iterations, or `None` for endless.
        count: Option<u32>,
        /// Mid-period start offset so a repeat begins at the current
        /// value (Flutter's `_initialT`).
        initial_t_secs: f32,
        /// Elapsed time within this simulation in seconds.
        elapsed_secs: f32,
    },
    /// Analytic spring flight past the bound
    /// (Flutter's `SpringSimulation` inside `fling`,
    /// `animation/animation_controller.dart:773-797`).
    Fling {
        /// Spring seeded with the fling velocity; its target sits
        /// past the bound the flight heads to.
        spring: SpringScalar,
        /// Elapsed time within this simulation in seconds.
        elapsed_secs: f32,
        /// Whether the reduced-motion `200×` velocity boost is still
        /// owed at the first step (WP-2, ANIM-06; plain `fling`).
        velocity_boost_pending: bool,
    },
    /// External physics simulation handed to
    /// `animate_with`/`animate_back_with_simulation` (Flutter's
    /// `animateWith`, `animation/animation_controller.dart:821-854`).
    Driven {
        /// The caller-owned trajectory adapter.
        simulation: AnimationSimulation,
        /// Elapsed time within this simulation in seconds.
        elapsed_secs: f32,
    },
}

/// Owned adapter over the scroll layer's concrete [`Simulation`]s.
///
/// This is the value type [`AnimationControllerState::animate_with`] /
/// [`AnimationControllerState::animate_back_with_simulation`] accept (WP-2,
/// ANIM-04), so a friction/gravity/spring trajectory computed for scrolling
/// can drive a controller on the existing controller step system instead of
/// living only under `scroll/`.
///
/// The variants wrap exactly the simulation types the scroll layer already
/// implements the [`Simulation`] trait for. Use the clamping variants when the
/// trajectory must respect explicit output limits inside the simulation
/// itself (on top of the controller's own per-tick bound clamp).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AnimationSimulation {
    /// Fluid-drag trajectory (Flutter `FrictionSimulation`,
    /// `physics/friction_simulation.dart:35-165`).
    Friction(FrictionSimulation),
    /// Friction clamped to an explicit range
    /// (`BoundedFrictionSimulation`, `physics/friction_simulation.dart:172-201`).
    BoundedFriction(BoundedFrictionSimulation),
    /// Constant-acceleration trajectory (Flutter `GravitySimulation`,
    /// `physics/gravity_simulation.dart:56-94`).
    Gravity(GravitySimulation),
    /// Analytic damped-spring trajectory (Flutter `SpringSimulation`,
    /// `physics/spring_simulation.dart:204-396`). Unlike a fling spring, an
    /// underdamped spring is fine here — that is exactly what `animateWith` is
    /// for (`animation/animation_controller.dart:788-793`).
    ///
    /// WP-23-2/ANIM-03: this wraps the motion-layer [`SpringSimulation`]
    /// (default tolerance `±0.001`, `physics/tolerance.dart:20-23`), **not**
    /// the scroll layer's `ScrollSpringSimulation` (DPR scroll tolerance
    /// `1.0`/`20.0`).
    ///
    /// The scroll spring's done-test would call a `0.0..=1.0` controller
    /// spring done almost immediately and snap it to the end value. The scroll
    /// simulation stays scroll-internal.
    Spring(SpringSimulation),
    /// Android spline ballistic trajectory
    /// (Flutter `ClampingScrollSimulation`, `widgets/scroll_simulation.dart:164-266`).
    Clamping(ClampingScrollSimulation),
    /// iOS ballistic trajectory (Flutter `BouncingScrollSimulation`,
    /// `widgets/scroll_simulation.dart:18-132`).
    Bouncing(BouncingScrollSimulation),
    /// Friction with clamped outputs (Flutter `ClampedSimulation`
    /// over `FrictionSimulation`, `physics/clamped_simulation.dart:28-70`).
    ClampedFriction(ClampedSimulation<FrictionSimulation>),
    /// Gravity with clamped outputs (`ClampedSimulation` over
    /// `GravitySimulation`).
    ClampedGravity(ClampedSimulation<GravitySimulation>),
    /// Spring with clamped outputs (`ClampedSimulation` over the
    /// motion-layer [`SpringSimulation`]).
    ClampedSpring(ClampedSimulation<SpringSimulation>),
}

impl AnimationSimulation {
    /// Returns `true` for the spring-backed variants, whose settle
    /// the controller step system reports as
    /// `AnimatedPrimitiveCompleted` (WP-2, ANIM-07).
    const fn is_spring_kind(&self) -> bool {
        matches!(
            self,
            Self::Spring(_) | Self::ClampedSpring(_) | Self::Bouncing(_)
        )
    }

    /// Creates a friction simulation passing through the given
    /// start/end positions and velocities (Flutter
    /// `FrictionSimulation.through`, `physics/friction_simulation.dart:71-86`);
    /// see [`FrictionSimulation::through`] for the preconditions.
    #[must_use]
    pub fn friction_through(
        start_position: f32,
        end_position: f32,
        start_velocity: f32,
        end_velocity: f32,
    ) -> Self {
        Self::Friction(FrictionSimulation::through(
            start_position,
            end_position,
            start_velocity,
            end_velocity,
        ))
    }

    /// Creates a spring simulation from `start` towards `end` with
    /// the given initial velocity (Flutter `SpringSimulation`,
    /// `physics/spring_simulation.dart:219-227`).
    #[must_use]
    pub const fn spring(simulation: SpringSimulation) -> Self {
        Self::Spring(simulation)
    }

    /// Wraps a spring simulation with a position clamp (Flutter
    /// `ClampedSimulation(simulation, xMin:, xMax:)`,
    /// `physics/clamped_simulation.dart:28-70`).
    #[must_use]
    pub const fn clamped_spring(simulation: SpringSimulation, x_min: f32, x_max: f32) -> Self {
        Self::ClampedSpring(ClampedSimulation::with_limits(
            simulation,
            x_min,
            x_max,
            f32::NEG_INFINITY,
            f32::INFINITY,
        ))
    }
}

impl From<FrictionSimulation> for AnimationSimulation {
    fn from(simulation: FrictionSimulation) -> Self {
        Self::Friction(simulation)
    }
}

impl From<BoundedFrictionSimulation> for AnimationSimulation {
    fn from(simulation: BoundedFrictionSimulation) -> Self {
        Self::BoundedFriction(simulation)
    }
}

impl From<GravitySimulation> for AnimationSimulation {
    fn from(simulation: GravitySimulation) -> Self {
        Self::Gravity(simulation)
    }
}

impl From<SpringSimulation> for AnimationSimulation {
    fn from(simulation: SpringSimulation) -> Self {
        Self::Spring(simulation)
    }
}

impl From<ClampingScrollSimulation> for AnimationSimulation {
    fn from(simulation: ClampingScrollSimulation) -> Self {
        Self::Clamping(simulation)
    }
}

impl From<BouncingScrollSimulation> for AnimationSimulation {
    fn from(simulation: BouncingScrollSimulation) -> Self {
        Self::Bouncing(simulation)
    }
}

impl From<ClampedSimulation<FrictionSimulation>> for AnimationSimulation {
    fn from(simulation: ClampedSimulation<FrictionSimulation>) -> Self {
        Self::ClampedFriction(simulation)
    }
}

impl From<ClampedSimulation<GravitySimulation>> for AnimationSimulation {
    fn from(simulation: ClampedSimulation<GravitySimulation>) -> Self {
        Self::ClampedGravity(simulation)
    }
}

impl From<ClampedSimulation<SpringSimulation>> for AnimationSimulation {
    fn from(simulation: ClampedSimulation<SpringSimulation>) -> Self {
        Self::ClampedSpring(simulation)
    }
}

impl Simulation for AnimationSimulation {
    fn position_at(&self, time_secs: f32) -> f32 {
        match self {
            Self::Friction(simulation) => FrictionSimulation::position_at(simulation, time_secs),
            Self::BoundedFriction(simulation) => {
                BoundedFrictionSimulation::position_at(simulation, time_secs)
            }
            Self::Gravity(simulation) => GravitySimulation::position_at(simulation, time_secs),
            Self::Spring(simulation) => SpringSimulation::position_at(simulation, time_secs),
            Self::Clamping(simulation) => {
                ClampingScrollSimulation::position_at(simulation, time_secs)
            }
            Self::Bouncing(simulation) => {
                BouncingScrollSimulation::position_at(simulation, time_secs)
            }
            Self::ClampedFriction(simulation) => simulation.position_at(time_secs),
            Self::ClampedGravity(simulation) => simulation.position_at(time_secs),
            Self::ClampedSpring(simulation) => simulation.position_at(time_secs),
        }
    }

    fn velocity_at(&self, time_secs: f32) -> f32 {
        match self {
            Self::Friction(simulation) => FrictionSimulation::velocity_at(simulation, time_secs),
            Self::BoundedFriction(simulation) => {
                BoundedFrictionSimulation::velocity_at(simulation, time_secs)
            }
            Self::Gravity(simulation) => GravitySimulation::velocity_at(simulation, time_secs),
            Self::Spring(simulation) => SpringSimulation::velocity_at(simulation, time_secs),
            Self::Clamping(simulation) => {
                ClampingScrollSimulation::velocity_at(simulation, time_secs)
            }
            Self::Bouncing(simulation) => {
                BouncingScrollSimulation::velocity_at(simulation, time_secs)
            }
            Self::ClampedFriction(simulation) => simulation.velocity_at(time_secs),
            Self::ClampedGravity(simulation) => simulation.velocity_at(time_secs),
            Self::ClampedSpring(simulation) => simulation.velocity_at(time_secs),
        }
    }

    fn is_done_at(&self, time_secs: f32) -> bool {
        match self {
            Self::Friction(simulation) => FrictionSimulation::is_done_at(simulation, time_secs),
            Self::BoundedFriction(simulation) => {
                BoundedFrictionSimulation::is_done_at(simulation, time_secs)
            }
            Self::Gravity(simulation) => GravitySimulation::is_done_at(simulation, time_secs),
            Self::Spring(simulation) => SpringSimulation::is_done_at(simulation, time_secs),
            Self::Clamping(simulation) => {
                ClampingScrollSimulation::is_done_at(simulation, time_secs)
            }
            Self::Bouncing(simulation) => {
                BouncingScrollSimulation::is_done_at(simulation, time_secs)
            }
            Self::ClampedFriction(simulation) => simulation.is_done_at(time_secs),
            Self::ClampedGravity(simulation) => simulation.is_done_at(time_secs),
            Self::ClampedSpring(simulation) => simulation.is_done_at(time_secs),
        }
    }
}

impl AnimationControllerState {
    /// Advances the controller by `dt_secs`, reporting whether the rendered
    /// value changed.
    ///
    /// While [`Self::muted`], elapsed time accrues but the value is frozen and
    /// no status change is reported. The accrued delta is applied in one step
    /// after unmuting, and queued transitions then flush in order.
    ///
    /// With reduced motion the active timed simulation follows `style` (snap,
    /// or `20×` fast in [`ReducedMotionStyle::Scale`] mode) unless the
    /// behaviour is [`super::state::AnimationBehavior::Preserve`], which
    /// ignores reduced motion entirely.
    ///
    /// Repeat periods and caller-owned external simulations are never rescaled
    /// (WP-2, ANIM-05). Fling springs take their `200×` velocity boost here at
    /// the first step instead of snapping in Scale mode (WP-2, ANIM-06).
    ///
    /// The ECS controller step system is the usual driver for controller
    /// components, but a host may also embed a controller inside its own state
    /// component (the Cupertino switch's `0.0..=1.0` position controller) and
    /// step it manually from its own system.
    ///
    /// Such embedded drivers drain the queued status transitions through
    /// [`Self::take_status_change`] themselves instead of receiving
    /// `AnimationStatusChanged` events on an entity.
    #[allow(
        clippy::too_many_lines,
        reason = "one arm per simulation kind sharing the velocity/completion accounting; splitting would scatter that accounting across helpers"
    )]
    pub fn step(&mut self, dt_secs: f32, reduced_motion: bool, style: ReducedMotionStyle) -> bool {
        if self.muted {
            if dt_secs.is_finite() && dt_secs > 0.0 {
                self.muted_elapsed_secs += dt_secs;
            }
            return false;
        }
        let accrued = std::mem::take(&mut self.muted_elapsed_secs);
        let effective_dt = if dt_secs.is_finite() && dt_secs > 0.0 {
            dt_secs + accrued
        } else {
            accrued
        };
        if self.simulation.is_none() {
            return false;
        }
        let before = self.value;
        let reduced = !self.behavior.animations_enabled(reduced_motion);
        let mut driven_velocity: Option<f32> = None;
        match &mut self.simulation {
            Some(ControllerSimulation::Timed(curve)) => {
                let snaps = style.snaps(reduced);
                let elapsed_after =
                    effective_dt.mul_add(style.dt_scale(reduced), curve.elapsed_secs);
                let _ = curve.step_styled(effective_dt, reduced, style);
                self.value = clamp_bounded(curve.value(), self.lower_bound, self.upper_bound);
                self.last_elapsed_secs = Some(curve.elapsed_secs);
                // Flutter's `_InterpolationSimulation.isDone` is
                // strict (`t > duration`,
                // `animation/animation_controller.dart:993`), unlike
                // `TimedCurve.completed`'s `>=` settle edge for the
                // implicit primitives: landing exactly on the
                // duration still reports the running status for that
                // tick, and only an overshooting step completes.
                // Snap mode and zero-duration runs complete at once.
                if snaps || curve.duration_secs <= 0.0 || elapsed_after > curve.duration_secs {
                    self.finish_timed();
                }
            }
            Some(ControllerSimulation::Repeat {
                min,
                max,
                period_secs,
                reverse,
                count,
                initial_t_secs,
                elapsed_secs,
            }) => {
                // Repeats are never rescaled or snapped by reduced
                // motion (WP-2, ANIM-05): `_RepeatingSimulation`
                // (`animation/animation_controller.dart:998-1054`)
                // has no scale factor, so the period runs unchanged
                // in both styles and an endless repeat cannot
                // terminate early.
                *elapsed_secs += effective_dt;
                let (min, max, period_secs, reverse, count, initial_t_secs, elapsed) = (
                    *min,
                    *max,
                    *period_secs,
                    *reverse,
                    *count,
                    *initial_t_secs,
                    *elapsed_secs,
                );
                self.step_repeat(
                    min,
                    max,
                    period_secs,
                    reverse,
                    count,
                    initial_t_secs,
                    elapsed,
                );
            }
            Some(ControllerSimulation::Fling {
                spring,
                elapsed_secs,
                velocity_boost_pending,
            }) => {
                // The reduced-motion velocity boost lands here, at
                // the first step, where the step system knows the
                // `UiMotionConfig` style (WP-2, ANIM-06; Flutter
                // `animation/animation_controller.dart:784-786`).
                // `fling_styled` pre-scaled runs already carry the
                // boost and clear the flag without applying it again.
                if *velocity_boost_pending {
                    *velocity_boost_pending = false;
                    spring.velocity *= style.fling_velocity_scale(reduced);
                }
                *elapsed_secs += effective_dt;
                self.last_elapsed_secs = Some(*elapsed_secs);
                // Scale mode does not snap flings (the velocity boost
                // above does the work); Snap mode snaps as before.
                let snap = reduced && style == ReducedMotionStyle::Snap;
                let _ = spring.step(effective_dt, snap);
                self.value = clamp_bounded(spring.value, self.lower_bound, self.upper_bound);
                if spring.is_settled_within(super::state::FLING_TOLERANCE_DISTANCE, f32::INFINITY) {
                    self.finish_flight();
                }
            }
            Some(ControllerSimulation::Driven {
                simulation,
                elapsed_secs,
            }) => {
                *elapsed_secs += effective_dt;
                self.last_elapsed_secs = Some(*elapsed_secs);
                let position = simulation.position_at(*elapsed_secs);
                if position.is_finite() {
                    self.value = clamp_bounded(position, self.lower_bound, self.upper_bound);
                }
                let velocity = simulation.velocity_at(*elapsed_secs);
                driven_velocity = Some(finite_or(velocity, 0.0));
                let spring_settled = simulation.is_spring_kind();
                if simulation.is_done_at(*elapsed_secs) {
                    self.finish_driven(spring_settled);
                }
            }
            None => {}
        }
        if effective_dt > 0.0 && self.simulation.is_some() {
            self.last_velocity =
                driven_velocity.unwrap_or_else(|| (self.value - before) / effective_dt);
        }
        if self.simulation.is_none() {
            self.last_velocity = 0.0;
        }
        self.value.total_cmp(&before) != Ordering::Equal
    }

    /// Lands a finished timed run on its target and posts the terminal status.
    ///
    /// The status follows the run direction: `Completed` forward,
    /// `Dismissed` reverse.
    fn finish_timed(&mut self) {
        let Some(ControllerSimulation::Timed(curve)) = self.simulation else {
            return;
        };
        self.value = clamp_bounded(curve.to, self.lower_bound, self.upper_bound);
        self.simulation = None;
        self.last_elapsed_secs = None;
        let status = match self.direction {
            AnimationDirection::Forward => AnimationStatus::Completed,
            AnimationDirection::Reverse => AnimationStatus::Dismissed,
        };
        self.set_status(status);
    }

    /// Lands a settled fling on the bound it flew past and posts the terminal
    /// status.
    ///
    /// It also flags `pending_primitive_completed`, because a settled fling
    /// spring reports completion like the timed primitives do (WP-2, ANIM-07).
    fn finish_flight(&mut self) {
        let Some(ControllerSimulation::Fling { .. }) = self.simulation else {
            return;
        };
        self.simulation = None;
        self.last_elapsed_secs = None;
        let status = match self.direction {
            AnimationDirection::Forward => AnimationStatus::Completed,
            AnimationDirection::Reverse => AnimationStatus::Dismissed,
        };
        self.set_status(status);
        // Land exactly on the bound the spring flew past.
        self.value = match self.direction {
            AnimationDirection::Forward => self.upper_bound,
            AnimationDirection::Reverse => self.lower_bound,
        };
        // A settled fling spring reports completion like the timed
        // primitives do (WP-2, ANIM-07).
        self.pending_primitive_completed = true;
    }

    /// Ends an external-simulation run and posts the terminal status.
    ///
    /// The status comes from the run direction, not the final position
    /// (Flutter `_tick`, `animation/animation_controller.dart:940-944`): an
    /// `animate_with` run completes and an `animate_back_with` run dismisses.
    /// When `spring_settled` is set, the run also flags
    /// `pending_primitive_completed`.
    fn finish_driven(&mut self, spring_settled: bool) {
        let Some(ControllerSimulation::Driven { .. }) = self.simulation else {
            return;
        };
        self.simulation = None;
        self.last_elapsed_secs = None;
        // Flutter `_tick` derives the terminal status from the run
        // direction, not the final position
        // (`animation/animation_controller.dart:940-944`): an
        // `animate_with` run completes, an `animate_back_with` run
        // dismisses — matching the pinned running status.
        let status = match self.direction {
            AnimationDirection::Forward => AnimationStatus::Completed,
            AnimationDirection::Reverse => AnimationStatus::Dismissed,
        };
        self.set_status(status);
        if spring_settled {
            self.pending_primitive_completed = true;
        }
    }

    /// Advances a repeating run to `elapsed_secs` and updates value, direction
    /// and status.
    ///
    /// A non-positive period stops the run. With a finite `count`, the run
    /// finishes once `elapsed_secs` reaches the exit time.
    #[allow(
        clippy::too_many_arguments,
        reason = "one field per repeating-simulation parameter; a struct would only restate the enum variant"
    )]
    fn step_repeat(
        &mut self,
        min: f32,
        max: f32,
        period_secs: f32,
        reverse: bool,
        count: Option<u32>,
        initial_t_secs: f32,
        elapsed_secs: f32,
    ) {
        self.last_elapsed_secs = Some(elapsed_secs);
        if period_secs <= 0.0 {
            self.stop();
            return;
        }
        if let Some(count) = count {
            let exit_secs = u32_to_f32(count).mul_add(period_secs, -initial_t_secs);
            if elapsed_secs >= exit_secs {
                self.finish_repeat(min, max, reverse, count);
                return;
            }
        }
        let total = elapsed_secs + initial_t_secs;
        let periods = total / period_secs;
        let phase = periods.fract();
        let leg_is_odd = periods.floor().rem_euclid(2.0) > 0.5;
        if reverse && leg_is_odd {
            self.direction = AnimationDirection::Reverse;
            self.value = lerp(max, min, phase);
        } else {
            self.direction = AnimationDirection::Forward;
            self.value = lerp(min, max, phase);
        }
        let status = self.direction.to_status();
        self.set_status(status);
    }

    /// Lands a finished repeat run on its final leg's value and posts the
    /// terminal status.
    ///
    /// The final leg ends at the maximum, except an even number of alternating
    /// legs, which ends back at the minimum.
    fn finish_repeat(&mut self, min: f32, max: f32, reverse: bool, count: u32) {
        // The final leg ends at the maximum, except an even number
        // of alternating legs, which ends back at the minimum. (The
        // deliberate deviation from Flutter's wrap-at-exit value is
        // documented on `repeat` and pinned by its tests.)
        let ends_at_min = reverse && count.is_multiple_of(2);
        self.value = if ends_at_min { min } else { max };
        self.direction = if ends_at_min {
            AnimationDirection::Reverse
        } else {
            AnimationDirection::Forward
        };
        let status = if ends_at_min && (max - min).abs() > f32::EPSILON {
            AnimationStatus::Dismissed
        } else {
            AnimationStatus::Completed
        };
        self.set_status(status);
        self.simulation = None;
        self.last_elapsed_secs = None;
    }
}

#[cfg(test)]
mod tests {
    use super::{AnimationControllerState, AnimationSimulation, ControllerSimulation};
    use crate::motion::controller::state::AnimationDirection;
    use crate::motion::controller::state::AnimationStatus;
    use crate::motion::curve::EasingCurve;
    use crate::motion::driver::SpringDescription;
    use crate::motion::spring::{ReducedMotionStyle, SpringSimulation};
    use crate::scroll::{ClampedSimulation, FrictionSimulation, GravitySimulation, Simulation};

    #[test]
    fn repeat_ignores_reduced_motion_in_both_styles() {
        // WP-2/ANIM-05: `_RepeatingSimulation` has no 0.05 scale
        // (`animation/animation_controller.dart:998-1054`), so a
        // repeat period is never sped up, snapped, or finished early.
        let mut scaled = AnimationControllerState::new(1.0);
        scaled.repeat(1.0, None, false);
        let _ = scaled.step(0.25, true, ReducedMotionStyle::Scale);
        assert!(
            (scaled.value() - 0.25).abs() < 1e-6,
            "period must not run 20x fast: {}",
            scaled.value()
        );
        assert!(scaled.is_animating());

        let mut snapped = AnimationControllerState::new(1.0);
        snapped.repeat(0.5, Some(1), false);
        let _ = snapped.step(0.25, true, ReducedMotionStyle::Snap);
        assert!((snapped.value() - 0.5).abs() < 1e-6);
        assert!(
            snapped.is_animating(),
            "Snap must not terminate a repeat early"
        );
        let _ = snapped.step(0.25, true, ReducedMotionStyle::Snap);
        assert!(!snapped.is_animating(), "count=1 ends after one period");
        assert_eq!(snapped.status(), AnimationStatus::Completed);
    }

    #[test]
    fn plain_fling_gets_step_time_velocity_boost() {
        // WP-2/ANIM-06: plain `fling` applies the 200x reduced-motion
        // velocity scale at the first step (Flutter
        // `animation/animation_controller.dart:784-786`), no
        // `fling_styled` call-site threading needed.
        let mut plain = AnimationControllerState::new(1.0);
        plain.fling(1.0);
        let _ = plain.step(0.016, false, ReducedMotionStyle::Snap);

        let mut boosted = AnimationControllerState::new(1.0);
        boosted.fling(1.0);
        let _ = boosted.step(0.016, true, ReducedMotionStyle::Scale);

        assert!(
            boosted.value() > 0.9,
            "200x velocity should reach the bound almost immediately, got {}",
            boosted.value()
        );
        assert!(
            plain.value() < 0.2,
            "unboosted fling only crawls in one frame, got {}",
            plain.value()
        );

        // Preserve ignores the boost entirely.
        let mut preserved = AnimationControllerState::new(1.0)
            .with_behavior(super::super::state::AnimationBehavior::Preserve);
        preserved.fling(1.0);
        let _ = preserved.step(0.016, true, ReducedMotionStyle::Scale);
        assert!((preserved.value() - plain.value()).abs() < 1e-6);
        assert!(!preserved.take_primitive_completed());
    }

    #[test]
    fn plain_fling_boosts_once_at_step_time_without_double_applying() {
        // Successor of the deprecated `fling_styled` call-time path:
        // plain `fling` seeds the pending step-time boost, which
        // fires exactly once on the first reduced-motion step.
        let mut boosted = AnimationControllerState::new(1.0);
        boosted.fling(1.0);
        let _ = boosted.step(0.016, true, ReducedMotionStyle::Scale);
        assert!(boosted.value() > 0.9, "got {}", boosted.value());
        // The pending step-time boost must not fire a second 200x:
        // a second small step stays far from a fresh boosted jump
        // only if the first boost already consumed the pending flag
        // (the value simply continues towards the bound).
        let after_first = boosted.value();
        let _ = boosted.step(0.016, true, ReducedMotionStyle::Scale);
        assert!(boosted.value() >= after_first, "fling keeps travelling");
        assert!(boosted.value() <= 1.0);
    }

    #[test]
    fn fling_settle_reports_primitive_completed_once() {
        let mut controller = AnimationControllerState::new(1.0).with_value(0.2);
        controller.fling(3.0);
        for _ in 0..200 {
            if !controller.is_animating() {
                break;
            }
            let _ = controller.step(0.05, false, ReducedMotionStyle::Scale);
        }
        assert!(!controller.is_animating());
        assert_eq!(controller.status(), AnimationStatus::Completed);
        assert!(controller.take_primitive_completed());
        assert!(
            !controller.take_primitive_completed(),
            "the settle edge fires exactly once"
        );
    }

    #[test]
    fn embedded_controller_steps_manually_with_bounds_proportional_retarget() {
        // Hosts embedding a controller in their own state component
        // (the Cupertino switch's 200 ms position controller) drive
        // `step` manually and drain the status queue themselves.
        // Retargets scale by the bounds range (`upper - lower`),
        // never by the interrupted leg, so repeated reversals keep
        // the controller speed (`animation/animation_controller.dart:660-670`).
        let mut controller = AnimationControllerState::new(0.2);
        controller.forward();
        let _ = controller.step(0.1, false, ReducedMotionStyle::Snap);
        assert!(
            (controller.value() - 0.5).abs() < 1e-6,
            "halfway raw: {}",
            controller.value()
        );
        // Reverse from 0.5: remaining fraction 0.5 of the 0..1 range
        // takes 100 ms, landing exactly on the lower bound.
        controller.reverse();
        let _ = controller.step(0.1, false, ReducedMotionStyle::Snap);
        assert!(
            controller.value().abs() < 1e-6,
            "proportional reverse lands in 100 ms: {}",
            controller.value()
        );
        // A second partial cycle must not compound-shrink: forward
        // 50 ms reaches 0.25, reverse then needs exactly 50 ms.
        controller.forward();
        let _ = controller.step(0.05, false, ReducedMotionStyle::Snap);
        assert!((controller.value() - 0.25).abs() < 1e-6);
        controller.reverse();
        let _ = controller.step(0.05, false, ReducedMotionStyle::Snap);
        assert!(
            controller.value().abs() < 1e-6,
            "second reverse lands in 50 ms: {}",
            controller.value()
        );
        // The embedded driver drains every queued transition, so the
        // queue (dismissed→forward→reverse→…) cannot grow unbounded.
        let mut drained = 0;
        while controller.take_status_change().is_some() {
            drained += 1;
        }
        assert!(
            drained >= 4,
            "expected queued transitions, drained {drained}"
        );
        assert_eq!(controller.take_status_change(), None);
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "underdamped fling spring")]
    fn underdamped_fling_spring_panics_in_debug() {
        // Flutter asserts against underdamped fling springs
        // (`animation/animation_controller.dart:788-794`); debug
        // builds keep that contract as a `debug_assert!`.
        let mut controller = AnimationControllerState::new(1.0).with_value(0.2);
        controller.fling_with_spring(3.0, 1.0, 500.0, 0.0);
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn underdamped_fling_spring_raises_to_critical_in_release() {
        // Release fallback: damping raised to critical, the flight
        // still lands monotonically on the bound.
        let mut controller = AnimationControllerState::new(1.0).with_value(0.2);
        controller.fling_with_spring(3.0, 1.0, 500.0, 0.0);
        let mut previous = 0.2;
        for _ in 0..200 {
            if !controller.is_animating() {
                break;
            }
            let _ = controller.step(0.05, false, ReducedMotionStyle::Scale);
            assert!(controller.value() >= previous - 1e-6);
            previous = controller.value();
        }
        assert_eq!(controller.status(), AnimationStatus::Completed);
        assert!((controller.value() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn friction_through_drives_controller_to_end_position() {
        // `FrictionSimulation.through` solves the drag so the
        // trajectory passes the end position at the end velocity
        // (`physics/friction_simulation.dart:71-115`); `animate_with`
        // pins the status forward for the whole run
        // (`animation/animation_controller.dart:813-819`).
        let simulation = AnimationSimulation::friction_through(0.0, 0.8, 2.0, 0.2);
        let mut controller = AnimationControllerState::new(1.0);
        controller.animate_with(simulation);
        assert_eq!(controller.status(), AnimationStatus::Forward);
        assert!((controller.value()).abs() < 1e-6);
        for _ in 0..200 {
            if !controller.is_animating() {
                break;
            }
            let _ = controller.step(0.05, false, ReducedMotionStyle::Scale);
            if controller.is_animating() {
                assert_eq!(controller.status(), AnimationStatus::Forward);
            }
        }
        assert!(!controller.is_animating(), "friction must decay to done");
        assert_eq!(controller.status(), AnimationStatus::Completed);
        assert!(
            (controller.value() - 0.8).abs() < 0.01,
            "lands at the through end position: {}",
            controller.value()
        );
        assert!(
            !controller.take_primitive_completed(),
            "friction is not a spring settle"
        );
    }

    #[test]
    fn gravity_drives_controller_and_clamps_to_bound() {
        // GravitySimulation x(t) = x0 + v*t + a*t^2/2, done at
        // |x| >= endDistance (`physics/gravity_simulation.dart:84-94`):
        // a=2 from rest reaches 1.0 at t=1 and overshoots after.
        let simulation = AnimationSimulation::from(GravitySimulation::new(2.0, 0.0, 1.0, 0.0));
        let mut controller = AnimationControllerState::new(1.0);
        controller.animate_with(simulation);
        let _ = controller.step(0.5, false, ReducedMotionStyle::Scale);
        assert!(
            (controller.value() - 0.25).abs() < 1e-6,
            "x(0.5) = 0.25: {}",
            controller.value()
        );
        assert_eq!(controller.status(), AnimationStatus::Forward);
        let _ = controller.step(0.6, false, ReducedMotionStyle::Scale);
        assert!(!controller.is_animating(), "done past end distance");
        assert_eq!(controller.status(), AnimationStatus::Completed);
        assert_eq!(
            controller.value(),
            1.0,
            "x(1.1) = 1.21 clamps to the upper bound"
        );
    }

    #[test]
    fn animate_back_with_simulation_pins_reverse_status() {
        // `animateBackWith` keeps `reverse` for the entire run
        // (`animation/animation_controller.dart:832-854`) even
        // though the trajectory itself just moves.
        let mut controller = AnimationControllerState::new(1.0).with_value(1.0);
        controller.animate_back_with_simulation(AnimationSimulation::friction_through(
            1.0, 0.2, -2.0, -0.2,
        ));
        assert_eq!(controller.status(), AnimationStatus::Reverse);
        for _ in 0..200 {
            if !controller.is_animating() {
                break;
            }
            let _ = controller.step(0.05, false, ReducedMotionStyle::Scale);
            if controller.is_animating() {
                assert_eq!(controller.status(), AnimationStatus::Reverse);
            }
        }
        assert!(!controller.is_animating());
        assert_eq!(controller.status(), AnimationStatus::Dismissed);
        assert!(
            (controller.value() - 0.2).abs() < 0.01,
            "lands at the through end: {}",
            controller.value()
        );
    }

    #[test]
    fn clamped_spring_drives_and_settles_beyond_bound() {
        // ClampedSimulation forwards isDone from the wrapped spring
        // while clamping only the reported position
        // (`physics/clamped_simulation.dart:58-70`): a spring to
        // -0.5 reports 0.0 once past the bound but runs until the
        // spring itself settles.
        // WP-23-2/ANIM-03: the motion-layer `SpringSimulation` already
        // carries the controller-unit tolerance (`Tolerance::DEFAULT`,
        // ±0.001) by default — the scroll default (1px / 20px/s) would
        // call this 0..=1 spring done immediately.
        let spring = SpringSimulation::new(SpringDescription::DEFAULT, 0.9, -0.5, 0.0);
        let simulation = AnimationSimulation::clamped_spring(spring, 0.0, 1.0);
        let mut controller = AnimationControllerState::new(1.0).with_value(0.9);
        controller.animate_back_with_simulation(simulation);
        assert_eq!(controller.status(), AnimationStatus::Reverse);
        for _ in 0..600 {
            if !controller.is_animating() {
                break;
            }
            let _ = controller.step(0.05, false, ReducedMotionStyle::Scale);
            assert!(
                (0.0..=1.0).contains(&controller.value()),
                "clamped value stays in bounds: {}",
                controller.value()
            );
        }
        assert!(!controller.is_animating(), "spring must settle");
        assert_eq!(controller.status(), AnimationStatus::Dismissed);
        assert_eq!(controller.value(), 0.0);
        assert!(
            controller.take_primitive_completed(),
            "a settled spring simulation reports primitive completion"
        );
    }

    #[test]
    fn animated_simulation_adapter_delegates_to_wrapped_sims() {
        // The adapter is a faithful forwarder: same positions,
        // velocities, and done flags as the wrapped scroll sims.
        let friction = FrictionSimulation::through(0.0, 10.0, 100.0, 10.0);
        let adapted = AnimationSimulation::from(friction);
        for t in [0.0, 0.25, 0.5, 1.0] {
            assert_eq!(adapted.position_at(t), friction.position_at(t));
            assert_eq!(adapted.velocity_at(t), friction.velocity_at(t));
            assert_eq!(adapted.is_done_at(t), friction.is_done_at(t));
        }

        let spring = SpringSimulation::new(SpringDescription::DEFAULT, 100.0, 0.0, 0.0);
        let clamped =
            ClampedSimulation::with_limits(spring, 0.0, 50.0, f32::NEG_INFINITY, f32::INFINITY);
        let adapted = AnimationSimulation::from(clamped);
        assert_eq!(adapted.position_at(0.0), 50.0, "clamped at xMax");
        assert_eq!(
            adapted.is_done_at(0.0),
            clamped.is_done_at(0.0),
            "done forwards unclamped"
        );
    }

    #[test]
    fn animate_with_spring_uses_default_tolerance_not_scroll_tolerance() {
        // WP-23-2/ANIM-03 (`physics/tolerance.dart:20-23`,
        // `physics/simulation.dart:36-40`): a `SpringSimulation` in a
        // bounded 0..=1 controller must not read as done on the first
        // tick — the scroll tolerance (distance 1.0, velocity 20.0)
        // would finish it immediately and jump to the end value.
        let spring = SpringSimulation::new(SpringDescription::DEFAULT, 0.0, 1.0, 0.0);
        let mut controller = AnimationControllerState::new(1.0);
        controller.animate_with(AnimationSimulation::spring(spring));
        let _ = controller.step(0.016, false, ReducedMotionStyle::Scale);
        assert!(
            controller.is_animating(),
            "first tick must not finish a 0..=1 spring: value {}",
            controller.value()
        );
        assert!(!controller.take_primitive_completed());
        // …and it does settle eventually, reporting completion once.
        for _ in 0..600 {
            if !controller.is_animating() {
                break;
            }
            let _ = controller.step(0.05, false, ReducedMotionStyle::Scale);
        }
        assert!(!controller.is_animating(), "spring must settle");
        assert_eq!(controller.status(), AnimationStatus::Completed);
        assert!(
            (controller.value() - 1.0).abs() < 1e-3,
            "settles within the default tolerance: {}",
            controller.value()
        );
        assert!(controller.take_primitive_completed());
        assert!(!controller.take_primitive_completed());
    }

    #[test]
    fn controller_simulation_kinds_stay_current() {
        // Smoke-pin the run-kind plumbing: a timed run uses the
        // explicit curve and completes strictly past its duration.
        let mut controller = AnimationControllerState::new(1.0);
        controller.animate_to_with(1.0, 1.0, EasingCurve::Linear);
        assert!(matches!(
            controller.simulation,
            Some(ControllerSimulation::Timed(_))
        ));
        assert_eq!(controller.direction, AnimationDirection::Forward);
        let _ = controller.step(1.0, false, ReducedMotionStyle::Scale);
        assert_eq!(controller.status(), AnimationStatus::Forward);
        let _ = controller.step(0.001, false, ReducedMotionStyle::Scale);
        assert_eq!(controller.status(), AnimationStatus::Completed);
    }
}
