//! Timed scalar and colour transitions, tween types, and timed configuration.
use super::controller::AnimationBehavior;
use super::curve::EasingCurve;
use super::helpers::{SAME_TARGET_EPSILON, sanitize_duration};
use super::spring::ReducedMotionStyle;
use crate::numeric::{finite_or, lerp_srgba};
use bevy::color::Color;
use bevy::math::Vec2;
use std::cmp::Ordering;

/// Linear progress in `0.0..=1.0` shared by [`TimedCurve`] and
/// [`TimedColor`] (the common core of both timed transitions).
fn timed_progress(elapsed_secs: f32, duration_secs: f32) -> f32 {
    if duration_secs <= 0.0 {
        1.0
    } else {
        (elapsed_secs / duration_secs).clamp(0.0, 1.0)
    }
}

/// Shared advance/step core of [`TimedCurve::step_styled`] and
/// [`TimedColor::step_styled`]: snap-or-scale the delta, advance the
/// elapsed time capped at the duration, and pin the completion flag.
///
/// Settled early-out: a completed transition whose elapsed time
/// already equals its duration is left untouched (further steps are
/// value-idempotent), so hosts ticking settled curves every frame
/// pay one comparison instead of a recompute.
///
/// The guard is phrased on `elapsed == duration` rather than `completed`
/// alone so a hand-written `completed = true` with time remaining still
/// takes the legacy path (and snaps `elapsed` up to the duration).
#[allow(
    clippy::float_cmp,
    reason = "exact elapsed==duration pinning is the documented legacy-path guard above"
)]
fn timed_step_core(
    elapsed_secs: &mut f32,
    duration_secs: f32,
    completed: &mut bool,
    dt_secs: f32,
    reduced_motion: bool,
    style: ReducedMotionStyle,
) {
    if *completed && *elapsed_secs == duration_secs {
        return;
    }
    if duration_secs <= 0.0 || style.snaps(reduced_motion) {
        *elapsed_secs = duration_secs;
        *completed = true;
        return;
    }
    let effective_dt = dt_secs * style.dt_scale(reduced_motion);
    if effective_dt.is_finite() && effective_dt > 0.0 {
        *elapsed_secs = (*elapsed_secs + effective_dt).min(duration_secs);
    }
    if *elapsed_secs >= duration_secs {
        *completed = true;
    }
}

/// Muted advance core (WP-27-3/C-L16, ANIM-15).
///
/// The wall clock keeps running while a Flutter ticker is muted
/// (`TickerMode(enabled: false)`, `widgets/ticker_provider.dart:42-44`:
/// "Animations driven by such tickers are not paused, they just don't
/// call their callbacks. Time still elapses"). Elapsed time therefore
/// accrues exactly like a normal step, but the `completed` flag is
/// deliberately left untouched.
///
/// The first enabled step after the mute pins completion and reports
/// it: systems write the jumped-to value and fire their completion edge
/// exactly once on that resume frame. A zero duration stays
/// born-completed at its duration, as constructed.
fn timed_accrue_core(
    elapsed_secs: &mut f32,
    duration_secs: f32,
    dt_secs: f32,
    reduced_motion: bool,
    style: ReducedMotionStyle,
) {
    if duration_secs <= 0.0 {
        *elapsed_secs = duration_secs;
        return;
    }
    if style.snaps(reduced_motion) {
        *elapsed_secs = duration_secs;
        return;
    }
    let effective_dt = dt_secs * style.dt_scale(reduced_motion);
    if effective_dt.is_finite() && effective_dt > 0.0 {
        *elapsed_secs = (*elapsed_secs + effective_dt).min(duration_secs);
    }
}

/// Timed, eased scalar transition (Flutter's `Duration` + `Curve` pair).
///
/// Timed curves are the duration-based counterpart to [`crate::motion::SpringScalar`]: the value
/// is computed in closed form from `elapsed_secs`, so it is frame-rate independent,
/// deterministic in headless runs, and completes exactly at `duration_secs`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimedCurve {
    /// Value the transition started from.
    pub from: f32,
    /// Target value the transition heads towards.
    pub to: f32,
    /// Elapsed time in seconds.
    pub elapsed_secs: f32,
    /// Total duration in seconds (`0.0` completes immediately).
    ///
    /// Proportional retargets ([`Self::set_target_proportional`])
    /// shorten this field to the remaining leg; the unshortened
    /// duration stays in [`Self::full_duration_secs`].
    pub duration_secs: f32,
    /// Full (non-proportional) transition duration in seconds.
    ///
    /// Proportional retargets never mutate this field: they always recompute
    /// from it (Flutter's controller keeps the full `duration` and derives the
    /// simulation duration from the remaining fraction,
    /// `animation/animation_controller.dart:660-670`), so repeated
    /// proportional retargets cannot compound-shrink the duration.
    ///
    /// [`Self::set_target`] restarts at this duration; hosts that configure a
    /// restart duration write this field (not `duration_secs`, which a
    /// proportional leg may have shortened).
    pub full_duration_secs: f32,
    /// Easing applied to the linear progress.
    pub curve: EasingCurve,
    /// Completion flag, set once `elapsed_secs >= duration_secs`
    /// (the implicit-primitive settle edge; controller timed runs
    /// gate their completion stricter, at `t > duration`, mirroring
    /// Flutter's `_InterpolationSimulation.isDone` in
    /// `AnimationControllerState`).
    pub completed: bool,
}

impl TimedCurve {
    /// Creates a transition from `from` to `to` over `duration_secs`.
    ///
    /// Non-finite endpoints fall back to `0.0`/`from`; a zero or non-finite
    /// duration starts completed, matching Flutter's `Duration.zero`.
    #[must_use]
    pub fn new(from: f32, to: f32, duration_secs: f32, curve: EasingCurve) -> Self {
        let from = finite_or(from, 0.0);
        let to = finite_or(to, from);
        let duration_secs = sanitize_duration(duration_secs);
        let completed = duration_secs <= 0.0;
        Self {
            from,
            to,
            elapsed_secs: if completed { duration_secs } else { 0.0 },
            duration_secs,
            full_duration_secs: duration_secs,
            curve,
            completed,
        }
    }

    /// Creates a settled transition pinned at `value`.
    #[must_use]
    pub fn settled_at(value: f32) -> Self {
        Self::new(value, value, 0.0, EasingCurve::Linear)
    }

    /// Retargets the transition from the current rendered value.
    ///
    /// This restarts the elapsed time at the full duration
    /// ([`Self::full_duration_secs`], undoing any proportional
    /// shortening), so a mid-flight retarget never jumps. A
    /// retarget to the current value completes immediately.
    pub fn set_target(&mut self, next: f32) {
        if !next.is_finite() {
            return;
        }
        self.from = self.value();
        self.to = next;
        self.duration_secs = self.full_duration_secs;
        self.elapsed_secs = 0.0;
        self.completed = self.duration_secs <= 0.0 || (self.from - self.to).abs() <= f32::EPSILON;
        if self.completed {
            self.elapsed_secs = self.duration_secs;
        }
    }

    /// Retargets proportionally, shortening the duration to the remaining
    /// distance (Flutter's `AnimationController.animateTo` semantics).
    ///
    /// The new duration is `full * |target - current| / range`, where
    /// `full` is the immutable [`Self::full_duration_secs`] (never the
    /// possibly shortened `duration_secs`, so repeated proportional
    /// retargets cannot compound-shrink) and `range` is
    /// `|to - from|` of the transition being interrupted.
    ///
    /// [`Self::set_target`] (full restart) remains the implicit-widget
    /// behaviour; use this for controller-style retargets that should arrive
    /// at the same speed.
    ///
    /// On a settled curve (`from == to`) there is no range to scale by, so —
    /// like Flutter's infinite-range fraction
    /// (`animation/animation_controller.dart:660-662`) — the run takes the
    /// full duration instead of snapping to the target, unless the full
    /// duration is zero or the target is the current value.
    ///
    /// For repeated retargets against fixed bounds prefer
    /// [`crate::motion::AnimationControllerState`], which scales by
    /// `upper_bound - lower_bound` like Flutter's controller.
    pub fn set_target_proportional(&mut self, next: f32) {
        let full_duration_secs = self.full_duration_secs;
        self.retarget_with_remaining(next, full_duration_secs);
    }

    /// Proportional retarget with an explicit full-transition duration.
    ///
    /// See [`Self::set_target_proportional`] for the scaling rule; the
    /// explicit full duration also becomes the curve's new
    /// [`Self::full_duration_secs`]. The range still comes from the
    /// interrupted transition, with a settled curve falling back to
    /// the full duration as described there.
    pub fn retarget_with_remaining(&mut self, next: f32, full_duration_secs: f32) {
        if !next.is_finite() {
            return;
        }
        let current = self.value();
        let range = (self.to - self.from).abs();
        let remaining = (next - current).abs();
        let full = sanitize_duration(full_duration_secs);
        self.full_duration_secs = full;
        self.from = current;
        self.to = next;
        if remaining <= f32::EPSILON || full <= 0.0 {
            self.duration_secs = full;
            self.elapsed_secs = full;
            self.completed = true;
            return;
        }
        self.duration_secs = if range <= f32::EPSILON {
            full
        } else {
            full * (remaining / range)
        };
        self.elapsed_secs = 0.0;
        self.completed = self.duration_secs <= 0.0;
        if self.completed {
            self.elapsed_secs = self.duration_secs;
        }
    }

    /// Returns `true` when `next` is (within epsilon) the target this
    /// transition is already heading to — Flutter's `didUpdateWidget` guard
    /// that avoids restarting a curve whose target did not change.
    #[must_use]
    pub fn targets_same(&self, next: f32) -> bool {
        next.is_finite() && (self.to - next).abs() <= SAME_TARGET_EPSILON
    }

    /// Linear progress in `0.0..=1.0`.
    #[must_use]
    pub fn progress(&self) -> f32 {
        timed_progress(self.elapsed_secs, self.duration_secs)
    }

    /// Current eased value.
    #[must_use]
    pub fn value(&self) -> f32 {
        if self.completed || self.duration_secs <= 0.0 {
            return self.to;
        }
        let eased = self.curve.ease(self.progress());
        (self.to - self.from).mul_add(eased, self.from)
    }

    /// Returns `true` once the transition reached its target.
    #[must_use]
    pub const fn is_complete(&self) -> bool {
        self.completed
    }

    /// Advances the transition by `dt_secs` and reports whether `value` changed.
    ///
    /// With `reduced_motion` (or a zero duration) the transition snaps to its
    /// target immediately, mirroring `MediaQuery.disableAnimations`. This is
    /// the [`ReducedMotionStyle::Snap`] path; see [`Self::step_styled`] for
    /// the fast-running [`ReducedMotionStyle::Scale`] mode.
    #[must_use]
    pub fn step(&mut self, dt_secs: f32, reduced_motion: bool) -> bool {
        self.step_styled(dt_secs, reduced_motion, ReducedMotionStyle::Snap)
    }

    /// Advances the transition by `dt_secs` under the given reduced-motion
    /// `style` and reports whether `value` changed.
    ///
    /// - [`ReducedMotionStyle::Snap`] with `reduced_motion` completes
    ///   immediately (identical to [`Self::step`]).
    /// - [`ReducedMotionStyle::Scale`] with `reduced_motion` multiplies the
    ///   effective delta by [`crate::motion::REDUCED_MOTION_DT_SCALE`] (`20×`,
    ///   so a 10 s transition ends after 500 ms of simulated time).
    ///
    /// Without reduced motion the style has no effect.
    #[must_use]
    pub fn step_styled(
        &mut self,
        dt_secs: f32,
        reduced_motion: bool,
        style: ReducedMotionStyle,
    ) -> bool {
        let before = self.value();
        timed_step_core(
            &mut self.elapsed_secs,
            self.duration_secs,
            &mut self.completed,
            dt_secs,
            reduced_motion,
            style,
        );
        self.value().total_cmp(&before) != Ordering::Equal
    }

    /// Accrues muted elapsed time (WP-27-3/C-L16, ANIM-15).
    ///
    /// Advances [`Self::elapsed_secs`] by the styled delta exactly like
    /// [`Self::step_styled`], but does not pin [`Self::completed`] and reports
    /// nothing.
    ///
    /// The motion step systems call this while the
    /// [`TickerModeNode`](crate::layout::TickerModeNode) gate is disabled and
    /// suppress every write/event for that frame. The value therefore stays at
    /// its last written state while hidden and jumps to the wall-clock position
    /// (or completion) on the first enabled step, mirroring a muted Flutter
    /// ticker (`scheduler/ticker.dart`).
    pub fn accrue_muted(&mut self, dt_secs: f32, reduced_motion: bool, style: ReducedMotionStyle) {
        timed_accrue_core(
            &mut self.elapsed_secs,
            self.duration_secs,
            dt_secs,
            reduced_motion,
            style,
        );
    }
}

/// Timed, eased color transition in `sRGB` space.
///
/// Mirrors [`TimedCurve`] for `BackgroundColor`; channels are interpolated in
/// `sRGB`, matching Flutter's `Color.lerp`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimedColor {
    /// Color the transition started from.
    pub from: Color,
    /// Target color.
    pub to: Color,
    /// Elapsed time in seconds.
    pub elapsed_secs: f32,
    /// Total duration in seconds (`0.0` completes immediately).
    ///
    /// Proportional retargets shorten this field per leg; the
    /// unshortened duration stays in [`Self::full_duration_secs`].
    pub duration_secs: f32,
    /// Full (non-proportional) transition duration in seconds.
    ///
    /// Proportional retargets never mutate this field (the former
    /// `duration_secs *= ratio` compounding bug); see
    /// [`TimedCurve::full_duration_secs`] for the full contract.
    pub full_duration_secs: f32,
    /// Easing applied to the linear progress.
    pub curve: EasingCurve,
    /// Completion flag, set once `elapsed_secs >= duration_secs`.
    pub completed: bool,
}

impl TimedColor {
    /// Creates a color transition from `from` to `to` over `duration_secs`.
    #[must_use]
    pub fn new(from: Color, to: Color, duration_secs: f32, curve: EasingCurve) -> Self {
        let duration_secs = sanitize_duration(duration_secs);
        let completed = duration_secs <= 0.0;
        Self {
            from,
            to,
            elapsed_secs: if completed { duration_secs } else { 0.0 },
            duration_secs,
            full_duration_secs: duration_secs,
            curve,
            completed,
        }
    }

    /// Creates a settled color transition pinned at `color`.
    #[must_use]
    pub fn settled_at(color: Color) -> Self {
        Self::new(color, color, 0.0, EasingCurve::Linear)
    }

    /// Retargets the transition from the current rendered color,
    /// restarting at the full duration ([`Self::full_duration_secs`]).
    pub fn set_target(&mut self, next: Color) {
        self.from = self.value();
        self.to = next;
        self.duration_secs = self.full_duration_secs;
        self.elapsed_secs = 0.0;
        self.completed = self.duration_secs <= 0.0;
        if self.completed {
            self.elapsed_secs = self.duration_secs;
        }
    }

    /// Proportional retarget, mirroring [`TimedCurve::set_target_proportional`]:
    /// the new duration scales with the remaining per-channel distance
    /// relative to the interrupted transition's range.
    ///
    /// It is always computed from the immutable [`Self::full_duration_secs`] —
    /// never by multiplying the current (possibly already shortened) duration,
    /// which compounded and shrank on every repeated retarget.
    pub fn set_target_proportional(&mut self, next: Color) {
        let full_duration_secs = self.full_duration_secs;
        self.retarget_with_remaining(next, full_duration_secs);
    }

    /// Proportional retarget with an explicit full-transition duration,
    /// mirroring [`TimedCurve::retarget_with_remaining`]; the explicit
    /// full duration also becomes the new [`Self::full_duration_secs`].
    ///
    /// A settled colour (`from == to`) has no channel range to scale
    /// by, so a different target takes the full duration instead of
    /// snapping, unless the full duration is zero or the target is
    /// the current colour.
    pub fn retarget_with_remaining(&mut self, next: Color, full_duration_secs: f32) {
        let current_color = self.value();
        let current = current_color.to_srgba();
        let from = self.from.to_srgba();
        let to = self.to.to_srgba();
        let next_srgba = next.to_srgba();
        let channel = |range: f32, start: f32, target: f32| -> f32 {
            if range.abs() <= f32::EPSILON {
                0.0
            } else {
                (target - start).abs() / range.abs()
            }
        };
        let ranges = [
            to.red - from.red,
            to.green - from.green,
            to.blue - from.blue,
            to.alpha - from.alpha,
        ];
        let mut ratio = channel(ranges[0], current.red, next_srgba.red)
            .max(channel(ranges[1], current.green, next_srgba.green))
            .max(channel(ranges[2], current.blue, next_srgba.blue))
            .max(channel(ranges[3], current.alpha, next_srgba.alpha));
        let settled_range = ranges.iter().all(|range| range.abs() <= f32::EPSILON);
        let remaining = (next_srgba.red - current.red).abs() > f32::EPSILON
            || (next_srgba.green - current.green).abs() > f32::EPSILON
            || (next_srgba.blue - current.blue).abs() > f32::EPSILON
            || (next_srgba.alpha - current.alpha).abs() > f32::EPSILON;
        if settled_range && remaining {
            ratio = 1.0;
        }
        let full = sanitize_duration(full_duration_secs);
        self.full_duration_secs = full;
        self.from = current_color;
        self.to = next;
        self.elapsed_secs = 0.0;
        self.duration_secs = full * ratio;
        self.completed = self.duration_secs <= 0.0 || !remaining;
        if self.completed {
            self.elapsed_secs = self.duration_secs;
        }
    }

    /// Returns `true` when `next` matches the current target per channel
    /// (within epsilon) — the no-restart guard for colour retargets.
    #[must_use]
    pub fn targets_same(&self, next: Color) -> bool {
        let to = self.to.to_srgba();
        let next = next.to_srgba();
        (to.red - next.red).abs() <= SAME_TARGET_EPSILON
            && (to.green - next.green).abs() <= SAME_TARGET_EPSILON
            && (to.blue - next.blue).abs() <= SAME_TARGET_EPSILON
            && (to.alpha - next.alpha).abs() <= SAME_TARGET_EPSILON
    }

    /// Linear progress in `0.0..=1.0`.
    #[must_use]
    pub fn progress(&self) -> f32 {
        timed_progress(self.elapsed_secs, self.duration_secs)
    }

    /// Current eased color.
    #[must_use]
    pub fn value(&self) -> Color {
        if self.completed || self.duration_secs <= 0.0 {
            return self.to;
        }
        lerp_srgba(self.from, self.to, self.curve.ease(self.progress()))
    }

    /// Returns `true` once the transition reached its target.
    #[must_use]
    pub const fn is_complete(&self) -> bool {
        self.completed
    }

    /// Advances the transition by `dt_secs` and reports whether `value` changed.
    ///
    /// With `reduced_motion` the transition snaps to its target
    /// immediately (the [`ReducedMotionStyle::Snap`] path); see
    /// [`Self::step_styled`] for the fast-running scale mode.
    #[must_use]
    pub fn step(&mut self, dt_secs: f32, reduced_motion: bool) -> bool {
        self.step_styled(dt_secs, reduced_motion, ReducedMotionStyle::Snap)
    }

    /// Advances the transition by `dt_secs` under the given reduced-motion
    /// `style`, mirroring [`TimedCurve::step_styled`]: snap instantly in
    /// [`ReducedMotionStyle::Snap`] mode, run at
    /// [`crate::motion::REDUCED_MOTION_DT_SCALE`]× speed in
    /// [`ReducedMotionStyle::Scale`] mode while reduced motion applies.
    #[must_use]
    pub fn step_styled(
        &mut self,
        dt_secs: f32,
        reduced_motion: bool,
        style: ReducedMotionStyle,
    ) -> bool {
        let before = self.value();
        timed_step_core(
            &mut self.elapsed_secs,
            self.duration_secs,
            &mut self.completed,
            dt_secs,
            reduced_motion,
            style,
        );
        self.value() != before
    }

    /// Accrues muted elapsed time, mirroring
    /// [`TimedCurve::accrue_muted`] (WP-27-3/C-L16, ANIM-15).
    pub fn accrue_muted(&mut self, dt_secs: f32, reduced_motion: bool, style: ReducedMotionStyle) {
        timed_accrue_core(
            &mut self.elapsed_secs,
            self.duration_secs,
            dt_secs,
            reduced_motion,
            style,
        );
    }
}

/// Builder/state timed-animation configuration for implicit widgets.
///
/// When a state carries one, its existing spring setters (`set_target_*`)
/// drive [`TimedCurve`]/[`TimedColor`] transitions with this duration and
/// curve instead of springs, and completion emits
/// [`crate::motion::AnimatedPrimitiveCompleted`] (the ECS equivalent of Flutter's `onEnd`).
///
/// `on_end == false` suppresses that event for transitions started under
/// this config; direct `set_timed_*` calls without a config keep the
/// historical always-emit behaviour.
///
/// With no config at all, states keep the spring behaviour existing callers
/// (Material/Cupertino) rely on. Flutter requires `duration`, but inventing one
/// would silently change spring-tuned fades, so the timed path is strictly
/// opt-in per widget.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimedConfig {
    /// Transition duration in seconds.
    pub duration_secs: f32,
    /// Easing applied to timed transitions.
    pub curve: EasingCurve,
    /// Whether completion of a config-driven transition emits
    /// [`crate::motion::AnimatedPrimitiveCompleted`] (`onEnd`).
    pub on_end: bool,
    /// Easing for reverse runs, or `None` to reuse [`Self::curve`]
    /// (Flutter's `CurvedAnimation.reverseCurve` /
    /// `AnimationStyle.reverseCurve`,
    /// `animation/animations.dart:383-464`,
    /// `animation/animation_style.dart:31-97`).
    ///
    /// Consumed by [`crate::motion::AnimationControllerState::from_timed_config`];
    /// the implicit-widget spring/timed setters keep using the
    /// forward fields, because a retarget to a lower value is not a
    /// reverse leg of the same timeline.
    pub reverse_curve: Option<EasingCurve>,
    /// Reverse transition duration in seconds, or `None` to fall
    /// back to [`Self::duration_secs`] (Flutter's `reverseDuration`).
    pub reverse_duration_secs: Option<f32>,
    /// Reduced-motion behaviour (Flutter's `AnimationBehavior`):
    /// [`AnimationBehavior::Normal`] (default) applies reduced
    /// motion, [`AnimationBehavior::Preserve`] ignores it.
    pub behavior: AnimationBehavior,
}

impl TimedConfig {
    /// Creates a config whose transitions emit the completion event.
    #[must_use]
    pub const fn new(duration_secs: f32, curve: EasingCurve) -> Self {
        Self {
            duration_secs: sanitize_duration(duration_secs),
            curve,
            on_end: true,
            reverse_curve: None,
            reverse_duration_secs: None,
            behavior: AnimationBehavior::Normal,
        }
    }

    /// Sets whether completion emits [`crate::motion::AnimatedPrimitiveCompleted`].
    #[must_use]
    pub const fn with_on_end(mut self, on_end: bool) -> Self {
        self.on_end = on_end;
        self
    }

    /// Sets the reverse-run easing curve.
    #[must_use]
    pub const fn with_reverse_curve(mut self, curve: EasingCurve) -> Self {
        self.reverse_curve = Some(curve);
        self
    }

    /// Sets the reverse-run duration in seconds.
    #[must_use]
    pub const fn with_reverse_duration_secs(mut self, duration_secs: f32) -> Self {
        self.reverse_duration_secs = Some(sanitize_duration(duration_secs));
        self
    }

    /// Sets the reduced-motion behaviour.
    #[must_use]
    pub const fn with_behavior(mut self, behavior: AnimationBehavior) -> Self {
        self.behavior = behavior;
        self
    }

    /// Returns `true` when a transition under this config may emit.
    #[must_use]
    pub const fn emits_on_end(self) -> bool {
        self.on_end
    }

    /// The curve for a run in the given direction: the reverse
    /// curve for reverse runs when one is set (Flutter's
    /// `CurvedAnimation` curve selection,
    /// `animation/animations.dart:438-446`).
    #[must_use]
    pub const fn active_curve(self, reverse: bool) -> EasingCurve {
        if reverse {
            match self.reverse_curve {
                Some(curve) => curve,
                None => self.curve,
            }
        } else {
            self.curve
        }
    }

    /// The full duration for a run in the given direction: the
    /// reverse duration for reverse runs when one is set.
    #[must_use]
    pub const fn active_duration_secs(self, reverse: bool) -> f32 {
        if reverse {
            match self.reverse_duration_secs {
                Some(duration) => duration,
                None => self.duration_secs,
            }
        } else {
            self.duration_secs
        }
    }

    /// Returns Flutter's `_enableAnimations` for this config's
    /// behaviour at `reduced_motion`: `false` only for
    /// [`AnimationBehavior::Normal`] under reduced motion
    /// (`animation/animation_controller.dart:75-78`).
    #[must_use]
    pub const fn animations_enabled(self, reduced_motion: bool) -> bool {
        self.behavior.animations_enabled(reduced_motion)
    }
}

impl Default for TimedConfig {
    fn default() -> Self {
        Self::new(0.0, EasingCurve::Linear)
    }
}

/// Scalar interpolation range mirroring Flutter's `Tween<double>`.
///
/// This is the stateless companion to [`TimedCurve`]: it describes *what* to
/// interpolate, while a curve plus a [`TimedCurve`] decide *when*. It is the
/// building block for `TweenAnimationBuilder`-style helpers:
/// `tween.transform(progress)` equals Flutter's `Tween.transform(t)`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Tween {
    /// Value at `t = 0`.
    pub begin: f32,
    /// Value at `t = 1`.
    pub end: f32,
}

/// Generates the identical `evaluate`/`reversed` pair of the
/// `begin`/`end` tween types below ([`Tween`], [`ColorTween`],
/// [`IntTween`], [`StepTween`], [`SizeTween`]); `transform` stays
/// per-type because the interpolation rule differs. [`RectTween`]
/// carries origin/size pairs instead of `begin`/`end`, so its pair
/// stays hand-written.
macro_rules! tween_evaluate_reversed {
    ($ty:ty, $ret:ty) => {
        impl $ty {
            /// Returns the value at `t` after applying `curve`.
            #[must_use]
            pub fn evaluate(self, curve: EasingCurve, t: f32) -> $ret {
                self.transform(curve.ease(t))
            }

            /// Returns the tween with `begin`/`end` swapped.
            #[must_use]
            pub const fn reversed(self) -> Self {
                Self {
                    begin: self.end,
                    end: self.begin,
                }
            }
        }
    };
}

impl Tween {
    /// Creates a tween from `begin` to `end`.
    #[must_use]
    pub const fn new(begin: f32, end: f32) -> Self {
        Self { begin, end }
    }

    /// Returns the value at linear progress `t` (Flutter's `Tween.transform`).
    ///
    /// The endpoints are exact — `transform(0.0)` is `begin` and
    /// `transform(1.0)` is `end`, matching Flutter's `Tween.transform` guard
    /// (`animation/tween.dart:362-369`) — and a tween with `begin == end`
    /// returns that value for every finite `t` instead of `NaN` (which
    /// `(end - begin)` would produce for infinite endpoints).
    ///
    /// Values outside `0.0..=1.0` still extrapolate, as in Flutter.
    #[must_use]
    #[allow(
        clippy::float_cmp,
        clippy::same_name_method,
        reason = "Flutter's Tween.transform guard compares t to the endpoints exactly, and the Animatable trait mirrors Flutter's trait of the same name; an approximate comparison would change extrapolated values at the boundary"
    )]
    pub fn transform(self, t: f32) -> f32 {
        if !t.is_finite() || t == 0.0 {
            return self.begin;
        }
        if t == 1.0 {
            return self.end;
        }
        if self.begin.total_cmp(&self.end) == Ordering::Equal {
            return self.begin;
        }
        (self.end - self.begin).mul_add(t, self.begin)
    }
}

tween_evaluate_reversed!(Tween, f32);

/// Color interpolation range mirroring Flutter's `ColorTween`.
///
/// Channels are interpolated in `sRGB`, matching Flutter's `Color.lerp`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorTween {
    /// Color at `t = 0`.
    pub begin: Color,
    /// Color at `t = 1`.
    pub end: Color,
}

impl ColorTween {
    /// Creates a color tween from `begin` to `end`.
    #[must_use]
    pub const fn new(begin: Color, end: Color) -> Self {
        Self { begin, end }
    }

    /// Returns the color at linear progress `t`.
    #[must_use]
    #[allow(
        clippy::same_name_method,
        reason = "the Animatable trait mirrors Flutter's trait of the same name; the inherent transform is the established ColorTween API"
    )]
    pub fn transform(self, t: f32) -> Color {
        if !t.is_finite() {
            return self.begin;
        }
        lerp_srgba(self.begin, self.end, t)
    }
}

tween_evaluate_reversed!(ColorTween, Color);

/// Integer interpolation range mirroring Flutter's `IntTween`
/// (`animation/tween.dart:473-491`): interpolates linearly and rounds to
/// the nearest integer (half away from zero, like Dart's `round`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IntTween {
    /// Value at `t = 0`.
    pub begin: i64,
    /// Value at `t = 1`.
    pub end: i64,
}

impl IntTween {
    /// Creates an int tween from `begin` to `end`.
    #[must_use]
    pub const fn new(begin: i64, end: i64) -> Self {
        Self { begin, end }
    }

    /// Returns the rounded integer value at linear progress `t`.
    ///
    /// The endpoints are exact (`t = 0` yields `begin`, `t = 1` yields
    /// `end`); a non-finite `t` yields `begin`.
    #[must_use]
    #[allow(
        clippy::float_cmp,
        clippy::same_name_method,
        reason = "Flutter's Tween.transform guard compares t to the endpoints exactly, and the Animatable trait mirrors Flutter's trait of the same name"
    )]
    pub fn transform(self, t: f32) -> i64 {
        if !t.is_finite() || t == 0.0 {
            return self.begin;
        }
        if t == 1.0 {
            return self.end;
        }
        rounded_int(self.begin, self.end, t)
    }
}

tween_evaluate_reversed!(IntTween, i64);

/// Integer interpolation range mirroring Flutter's `StepTween`
/// (`animation/tween.dart:501-513`): interpolates linearly and floors, so
/// the value never exceeds the linear double interpolation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StepTween {
    /// Value at `t = 0`.
    pub begin: i64,
    /// Value at `t = 1`.
    pub end: i64,
}

impl StepTween {
    /// Creates a step tween from `begin` to `end`.
    #[must_use]
    pub const fn new(begin: i64, end: i64) -> Self {
        Self { begin, end }
    }

    /// Returns the floored integer value at linear progress `t`.
    ///
    /// The endpoints are exact; a non-finite `t` yields `begin`.
    #[must_use]
    #[allow(
        clippy::float_cmp,
        clippy::same_name_method,
        reason = "Flutter's Tween.transform guard compares t to the endpoints exactly, and the Animatable trait mirrors Flutter's trait of the same name"
    )]
    pub fn transform(self, t: f32) -> i64 {
        if !t.is_finite() || t == 0.0 {
            return self.begin;
        }
        if t == 1.0 {
            return self.end;
        }
        floored_int(self.begin, self.end, t)
    }
}

tween_evaluate_reversed!(StepTween, i64);

/// Interpolates in `f64` and rounds half away from zero (Dart's `round`).
fn rounded_int(begin: i64, end: i64, t: f32) -> i64 {
    // Flutter carries ints through doubles (`animation/tween.dart:487`), so
    // magnitudes beyond 2^53 lose integer precision exactly as in Dart.
    #[allow(
        clippy::cast_precision_loss,
        reason = "Flutter's IntTween interpolates through doubles; precision past 2^53 matches Dart"
    )]
    let value = (end as f64 - begin as f64).mul_add(f64::from(t), begin as f64);
    #[allow(
        clippy::cast_possible_truncation,
        reason = "float-to-int `as` saturates at the i64 bounds, matching Dart's clamped round for out-of-range values"
    )]
    let rounded = value.round() as i64;
    rounded
}

/// Interpolates in `f64` and floors (Dart's `floor`).
fn floored_int(begin: i64, end: i64, t: f32) -> i64 {
    #[allow(
        clippy::cast_precision_loss,
        reason = "Flutter's StepTween interpolates through doubles; precision past 2^53 matches Dart"
    )]
    let value = (end as f64 - begin as f64).mul_add(f64::from(t), begin as f64);
    #[allow(
        clippy::cast_possible_truncation,
        reason = "float-to-int `as` saturates at the i64 bounds, matching Dart's clamped floor for out-of-range values"
    )]
    let floored = value.floor() as i64;
    floored
}

/// A tween with a constant value.
///
/// Mirrors Flutter's `ConstantTween` (`animation/tween.dart:516-531`):
/// every progress yields the same value (Flutter's `begin == end ==
/// value`). The segment-hold building block for
/// [`crate::motion::TweenSequence`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ConstantTween<T> {
    /// The constant value yielded at every progress.
    pub value: T,
}

impl<T> ConstantTween<T> {
    /// Creates a constant tween holding `value`.
    #[must_use]
    pub const fn new(value: T) -> Self {
        Self { value }
    }

    /// Returns the constant value at any progress `t`.
    #[must_use]
    #[allow(
        clippy::same_name_method,
        reason = "the Animatable trait mirrors Flutter's trait of the same name; the inherent transform returns the held reference without cloning"
    )]
    pub const fn transform(&self, _t: f32) -> &T {
        &self.value
    }
}

/// Size interpolation range mirroring Flutter's `SizeTween`
/// (`animation/tween.dart:426-442`), with sizes as [`Vec2`] extents in
/// logical pixels. The endpoints are exact.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SizeTween {
    /// Size at `t = 0`.
    pub begin: Vec2,
    /// Size at `t = 1`.
    pub end: Vec2,
}

impl SizeTween {
    /// Creates a size tween from `begin` to `end`.
    #[must_use]
    pub const fn new(begin: Vec2, end: Vec2) -> Self {
        Self { begin, end }
    }

    /// Returns the interpolated size at linear progress `t`.
    ///
    /// A non-finite `t` yields `begin`; the endpoints are exact.
    #[must_use]
    #[allow(
        clippy::float_cmp,
        clippy::same_name_method,
        reason = "Flutter's Tween.transform guard compares t to the endpoints exactly, and the Animatable trait mirrors Flutter's trait of the same name"
    )]
    pub fn transform(self, t: f32) -> Vec2 {
        if !t.is_finite() || t == 0.0 {
            return self.begin;
        }
        if t == 1.0 {
            return self.end;
        }
        self.begin.lerp(self.end, t)
    }
}

tween_evaluate_reversed!(SizeTween, Vec2);

/// Rectangle interpolation range mirroring Flutter's `RectTween`
/// (`animation/tween.dart:447-467`): a rect is an origin plus a size (each
/// a [`Vec2`]), interpolated component-wise; the endpoints are exact.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RectTween {
    /// Origin at `t = 0`.
    pub begin_origin: Vec2,
    /// Size at `t = 0`.
    pub begin_size: Vec2,
    /// Origin at `t = 1`.
    pub end_origin: Vec2,
    /// Size at `t = 1`.
    pub end_size: Vec2,
}

impl RectTween {
    /// Creates a rect tween from `(begin_origin, begin_size)` to
    /// `(end_origin, end_size)`.
    #[must_use]
    pub const fn new(
        begin_origin: Vec2,
        begin_size: Vec2,
        end_origin: Vec2,
        end_size: Vec2,
    ) -> Self {
        Self {
            begin_origin,
            begin_size,
            end_origin,
            end_size,
        }
    }

    /// Returns the interpolated `(origin, size)` at linear progress `t`.
    ///
    /// A non-finite `t` yields the begin rect; the endpoints are exact.
    #[must_use]
    #[allow(
        clippy::float_cmp,
        clippy::same_name_method,
        reason = "Flutter's Tween.transform guard compares t to the endpoints exactly, and the Animatable trait mirrors Flutter's trait of the same name"
    )]
    pub fn transform(self, t: f32) -> (Vec2, Vec2) {
        if !t.is_finite() || t == 0.0 {
            return (self.begin_origin, self.begin_size);
        }
        if t == 1.0 {
            return (self.end_origin, self.end_size);
        }
        (
            self.begin_origin.lerp(self.end_origin, t),
            self.begin_size.lerp(self.end_size, t),
        )
    }

    /// Returns the rect at `t` after applying `curve`.
    #[must_use]
    pub fn evaluate(self, curve: EasingCurve, t: f32) -> (Vec2, Vec2) {
        self.transform(curve.ease(t))
    }

    /// Returns the tween with `begin`/`end` swapped.
    #[must_use]
    pub const fn reversed(self) -> Self {
        Self {
            begin_origin: self.end_origin,
            begin_size: self.end_size,
            end_origin: self.begin_origin,
            end_size: self.begin_size,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ConstantTween, IntTween, RectTween, SizeTween, StepTween, Tween};
    use crate::motion::curve::EasingCurve;
    use bevy::math::Vec2;

    #[test]
    fn tween_transform_endpoints_are_exact() {
        let tween = Tween::new(0.1, 0.3);
        assert_eq!(tween.transform(0.0), 0.1);
        assert_eq!(tween.transform(1.0), 0.3);
        // Extrapolation outside the unit interval is preserved.
        assert!((Tween::new(0.0, 1.0).transform(2.0) - 2.0).abs() < 1e-6);
        assert!((Tween::new(0.0, 1.0).transform(-0.5) + 0.5).abs() < 1e-6);
    }

    #[test]
    fn tween_transform_begin_equals_end_never_nan() {
        assert_eq!(Tween::new(5.0, 5.0).transform(0.5), 5.0);
        let infinite = Tween::new(f32::INFINITY, f32::INFINITY);
        assert_eq!(infinite.transform(0.0), f32::INFINITY);
        assert_eq!(infinite.transform(0.5), f32::INFINITY);
        assert_eq!(infinite.transform(1.0), f32::INFINITY);
    }

    #[test]
    fn int_tween_rounds_like_dart() {
        let tween = IntTween::new(0, 10);
        assert_eq!(tween.transform(0.0), 0);
        assert_eq!(tween.transform(1.0), 10);
        assert_eq!(tween.transform(0.24), 2);
        // 2.5 rounds half away from zero (Dart `round`), in both directions.
        assert_eq!(tween.transform(0.25), 3);
        assert_eq!(IntTween::new(10, 0).transform(0.25), 8);
        assert_eq!(tween.transform(f32::NAN), 0);
    }

    #[test]
    fn step_tween_floors_like_dart() {
        let tween = StepTween::new(0, 10);
        assert_eq!(tween.transform(0.0), 0);
        assert_eq!(tween.transform(1.0), 10);
        assert_eq!(tween.transform(0.29), 2);
        assert_eq!(StepTween::new(10, 0).transform(0.25), 7);
    }

    #[test]
    fn constant_tween_holds_value() {
        let tween = ConstantTween::new(42_i64);
        assert_eq!(*tween.transform(0.0), 42);
        assert_eq!(*tween.transform(0.77), 42);
        assert_eq!(*tween.transform(1.0), 42);
    }

    #[test]
    fn size_and_rect_tweens_interpolate_endpoints_exactly() {
        let size = SizeTween::new(Vec2::new(10.0, 20.0), Vec2::new(30.0, 60.0));
        assert_eq!(size.transform(0.0), Vec2::new(10.0, 20.0));
        assert_eq!(size.transform(1.0), Vec2::new(30.0, 60.0));
        assert_eq!(size.transform(0.5), Vec2::new(20.0, 40.0));

        let rect = RectTween::new(
            Vec2::new(0.0, 0.0),
            Vec2::new(10.0, 10.0),
            Vec2::new(100.0, 50.0),
            Vec2::new(20.0, 30.0),
        );
        assert_eq!(rect.transform(0.0), (Vec2::ZERO, Vec2::new(10.0, 10.0)));
        assert_eq!(
            rect.transform(1.0),
            (Vec2::new(100.0, 50.0), Vec2::new(20.0, 30.0))
        );
        assert_eq!(
            rect.transform(0.5),
            (Vec2::new(50.0, 25.0), Vec2::new(15.0, 20.0))
        );
        assert_eq!(
            rect.reversed().transform(0.0),
            (Vec2::new(100.0, 50.0), Vec2::new(20.0, 30.0))
        );
    }

    #[test]
    fn tween_evaluate_applies_curve() {
        let tween = Tween::new(0.0, 10.0);
        // Decelerate(0.5) = 0.75 exactly.
        assert!((tween.evaluate(EasingCurve::Decelerate, 0.5) - 7.5).abs() < 1e-6);
        assert_eq!(tween.reversed().transform(0.25), 7.5);
    }

    #[test]
    fn scale_style_runs_twenty_times_fast_under_reduced_motion() {
        use super::{TimedColor, TimedCurve};
        use crate::motion::spring::ReducedMotionStyle;
        use bevy::color::Color;

        // A 10 s transition ends at 500 ms of simulated time in Scale mode.
        let mut curve = TimedCurve::new(0.0, 1.0, 10.0, EasingCurve::Linear);
        let _ = curve.step_styled(0.25, true, ReducedMotionStyle::Scale);
        assert!(
            (curve.value() - 0.5).abs() < 1e-6,
            "halfway at 250 ms: {}",
            curve.value()
        );
        assert!(!curve.is_complete());
        let _ = curve.step_styled(0.25, true, ReducedMotionStyle::Scale);
        assert!(
            curve.is_complete(),
            "10 s transition done at 500 ms simulated"
        );
        assert_eq!(curve.value(), 1.0);

        // Colours scale the same way.
        let mut color = TimedColor::new(Color::BLACK, Color::WHITE, 10.0, EasingCurve::Linear);
        let _ = color.step_styled(0.5, true, ReducedMotionStyle::Scale);
        assert!(color.is_complete());
        assert_eq!(color.value(), Color::WHITE);

        // Without reduced motion the style changes nothing.
        let mut plain = TimedCurve::new(0.0, 1.0, 10.0, EasingCurve::Linear);
        let _ = plain.step_styled(0.5, false, ReducedMotionStyle::Scale);
        assert!(!plain.is_complete());
        assert!((plain.value() - 0.05).abs() < 1e-6);
    }

    #[test]
    fn snap_style_is_byte_identical_to_legacy_step() {
        use super::TimedCurve;
        use crate::motion::spring::ReducedMotionStyle;

        // Snap + reduced motion snaps instantly, exactly like step().
        let mut styled = TimedCurve::new(0.0, 5.0, 10.0, EasingCurve::Linear);
        let mut legacy = styled;
        assert_eq!(
            styled.step_styled(0.001, true, ReducedMotionStyle::Snap),
            legacy.step(0.001, true)
        );
        assert_eq!(styled, legacy);
        assert_eq!(styled.value(), 5.0);

        // And without reduced motion both advance identically.
        let mut styled = TimedCurve::new(0.0, 5.0, 10.0, EasingCurve::Linear);
        let mut legacy = styled;
        assert_eq!(
            styled.step_styled(0.3, false, ReducedMotionStyle::Scale),
            legacy.step(0.3, false)
        );
        assert_eq!(styled, legacy);
    }

    #[test]
    fn settled_curve_and_color_stay_stable_under_further_steps() {
        use super::{TimedColor, TimedCurve};
        use crate::motion::spring::ReducedMotionStyle;
        use bevy::color::Color;

        // The completing step reports the change exactly once; every
        // later step on the settled curve is a no-op (the early-out
        // in `timed_step_core`) with the value pinned at the target.
        let mut curve = TimedCurve::new(0.0, 2.0, 0.1, EasingCurve::Linear);
        assert!(curve.step(0.1, false), "completing step changes the value");
        assert!(curve.is_complete());
        for _ in 0..3 {
            assert!(!curve.step(0.1, false), "settled steps report no change");
            assert_eq!(curve.value(), 2.0);
            assert_eq!(curve.elapsed_secs, 0.1);
        }
        // A curve constructed settled never reports a change either.
        let mut settled = TimedCurve::settled_at(3.0);
        assert!(!settled.step(1.0, false));
        assert_eq!(settled.value(), 3.0);
        // Reduced-motion snap on an already-settled curve is a no-op.
        assert!(!settled.step_styled(1.0, true, ReducedMotionStyle::Snap));

        let mut color = TimedColor::new(Color::BLACK, Color::WHITE, 0.1, EasingCurve::Linear);
        assert!(color.step(0.1, false));
        assert!(color.is_complete());
        for _ in 0..3 {
            assert!(!color.step(0.1, false));
            assert_eq!(color.value(), Color::WHITE);
        }
    }

    #[test]
    fn muted_accrual_advances_elapsed_without_pinning_completion() {
        use super::{TimedColor, TimedCurve};
        use crate::motion::spring::ReducedMotionStyle;
        use bevy::color::Color;

        // WP-27-3/ANIM-15: while muted the clock runs (elapsed
        // accrues, capped at the duration) but `completed` stays
        // false, so the first enabled step pins/reports the edge.
        let mut curve = TimedCurve::new(0.0, 1.0, 1.0, EasingCurve::Linear);
        curve.accrue_muted(0.25, false, ReducedMotionStyle::Scale);
        assert!((curve.elapsed_secs - 0.25).abs() < 1e-6);
        assert!(!curve.is_complete());
        curve.accrue_muted(5.0, false, ReducedMotionStyle::Scale);
        assert_eq!(curve.elapsed_secs, 1.0, "accrual caps at the duration");
        assert!(!curve.is_complete(), "the mute itself never completes");
        let _ = curve.step_styled(0.0, false, ReducedMotionStyle::Scale);
        assert!(curve.is_complete(), "the resume step pins completion");
        assert_eq!(curve.value(), 1.0);

        // Reduced-motion Scale accrues at the same 20x rate a step
        // would use; Snap accrual parks elapsed at the duration
        // (still unpinned until the resume step).
        let mut scaled = TimedCurve::new(0.0, 1.0, 10.0, EasingCurve::Linear);
        scaled.accrue_muted(0.25, true, ReducedMotionStyle::Scale);
        assert!((scaled.elapsed_secs - 5.0).abs() < 1e-6);
        let mut snapped = TimedCurve::new(0.0, 1.0, 10.0, EasingCurve::Linear);
        snapped.accrue_muted(0.001, true, ReducedMotionStyle::Snap);
        assert_eq!(snapped.elapsed_secs, 10.0);
        assert!(!snapped.is_complete());

        // Colours accrue identically.
        let mut color = TimedColor::new(Color::BLACK, Color::WHITE, 1.0, EasingCurve::Linear);
        color.accrue_muted(2.0, false, ReducedMotionStyle::Scale);
        assert_eq!(color.elapsed_secs, 1.0);
        assert!(!color.is_complete());
        let _ = color.step(0.0, false);
        assert!(color.is_complete());
        assert_eq!(color.value(), Color::WHITE);
    }

    #[test]
    fn preserve_behavior_ignores_reduced_motion() {
        use super::TimedConfig;
        use crate::motion::AnimationBehavior;

        let preserve =
            TimedConfig::new(1.0, EasingCurve::Linear).with_behavior(AnimationBehavior::Preserve);
        assert!(preserve.animations_enabled(true));
        assert!(preserve.animations_enabled(false));
        let normal = TimedConfig::new(1.0, EasingCurve::Linear);
        assert!(!normal.animations_enabled(true));
        assert!(normal.animations_enabled(false));
        assert_eq!(normal.behavior, AnimationBehavior::Normal);
    }
}
