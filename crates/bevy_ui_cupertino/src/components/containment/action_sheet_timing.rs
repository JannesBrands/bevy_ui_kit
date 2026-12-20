//! Fixed-duration inset-animation timing for the action sheet
//! (CUP-07), split from [`super`] for the
//! file-size limit.
//!
//! The inherent impls here carry the builder timing setters, the
//! state's progress/lifecycle helpers, and its fixed-duration
//! `advance` legs; the spring path and the widget spawn stay in
//! the parent module.

use super::{CupertinoActionSheet, CupertinoActionSheetState};
use bevy::color::Color;
use bevy_ui_foundation::EasingCurve;
use std::time::Duration;

impl CupertinoActionSheetState {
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
    /// Current entry progress in `0.0..=1.0`.
    #[must_use]
    pub const fn progress(&self) -> f32 {
        self.modal().progress()
    }

    /// Downward translation of the layout as a percent of its own height:
    /// 100% (off-screen) entering, 0% presented, 100% reversed on dismiss.
    #[must_use]
    pub fn translate_y_percent(&self) -> f32 {
        (1.0 - self.progress()) * 100.0
    }

    /// Barrier colour at the current progress.
    #[must_use]
    pub fn barrier(&self) -> Color {
        self.modal().barrier()
    }

    /// Starts the reverse slide down.
    ///
    /// Only starts the animation: the settled-dismissed event
    /// ([`CupertinoActionSheetDismissed`](crate::CupertinoActionSheetDismissed)) fires from the step system
    /// once the spring settles at `0`, and picking/tabbing are
    /// disabled for the exit. The sheet is never auto-despawned.
    pub const fn dismiss(&mut self) {
        self.dismissed_reported = false;
        self.exit_interaction_off = false;
        let mut modal = self.modal();
        modal.dismiss();
        self.progress_spring = modal.progress_spring;
        self.timed_from = self.progress_spring.value;
        self.timed_elapsed_secs = 0.0;
    }

    /// Restarts the slide-up entry.
    pub const fn present(&mut self) {
        self.dismissed_reported = false;
        self.exit_interaction_off = false;
        let mut modal = self.modal();
        modal.present();
        self.progress_spring = modal.progress_spring;
        self.timed_from = self.progress_spring.value;
        self.timed_elapsed_secs = 0.0;
    }

    /// Whether the reverse exit has settled at `0` (the
    /// settled-dismissed event is due on the next step pass).
    #[must_use]
    pub fn is_settled_closed(&self) -> bool {
        self.modal().is_settled_closed()
    }
}

impl CupertinoActionSheet {
    /// Sets the fixed-duration entry animation (CUP-07): the sheet
    /// eases to presented over `duration` along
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
    /// slide eases to rest over `duration` along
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

    /// Sets both fixed-duration legs at once (CUP-07).
    #[must_use]
    pub const fn animation_duration(mut self, duration: Duration) -> Self {
        self.enter_duration = Some(duration);
        self.exit_duration = Some(duration);
        self
    }

    /// Sets the easing curve of the fixed-duration legs; ignored
    /// while no duration is set and the standard spring drives the
    /// animation.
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
