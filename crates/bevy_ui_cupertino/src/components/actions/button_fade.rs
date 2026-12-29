//! Button press-fade state machine: the queued
//! press/release legs and their controller-value rendering,
//! split from [`super::button`] for the file-size limit.

use super::button::{
    CUPERTINO_BUTTON_PRESS_FADE_SECS, CUPERTINO_BUTTON_PRESSED_OPACITY,
    CUPERTINO_BUTTON_RELEASE_FADE_SECS,
};
use bevy::ecs::component::Component;
use bevy_ui_foundation::numeric::positive_or;
use bevy_ui_foundation::{EasingCurve, TimedCurve};

/// A queued press/release fade waiting for the running fade to finish.
///
/// Flutter's `_animate` (`button.dart:426-447`) is a no-op while the
/// controller is animating; its `TickerFuture.then` re-reads the held
/// state on completion and starts the leg for the then-current target.
/// This single slot is that re-read: the latest target requested while
/// a fade runs replaces any earlier queued target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CupertinoButtonPendingFade {
    /// Opacity the queued fade heads to.
    pub target: f32,
    /// Queued leg duration in seconds (120 ms press / 180 ms release).
    pub duration_secs: f32,
    /// Inner leg curve (the [`EasingCurve::Decelerate`] shell is
    /// applied over it in [`CupertinoButtonState::advance`]).
    pub curve: EasingCurve,
}

/// Press/fade state of a [`super::button::CupertinoButton`].
///
/// The state machine is pure ECS data: pointer observers start a fade and
/// [`crate::components::actions::step_cupertino_button_fades_system`]
/// advances [`Self::opacity`] toward [`Self::target_opacity`].
///
/// [`crate::foundation::UiOpacity`] is kept in sync for the opacity
/// propagation primitive. A target requested while a fade is running is
/// queued in [`Self::pending_fade`] and starts only once the running
/// fade completes (Flutter's `_animate`/`ticker.then`,
/// `button.dart:426-447`).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent press/hold/long-press lifecycle flags mirroring Flutter's button state"
)]
pub struct CupertinoButtonState {
    /// `true` while the primary pointer holds the button.
    pub pressed: bool,
    /// `true` while the pointer is inside the button bounds.
    pub inside: bool,
    /// Current opacity in `0.0..=1.0`.
    pub opacity: f32,
    /// Active press/release fade (120 ms press fade, 180 ms release fade).
    ///
    /// The curve interpolates Flutter's controller *value* (0 at
    /// rest, 1 fully pressed), not the rendered opacity: the
    /// rendered [`Self::opacity`] is `1 + (pressed_opacity − 1) ·
    /// decelerate(value)` (`button.dart:342-349`), so the release
    /// leg decelerates from the pressed value instead of
    /// re-accelerating out of the pressed opacity.
    pub fade: TimedCurve,
    /// Pressed opacity recorded by the latest [`Self::press`] (the
    /// render endpoint for controller value 1).
    pub pressed_opacity: f32,
    /// Target queued behind the running fade, if any (see the type
    /// docs); promoted by [`Self::advance`] at fade completion.
    pub pending_fade: Option<CupertinoButtonPendingFade>,
    /// `true` while the pointer is held down (the tap is in progress),
    /// even when a slop excursion has temporarily un-pressed the button.
    ///
    /// Cleared by release/cancel; gates the slop re-press.
    pub held: bool,
    /// `true` once this hold phase emitted
    /// [`super::button::CupertinoButtonLongPress`]; suppresses the click activation
    /// belonging to this hold and any repeat long-press emission.
    ///
    /// The flag is *not* cleared by [`Self::release`]/[`Self::cancel`]:
    /// the click `GestureActivated` for the hold can only be recognised
    /// (and consumed) while it is still set.
    ///
    /// It is cleared by that consumption, by the tap-cancelled observer
    /// (no click follows a cancelled tap), by the pointer drag-end
    /// observer (the press fully ended; any follow-up click was already
    /// dispatched), or by the next press ([`Self::press`]).
    ///
    /// A keyboard/semantic activation after the hold therefore fires
    /// exactly once the token is gone.
    pub long_press_emitted: bool,
}

impl Default for CupertinoButtonState {
    fn default() -> Self {
        Self {
            pressed: false,
            inside: true,
            opacity: 1.0,
            fade: TimedCurve::settled_at(0.0),
            pressed_opacity: CUPERTINO_BUTTON_PRESSED_OPACITY,
            pending_fade: None,
            held: false,
            long_press_emitted: false,
        }
    }
}

/// Rendered opacity for a controller `value` (0 at rest, 1 fully
/// pressed): Flutter shapes the controller value with
/// `Curves.decelerate` and interpolates toward the pressed opacity
/// (`button.dart:342-349`).
fn rendered_opacity_for(value: f32, pressed_opacity: f32) -> f32 {
    (pressed_opacity - 1.0).mul_add(EasingCurve::Decelerate.ease(value), 1.0)
}

/// Controller value whose rendered opacity is `target`.
fn controller_value_for(target: f32, pressed_opacity: f32) -> f32 {
    let range = 1.0 - pressed_opacity;
    if range.abs() <= f32::EPSILON {
        return 0.0;
    }
    ((1.0 - target) / range).clamp(0.0, 1.0)
}

impl CupertinoButtonState {
    /// Accrues muted fade time without writing opacity, promoting a
    /// queued fade, or reporting completion (WP-27-3/C-L16, ANIM-15).
    ///
    /// The running leg's clock keeps running while the button sits
    /// under a disabled `TickerMode` gate; the resume step applies the
    /// accrued delta and promotes any queued leg exactly like a
    /// resumed Flutter ticker.
    pub fn advance_muted(&mut self, delta_secs: f32, reduced_motion: bool) {
        if !self.active_fade_in_flight() {
            return;
        }
        if reduced_motion || !delta_secs.is_finite() {
            self.fade.accrue_muted(
                0.0,
                true,
                crate::foundation::motion::ReducedMotionStyle::Snap,
            );
        } else if delta_secs > 0.0 {
            self.fade.accrue_muted(
                delta_secs,
                false,
                crate::foundation::motion::ReducedMotionStyle::Snap,
            );
        }
    }

    /// Returns `true` while the active leg itself is still in flight
    /// (a queued leg alone does not count until it is promoted).
    fn active_fade_in_flight(&self) -> bool {
        if self.fade.is_complete() {
            return false;
        }
        let value = self.fade.value();
        value.to_bits() != self.fade.to.to_bits()
            || rendered_opacity_for(value, self.pressed_opacity).to_bits() != self.opacity.to_bits()
    }

    /// Returns `true` while a fade is still in flight, queued leg
    /// included.
    #[must_use]
    pub fn is_fading(&self) -> bool {
        self.active_fade_in_flight() || self.pending_fade.is_some()
    }

    /// Opacity the active fade is heading to.
    #[must_use]
    pub fn target_opacity(&self) -> f32 {
        rendered_opacity_for(self.fade.to, self.pressed_opacity)
    }

    /// Opacity the queued fade will head to once the running fade
    /// completes, or `None` when no target is queued.
    #[must_use]
    pub const fn pending_target_opacity(&self) -> Option<f32> {
        match self.pending_fade {
            Some(pending) => Some(pending.target),
            None => None,
        }
    }

    /// Starts a fade from the current opacity to `target`.
    ///
    /// While a fade is running the running leg is *not* replaced
    /// (Flutter's `_animate` returns early while animating,
    /// `button.dart:427-429`): the request is queued in
    /// [`Self::pending_fade`] — latest target wins, and a request for
    /// the running leg's own target clears the queue — and
    /// [`Self::advance`] promotes it when the running leg completes.
    ///
    /// At rest the fade starts immediately, as before.
    fn start_fade(&mut self, target: f32, duration: f32, curve: EasingCurve) {
        let target = target.clamp(0.0, 1.0);
        let value_target = controller_value_for(target, self.pressed_opacity);
        if self.active_fade_in_flight() {
            self.pending_fade = if value_target.to_bits() == self.fade.to.to_bits() {
                None
            } else {
                Some(CupertinoButtonPendingFade {
                    target,
                    duration_secs: duration.max(0.0),
                    curve,
                })
            };
            return;
        }
        self.pending_fade = None;
        self.fade = TimedCurve::new(self.fade.value(), value_target, duration.max(0.0), curve);
    }

    /// Starts the press fade toward `pressed_opacity`.
    pub fn press(&mut self, pressed_opacity: f32) {
        if self.pressed {
            return;
        }
        self.pressed_opacity = pressed_opacity;
        self.pressed = true;
        self.held = true;
        self.inside = true;
        self.start_fade(
            pressed_opacity,
            CUPERTINO_BUTTON_PRESS_FADE_SECS,
            EasingCurve::EmphasizedCubic,
        );
    }

    /// Ends the press and returns `true` when the release is a valid
    /// press release.
    ///
    /// The release is valid when the pointer is still inside and the
    /// press is live; a slop excursion that un-pressed the button
    /// makes the release inert.
    ///
    /// The return value only reports the press validity for
    /// pure-state callers: the *activation* itself is emitted solely
    /// from the `GestureActivated` observer (F-14), never from the
    /// release.
    ///
    /// [`Self::long_press_emitted`] deliberately survives the release
    /// (see its documentation): the click activation belonging to
    /// this hold still has to be recognised and consumed, and only
    /// then may a later keyboard/semantic activation fire.
    #[must_use]
    pub fn release(&mut self) -> bool {
        let was_held = self.pressed || self.held;
        if !was_held {
            return false;
        }
        let activated = self.inside && self.pressed;
        self.pressed = false;
        self.held = false;
        self.start_fade(
            1.0,
            CUPERTINO_BUTTON_RELEASE_FADE_SECS,
            EasingCurve::EaseOutCubic,
        );
        activated
    }

    /// Cancels the press (drag-away or pointer cancel) and restores
    /// opacity.
    ///
    /// Like [`Self::release`], this does not clear
    /// [`Self::long_press_emitted`] (see its documentation); the
    /// tap-cancelled observer clears it because no click activation
    /// follows a cancelled tap.
    pub fn cancel(&mut self) {
        let was_held = self.pressed || self.held;
        if !was_held {
            return;
        }
        self.pressed = false;
        self.held = false;
        self.start_fade(
            1.0,
            CUPERTINO_BUTTON_RELEASE_FADE_SECS,
            EasingCurve::EaseOutCubic,
        );
    }

    /// Updates the inside/outside flag while held (exact-bounds mode).
    pub fn set_inside(&mut self, inside: bool, pressed_opacity: f32) {
        self.set_inside_with_slop(inside, pressed_opacity, 0.0);
    }

    /// Updates the inside/outside flag while held, with tap-move slop.
    ///
    /// `inside` is computed against the bounds inflated by `press_slop`
    /// (the caller inflates). Moving outside un-presses and fades back;
    /// with a positive slop the hold stays alive (`held`) so moving back
    /// inside re-presses (Flutter's `_handleTapMove` re-held-down flip,
    /// `button.dart:392-416`). With zero slop the tap is abandoned, as
    /// before.
    pub fn set_inside_with_slop(&mut self, inside: bool, pressed_opacity: f32, press_slop: f32) {
        if self.inside == inside {
            return;
        }
        self.inside = inside;
        if inside {
            if self.held && !self.pressed && press_slop > 0.0 {
                self.pressed = true;
                self.start_fade(
                    pressed_opacity,
                    CUPERTINO_BUTTON_PRESS_FADE_SECS,
                    EasingCurve::EmphasizedCubic,
                );
            }
        } else if self.pressed {
            self.pressed = false;
            if press_slop <= 0.0 {
                self.held = false;
            }
            self.start_fade(
                1.0,
                CUPERTINO_BUTTON_RELEASE_FADE_SECS,
                EasingCurve::EaseOutCubic,
            );
        }
    }

    /// Advances the active fade by `delta_secs`.
    ///
    /// The press fade (120 ms) uses `Curves.easeInOutCubicEmphasized` and the
    /// release/cancel fade (180 ms) uses `Curves.easeOutCubic` as the
    /// inner `animateTo` curves, mirroring Flutter's `_animate`
    /// (`button.dart:426-447`).
    ///
    /// The legs interpolate the controller value; the rendered
    /// opacity shapes that value with the controller's outer
    /// `Curves.decelerate` (`button.dart:342-349`), so the release
    /// leg decelerates out of the pressed value instead of
    /// re-accelerating from the pressed opacity.
    ///
    /// When the running leg completes, a queued target
    /// ([`Self::pending_fade`]) is promoted in the same call and the
    /// leftover delta carries into it, so a press released mid-fade
    /// first finishes dimming to the pressed opacity and only then
    /// fades back — Flutter's `ticker.then` re-check
    /// (`button.dart:441-446`).
    ///
    /// Under reduced motion (or an infinite delta, the no-clock
    /// signal) the whole queue snaps through.
    ///
    /// Returns `true` when the opacity changed. A zero-duration fade — or any
    /// fade under reduced motion — snaps to its target immediately.
    #[must_use]
    pub fn advance(&mut self, delta_secs: f32, reduced_motion: bool) -> bool {
        let before = self.opacity;
        // A leg completed by muted accrual carries its endpoint in
        // the curve but not yet in `opacity` (muted passes never
        // write it); refresh the rendered value before the loop so
        // the settle/promotion checks below see the landed state.
        if self.fade.is_complete() {
            self.opacity = rendered_opacity_for(self.fade.value(), self.pressed_opacity);
        }
        // An infinite delta is how the step system signals "no clock": snap
        // to the target, exactly like reduced motion.
        let snap = reduced_motion || delta_secs == f32::INFINITY;
        let mut remaining = positive_or(delta_secs, 0.0);
        loop {
            if !self.active_fade_in_flight() {
                // Settled leg: promote a queued target (started at this
                // leg's endpoint) or stop. A queued target equal to the
                // settled endpoint is dropped, like Flutter's re-check.
                let Some(pending) = self.pending_fade.take() else {
                    break;
                };
                if controller_value_for(pending.target, self.pressed_opacity).to_bits()
                    == self.fade.to.to_bits()
                {
                    break;
                }
                self.fade = TimedCurve::new(
                    self.fade.value(),
                    controller_value_for(pending.target, self.pressed_opacity),
                    pending.duration_secs,
                    pending.curve,
                );
                self.opacity = rendered_opacity_for(self.fade.value(), self.pressed_opacity);
                continue;
            }
            let elapsed_before = self.fade.elapsed_secs;
            let _ = self.fade.step(remaining, snap);
            self.opacity = rendered_opacity_for(self.fade.value(), self.pressed_opacity);
            if !self.fade.is_complete() {
                break;
            }
            if !snap {
                let consumed = (self.fade.elapsed_secs - elapsed_before).max(0.0);
                remaining = (remaining - consumed).max(0.0);
            }
            // Completed: loop to promote any queued leg (with the
            // leftover delta above, or snapped under reduced motion).
        }
        self.opacity.to_bits() != before.to_bits()
    }
}
