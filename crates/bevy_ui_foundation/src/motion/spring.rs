use super::driver::{Simulation, SpringDescription, SpringType, Tolerance};
use crate::numeric::spring_solution;
use bevy::ecs::resource::Resource;
use std::cmp::Ordering;

/// Mass used by [`SpringScalar::new`] when no explicit value is supplied.
pub const DEFAULT_SPRING_MASS: f32 = 1.0;

/// Stiffness used by [`SpringScalar::new`] when no explicit value is supplied.
pub const DEFAULT_SPRING_STIFFNESS: f32 = 300.0;

/// Damping used by [`SpringScalar::new`] when no explicit value is supplied.
pub const DEFAULT_SPRING_DAMPING: f32 = 32.0;

/// Distance (and velocity) below which a spring counts as settled.
const SETTLE_EPSILON: f32 = 1e-3;

/// Effective-delta multiplier of [`ReducedMotionStyle::Scale`].
///
/// Timed transitions run at `20×` speed (duration `×0.05`) while reduced
/// motion applies, mirroring Flutter's reduced-motion duration scale.
pub const REDUCED_MOTION_DT_SCALE: f32 = 20.0;

/// Fling-velocity multiplier of [`ReducedMotionStyle::Scale`].
///
/// Flutter scales the fling velocity by `200` when animations are
/// disabled and the normal behaviour applies
/// (`animation/animation_controller.dart:773-797`).
pub const REDUCED_MOTION_FLING_VELOCITY_SCALE: f32 = 200.0;

/// How reduced motion is applied to timed animations, mirroring Flutter's
/// two reduced-motion behaviours (`animation/animation_controller.dart:50-78`).
///
/// `Scale` is the default (WP-1, ANIM-02): Flutter scales every duration
/// to `5 %` when animations are disabled
/// (`animation/animation_controller.dart:651`), so a reduced-motion timed
/// transition runs at [`REDUCED_MOTION_DT_SCALE`]× speed (duration
/// `×0.05`) and controller flings multiply their velocity by
/// [`REDUCED_MOTION_FLING_VELOCITY_SCALE`] instead (see
/// `AnimationControllerState::fling`'s step-time boost). `Snap` is the explicit
/// opt-in: a reduced-motion timed transition jumps straight to its
/// target. The scale applies to
/// [`crate::motion::TimedCurve`]/[`crate::motion::TimedColor`] transitions
/// and controller runs; spring primitives keep their snap in both modes
/// (they have no Flutter duration to scale). Animations configured with
/// [`crate::motion::AnimationBehavior::Preserve`] ignore reduced motion
/// entirely, in either style.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReducedMotionStyle {
    /// Reduced-motion transitions snap instantly to their target
    /// (explicit opt-in; not the default).
    Snap,
    /// Reduced-motion transitions run fast instead of snapping:
    /// effective delta `×20` (duration `×0.05`). This is the default,
    /// mirroring Flutter's `:651` duration scale.
    #[default]
    Scale,
}

impl ReducedMotionStyle {
    /// Returns `true` when reduced motion snaps: style [`Self::Snap`]
    /// with `reduced_motion_applies`.
    #[must_use]
    pub const fn snaps(self, reduced_motion_applies: bool) -> bool {
        reduced_motion_applies && matches!(self, Self::Snap)
    }

    /// Effective-delta multiplier for a step: [`REDUCED_MOTION_DT_SCALE`]
    /// in [`Self::Scale`] mode while reduced motion applies, else `1.0`.
    #[must_use]
    pub const fn dt_scale(self, reduced_motion_applies: bool) -> f32 {
        match (self, reduced_motion_applies) {
            (Self::Scale, true) => REDUCED_MOTION_DT_SCALE,
            _ => 1.0,
        }
    }

    /// Fling-velocity multiplier: [`REDUCED_MOTION_FLING_VELOCITY_SCALE`]
    /// in [`Self::Scale`] mode while reduced motion applies, else `1.0`.
    #[must_use]
    pub const fn fling_velocity_scale(self, reduced_motion_applies: bool) -> f32 {
        match (self, reduced_motion_applies) {
            (Self::Scale, true) => REDUCED_MOTION_FLING_VELOCITY_SCALE,
            _ => 1.0,
        }
    }
}

/// Global spring configuration shared by every animated primitive.
///
/// Sealed with `#[non_exhaustive]`: downstream code constructs it via
/// [`UiMotionConfig::new`] or [`UiMotionConfig::default`] instead of a
/// struct literal, so future fields can be added without breaking
/// downstream construction. The `reduced_motion` field itself stays
/// public: hosts (and the theme sync systems) read and write it directly
/// from either side, as documented on [`sync_reduced_motion`].
///
/// Reduced-motion *detection* is a host duty: Bevy 0.20 exposes no
/// reliable OS `prefers-reduced-motion` source, so the host populates
/// [`Self::reduced_motion`] from its platform/theme settings (directly,
/// or through [`sync_reduced_motion`], which stays the theme↔config
/// bridge) and picks the [`ReducedMotionStyle`] it wants applied. The
/// foundation never reads OS settings itself.
#[non_exhaustive]
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UiMotionConfig {
    /// When `true`, every spring snaps to its target instead of animating.
    ///
    /// Hosts synchronize this from a theme so that accessibility settings and
    /// `prefers-reduced-motion` disable all decorative movement at once.
    pub reduced_motion: bool,
    /// How reduced motion is applied while [`Self::reduced_motion`] holds
    /// (snap instantly, or run fast); defaults to
    /// [`ReducedMotionStyle::Scale`], Flutter's `0.05` duration scale
    /// (`animation/animation_controller.dart:651`).
    pub reduced_motion_style: ReducedMotionStyle,
}

impl UiMotionConfig {
    /// Creates a config with the given reduced-motion preference
    /// ([`ReducedMotionStyle::Scale`] application style, the default).
    #[must_use]
    pub const fn new(reduced_motion: bool) -> Self {
        Self {
            reduced_motion,
            reduced_motion_style: ReducedMotionStyle::Scale,
        }
    }

    /// Sets the reduced-motion preference.
    pub const fn set_reduced_motion(&mut self, reduced_motion: bool) {
        self.reduced_motion = reduced_motion;
    }

    /// Sets the reduced-motion application style.
    pub const fn set_reduced_motion_style(&mut self, style: ReducedMotionStyle) {
        self.reduced_motion_style = style;
    }

    /// Returns this config with the given reduced-motion application style.
    #[must_use]
    pub const fn with_reduced_motion_style(mut self, style: ReducedMotionStyle) -> Self {
        self.reduced_motion_style = style;
        self
    }
}

/// Synchronizes a theme's `reduced_motion` flag with [`UiMotionConfig`].
///
/// Whichever side changed since the previous frame (`prev`, the
/// `(theme, motion)` pair from the last call) wins and is propagated to the
/// other, so hosts may drive the preference from either side and toggling it
/// back off works from both. If both sides change in the same frame to
/// conflicting values, the theme wins.
pub const fn sync_reduced_motion(
    theme_reduced: &mut bool,
    motion: &mut UiMotionConfig,
    prev: &mut (bool, bool),
) {
    let theme_changed = *theme_reduced != prev.0;
    let motion_changed = motion.reduced_motion != prev.1;
    if theme_changed {
        // Theme changed (this also covers the both-changed conflict: the
        // theme is the documented winner).
        if motion.reduced_motion != *theme_reduced {
            motion.reduced_motion = *theme_reduced;
        }
    } else if motion_changed && motion.reduced_motion != *theme_reduced {
        *theme_reduced = motion.reduced_motion;
    }
    *prev = (*theme_reduced, motion.reduced_motion);
}

/// A single damped-spring scalar used by every animated primitive.
///
/// The spring is retargetable mid-flight: [`Self::set_target`] only changes the
/// target, leaving `value` and `velocity` untouched, so a new target never
/// produces a visible jump. Stepping evaluates the exact analytic solution
/// of `mass * x'' = -stiffness * (x - target) - damping * x'` from the
/// current `(value, velocity)` pair (Flutter's `_SpringSolution`,
/// `physics/spring_simulation.dart:284-396`, via
/// [`crate::numeric::spring_solution`]), so any `dt` — including a stalled
/// frame or a headless test jump — advances the true trajectory instead of
/// discarding wall-clock time or depending on the frame rate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringScalar {
    /// Current animated value in the spring's own units.
    pub value: f32,
    /// Value the spring is heading towards.
    pub target: f32,
    /// Current rate of change in units per second.
    pub velocity: f32,
    /// Spring mass (`m`); `1.0` unless overridden with [`Self::with_mass`].
    /// Only the ratios `stiffness / mass` and `damping / mass` shape the
    /// trajectory, so unit-mass springs express Flutter's
    /// `SpringDescription(mass: m, stiffness: k, damping: c)` with
    /// `k / m` and `c / m`.
    pub mass: f32,
    /// Spring stiffness (`k`).
    pub stiffness: f32,
    /// Viscous damping (`c`).
    pub damping: f32,
}

impl Default for SpringScalar {
    fn default() -> Self {
        Self {
            value: 0.0,
            target: 0.0,
            velocity: 0.0,
            mass: DEFAULT_SPRING_MASS,
            stiffness: DEFAULT_SPRING_STIFFNESS,
            damping: DEFAULT_SPRING_DAMPING,
        }
    }
}

impl SpringScalar {
    /// Creates a settled spring positioned at `initial`.
    #[must_use]
    pub fn new(initial: f32) -> Self {
        Self {
            value: initial,
            target: initial,
            velocity: 0.0,
            ..Self::default()
        }
    }

    /// Overrides stiffness and damping, ignoring non-finite or non-positive values.
    #[must_use]
    pub fn with_params(mut self, stiffness: f32, damping: f32) -> Self {
        if stiffness.is_finite() && stiffness > 0.0 {
            self.stiffness = stiffness;
        }
        if damping.is_finite() && damping > 0.0 {
            self.damping = damping;
        }
        self
    }

    /// Overrides the mass, ignoring non-finite or non-positive values.
    ///
    /// Flutter springs carry an explicit mass (`SpringDescription.mass`,
    /// `physics/spring_simulation.dart:84-91`); the default is `1.0`. A
    /// spring built with Flutter's scroll constants should use it
    /// directly — `SpringScalar::new(x).with_mass(0.5).with_params(100.0,
    /// 15.556_349)` reproduces `ScrollSpringDescription::DEFAULT` exactly,
    /// where the unit-mass form needs the scaled effective constants
    /// `k / m` and `c / m`.
    #[must_use]
    pub fn with_mass(mut self, mass: f32) -> Self {
        if mass.is_finite() && mass > 0.0 {
            self.mass = mass;
        }
        self
    }

    /// Seeds the initial velocity, ignoring non-finite values.
    ///
    /// The analytic step treats `(value, velocity)` as the initial
    /// conditions of the trajectory (Flutter `SpringSimulation`'s
    /// `velocity` argument, `physics/spring_simulation.dart:219-227`), so
    /// a fling can be launched with its release velocity instead of
    /// starting from rest.
    #[must_use]
    pub const fn with_velocity(mut self, velocity: f32) -> Self {
        if velocity.is_finite() {
            self.velocity = velocity;
        }
        self
    }

    /// Retargets the spring without resetting `value` or `velocity`.
    ///
    /// Non-finite targets are ignored so a bad layout value can never poison the
    /// integrator.
    pub const fn set_target(&mut self, next: f32) {
        if next.is_finite() {
            self.target = next;
        }
    }

    /// Stops all motion by zeroing the spring's current velocity.
    ///
    /// Mirrors Flutter's `AnimationController.animateWith` restarting a
    /// spring simulation from rest (`_kThumbSpringAnimationSimulation`
    /// comment: "Every time a new spring animation starts the previous
    /// animation stops", `sliding_segmented_control.dart:90-94`: a fresh
    /// `Simulation` is driven with initial velocity `0`). The current
    /// `value` and `target` are left untouched.
    pub const fn reset_velocity(&mut self) {
        self.velocity = 0.0;
    }

    /// Retargets the spring and resets its velocity to zero.
    ///
    /// This is the Flutter retarget semantics: a new spring simulation starts
    /// from the current value at rest (`animateWith`), never carrying the
    /// interrupted run's velocity into the new leg. Non-finite targets are
    /// ignored; the velocity still resets so a bad layout value cannot poison
    /// the integrator.
    pub const fn set_target_from_rest(&mut self, next: f32) {
        self.set_target(next);
        self.velocity = 0.0;
    }

    /// Returns `true` when the spring is within `1e-3` of its target and at rest.
    #[must_use]
    pub fn is_settled(&self) -> bool {
        (self.value - self.target).abs() < SETTLE_EPSILON && self.velocity.abs() < SETTLE_EPSILON
    }

    /// Returns `true` when the spring is within `distance` of its
    /// target and slower than `velocity` — Flutter's `Tolerance`
    /// done-test (`physics/tolerance.dart:14-24`,
    /// `physics/spring_simulation.dart:270-280`), parametrized so the
    /// fling spring can use `velocity = infinity` with only a
    /// distance bound (`animation/animation_controller.dart:45`).
    ///
    /// Non-finite tolerances follow float comparison rules: an
    /// infinite bound always passes its half, a `NaN` bound never
    /// does.
    #[must_use]
    pub fn is_settled_within(&self, distance: f32, velocity: f32) -> bool {
        (self.value - self.target).abs() < distance && self.velocity.abs() < velocity
    }

    /// Advances the spring by `dt_secs` and reports whether `value` changed.
    ///
    /// With `reduced_motion` the spring snaps to its target immediately.
    /// Otherwise the step evaluates the exact analytic solution from the
    /// current `(value, velocity)` initial conditions via
    /// [`crate::numeric::spring_solution`] (Flutter's `_SpringSolution`,
    /// `physics/spring_simulation.dart:302-396`): the result is
    /// frame-rate independent, no `dt` is clamped away, and a retargeted
    /// spring keeps its in-flight velocity. Once settled, the value is
    /// pinned to the target to avoid asymptotic drift.
    #[must_use]
    #[allow(
        clippy::float_cmp,
        reason = "exact rest detection: NaN intentionally fails the equality and falls through to the legacy paths"
    )]
    pub fn step(&mut self, dt_secs: f32, reduced_motion: bool) -> bool {
        if !self.target.is_finite() {
            return false;
        }
        // Resting exactly on the target: the analytic solution would
        // return this same state (displacement and velocity stay
        // zero), so skip the `spring_solution` evaluation entirely.
        // `NaN` values fail the equality and keep the paths below.
        if self.value == self.target && self.velocity == 0.0 {
            return false;
        }
        if reduced_motion || !self.value.is_finite() {
            return self.snap();
        }
        if !dt_secs.is_finite() || dt_secs <= 0.0 {
            return false;
        }
        if !self.mass.is_finite()
            || self.mass <= 0.0
            || !self.stiffness.is_finite()
            || !self.damping.is_finite()
        {
            return self.snap();
        }

        let initial_velocity = if self.velocity.is_finite() {
            self.velocity
        } else {
            0.0
        };
        let previous = self.value;
        let (displacement, velocity) = spring_solution(
            self.mass,
            self.stiffness,
            self.damping,
            self.value - self.target,
            initial_velocity,
            dt_secs,
        );
        self.value = self.target + displacement;
        self.velocity = velocity;

        if !self.value.is_finite() {
            return self.snap();
        }
        if self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
        }
        self.value.total_cmp(&previous) != Ordering::Equal
    }

    /// Advances the spring by `dt_secs` and reports whether `value` changed.
    ///
    /// Retained for callers that tuned a per-spring `max_step` for the
    /// former semi-implicit Euler integrator (the Cupertino dialog, wheel,
    /// menu, and sliding-thumb sites, at `≤5 ms` for stiff springs and
    /// `≤10 ms` for softer ones). The analytic step is exact for any
    /// `dt`, so subdividing no longer changes the trajectory and
    /// `max_step` is accepted for API compatibility but otherwise
    /// ignored — including non-positive or non-finite values, which
    /// previously fell back to a single clamped step and now simply take
    /// the same single analytic step. Results match one
    /// [`SpringScalar::step`] call, including settle pinning.
    ///
    /// Reduced motion is the caller's branch, as at the existing
    /// sub-stepping sites: when reduced motion is active call
    /// `step(dt_secs, true)` to snap instead of stepping.
    #[deprecated(note = "does not substep: the analytic step is exact for any dt; use step")]
    #[must_use]
    pub fn step_substepped(&mut self, dt_secs: f32, _max_step: f32) -> bool {
        self.step(dt_secs, false)
    }

    /// Pins the spring to its target and stops all motion.
    fn snap(&mut self) -> bool {
        let changed = self.value.total_cmp(&self.target) != Ordering::Equal;
        self.value = self.target;
        self.velocity = 0.0;
        changed
    }
}

/// Analytic damped-spring trajectory for `animateWith` runs (Flutter
/// `SpringSimulation`, `physics/spring_simulation.dart:204-266`).
///
/// This is the motion-layer counterpart of the scroll layer's
/// [`crate::scroll::ScrollSpringSimulation`]: both evaluate the same
/// analytic solution (`physics/spring_simulation.dart:284-396`, via
/// [`crate::numeric::spring_solution`]), but the done tolerance and the
/// end-snapping follow `SpringSimulation`, not the scroll subclass:
///
/// * [`Self::new`] defaults to [`Tolerance::DEFAULT`] (`±0.001` on
///   distance and velocity, `physics/tolerance.dart:20-23`,
///   `physics/simulation.dart:36-40`). A `0.0..=1.0` controller spring
///   therefore does **not** read as done at `t = 0` the way the scroll
///   tolerance (`1.0` px / `20.0` px/s at DPR 1) would call it.
/// * Position/velocity snap exactly to the end only when
///   [`Self::snap_to_end`] is set (Flutter's `snapToEnd`, default
///   `false`); otherwise both report the raw analytic values even once
///   [`Self::is_done_at`] fires.
///
/// [`crate::scroll::ScrollSpringSimulation`] keeps its scroll tolerance
/// and its always-snap `x` for the scroll layer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringSimulation {
    /// Spring constants driving the trajectory.
    pub spring: SpringDescription,
    /// Position at `t = 0`, in the simulation's length units.
    pub start: f32,
    /// Rest position the spring settles at.
    pub end: f32,
    /// Initial velocity at `t = 0`, in length units per second.
    pub velocity: f32,
    /// Done tolerance (`Simulation.tolerance`); [`Self::new`] defaults
    /// to [`Tolerance::DEFAULT`].
    pub tolerance: Tolerance,
    /// Whether position and velocity pin exactly to the end once done
    /// (Flutter's `snapToEnd`, default `false`).
    pub snap_to_end: bool,
}

#[allow(
    clippy::same_name_method,
    reason = "inherent position_at/velocity_at/is_done_at/x/dx are the public Flutter-name API; the Simulation trait forwards to them"
)]
impl SpringSimulation {
    /// Creates a spring simulation from `start` towards `end` with the
    /// given initial velocity and Flutter's default tolerance
    /// (`physics/spring_simulation.dart:219-227`); `snapToEnd` starts
    /// `false`.
    #[must_use]
    pub const fn new(spring: SpringDescription, start: f32, end: f32, velocity: f32) -> Self {
        Self {
            spring,
            start,
            end,
            velocity,
            tolerance: Tolerance::DEFAULT,
            snap_to_end: false,
        }
    }

    /// Overrides the done tolerance (`Simulation.tolerance`).
    #[must_use]
    pub const fn with_tolerance(mut self, tolerance: Tolerance) -> Self {
        self.tolerance = tolerance;
        self
    }

    /// Sets whether [`Self::position_at`] pins to [`Self::end`] and
    /// [`Self::velocity_at`] reports `0` once done (Flutter's
    /// `snapToEnd`).
    #[must_use]
    pub const fn with_snap_to_end(mut self, snap_to_end: bool) -> Self {
        self.snap_to_end = snap_to_end;
        self
    }

    /// Exact (displacement-from-`end`, velocity) pair at `t`, before any
    /// snap-to-end adjustment. Delegates to the shared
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
    /// ([`SpringDescription::spring_type`]).
    #[must_use]
    pub fn spring_type(&self) -> SpringType {
        self.spring.spring_type()
    }

    /// Returns `true` when the trajectory is within [`Self::tolerance`]
    /// of `end` at rest (Flutter `SpringSimulation.isDone`,
    /// `physics/spring_simulation.dart:258-261`).
    #[must_use]
    pub fn is_done_at(&self, time_secs: f32) -> bool {
        let (x, dx) = self.raw_solution(time_secs);
        self.tolerance.is_within(x, dx)
    }

    /// Position at `time_secs`; exactly `end` once done only when
    /// [`Self::snap_to_end`] is set, otherwise the raw analytic value
    /// (Flutter `SpringSimulation.x`, `physics/spring_simulation.dart:245-252`).
    #[must_use]
    pub fn position_at(&self, time_secs: f32) -> f32 {
        if self.snap_to_end && self.is_done_at(time_secs) {
            self.end
        } else {
            self.end + self.raw_solution(time_secs).0
        }
    }

    /// Velocity at `time_secs`; `0` once done only when
    /// [`Self::snap_to_end`] is set, otherwise the raw analytic velocity
    /// (Flutter `SpringSimulation.dx`, `physics/spring_simulation.dart:254-260`).
    #[must_use]
    pub fn velocity_at(&self, time_secs: f32) -> f32 {
        if self.snap_to_end && self.is_done_at(time_secs) {
            0.0
        } else {
            self.raw_solution(time_secs).1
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
}

impl Simulation for SpringSimulation {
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

#[cfg(test)]
mod tests {
    use super::SpringScalar;
    use super::SpringSimulation;
    use crate::motion::driver::{SpringDescription, Tolerance};

    #[test]
    fn reduced_motion_snaps_immediately() {
        let mut spring = SpringScalar::new(0.0);
        spring.set_target(10.0);

        assert!(spring.step(0.0, true));
        assert!((spring.value - 10.0).abs() < f32::EPSILON);
        assert!(spring.is_settled());
    }

    #[test]
    fn retargeting_keeps_value_and_velocity() {
        let mut spring = SpringScalar::new(0.0);
        spring.set_target(5.0);
        let _ = spring.step(1.0 / 60.0, false);

        let value = spring.value;
        let velocity = spring.velocity;
        spring.set_target(-5.0);

        assert!((spring.value - value).abs() < f32::EPSILON);
        assert!((spring.velocity - velocity).abs() < f32::EPSILON);
    }

    #[test]
    fn set_target_from_rest_keeps_value_and_resets_velocity() {
        let mut spring = SpringScalar::new(0.0);
        spring.set_target(10.0);
        let _ = spring.step(1.0 / 60.0, false);
        let value = spring.value;
        assert!(spring.velocity > 0.0, "spring moving: {}", spring.velocity);

        spring.set_target_from_rest(-5.0);
        assert!((spring.value - value).abs() < f32::EPSILON);
        assert_eq!(spring.velocity, 0.0);
        assert!((spring.target + 5.0).abs() < f32::EPSILON);

        // Resetting the velocity alone stops motion without moving the target.
        spring.set_target(3.0);
        let _ = spring.step(1.0 / 60.0, false);
        spring.reset_velocity();
        assert_eq!(spring.velocity, 0.0);
        assert!((spring.target - 3.0).abs() < f32::EPSILON);

        // A non-finite target is ignored but still stops the motion.
        let _ = spring.step(1.0 / 60.0, false);
        spring.set_target_from_rest(f32::NAN);
        assert!((spring.target - 3.0).abs() < f32::EPSILON);
        assert_eq!(spring.velocity, 0.0);
    }

    #[test]
    fn non_finite_targets_are_ignored() {
        let mut spring = SpringScalar::new(1.0);
        spring.set_target(f32::NAN);

        assert!((spring.target - 1.0).abs() < f32::EPSILON);
        assert!((spring.value - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn analytic_large_step_settles_without_time_loss() {
        // The former Euler step clamped a 1 s delta to 50 ms of motion;
        // the analytic step consumes the whole delta (Flutter's
        // `_SpringSolution` has no step clamp,
        // `physics/spring_simulation.dart:302-396`), so the default
        // spring is already settled after 1 s and pinned to the target.
        let mut spring = SpringScalar::new(0.0).with_params(300.0, 32.0);
        spring.set_target(100.0);

        assert!(spring.step(1.0, false));
        assert!(spring.value.is_finite());
        assert!(spring.is_settled());
        assert!((spring.value - 100.0).abs() < f32::EPSILON);

        for _ in 0..600 {
            let _ = spring.step(1.0 / 60.0, false);
        }
        assert!(spring.is_settled());
        assert!((spring.value - 100.0).abs() < f32::EPSILON);
    }

    #[test]
    fn analytic_step_matches_flutter_solution_values() {
        // Flutter's overdamped scroll-default spring (m=0.5, k=100,
        // c≈15.5563) from 150 towards 100 at rest: x(0.1) ≈ 130.437 and
        // dx(0.2) ≈ -116.21 from the analytic `_OverdampedSolution`
        // (`physics/spring_simulation.dart:329-359`). Two re-anchored
        // 100 ms steps must land on the same one-shot trajectory, since
        // the stepper feeds (value, velocity) back as initial conditions.
        let mut spring = SpringScalar::new(150.0)
            .with_mass(0.5)
            .with_params(100.0, 15.556_349);
        assert!((spring.mass - 0.5).abs() < f32::EPSILON);
        spring.set_target(100.0);

        assert!(spring.step(0.1, false));
        assert!(
            (spring.value - 130.437).abs() < 0.05,
            "x(0.1) = {}",
            spring.value
        );
        assert!(spring.step(0.1, false));
        assert!(
            (spring.velocity + 116.21).abs() < 0.5,
            "dx(0.2) = {}",
            spring.velocity
        );

        // The unit-mass effective constants (k/m, c/m) trace the identical
        // trajectory the pre-mass Cupertino wheel spring used.
        let mut scaled = SpringScalar::new(150.0).with_params(200.0, 31.112_698);
        scaled.set_target(100.0);
        for _ in 0..12 {
            let _ = scaled.step(1.0 / 60.0, false);
        }
        let mut direct = SpringScalar::new(150.0)
            .with_mass(0.5)
            .with_params(100.0, 15.556_349);
        direct.set_target(100.0);
        for _ in 0..12 {
            let _ = direct.step(1.0 / 60.0, false);
        }
        assert!(
            (scaled.value - direct.value).abs() < 1e-3,
            "scaled-k {} vs mass-k {}",
            scaled.value,
            direct.value
        );

        // Invalid masses are ignored, keeping the previous mass.
        let guarded = SpringScalar::new(0.0)
            .with_mass(0.5)
            .with_mass(0.0)
            .with_mass(f32::NAN);
        assert!((guarded.mass - 0.5).abs() < f32::EPSILON);
        assert!((SpringScalar::new(0.0).mass - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn analytic_step_uses_seeded_initial_velocity() {
        // Critically damped (m=1, k=100, c=20) with Flutter's
        // `SpringSimulation` velocity argument
        // (`physics/spring_simulation.dart:219-227`): at the target with
        // velocity 100, x(0.1) = 100 * 0.1 * e^-1 ≈ 3.679.
        let mut spring = SpringScalar::new(0.0)
            .with_params(100.0, 20.0)
            .with_velocity(100.0);
        assert!(spring.step(0.1, false));
        assert!(
            (spring.value - 3.679_5).abs() < 1e-3,
            "x(0.1) = {}",
            spring.value
        );

        // Non-finite seeds are ignored.
        let guarded = SpringScalar::new(0.0).with_velocity(f32::NAN);
        assert_eq!(guarded.velocity, 0.0);
    }

    #[test]
    fn analytic_step_converges_and_guards_inputs() {
        // A large frame delta stays finite and settles exactly like
        // repeated step() calls would (the analytic step needs no
        // subdivision; the deprecated `step_substepped` wrapper took
        // this same single step and ignored its `max_step`).
        let mut spring = SpringScalar::new(0.0).with_params(300.0, 32.0);
        spring.set_target(100.0);
        assert!(spring.step(1.0, false));
        assert!(spring.value.is_finite());
        assert!(spring.value > 0.0 && spring.value <= 100.0);
        for _ in 0..120 {
            let _ = spring.step(1.0 / 60.0, false);
        }
        assert!(spring.is_settled());
        assert!((spring.value - 100.0).abs() < f32::EPSILON);

        // Empty/invalid deltas are no-ops.
        let mut spring = SpringScalar::new(0.0);
        spring.set_target(10.0);
        assert!(!spring.step(0.0, false));
        assert!(!spring.step(-1.0, false));
        assert!(!spring.step(f32::NAN, false));
        assert_eq!(spring.value, 0.0);
        assert!(spring.step(1.0 / 60.0, false));
        assert!(spring.value > 0.0);

        // The existing reduced-motion snap path is untouched.
        let mut spring = SpringScalar::new(0.0);
        spring.set_target(10.0);
        assert!(spring.step(0.0, true));
        assert!((spring.value - 10.0).abs() < f32::EPSILON);
    }

    #[test]
    fn resting_spring_stays_stable_and_reports_no_change() {
        // Exactly at rest on the target (after settle pinning): the
        // rest early-out reports value-stability instead of running
        // the analytic solution every frame.
        let mut spring = SpringScalar::new(0.0).with_params(300.0, 32.0);
        spring.set_target(4.0);
        for _ in 0..240 {
            let _ = spring.step(1.0 / 60.0, false);
        }
        assert!(spring.is_settled());
        assert_eq!(spring.value, 4.0);
        assert_eq!(spring.velocity, 0.0);
        for _ in 0..3 {
            assert!(!spring.step(1.0 / 60.0, false));
            assert_eq!(spring.value, 4.0);
            assert_eq!(spring.velocity, 0.0);
        }
        // A spring constructed at rest is stable from the first step.
        let mut resting = SpringScalar::new(2.5);
        assert!(!resting.step(1.0 / 60.0, false));
        assert_eq!(resting.value, 2.5);
    }

    #[test]
    fn reduced_motion_style_defaults_to_scale() {
        use super::{ReducedMotionStyle, UiMotionConfig};

        // Scale is the default everywhere (WP-1, ANIM-02): Flutter
        // scales durations to 0.05 under reduced motion
        // (`animation/animation_controller.dart:651`); Snap remains an
        // explicit opt-in via `with_reduced_motion_style`.
        assert_eq!(ReducedMotionStyle::default(), ReducedMotionStyle::Scale);
        assert_eq!(
            UiMotionConfig::default().reduced_motion_style,
            ReducedMotionStyle::Scale
        );
        assert_eq!(
            UiMotionConfig::new(true).reduced_motion_style,
            ReducedMotionStyle::Scale
        );
        assert_eq!(
            UiMotionConfig::new(true)
                .with_reduced_motion_style(ReducedMotionStyle::Snap)
                .reduced_motion_style,
            ReducedMotionStyle::Snap
        );
        let mut config = UiMotionConfig::new(false);
        config.set_reduced_motion_style(ReducedMotionStyle::Scale);
        assert_eq!(config.reduced_motion_style, ReducedMotionStyle::Scale);
        assert_eq!(
            UiMotionConfig::new(true)
                .with_reduced_motion_style(ReducedMotionStyle::Scale)
                .reduced_motion_style,
            ReducedMotionStyle::Scale
        );

        // Scale multipliers apply only while reduced motion applies.
        assert!(ReducedMotionStyle::Snap.snaps(true));
        assert!(!ReducedMotionStyle::Snap.snaps(false));
        assert!(!ReducedMotionStyle::Scale.snaps(true));
        assert_eq!(ReducedMotionStyle::Scale.dt_scale(true), 20.0);
        assert_eq!(ReducedMotionStyle::Scale.dt_scale(false), 1.0);
        assert_eq!(ReducedMotionStyle::Snap.dt_scale(true), 1.0);
        assert_eq!(ReducedMotionStyle::Scale.fling_velocity_scale(true), 200.0);
        assert_eq!(ReducedMotionStyle::Scale.fling_velocity_scale(false), 1.0);
    }

    #[test]
    fn spring_simulation_defaults_to_flutter_tolerance() {
        // WP-23-2/ANIM-03: `SpringSimulation` carries
        // `Tolerance.defaultTolerance` (all fields ±0.001,
        // `physics/tolerance.dart:20-23`), not the scroll tolerance
        // (1.0 px / 20.0 px/s at DPR 1) the scroll subclass uses.
        let sim = SpringSimulation::new(SpringDescription::DEFAULT, 0.0, 1.0, 0.0);
        assert_eq!(sim.tolerance, Tolerance::DEFAULT);
        assert!(!sim.snap_to_end);
        // A 0..=1 controller spring is not done at t=0 under the
        // default tolerance (the scroll tolerance would call the
        // still-full 1.0 displacement done almost immediately).
        assert!(!sim.is_done_at(0.0));
        assert!(!sim.is_done_at(0.05));
        assert!(sim.is_done_at(10.0));
    }

    #[test]
    fn spring_simulation_snap_to_end_pins_position_and_velocity() {
        // Flutter `snapToEnd` (default false,
        // `physics/spring_simulation.dart:245-260`): without it the raw
        // analytic values report even when done; with it x pins to the
        // end and dx to 0.
        let near = SpringSimulation::new(SpringDescription::DEFAULT, 0.9995, 1.0, 0.0);
        assert!(near.is_done_at(0.0), "0.0005 away at rest is done at 1e-3");
        assert!((near.position_at(0.0) - 0.9995).abs() < 1e-6);
        let snapped = near.with_snap_to_end(true);
        assert_eq!(snapped.position_at(0.0), 1.0);
        assert_eq!(snapped.velocity_at(0.0), 0.0);

        let drifting = SpringSimulation::new(SpringDescription::DEFAULT, 1.0, 1.0, 0.0005);
        assert!(drifting.is_done_at(0.0));
        assert!((drifting.velocity_at(0.0) - 0.0005).abs() < 1e-9);
        assert_eq!(drifting.with_snap_to_end(true).velocity_at(0.0), 0.0);
    }
}
