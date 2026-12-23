//! State of the animation controller: lifecycle status, reduced-motion
//! behaviour and the `AnimationControllerState` component that drives timed,
//! spring and repeating runs.

use super::super::curve::EasingCurve;
use super::super::driver::Simulation;
use super::super::helpers::sanitize_duration;
use super::super::spring::{ReducedMotionStyle, SpringScalar};
use super::super::timed::{TimedConfig, TimedCurve};
use super::runs::{AnimationSimulation, ControllerSimulation};
use crate::numeric::finite_or;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::event::EntityEvent;
use std::cmp::Ordering;
use std::collections::VecDeque;

/// How a controller behaves while reduced motion is requested.
///
/// Mirrors Flutter's `AnimationBehavior`
/// (`animation/animation_controller.dart:50-78`): instead of a
/// `TickerProvider`-bound controller, this is a plain field on
/// [`AnimationControllerState`] and [`TimedConfig`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnimationBehavior {
    /// Reduced motion applies: timed runs follow the configured
    /// [`ReducedMotionStyle`] — running at `20×` speed in
    /// [`ReducedMotionStyle::Scale`] mode (the default) or snapping
    /// instantly in [`ReducedMotionStyle::Snap`] mode.
    #[default]
    Normal,
    /// Reduced motion is ignored; the animation runs unchanged.
    ///
    /// Flutter's default for repeating animations, so they cannot flash
    /// rapidly when animations are disabled
    /// (`animation/animation_controller.dart:64-72`).
    Preserve,
}

impl AnimationBehavior {
    /// Returns `true` when animation may proceed at `reduced_motion`:
    /// with reduced motion off always, with it on only for
    /// [`Self::Preserve`] (Flutter's `_enableAnimations`,
    /// `animation/animation_controller.dart:75-78`).
    #[must_use]
    pub const fn animations_enabled(self, reduced_motion: bool) -> bool {
        match self {
            Self::Normal => !reduced_motion,
            Self::Preserve => true,
        }
    }
}

/// Lifecycle status of an [`AnimationControllerState`].
///
/// Mirrors Flutter's `AnimationStatus`
/// (`animation/animation.dart:22-58`). Observers subscribe to status
/// transitions through the [`AnimationStatusChanged`] entity event
/// instead of Flutter's status-listener list.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnimationStatus {
    /// Stopped at the lower bound.
    #[default]
    Dismissed,
    /// Running towards the upper bound (or an `animate_to` target).
    Forward,
    /// Running towards the lower bound (or an `animate_back` target).
    Reverse,
    /// Stopped at the upper bound.
    Completed,
}

impl AnimationStatus {
    /// Returns `true` when stopped at the lower bound.
    #[must_use]
    pub const fn is_dismissed(self) -> bool {
        matches!(self, Self::Dismissed)
    }

    /// Returns `true` when stopped at the upper bound.
    #[must_use]
    pub const fn is_completed(self) -> bool {
        matches!(self, Self::Completed)
    }

    /// Returns `true` when running in either direction.
    #[must_use]
    pub const fn is_animating(self) -> bool {
        matches!(self, Self::Forward | Self::Reverse)
    }

    /// Returns `true` when aimed at completion
    /// (`forward` or `completed`; Flutter's `isForwardOrCompleted`,
    /// `animation/animation.dart:50-58`).
    #[must_use]
    pub const fn is_forward_or_completed(self) -> bool {
        matches!(self, Self::Forward | Self::Completed)
    }
}

/// Emitted on a controller entity whenever its [`AnimationStatus`]
/// changes (the ECS equivalent of Flutter's status listeners,
/// `animation/animation_controller.dart:925-934`).
///
/// Events are flushed by the controller step system in transition order:
/// every transition is queued when it happens (WP-2, ANIM-07), so a run that
/// starts and finishes between two steps reports `forward` and then
/// `completed` instead of one coalesced net change.
///
/// A transition performed while [`AnimationControllerState::muted`] is
/// deferred until the controller is unmuted and stepped again, but stays
/// queued in order while muted.
///
/// Value changes carry no dedicated per-tick event (Flutter notifies value
/// listeners every tick); hosts observe them through Bevy's
/// `Changed<AnimationControllerState>` filter instead, and [`Self::status`]
/// carries the lifecycle edge.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AnimationStatusChanged {
    /// The entity carrying the controller.
    pub entity: Entity,
    /// The status before the transition.
    pub previous_status: AnimationStatus,
    /// The status after the transition.
    pub status: AnimationStatus,
}

/// Mass of Flutter's default fling spring
/// (`SpringDescription.withDampingRatio(mass: 1.0, stiffness: 500.0)`,
/// `animation/animation_controller.dart:40-44`).
pub const FLING_SPRING_MASS: f32 = 1.0;

/// Stiffness of Flutter's default fling spring
/// (`animation/animation_controller.dart:40-44`).
pub const FLING_SPRING_STIFFNESS: f32 = 500.0;

/// Distance tolerance of Flutter's fling spring
/// (`Tolerance(distance: 0.01, velocity: infinity)`,
/// `animation/animation_controller.dart:45`): the spring target sits
/// this far past the bound it flies towards.
pub const FLING_TOLERANCE_DISTANCE: f32 = 0.01;

/// Internal run direction, kept separate from [`AnimationStatus`] so a
/// stopped controller remembers which way it was last heading
/// (Flutter's `_AnimationDirection`,
/// `animation/animation_controller.dart:451`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum AnimationDirection {
    /// Heading towards the upper bound.
    #[default]
    Forward,
    /// Heading towards the lower bound.
    Reverse,
}

impl AnimationDirection {
    /// Maps the internal direction onto the matching running
    /// [`AnimationStatus`].
    pub(super) const fn to_status(self) -> AnimationStatus {
        match self {
            Self::Forward => AnimationStatus::Forward,
            Self::Reverse => AnimationStatus::Reverse,
        }
    }
}

/// ECS-lite `AnimationController` component.
///
/// Bounds, durations, direction, status and muting as one component
/// stepped by `UiFoundationPlugin`, instead of Flutter's
/// `TickerProvider`-driven controller
/// (`animation/animation_controller.dart:230-298`).
///
/// The rendered output is [`Self::value`], bound-clamped like Flutter's
/// clamped `_value` in `_tick` (`animation/animation_controller.dart:939`)
/// and curve-eased only for runs started with an explicit curve (see
/// [`Self::curve`]). Hosts read it from their own systems or observe
/// [`AnimationStatusChanged`] for status transitions and Bevy's
/// `Changed<AnimationControllerState>` for value changes.
///
/// There is no ticker: elapsed time accrues only while the step system
/// advances the component. [`Self::muted`] freezes the visible value and
/// defers events while the simulation clock keeps running (the accrued delta
/// is applied in one step on unmute) — the ECS reading of Flutter's muted
/// ticker (`scheduler/ticker.dart`).
///
/// Curve ownership (WP-2, ANIM-03): Flutter's controller carries no curve
/// field (`animation/animation_controller.dart:585,645-666`); curves come
/// from a `CurvedAnimation` wrapper or a per-call `curve:` argument (default
/// linear).
///
/// The canonical paths here are therefore
/// [`Self::animate_to_with`]/[`Self::animate_back_with`] (explicit per-call
/// curve) and the [`crate::motion::CurvedAnimation`] binding over a linear
/// controller value.
///
/// [`Self::curve`]/[`Self::reverse_curve`] remain only as a deprecated
/// fallback read by [`Self::forward`]/[`Self::reverse`] (which have no
/// per-call curve in Flutter either) for existing callers;
/// [`Self::animate_to`]/[`Self::animate_back`] always run linear, exactly
/// like Flutter's defaults.
///
/// Proportional retargeting follows Flutter's `_animateToInternal`
/// (`animation/animation_controller.dart:660-670`): the run duration is the
/// direction's full duration scaled by
/// `|target - value| / (upper_bound - lower_bound)` (fraction `1.0` for an
/// infinite range), computed from the *unclamped* target, so interrupting or
/// reversing a run arrives at the same speed instead of restarting the full
/// duration.
///
/// The target itself is clamped only per tick (`:939`), so `animate_to(2.0)`
/// on `0.0..=1.0` keeps its beyond-bound target for the full (doubled)
/// duration while the reported value pins at the bound.
///
/// Unbounded controllers ([`Self::unbounded`]) have no finite forward/reverse
/// target: `forward`/`reverse`/`repeat`/`fling` are no-ops there, drive them
/// with `animate_to`/`animate_back`.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct AnimationControllerState {
    /// Smallest value the controller reports (Flutter's `lowerBound`).
    pub lower_bound: f32,
    /// Largest value the controller reports (Flutter's `upperBound`).
    pub upper_bound: f32,
    /// Full forward duration in seconds.
    pub duration_secs: f32,
    /// Full reverse duration in seconds; `None` falls back to
    /// [`Self::duration_secs`] (Flutter's `reverseDuration`).
    pub reverse_duration_secs: Option<f32>,
    /// Easing applied to forward runs started via [`Self::forward`]
    /// (and reverse runs without a reverse curve via [`Self::reverse`]).
    ///
    /// Deprecated fallback (WP-2, ANIM-03): Flutter controllers have
    /// no curve field. New code uses a per-call curve
    /// ([`Self::animate_to_with`]) or a
    /// [`crate::motion::CurvedAnimation`] binding; this field is only
    /// still read by `forward`/`reverse` for existing callers.
    #[deprecated(
        note = "Flutter's AnimationController carries no curve; use the per-call curve of animate_to_with/animate_back_with or a CurvedAnimation binding (this field remains the forward()/reverse() fallback for now)"
    )]
    pub curve: EasingCurve,
    /// Easing applied to reverse runs; `None` reuses [`Self::curve`]
    /// (Flutter's `CurvedAnimation.reverseCurve`,
    /// `animation/animations.dart:383-464`).
    ///
    /// Deprecated fallback, like [`Self::curve`]: only still read by
    /// [`Self::reverse`] for existing callers.
    #[deprecated(
        note = "Flutter's AnimationController carries no reverse curve; use the per-call curve of animate_back_with or a CurvedAnimation binding (this field remains the reverse() fallback for now)"
    )]
    pub reverse_curve: Option<EasingCurve>,
    /// Reduced-motion behaviour of this controller.
    pub behavior: AnimationBehavior,
    /// Mutes the controller: stepping accrues elapsed time but
    /// writes no value and emits no status event until unmuted.
    pub muted: bool,
    /// Current rendered (bound-clamped) value.
    pub(super) value: f32,
    /// Current lifecycle status.
    pub(super) status: AnimationStatus,
    /// Last run direction (kept while stopped).
    pub(super) direction: AnimationDirection,
    /// Active simulation, if any.
    pub(super) simulation: Option<ControllerSimulation>,
    /// Ordered status transitions not yet reported through
    /// [`AnimationStatusChanged`] (WP-2, ANIM-07).
    pub(super) pending_status_changes: VecDeque<(AnimationStatus, AnimationStatus)>,
    /// Set when a spring run (fling or external spring simulation)
    /// settled; drained by the step system as
    /// `AnimatedPrimitiveCompleted`.
    pub(super) pending_primitive_completed: bool,
    /// Elapsed seconds accrued while muted, applied on unmute.
    pub(super) muted_elapsed_secs: f32,
    /// Elapsed seconds of the active simulation (Flutter's
    /// `lastElapsedDuration`).
    pub(super) last_elapsed_secs: Option<f32>,
    /// Value rate of the most recent step, in units per second.
    pub(super) last_velocity: f32,
}

impl AnimationControllerState {
    /// Creates a controller bounded to `0.0..=1.0`, dismissed at
    /// `0.0`, with the given full duration in seconds.
    #[must_use]
    pub fn new(duration_secs: f32) -> Self {
        Self::with_bounds_inner(0.0, 1.0, 0.0, duration_secs, AnimationBehavior::Normal)
    }

    /// Creates an unbounded controller (Flutter's
    /// `AnimationController.unbounded`,
    /// `animation/animation_controller.dart:287-298`): bounds are
    /// infinite, the initial status follows the default forward
    /// direction, and the behaviour defaults to
    /// [`AnimationBehavior::Preserve`] as in Flutter.
    #[must_use]
    pub fn unbounded(duration_secs: f32) -> Self {
        Self::with_bounds_inner(
            f32::NEG_INFINITY,
            f32::INFINITY,
            0.0,
            duration_secs,
            AnimationBehavior::Preserve,
        )
    }

    /// Builds a controller from a [`TimedConfig`], carrying its
    /// duration, reverse duration and behaviour over. The config's
    /// `curve`/`reverse_curve` land in the deprecated fallback fields
    /// (WP-2, ANIM-03), so `forward()`/`reverse()` keep honouring them
    /// until those fields go away; per-call runs
    /// ([`Self::animate_to_with`]) ignore them.
    #[must_use]
    #[allow(
        deprecated,
        reason = "TimedConfig curves bridge into the deprecated fallback fields so forward()/reverse() keep their configured curves"
    )]
    pub fn from_timed_config(config: TimedConfig) -> Self {
        let mut controller = Self::new(config.duration_secs);
        controller.reverse_duration_secs = config.reverse_duration_secs;
        controller.curve = config.curve;
        controller.reverse_curve = config.reverse_curve;
        controller.behavior = config.behavior;
        controller
    }

    #[allow(
        deprecated,
        reason = "the constructor initializes the deprecated fallback curve fields to linear/none"
    )]
    /// Shared constructor behind [`Self::new`] and [`Self::unbounded`]: clamps
    /// the initial value into the bounds and derives the starting status from
    /// it.
    fn with_bounds_inner(
        lower_bound: f32,
        upper_bound: f32,
        initial: f32,
        duration_secs: f32,
        behavior: AnimationBehavior,
    ) -> Self {
        let value = clamp_bounded(finite_or(initial, 0.0), lower_bound, upper_bound);
        let direction = AnimationDirection::Forward;
        let status = status_for_value(value, lower_bound, upper_bound, direction);
        Self {
            lower_bound,
            upper_bound,
            duration_secs: sanitize_duration(duration_secs),
            reverse_duration_secs: None,
            curve: EasingCurve::Linear,
            reverse_curve: None,
            behavior,
            muted: false,
            value,
            status,
            direction,
            simulation: None,
            pending_status_changes: VecDeque::new(),
            pending_primitive_completed: false,
            muted_elapsed_secs: 0.0,
            last_elapsed_secs: None,
            last_velocity: 0.0,
        }
    }

    /// Overrides the bounds, clamping the current value into them.
    ///
    /// Non-finite bounds are kept (they model an unbounded side);
    /// `NaN` falls back to `0.0`/`1.0`, and an upper bound below the
    /// lower bound is raised to the lower bound.
    #[must_use]
    pub fn with_bounds(mut self, lower_bound: f32, upper_bound: f32) -> Self {
        let lower = if lower_bound.is_nan() {
            0.0
        } else {
            lower_bound
        };
        let upper = if upper_bound.is_nan() {
            1.0
        } else {
            upper_bound
        };
        self.lower_bound = lower;
        self.upper_bound = if upper < lower { lower } else { upper };
        self.value = clamp_bounded(self.value, self.lower_bound, self.upper_bound);
        self.status = status_for_value(
            self.value,
            self.lower_bound,
            self.upper_bound,
            self.direction,
        );
        self.pending_status_changes.clear();
        self
    }

    /// Overrides the initial value (clamped to the bounds).
    #[must_use]
    pub fn with_value(mut self, value: f32) -> Self {
        self.value = clamp_bounded(finite_or(value, 0.0), self.lower_bound, self.upper_bound);
        self.status = status_for_value(
            self.value,
            self.lower_bound,
            self.upper_bound,
            self.direction,
        );
        self.pending_status_changes.clear();
        self
    }

    /// Overrides the full forward duration in seconds.
    #[must_use]
    pub const fn with_duration(mut self, duration_secs: f32) -> Self {
        self.duration_secs = sanitize_duration(duration_secs);
        self
    }

    /// Overrides the full reverse duration in seconds.
    #[must_use]
    pub const fn with_reverse_duration_secs(mut self, duration_secs: f32) -> Self {
        self.reverse_duration_secs = Some(sanitize_duration(duration_secs));
        self
    }

    /// Overrides the forward easing curve.
    ///
    /// Deprecated (WP-2, ANIM-03): Flutter's controller has no curve
    /// field — the curve belongs to the per-call run
    /// ([`Self::animate_to_with`]) or a
    /// [`crate::motion::CurvedAnimation`] wrapper. Setting this field
    /// now only feeds the deprecated [`Self::curve`] fallback that
    /// [`Self::forward`] still reads for existing callers.
    #[must_use]
    #[deprecated(
        note = "use the per-call curve of animate_to_with or a CurvedAnimation binding; this setter only feeds the forward() fallback field"
    )]
    #[allow(
        deprecated,
        reason = "this deprecated setter is the documented write path into the deprecated fallback field"
    )]
    pub const fn with_curve(mut self, curve: EasingCurve) -> Self {
        self.curve = curve;
        self
    }

    /// Overrides the reverse easing curve.
    ///
    /// Deprecated (WP-2, ANIM-03), like [`Self::with_curve`]: only
    /// still read by [`Self::reverse`] as the fallback reverse curve.
    #[must_use]
    #[deprecated(
        note = "use the per-call curve of animate_back_with or a CurvedAnimation binding; this setter only feeds the reverse() fallback field"
    )]
    #[allow(
        deprecated,
        reason = "this deprecated setter is the documented write path into the deprecated fallback field"
    )]
    pub const fn with_reverse_curve(mut self, curve: EasingCurve) -> Self {
        self.reverse_curve = Some(curve);
        self
    }

    /// Overrides the reduced-motion behaviour.
    #[must_use]
    pub const fn with_behavior(mut self, behavior: AnimationBehavior) -> Self {
        self.behavior = behavior;
        self
    }

    /// Overrides the muted flag.
    #[must_use]
    pub const fn with_muted(mut self, muted: bool) -> Self {
        self.muted = muted;
        self
    }

    /// Current rendered value: bound-clamped, and curve-eased for
    /// runs started with an explicit curve.
    #[must_use]
    pub const fn value(&self) -> f32 {
        self.value
    }

    /// Current lifecycle status.
    #[must_use]
    pub const fn status(&self) -> AnimationStatus {
        self.status
    }

    /// Returns `true` while a simulation is running (including while
    /// muted, where the clock keeps accruing).
    #[must_use]
    pub const fn is_animating(&self) -> bool {
        self.simulation.is_some()
    }

    /// Elapsed seconds of the active simulation, or `None` when idle
    /// (Flutter's `lastElapsedDuration`).
    #[must_use]
    pub const fn last_elapsed_secs(&self) -> Option<f32> {
        self.last_elapsed_secs
    }

    /// Rate of change of the most recent step in units per second;
    /// `0.0` when idle (Flutter's `velocity`).
    #[must_use]
    pub const fn velocity(&self) -> f32 {
        if self.simulation.is_none() {
            0.0
        } else {
            self.last_velocity
        }
    }

    /// Records a status transition in the ordered pending queue
    /// (WP-2, ANIM-07) without emitting it; the step system flushes
    /// the queue as [`AnimationStatusChanged`] events.
    pub(super) fn set_status(&mut self, next: AnimationStatus) {
        if next != self.status {
            self.pending_status_changes.push_back((self.status, next));
            self.status = next;
        }
    }

    /// Sets the value directly, stopping any running simulation
    /// (Flutter's `value` setter,
    /// `animation/animation_controller.dart:388-398`).
    ///
    /// The value is clamped to the bounds; `NaN` is ignored. No
    /// value-change event is emitted (hosts observe the mutation
    /// through `Changed<AnimationControllerState>`); a status change
    /// caused by the new value is queued and reported by the next
    /// step, exactly like Flutter's `_checkStatusChanged` after the
    /// setter (`:385`).
    pub fn set_value(&mut self, new_value: f32) {
        if new_value.is_nan() {
            return;
        }
        self.stop();
        self.value = clamp_bounded(new_value, self.lower_bound, self.upper_bound);
        let status = status_for_value(
            self.value,
            self.lower_bound,
            self.upper_bound,
            self.direction,
        );
        self.set_status(status);
    }

    /// Stops the animation at the lower bound (or `0.0` for an
    /// unbounded controller), equivalent to setting the value to
    /// [`Self::lower_bound`] (Flutter's `reset`,
    /// `animation/animation_controller.dart:400-402`).
    pub fn reset(&mut self) {
        let target = finite_or(self.lower_bound, 0.0);
        self.set_value(target);
    }

    /// Stops the running simulation without changing value or status
    /// (Flutter's `stop`, `animation/animation_controller.dart:886-896`).
    pub const fn stop(&mut self) {
        self.simulation = None;
        self.last_elapsed_secs = None;
        self.last_velocity = 0.0;
        self.muted_elapsed_secs = 0.0;
    }

    /// Runs towards the upper bound over the proportional share of
    /// [`Self::duration_secs`] (Flutter's `forward`,
    /// `animation/animation_controller.dart:470-491`).
    ///
    /// The run eases with the deprecated [`Self::curve`] fallback
    /// field (WP-2, ANIM-03): Flutter's `forward` itself is linear
    /// and curving lives in `CurvedAnimation`, so new code should
    /// drive a linear controller through a
    /// [`crate::motion::CurvedAnimation`] binding or call
    /// [`Self::animate_to_with`] with an explicit curve.
    ///
    /// No-op for an unbounded upper bound.
    #[allow(
        deprecated,
        reason = "forward() is the documented remaining reader of the deprecated curve fallback field"
    )]
    pub fn forward(&mut self) {
        if self.upper_bound.is_finite() {
            let curve = self.curve;
            self.animate_internal(
                self.upper_bound,
                self.duration_secs,
                curve,
                AnimationDirection::Forward,
            );
        }
    }

    /// Sets the value to `from` (stopping any run), then forwards.
    pub fn forward_from(&mut self, from: f32) {
        self.set_value(from);
        self.forward();
    }

    /// Runs towards the lower bound over the proportional share of
    /// the reverse duration (Flutter's `reverse`,
    /// `animation/animation_controller.dart:502-527`).
    ///
    /// Like [`Self::forward`], the run eases with the deprecated
    /// [`Self::reverse_curve`] fallback field; prefer
    /// [`Self::animate_back_with`] or a
    /// [`crate::motion::CurvedAnimation`] binding.
    ///
    /// No-op for an unbounded lower bound.
    #[allow(
        deprecated,
        reason = "reverse() is the documented remaining reader of the deprecated reverse-curve fallback field"
    )]
    pub fn reverse(&mut self) {
        if self.lower_bound.is_finite() {
            let duration = self.reverse_duration();
            let curve = self.active_curve(AnimationDirection::Reverse);
            self.animate_internal(
                self.lower_bound,
                duration,
                curve,
                AnimationDirection::Reverse,
            );
        }
    }

    /// Sets the value to `from` (stopping any run), then reverses.
    pub fn reverse_from(&mut self, from: f32) {
        self.set_value(from);
        self.reverse();
    }

    /// Reverses when aimed at completion, forwards otherwise
    /// (Flutter's `toggle`, `animation/animation_controller.dart:532-569`).
    pub fn toggle(&mut self) {
        if self.status.is_forward_or_completed() {
            self.reverse();
        } else {
            self.forward();
        }
    }

    /// Drives the value to `target` in the forward direction over
    /// the proportional share of [`Self::duration_secs`] (Flutter's
    /// `animateTo`, `animation/animation_controller.dart:585-604`).
    ///
    /// Without an explicit curve the run is **linear** (Flutter's
    /// `curve = Curves.linear` default, `:585`; WP-2, ANIM-03) — it does not
    /// read the deprecated [`Self::curve`] fallback field. Use
    /// [`Self::animate_to_with`] for a curved run.
    ///
    /// The target is not clamped up front: the proportional duration and the
    /// interpolation use the raw target and only the reported value is
    /// clamped to the bounds per tick (`:660-670,939`).
    pub fn animate_to(&mut self, target: f32) {
        self.animate_internal(
            target,
            self.duration_secs,
            EasingCurve::Linear,
            AnimationDirection::Forward,
        );
    }

    /// Drives the value to `target` in the reverse direction over
    /// the proportional share of the reverse duration (Flutter's
    /// `animateBack`, `animation/animation_controller.dart:621-640`),
    /// linear unless [`Self::animate_back_with`] gives a curve
    /// (WP-2, ANIM-03). The target is not pre-clamped, as in
    /// [`Self::animate_to`].
    pub fn animate_back(&mut self, target: f32) {
        let duration = self.reverse_duration();
        self.animate_internal(
            target,
            duration,
            EasingCurve::Linear,
            AnimationDirection::Reverse,
        );
    }

    /// [`Self::animate_to`] with an explicit duration and curve
    /// (Flutter's `animateTo(duration:, curve:)`,
    /// `animation/animation_controller.dart:585-604`).
    ///
    /// This is the canonical curved path (WP-2, ANIM-03): an explicit
    /// duration is the total run duration, not scaled by the remaining bounds
    /// fraction (Flutter's `_animateToInternal` takes a provided `duration` as
    /// the simulation duration verbatim,
    /// `animation/animation_controller.dart:642-670`).
    ///
    /// A run to the current value still completes immediately.
    pub fn animate_to_with(&mut self, target: f32, duration_secs: f32, curve: EasingCurve) {
        self.animate_explicit(target, duration_secs, curve, AnimationDirection::Forward);
    }

    /// [`Self::animate_back`] with an explicit duration and curve
    /// (Flutter's `animateBack(duration:, curve:)`,
    /// `animation/animation_controller.dart:621-640`); the duration
    /// is the total run duration, as in [`Self::animate_to_with`].
    pub fn animate_back_with(&mut self, target: f32, duration_secs: f32, curve: EasingCurve) {
        self.animate_explicit(target, duration_secs, curve, AnimationDirection::Reverse);
    }

    /// Drives the controller with an external physics
    /// [`AnimationSimulation`] (Flutter's `animateWith`,
    /// `animation/animation_controller.dart:821-830`): the
    /// simulation's own trajectories (`FrictionSimulation`, gravity,
    /// spring, clamped/bounded compositions) now drive the controller
    /// on the existing step system instead of only the scroll layer.
    ///
    /// The status is pinned to `forward` for the whole run (`:813-819`) and
    /// switches to `completed` when the simulation reports done, whatever
    /// direction the trajectory travels; the reported value is the simulation
    /// position clamped to the bounds per tick (`:802,939`), starting at the
    /// clamped simulation start position (`:860`).
    ///
    /// Reduced motion does not rescale the caller's simulation — its timebase
    /// is the caller's, like a [`Self::repeat`] period (WP-2, ANIM-05). A
    /// spring simulation that settles also reports
    /// `AnimatedPrimitiveCompleted` through the step system.
    pub fn animate_with(&mut self, simulation: AnimationSimulation) {
        self.start_external(simulation, AnimationDirection::Forward);
    }

    /// [`AnimationControllerState::animate_with`] with the status
    /// pinned to `reverse` instead (Flutter's `animateBackWith`,
    /// `animation/animation_controller.dart:845-854`): the run ends
    /// `dismissed`.
    ///
    /// Named `..._simulation` because [`Self::animate_back_with`] is
    /// already the timed per-call-curve method (Flutter's
    /// `animateBack(duration:, curve:)`, `:621-640`); Rust has no
    /// overloads.
    pub fn animate_back_with_simulation(&mut self, simulation: AnimationSimulation) {
        self.start_external(simulation, AnimationDirection::Reverse);
    }

    /// Repeats between the bounds with the given period
    /// (Flutter's `repeat`,
    /// `animation/animation_controller.dart:714-742`).
    ///
    /// The sweep starts mid-period at the current value (Flutter's
    /// `_initialT`). With `reverse`, sweeps alternate direction and the
    /// status follows the leg (see [`Self::status`]).
    ///
    /// `count` iterations terminate the repeat on the final leg's end bound.
    /// That is a deliberate deviation from Flutter's `_RepeatingSimulation`
    /// (`animation/animation_controller.dart:998-1054`), whose value wraps at
    /// the exact exit tick, so a stepped finish would freeze wherever the tick
    /// overshoots.
    ///
    /// This stepper lands on the leg end instead, with the coherent
    /// `dismissed`/`completed` status for that bound (pinned by the
    /// controller integration tests).
    ///
    /// A zero count or non-positive period is ignored, as is a repeat on
    /// infinite bounds (give `animate_to` those instead).
    ///
    /// Reduced motion never rescales or snaps a repeat (WP-2, ANIM-05):
    /// `_RepeatingSimulation` carries no `0.05` scale
    /// (`animation/animation_controller.dart:998-1054`), so the period runs
    /// unchanged in both reduced-motion styles and an endless repeat cannot
    /// finish early.
    pub fn repeat(&mut self, period_secs: f32, count: Option<u32>, reverse: bool) {
        let period_secs = sanitize_duration(period_secs);
        if period_secs <= 0.0 || count == Some(0) {
            return;
        }
        let (min, max) = (self.lower_bound, self.upper_bound);
        if !min.is_finite() || !max.is_finite() || max < min {
            return;
        }
        let current = clamp_bounded(self.value, min, max);
        let initial_t_secs = if (max - min).abs() <= f32::EPSILON {
            0.0
        } else {
            ((current - min) / (max - min)) * period_secs
        };
        self.value = current;
        self.direction = AnimationDirection::Forward;
        self.set_status(AnimationStatus::Forward);
        self.muted_elapsed_secs = 0.0;
        self.last_elapsed_secs = Some(0.0);
        self.last_velocity = 0.0;
        self.simulation = Some(ControllerSimulation::Repeat {
            min,
            max,
            period_secs,
            reverse,
            count,
            initial_t_secs,
            elapsed_secs: 0.0,
        });
    }

    /// Flies towards the bound in the direction of `velocity` on
    /// Flutter's default fling spring (mass `1.0`, stiffness `500.0`,
    /// critically damped; `animation/animation_controller.dart:773-797`)
    /// and lands on that bound with status `completed`/`dismissed`.
    ///
    /// Under reduced motion ([`ReducedMotionStyle::Scale`] with
    /// [`AnimationBehavior::Normal`]) the first step multiplies the seeded
    /// velocity by `200` before advancing (WP-2, ANIM-06).
    ///
    /// Flutter scales the velocity when animations are disabled (`:784-786`),
    /// and the ECS step system is where the `UiMotionConfig` reduced-motion
    /// state is visible, so the boost no longer needs the deprecated
    /// [`Self::fling_styled`] side channel.
    ///
    /// No-op for a non-finite velocity or an infinite bound in the
    /// flight direction.
    pub fn fling(&mut self, velocity: f32) {
        let damping = 2.0 * (FLING_SPRING_STIFFNESS * FLING_SPRING_MASS).sqrt();
        self.start_fling(
            velocity,
            FLING_SPRING_MASS,
            FLING_SPRING_STIFFNESS,
            damping,
            true,
        );
    }

    /// Legacy [`Self::fling`] that pre-scales `velocity` by `200`
    /// under reduced motion at call time (Flutter scales the fling
    /// velocity when animations are disabled,
    /// `animation/animation_controller.dart:773-797`).
    ///
    /// Deprecated (WP-2, ANIM-06): plain [`Self::fling`] now applies
    /// the same `200×` boost inside the step path from
    /// `UiMotionConfig`, so hosts no longer thread the reduced-motion
    /// style through every fling call site.
    #[deprecated(
        note = "fling() applies the reduced-motion velocity boost at step time from UiMotionConfig; fling_styled is retained only as the call-time-scaled legacy path"
    )]
    pub fn fling_styled(&mut self, velocity: f32, reduced_motion: bool, style: ReducedMotionStyle) {
        let applies = !self.behavior.animations_enabled(reduced_motion);
        let scaled_velocity = velocity * style.fling_velocity_scale(applies);
        let damping = 2.0 * (FLING_SPRING_STIFFNESS * FLING_SPRING_MASS).sqrt();
        self.start_fling(
            scaled_velocity,
            FLING_SPRING_MASS,
            FLING_SPRING_STIFFNESS,
            damping,
            false,
        );
    }

    /// [`Self::fling`] with an explicit spring (Flutter's
    /// `fling(springDescription:)`,
    /// `animation/animation_controller.dart:773-797`).
    ///
    /// Flutter asserts the spring is not underdamped (an oscillating spring
    /// cannot fling, `:788-794`); here an underdamped `damping` trips the same
    /// assertion in debug builds (`debug_assert!`, WP-2) and is raised to the
    /// critically-damped value in release builds instead of being rejected, so
    /// a shipped fling still lands monotonically.
    ///
    /// Use [`Self::animate_with`] with an explicit spring simulation when an
    /// underdamped flight is intentional.
    pub fn fling_with_spring(&mut self, velocity: f32, mass: f32, stiffness: f32, damping: f32) {
        self.start_fling(velocity, mass, stiffness, damping, true);
    }

    /// Starts a spring fling towards the bound in the velocity's direction,
    /// raising underdamped springs to critical damping in release builds.
    fn start_fling(
        &mut self,
        velocity: f32,
        mass: f32,
        stiffness: f32,
        damping: f32,
        velocity_boost_pending: bool,
    ) {
        if !velocity.is_finite() {
            return;
        }
        self.direction = if velocity < 0.0 {
            AnimationDirection::Reverse
        } else {
            AnimationDirection::Forward
        };
        let bound = match self.direction {
            AnimationDirection::Forward => self.upper_bound,
            AnimationDirection::Reverse => self.lower_bound,
        };
        if !bound.is_finite() {
            return;
        }
        let target = match self.direction {
            AnimationDirection::Forward => bound + FLING_TOLERANCE_DISTANCE,
            AnimationDirection::Reverse => bound - FLING_TOLERANCE_DISTANCE,
        };
        let mut spring = SpringScalar::new(self.value)
            .with_mass(mass)
            .with_params(stiffness, damping)
            .with_velocity(velocity);
        // Flutter asserts against underdamped fling springs
        // (`animation/animation_controller.dart:788-794`); the
        // release fallback raises to critical damping (the builders
        // above keep the previous finite values for invalid inputs,
        // so these fields are the effective spring).
        let critical_damping = 2.0 * (spring.stiffness * spring.mass).sqrt();
        debug_assert!(
            !spring.damping.is_finite() || spring.damping >= critical_damping * (1.0 - 1e-6),
            "underdamped fling spring (damping {} < critical {}): an oscillating spring cannot fling; \
             use animate_with with an explicit spring simulation if underdamped flight is intentional",
            spring.damping,
            critical_damping
        );
        if spring.damping.is_finite() && spring.damping < critical_damping {
            spring.damping = critical_damping;
        }
        spring.set_target(target);
        let status = self.direction.to_status();
        self.set_status(status);
        self.muted_elapsed_secs = 0.0;
        self.last_elapsed_secs = Some(0.0);
        self.last_velocity = 0.0;
        self.simulation = Some(ControllerSimulation::Fling {
            spring,
            elapsed_secs: 0.0,
            velocity_boost_pending,
        });
    }

    /// Re-anchors a running timed simulation onto the current value
    /// and curve/duration fields, preserving its target and its
    /// remaining end time.
    ///
    /// There is no ticker to swap in the ECS model (Flutter's
    /// `resync(TickerProvider)`,
    /// `animation/animation_controller.dart:338-342`): repeat, fling and
    /// external simulations are already anchored to their absolute simulation
    /// state, so only timed runs observe changed `duration_secs`/curve fields
    /// here; idle controllers are unaffected.
    ///
    /// The re-anchored run keeps easing with the deprecated curve fallback
    /// fields, like [`Self::forward`]/[`Self::reverse`].
    #[allow(
        deprecated,
        reason = "resync re-anchors timed runs onto the still-supported fallback curve fields"
    )]
    pub fn resync(&mut self) {
        let Some(ControllerSimulation::Timed(curve)) = self.simulation else {
            return;
        };
        if curve.completed {
            return;
        }
        let current = self.value;
        let remaining = curve.duration_secs * (1.0 - curve.progress());
        let active = self.active_curve(self.direction);
        self.simulation = Some(ControllerSimulation::Timed(TimedCurve::new(
            current, curve.to, remaining, active,
        )));
    }

    /// Reverse duration in seconds, falling back to the forward duration.
    const fn reverse_duration(&self) -> f32 {
        match self.reverse_duration_secs {
            Some(duration) => duration,
            None => self.duration_secs,
        }
    }

    #[allow(
        deprecated,
        reason = "the fallback reader for the deprecated curve fields (forward/reverse/resync only)"
    )]
    /// Curve used by the legacy `forward`/`reverse`/`resync` paths for
    /// `direction`, honouring the deprecated fallback fields.
    const fn active_curve(&self, direction: AnimationDirection) -> EasingCurve {
        match direction {
            AnimationDirection::Forward => self.curve,
            AnimationDirection::Reverse => match self.reverse_curve {
                Some(curve) => curve,
                None => self.curve,
            },
        }
    }

    /// Starts a timed run whose duration is `full_duration_secs` scaled by the
    /// fraction of the bound range still to travel.
    fn animate_internal(
        &mut self,
        target: f32,
        full_duration_secs: f32,
        curve: EasingCurve,
        direction: AnimationDirection,
    ) {
        if !target.is_finite() {
            return;
        }
        // No up-front clamp (WP-2, ANIM-03): Flutter derives the
        // duration from the raw target and clamps only the reported
        // value per tick (`animation/animation_controller.dart:660-670,939`).
        let current = self.value;
        let full = sanitize_duration(full_duration_secs);
        let range = self.upper_bound - self.lower_bound;
        let fraction = if range.is_finite() && range > f32::EPSILON {
            (target - current).abs() / range
        } else {
            1.0
        };
        self.start_timed(target, full * fraction, curve, direction);
    }

    /// Starts a timed run of exactly `duration_secs` (Flutter's
    /// explicit-`duration` path in `_animateToInternal`,
    /// `animation/animation_controller.dart:666-670`): no
    /// proportional scaling, and no up-front target clamp either —
    /// the raw target rides the interpolation and only the reported
    /// value is clamped per tick.
    fn animate_explicit(
        &mut self,
        target: f32,
        duration_secs: f32,
        curve: EasingCurve,
        direction: AnimationDirection,
    ) {
        if !target.is_finite() {
            return;
        }
        self.start_timed(target, sanitize_duration(duration_secs), curve, direction);
    }

    /// Starts an external-simulation run (Flutter's `_startSimulation`,
    /// `animation/animation_controller.dart:856-867`): the value jumps
    /// to the clamped simulation start and the status pins to the
    /// run direction. A non-finite start position leaves the
    /// controller untouched.
    fn start_external(&mut self, simulation: AnimationSimulation, direction: AnimationDirection) {
        let initial = simulation.position_at(0.0);
        if !initial.is_finite() {
            return;
        }
        self.direction = direction;
        self.value = clamp_bounded(initial, self.lower_bound, self.upper_bound);
        self.set_status(direction.to_status());
        self.muted_elapsed_secs = 0.0;
        self.last_elapsed_secs = Some(0.0);
        self.last_velocity = 0.0;
        self.simulation = Some(ControllerSimulation::Driven {
            simulation,
            elapsed_secs: 0.0,
        });
    }

    /// Starts a timed run to `target` over
    /// `simulation_duration_secs`, or completes immediately when
    /// the duration is zero or the target is the current value
    /// (Flutter's zero-duration branch,
    /// `animation/animation_controller.dart:675-686`; the clamped
    /// value lands on the bound there as Flutter's
    /// `clampDouble(target, …)` does).
    fn start_timed(
        &mut self,
        target: f32,
        simulation_duration_secs: f32,
        curve: EasingCurve,
        direction: AnimationDirection,
    ) {
        self.direction = direction;
        let current = self.value;
        self.muted_elapsed_secs = 0.0;
        self.last_velocity = 0.0;
        if simulation_duration_secs <= 0.0 || (target - current).abs() <= f32::EPSILON {
            self.value = clamp_bounded(target, self.lower_bound, self.upper_bound);
            self.simulation = None;
            self.last_elapsed_secs = None;
            self.set_status(match direction {
                AnimationDirection::Forward => AnimationStatus::Completed,
                AnimationDirection::Reverse => AnimationStatus::Dismissed,
            });
            return;
        }
        self.simulation = Some(ControllerSimulation::Timed(TimedCurve::new(
            current,
            target,
            simulation_duration_secs,
            curve,
        )));
        self.set_status(direction.to_status());
        self.last_elapsed_secs = Some(0.0);
    }

    /// Returns the oldest pending status transition for the step
    /// system to emit as [`AnimationStatusChanged`], in queued order
    /// (WP-2, ANIM-07).
    ///
    /// While muted the queue stays pending (no event). Public so a
    /// host embedding a controller in its own state component and
    /// stepping it manually ([`Self::step`]) can drain (and optionally
    /// report) the queue itself, keeping it bounded.
    pub fn take_status_change(&mut self) -> Option<(AnimationStatus, AnimationStatus)> {
        if self.muted {
            return None;
        }
        self.pending_status_changes.pop_front()
    }

    /// Returns (and clears) whether a spring run settled during the
    /// last step, for the step system to raise as
    /// `AnimatedPrimitiveCompleted` on this controller's entity.
    pub(crate) fn take_primitive_completed(&mut self) -> bool {
        if self.muted {
            return false;
        }
        std::mem::take(&mut self.pending_primitive_completed)
    }
}

/// Clamps `value` into `lower..=upper` without panicking on
/// degenerate (host-mutated) bounds.
pub(super) fn clamp_bounded(value: f32, lower: f32, upper: f32) -> f32 {
    if value < lower {
        lower
    } else if value > upper {
        upper
    } else {
        value
    }
}

/// Status of a non-running controller value (Flutter's
/// `_internalSetValue`, `animation/animation_controller.dart:418-428`).
pub(super) fn status_for_value(
    value: f32,
    lower_bound: f32,
    upper_bound: f32,
    direction: AnimationDirection,
) -> AnimationStatus {
    if value.total_cmp(&lower_bound) == Ordering::Equal {
        AnimationStatus::Dismissed
    } else if value.total_cmp(&upper_bound) == Ordering::Equal {
        AnimationStatus::Completed
    } else {
        direction.to_status()
    }
}

/// Test-only view of the pending queue length, for the queue-order
/// unit tests in this module family.
#[cfg(test)]
pub(super) fn pending_status_count(state: &AnimationControllerState) -> usize {
    state.pending_status_changes.len()
}

#[cfg(test)]
mod tests {
    use super::{
        AnimationBehavior, AnimationControllerState, AnimationStatus, clamp_bounded,
        pending_status_count,
    };
    use crate::motion::curve::EasingCurve;
    use crate::motion::spring::ReducedMotionStyle;

    #[test]
    fn preserve_runs_despite_reduced_motion() {
        let mut controller =
            AnimationControllerState::new(1.0).with_behavior(AnimationBehavior::Preserve);
        controller.forward();
        let _ = controller.step(0.1, true, ReducedMotionStyle::Snap);
        assert!(
            (controller.value() - 0.1).abs() < 1e-6,
            "Preserve must animate normally, got {}",
            controller.value()
        );
        assert_eq!(controller.status(), AnimationStatus::Forward);
    }

    #[test]
    fn snap_mode_snaps_and_scale_mode_runs_fast() {
        let mut snapped = AnimationControllerState::new(1.0);
        snapped.forward();
        let _ = snapped.step(0.1, true, ReducedMotionStyle::Snap);
        assert_eq!(snapped.value(), 1.0);
        assert_eq!(snapped.status(), AnimationStatus::Completed);

        let mut scaled = AnimationControllerState::new(1.0);
        scaled.forward();
        // 50 ms at 20x speed = a full 1 s run; completion is strict
        // (t > duration, WP-2), so the landing frame itself still
        // reports forward and the next epsilon step completes.
        let _ = scaled.step(0.05, true, ReducedMotionStyle::Scale);
        assert_eq!(scaled.value(), 1.0);
        assert_eq!(scaled.status(), AnimationStatus::Forward);
        let _ = scaled.step(0.001, true, ReducedMotionStyle::Scale);
        assert_eq!(scaled.status(), AnimationStatus::Completed);

        // Half that simulated time lands halfway (linear curve).
        let mut halfway = AnimationControllerState::new(1.0);
        halfway.forward();
        let _ = halfway.step(0.025, true, ReducedMotionStyle::Scale);
        assert!((halfway.value() - 0.5).abs() < 1e-6);
    }

    #[test]
    fn animate_to_is_linear_not_the_deprecated_curve_field() {
        // WP-2/ANIM-03: `animate_to` without an explicit curve is
        // linear (Flutter `animateTo(..., curve = Curves.linear)`,
        // `animation/animation_controller.dart:585`); the deprecated
        // `curve` field no longer leaks into it.
        #[allow(
            deprecated,
            reason = "pinning that the deprecated fallback field is ignored by animate_to"
        )]
        let mut controller = {
            let mut controller = AnimationControllerState::new(1.0);
            controller.curve = EasingCurve::EaseIn;
            controller
        };
        controller.animate_to(1.0);
        let _ = controller.step(0.5, false, ReducedMotionStyle::Scale);
        assert!(
            (controller.value() - 0.5).abs() < 1e-6,
            "linear halfway, not easeIn behind it: {}",
            controller.value()
        );

        // The per-call path still honours its explicit curve.
        let mut curved = AnimationControllerState::new(1.0);
        curved.animate_to_with(1.0, 1.0, EasingCurve::EaseIn);
        let _ = curved.step(0.5, false, ReducedMotionStyle::Scale);
        assert!(
            controller.value() > curved.value() + 0.05,
            "easeIn lags linear at halfway: {} vs {}",
            curved.value(),
            controller.value()
        );
    }

    #[test]
    fn animate_to_beyond_bound_keeps_raw_target_for_full_duration() {
        // WP-2/ANIM-03: `animate_to(2.0)` on 0..=1 derives a doubled
        // duration from the unclamped target (Flutter
        // `_animateToInternal`, `animation_controller.dart:660-686`):
        // the value pins at the bound while the run continues, and
        // completion still waits for strict t > duration (:993).
        let mut controller = AnimationControllerState::new(1.0);
        controller.animate_to(2.0);
        let _ = controller.step(1.0, false, ReducedMotionStyle::Scale);
        assert_eq!(controller.value(), 1.0, "clamped at the bound mid-run");
        assert_eq!(controller.status(), AnimationStatus::Forward);
        assert!(controller.is_animating(), "raw target not reached yet");
        let _ = controller.step(1.0, false, ReducedMotionStyle::Scale);
        assert_eq!(
            controller.status(),
            AnimationStatus::Forward,
            "t == duration"
        );
        let _ = controller.step(0.01, false, ReducedMotionStyle::Scale);
        assert_eq!(controller.status(), AnimationStatus::Completed);
        assert_eq!(controller.value(), 1.0);
        assert!(!controller.is_animating());
    }

    #[test]
    fn status_queue_preserves_every_transition_in_one_step() {
        // WP-2/ANIM-07: a run started and finished within one step
        // reports dismissed -> forward -> completed in order instead
        // of one coalesced net change.
        let mut controller = AnimationControllerState::new(1.0);
        controller.forward();
        assert_eq!(pending_status_count(&controller), 1);
        let _ = controller.step(2.0, false, ReducedMotionStyle::Scale);
        assert_eq!(controller.status(), AnimationStatus::Completed);
        assert_eq!(
            controller.take_status_change(),
            Some((AnimationStatus::Dismissed, AnimationStatus::Forward))
        );
        assert_eq!(
            controller.take_status_change(),
            Some((AnimationStatus::Forward, AnimationStatus::Completed))
        );
        assert_eq!(controller.take_status_change(), None);
    }

    #[test]
    fn clamp_bounded_handles_degenerate_ranges() {
        assert_eq!(clamp_bounded(2.0, 0.0, 1.0), 1.0);
        assert_eq!(clamp_bounded(-1.0, 0.0, 1.0), 0.0);
        assert_eq!(clamp_bounded(0.5, 0.0, 1.0), 0.5);
    }
}
