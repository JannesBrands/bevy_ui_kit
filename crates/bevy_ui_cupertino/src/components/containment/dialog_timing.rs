//! Fixed-duration inset-animation timing for the alert dialog
//! (CUP-07), split from [`super`] for the file-size limit.
//!
//! The inherent impls here carry the builder timing setters and
//! the state's fixed-duration `advance` legs; the spring path and
//! the widget spawn stay in the parent module.

use super::super::modal_slide::advance_timed_leg;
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
    /// like the spring).
    ///
    /// With neither duration set the standard spring advances,
    /// byte-identical to the historical timing.
    #[must_use]
    pub fn advance(&mut self, dt_secs: f32, reduced_motion: bool) -> bool {
        let duration = if self.progress_spring.target == 0.0 {
            self.exit_duration
        } else {
            self.enter_duration
        };
        if let Some(duration) = duration {
            return advance_timed_leg(
                &mut self.progress_spring,
                self.timed_from,
                &mut self.timed_elapsed_secs,
                duration,
                dt_secs,
                reduced_motion,
                self.animation_curve,
            );
        }
        let mut modal = self.modal();
        let changed = modal.advance(dt_secs, reduced_motion);
        self.progress_spring = modal.progress_spring;
        changed
    }
}

impl CupertinoAlertDialog {
    /// Sets the fixed-duration entry animation.
    ///
    /// This applies Flutter's `insetAnimationDuration` to the
    /// presenting leg (CUP-07): the dialog eases to presented over
    /// `duration` along [`Self::animation_curve`] instead of
    /// following the standard spring. Unset (the default) keeps the
    /// spring timing.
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

    /// Sets the fixed-duration exit animation (CUP-07).
    ///
    /// The dismiss fade eases to zero over `duration` along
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

    /// Sets the easing curve of the fixed-duration legs.
    ///
    /// This uses Flutter's `insetAnimationCurve`. The curve is
    /// ignored while no duration is set and the standard spring
    /// drives the animation.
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
