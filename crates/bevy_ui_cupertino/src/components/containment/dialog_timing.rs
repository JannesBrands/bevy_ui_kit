//! Fixed-duration inset-animation timing for the alert dialog
//! (CUP-07), split from [`super`] for the file-size limit.
//!
//! The inherent impls here carry the builder timing setters and
//! the state's fixed-duration `advance` legs; the spring path and
//! the widget spawn stay in the parent module.

use super::{CupertinoAlertDialog, CupertinoAlertDialogState};
use bevy_ui_foundation::EasingCurve;
use std::time::Duration;

impl CupertinoAlertDialogState {
    /// Advances the entry/exit animation and reports whether
    /// progress changed.
    ///
    /// With a fixed [`Self::enter_duration`] / [`Self::exit_duration`]
    /// for the current leg (CUP-07), progress eases from the leg's
    /// start value to its target over that duration along
    /// [`Self::animation_curve`] (snapping under reduced motion,
    /// like the spring); with neither duration set the standard
    /// spring advances, byte-identical to the historical timing.
    #[must_use]
    pub fn advance(&mut self, dt_secs: f32, reduced_motion: bool) -> bool {
        let duration = if self.progress_spring.target == 0.0 {
            self.exit_duration
        } else {
            self.enter_duration
        };
        if let Some(duration) = duration {
            return self.advance_timed(duration, dt_secs, reduced_motion);
        }
        let mut modal = self.modal();
        let changed = modal.advance(dt_secs, reduced_motion);
        self.progress_spring = modal.progress_spring;
        changed
    }

    /// Advances one fixed-duration leg (see [`Self::advance`]) and
    /// reports whether progress changed. The spring value carries
    /// the eased progress and its velocity reads `0`, so the
    /// settled checks (`value` within epsilon of `target` at rest)
    /// fire exactly at completion.
    fn advance_timed(&mut self, duration: Duration, dt_secs: f32, reduced_motion: bool) -> bool {
        let before = self.progress();
        let target = self.progress_spring.target;
        if reduced_motion {
            self.progress_spring.value = target;
            self.progress_spring.velocity = 0.0;
            self.timed_elapsed_secs = duration.as_secs_f32();
            return self.progress().to_bits() != before.to_bits();
        }
        if dt_secs.is_finite() && dt_secs > 0.0 {
            self.timed_elapsed_secs += dt_secs;
        }
        let total = duration.as_secs_f32();
        let local = if total > 0.0 {
            (self.timed_elapsed_secs / total).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let eased = self.animation_curve.ease(local);
        self.progress_spring.value = (target - self.timed_from).mul_add(eased, self.timed_from);
        self.progress_spring.velocity = 0.0;
        if local >= 1.0 {
            self.progress_spring.value = target;
        }
        self.progress().to_bits() != before.to_bits()
    }
}

impl CupertinoAlertDialog {
    /// Sets the fixed-duration entry animation (Flutter's
    /// `insetAnimationDuration` applied to the presenting leg,
    /// CUP-07): the dialog eases to presented over `duration` along
    /// [`Self::animation_curve`] instead of following the standard
    /// spring. Unset (the default) keeps the spring timing.
    #[must_use]
    pub const fn enter_duration(mut self, duration: Duration) -> Self {
        self.enter_duration = Some(duration);
        self
    }

    /// Returns the configured fixed entry duration, if any.
    #[must_use]
    pub const fn enter_duration_value(&self) -> Option<Duration> {
        self.enter_duration
    }

    /// Sets the fixed-duration exit animation (CUP-07): the dismiss
    /// fade eases to zero over `duration` along
    /// [`Self::animation_curve`]. Unset (the default) keeps the
    /// spring timing.
    #[must_use]
    pub const fn exit_duration(mut self, duration: Duration) -> Self {
        self.exit_duration = Some(duration);
        self
    }

    /// Returns the configured fixed exit duration, if any.
    #[must_use]
    pub const fn exit_duration_value(&self) -> Option<Duration> {
        self.exit_duration
    }

    /// Sets both fixed-duration legs at once (Flutter's single
    /// `insetAnimationDuration`, CUP-07).
    #[must_use]
    pub const fn animation_duration(mut self, duration: Duration) -> Self {
        self.enter_duration = Some(duration);
        self.exit_duration = Some(duration);
        self
    }

    /// Sets the easing curve of the fixed-duration legs (Flutter's
    /// `insetAnimationCurve`); ignored while no duration is set and
    /// the standard spring drives the animation.
    #[must_use]
    pub const fn animation_curve(mut self, curve: EasingCurve) -> Self {
        self.animation_curve = curve;
        self
    }

    /// Returns the configured animation curve (meaningful only with
    /// a fixed duration; see [`Self::enter_duration_value`]).
    #[must_use]
    pub const fn animation_curve_value(&self) -> EasingCurve {
        self.animation_curve
    }
}
