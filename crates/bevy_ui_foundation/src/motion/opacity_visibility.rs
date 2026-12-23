//! Opacity and visibility animations: Flutter's `AnimatedOpacity` and the
//! `AnimatedSwitcher`/`FadeTransition` combination as [`AnimatedVisibility`],
//! driven by spring or timed-curve state components.

use super::curve::EasingCurve;
use super::driver::{MotionDriver, SpringDescription};
use super::helpers::animated_driver_builder;
use super::helpers::{sanitize_duration, spawn_children};
use super::spring::{ReducedMotionStyle, SpringScalar};
use super::timed::TimedCurve;
use crate::core::{AnyUiElement, IntoUiElement, UiStyle};
use crate::display::UiOpacity;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::ui::Display;

/// Spring- or timed-curve-driven local opacity for an [`AnimatedOpacity`] container.
///
/// May share an entity with [`crate::motion::AnimatedBoxState`]: the opacity state writes
/// [`UiOpacity`] while the box state writes `Node`/`BackgroundColor`, so both
/// advance independently.
#[derive(Component, Debug, Clone)]
pub struct AnimatedOpacityState {
    /// Spring driving [`UiOpacity`] in `0.0..=1.0`.
    pub opacity: SpringScalar,
    /// Timed curve overriding the opacity spring.
    pub timed: Option<TimedCurve>,
    /// Builder-selected driver (WP-1): timed retargets start timed
    /// transitions, spring retargets move the spring shaped by the
    /// driver's [`SpringDescription`].
    pub driver: MotionDriver,
    /// Pure completion-emission flag (`onEnd`); never changes the driver.
    pub emit_on_end: bool,
    /// `true` while a timed opacity retarget awaits its single
    /// completion report (WP-23-2/ANIM-02: set unconditionally on every
    /// timed retarget, including zero-duration ones born completed —
    /// the step's completion edge alone cannot see those).
    pub timed_pending: bool,
}

impl Default for AnimatedOpacityState {
    fn default() -> Self {
        Self {
            opacity: SpringScalar::new(1.0),
            timed: None,
            driver: MotionDriver::default(),
            emit_on_end: true,
            timed_pending: false,
        }
    }
}

impl AnimatedOpacityState {
    /// Installs a timed driver used by [`Self::set_target`].
    pub const fn set_duration_curve(&mut self, duration_secs: f32, curve: EasingCurve) {
        self.driver = MotionDriver::timed(duration_secs, curve);
    }

    /// Installs the builder-selected [`MotionDriver`]; see
    /// [`Self::set_duration_curve`] for the timed form.
    pub const fn set_driver(&mut self, driver: MotionDriver) {
        self.driver = driver;
    }

    /// Restores the spring driver and pins the spring to the rendered opacity.
    pub fn clear_duration_curve(&mut self) {
        self.driver = MotionDriver::default();
        let value = self.value();
        self.timed = None;
        self.timed_pending = false;
        self.opacity.value = value;
        self.opacity.target = value;
        self.opacity.velocity = 0.0;
    }

    /// Retargets the animated opacity, clamped into `0.0..=1.0`.
    ///
    /// Clears any timed opacity curve so the latest call wins — unless a
    /// timed config is installed, in which case a timed transition is
    /// started (same-target retargets are ignored).
    pub fn set_target(&mut self, opacity: f32) {
        if let MotionDriver::Timed {
            duration_secs,
            curve,
        } = self.driver
        {
            self.set_timed(opacity, duration_secs, curve);
            return;
        }
        self.timed = None;
        self.timed_pending = false;
        self.opacity.set_target(UiStyle::sanitize_opacity(opacity));
        self.driver.apply_spring(&mut self.opacity);
    }

    /// Animates opacity with a `Duration` + [`EasingCurve`] transition.
    ///
    /// This is the `AnimatedOpacity(duration: ..., curve: ...)` equivalent.
    /// Retargeting to the unchanged target does not restart the curve.
    pub fn set_timed(&mut self, opacity: f32, duration_secs: f32, curve: EasingCurve) {
        let target = UiStyle::sanitize_opacity(opacity);
        if self
            .timed
            .as_ref()
            .is_some_and(|timed| timed.targets_same(target))
        {
            return;
        }
        let from = self.value();
        self.timed = Some(TimedCurve::new(from, target, duration_secs, curve));
        // Unconditional (WP-23-2/ANIM-02): a zero-duration (or
        // reduced-motion-snapped) curve may already read completed
        // here; the pending flag is what lets the step emit `onEnd`
        // exactly once for it (Flutter sets the completed status
        // synchronously in its zero-duration branch,
        // `animation/animation_controller.dart:672-682`).
        self.timed_pending = true;
    }

    /// Current rendered opacity, preferring the timed curve.
    #[must_use]
    pub fn value(&self) -> f32 {
        self.timed
            .as_ref()
            .map_or(self.opacity.value, TimedCurve::value)
    }

    /// Advances the spring and optional timed curve.
    ///
    /// Returns `true` exactly once per timed retarget: when the curve
    /// is complete and the group was pending (zero-duration curves are
    /// born completed, so the pending flag — not the completion edge —
    /// carries them) or was incomplete before this step (the legacy
    /// edge for directly assigned curves).
    ///
    /// Springs keep the reduced-motion snap boolean in both styles
    /// (documented WP-1 deviation: a spring has no Flutter duration to
    /// scale); timed curves honour `style` via
    /// [`TimedCurve::step_styled`].
    pub(super) fn step(
        &mut self,
        dt_secs: f32,
        reduced_motion: bool,
        style: ReducedMotionStyle,
    ) -> bool {
        let _ = self.opacity.step(dt_secs, reduced_motion);
        if let Some(curve) = self.timed.as_mut() {
            let was_incomplete = !curve.completed;
            let _ = curve.step_styled(dt_secs, reduced_motion, style);
            if curve.completed && (was_incomplete || self.timed_pending) {
                self.timed_pending = false;
                return true;
            }
        }
        false
    }

    /// Accrues muted elapsed time without completing anything
    /// (WP-27-3/C-L16, ANIM-15); see `AnimatedBoxState::accrue_muted`.
    pub(super) fn accrue_muted(
        &mut self,
        dt_secs: f32,
        reduced_motion: bool,
        style: ReducedMotionStyle,
    ) {
        let _ = self.opacity.step(dt_secs, reduced_motion);
        if let Some(curve) = self.timed.as_mut() {
            curve.accrue_muted(dt_secs, reduced_motion, style);
        }
    }
}

/// Opacity container mirroring Flutter's `AnimatedOpacity`.
pub struct AnimatedOpacity {
    /// Initial local opacity in `0.0..=1.0`.
    initial: f32,
    /// Layout and visual style of the opacity node.
    style: UiStyle,
    /// Queued children rendered under the opacity node.
    children: Vec<AnyUiElement>,
    /// Builder-selected motion driver installed on the spawned state.
    driver: MotionDriver,
    /// Pure completion-emission flag (`onEnd`); never changes the driver.
    emit_on_end: bool,
}

impl AnimatedOpacity {
    /// Creates an opacity container starting at `opacity` (clamped into `0.0..=1.0`).
    ///
    /// A [`UiStyle`] opacity set through `Styled::opacity` is multiplied in, so
    /// both authored values contribute to the start state.
    #[must_use]
    pub fn new(opacity: f32, duration_secs: f32) -> Self {
        Self {
            initial: UiStyle::sanitize_opacity(opacity),
            style: UiStyle::default(),
            children: Vec::new(),
            driver: MotionDriver::timed(duration_secs, EasingCurve::Linear),
            emit_on_end: true,
        }
    }

    /// Creates an opacity container whose later retargets run on the
    /// given spring description instead of a timed transition.
    #[must_use]
    pub fn new_spring(opacity: f32, spring: SpringDescription) -> Self {
        Self {
            initial: UiStyle::sanitize_opacity(opacity),
            style: UiStyle::default(),
            children: Vec::new(),
            driver: MotionDriver::spring(spring),
            emit_on_end: true,
        }
    }
}

animated_driver_builder!(AnimatedOpacity);

impl IntoUiElement for AnimatedOpacity {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            initial,
            style,
            children,
            driver,
            emit_on_end,
        } = self;
        let local = style
            .opacity
            .map_or(initial, |extra| (initial * extra).clamp(0.0, 1.0));
        let entity = style.spawn_node_entity(commands, parent);
        commands.entity(entity).insert((
            UiOpacity(local),
            AnimatedOpacityState {
                opacity: SpringScalar::new(local),
                timed: None,
                driver,
                emit_on_end,
                timed_pending: false,
            },
        ));
        spawn_children(children, commands, entity);
        entity
    }
}

/// Spring-driven visibility toggle for an [`AnimatedVisibility`] container.
#[derive(Component, Debug, Clone)]
pub struct AnimatedVisibilityState {
    /// Whether the node should currently be visible.
    pub visible: bool,
    /// Spring driving both [`UiOpacity`] and the hidden threshold.
    pub progress: SpringScalar,
    /// Display mode restored while the node is visible.
    pub visible_display: Display,
}

impl Default for AnimatedVisibilityState {
    fn default() -> Self {
        Self {
            visible: true,
            progress: SpringScalar::new(1.0),
            visible_display: Display::Flex,
        }
    }
}

impl AnimatedVisibilityState {
    /// Shows or hides the node by retargeting its opacity spring.
    ///
    /// Hiding animates the node out before `Display::None` is applied, so the
    /// exit transition is visible; showing restores the display mode immediately.
    pub const fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
        self.progress.set_target(if visible { 1.0 } else { 0.0 });
    }
}

/// Authored style opacity that is multiplied into an [`AnimatedVisibility`]
/// container's animated progress.
///
/// Kept as a separate component (instead of a new
/// [`AnimatedVisibilityState`] field) so existing struct literals stay source
/// compatible. Spawned automatically by [`AnimatedVisibility`].
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct AnimatedVisibilityStyle {
    /// Static opacity applied on top of the visibility progress.
    pub base_opacity: f32,
}

impl Default for AnimatedVisibilityStyle {
    fn default() -> Self {
        Self { base_opacity: 1.0 }
    }
}

/// Optional timed override for an [`AnimatedVisibility`] container.
///
/// This adds Flutter's `AnimatedSwitcher(duration:, switchInCurve:)` behaviour
/// on top of the spring-driven [`AnimatedVisibilityState`]. Hosts keep using
/// [`AnimatedVisibilityState::set_visible`] for the logical state and start the
/// duration-based fade here:
///
/// ```ignore
/// let current = state.progress.value;
/// state.set_visible(false);
/// timed.set_visible(false, current, 0.3, EasingCurve::EaseInOut);
/// ```
#[derive(Component, Debug, Clone)]
pub struct AnimatedVisibilityTimed {
    /// Active timed curve, if any.
    pub curve: Option<TimedCurve>,
    /// Duration used when hiding (`AnimatedSwitcher.reverseDuration`).
    ///
    /// `None` reuses the forward duration passed to [`Self::set_visible`].
    pub reverse_duration_secs: Option<f32>,
    /// Curve used when hiding (`AnimatedSwitcher.switchOutCurve`).
    ///
    /// `None` reuses the forward curve passed to [`Self::set_visible`].
    pub switch_out_curve: Option<EasingCurve>,
    /// Builder-selected driver (T053/WP-1).
    ///
    /// When it is a timed driver, the step system starts a timed fade on
    /// the next frame after [`AnimatedVisibilityState::set_visible`]
    /// flips the logical state, so hosts keep using the existing spring
    /// setter API. This lives here — not on [`AnimatedVisibilityState`] —
    /// because external crates build that state with struct literals.
    pub driver: MotionDriver,
    /// Pure completion-emission flag (`onEnd`); never changes the driver.
    pub emit_on_end: bool,
    /// Last logical visibility the timed fade was started/synced for; the
    /// edge the system watches. `None` syncs without fading (first sight).
    pub tracked_visible: Option<bool>,
    /// `true` while a timed fade awaits its single completion report
    /// (WP-23-2/ANIM-02: set unconditionally on every timed fade start,
    /// including zero-duration ones born completed).
    pub timed_pending: bool,
}

impl Default for AnimatedVisibilityTimed {
    fn default() -> Self {
        Self {
            curve: None,
            reverse_duration_secs: None,
            switch_out_curve: None,
            driver: MotionDriver::default(),
            emit_on_end: true,
            tracked_visible: None,
            timed_pending: false,
        }
    }
}

impl AnimatedVisibilityTimed {
    /// Starts a duration-based fade towards `visible`, retargeting from `current`.
    ///
    /// Hiding uses [`Self::reverse_duration_secs`] and
    /// [`Self::switch_out_curve`] when they are configured, mirroring
    /// `AnimatedSwitcher`'s outgoing transition. Retargeting to the target
    /// already being animated towards is ignored (no restart).
    pub fn set_visible(
        &mut self,
        visible: bool,
        current: f32,
        duration_secs: f32,
        curve: EasingCurve,
    ) {
        let (duration_secs, curve) = if visible {
            (duration_secs, curve)
        } else {
            (
                self.reverse_duration_secs.unwrap_or(duration_secs),
                self.switch_out_curve.unwrap_or(curve),
            )
        };
        let target = if visible { 1.0 } else { 0.0 };
        if self
            .curve
            .as_ref()
            .is_some_and(|curve| curve.targets_same(target))
        {
            self.tracked_visible = Some(visible);
            return;
        }
        self.tracked_visible = Some(visible);
        self.curve = Some(TimedCurve::new(
            UiStyle::sanitize_opacity(current),
            target,
            sanitize_duration(duration_secs),
            curve,
        ));
        // Unconditional (WP-23-2/ANIM-02): a zero-duration fade is born
        // completed; only this flag lets the step report it once.
        self.timed_pending = true;
    }

    /// Installs a timed driver with an explicit duration/curve. The next
    /// logical visibility flip starts a timed fade (see [`Self::driver`]).
    pub const fn set_duration_curve(&mut self, duration_secs: f32, curve: EasingCurve) {
        self.driver = MotionDriver::timed(duration_secs, curve);
    }

    /// Installs the builder-selected [`MotionDriver`].
    pub const fn set_driver(&mut self, driver: MotionDriver) {
        self.driver = driver;
    }

    /// Sets the duration used when hiding (`AnimatedSwitcher.reverseDuration`).
    #[must_use]
    pub const fn reverse_duration(mut self, duration_secs: f32) -> Self {
        self.reverse_duration_secs = Some(sanitize_duration(duration_secs));
        self
    }

    /// Sets the curve used when hiding (`AnimatedSwitcher.switchOutCurve`).
    #[must_use]
    pub const fn switch_out_curve(mut self, curve: EasingCurve) -> Self {
        self.switch_out_curve = Some(curve);
        self
    }

    /// Clears the timed override so the spring takes over again.
    pub const fn clear(&mut self) {
        self.curve = None;
        self.timed_pending = false;
    }

    /// Current timed progress, if a curve is active.
    #[must_use]
    pub fn value(&self) -> Option<f32> {
        self.curve.as_ref().map(TimedCurve::value)
    }

    /// Advances the timed curve and reports whether it completed during
    /// this step. Exactly once per fade: pending (zero-duration fades
    /// are born completed) or the was-incomplete legacy edge.
    pub(super) fn step(
        &mut self,
        dt_secs: f32,
        reduced_motion: bool,
        style: ReducedMotionStyle,
    ) -> bool {
        if let Some(curve) = self.curve.as_mut() {
            let was_incomplete = !curve.completed;
            let _ = curve.step_styled(dt_secs, reduced_motion, style);
            if curve.completed && (was_incomplete || self.timed_pending) {
                self.timed_pending = false;
                return true;
            }
        }
        false
    }

    /// Accrues muted elapsed time without completing anything
    /// (WP-27-3/C-L16, ANIM-15); see `AnimatedBoxState::accrue_muted`.
    pub(super) fn accrue_muted(
        &mut self,
        dt_secs: f32,
        reduced_motion: bool,
        style: ReducedMotionStyle,
    ) {
        if let Some(curve) = self.curve.as_mut() {
            curve.accrue_muted(dt_secs, reduced_motion, style);
        }
    }
}

/// Visibility container mirroring Flutter's `AnimatedSwitcher`/`FadeTransition`
/// combination.
///
/// The container owns [`UiOpacity`]; a [`UiStyle`] opacity set through
/// `Styled::opacity` is multiplied in as a static base opacity
/// ([`AnimatedVisibilityStyle`]) instead of being overwritten.
pub struct AnimatedVisibility {
    /// Whether the node starts visible.
    visible: bool,
    /// Layout and visual style of the visibility node.
    style: UiStyle,
    /// Queued children rendered under the visibility node.
    children: Vec<AnyUiElement>,
    /// Builder-selected motion driver installed on the spawned companion.
    driver: MotionDriver,
    /// Pure completion-emission flag (`onEnd`); never changes the driver.
    emit_on_end: bool,
    /// Optional reverse (hide) duration for the timed companion.
    reverse_duration_secs: Option<f32>,
    /// Optional switch-out curve for the timed companion.
    switch_out_curve: Option<EasingCurve>,
}

impl AnimatedVisibility {
    /// Creates a visibility container that starts in the given state.
    ///
    /// A node created hidden starts settled at zero progress and is collapsed to
    /// `Display::None`; call [`AnimatedVisibilityState::set_visible`] on the spawned
    /// entity to animate it in.
    #[must_use]
    pub fn new(visible: bool, duration_secs: f32) -> Self {
        Self {
            visible,
            style: UiStyle::default(),
            children: Vec::new(),
            driver: MotionDriver::timed(duration_secs, EasingCurve::Linear),
            emit_on_end: true,
            reverse_duration_secs: None,
            switch_out_curve: None,
        }
    }

    /// Creates a visibility container whose flips run on the given
    /// spring description instead of a timed fade.
    #[must_use]
    pub fn new_spring(visible: bool, spring: SpringDescription) -> Self {
        Self {
            visible,
            style: UiStyle::default(),
            children: Vec::new(),
            driver: MotionDriver::spring(spring),
            emit_on_end: true,
            reverse_duration_secs: None,
            switch_out_curve: None,
        }
    }

    /// Sets the hide duration used with [`Self::duration`]
    /// (`switchOut` analogue).
    #[must_use]
    pub const fn reverse_duration(mut self, duration_secs: f32) -> Self {
        self.reverse_duration_secs = Some(sanitize_duration(duration_secs));
        self
    }

    /// Sets the hide curve used with [`Self::duration`].
    #[must_use]
    pub const fn switch_out_curve(mut self, curve: EasingCurve) -> Self {
        self.switch_out_curve = Some(curve);
        self
    }

    /// Sets the display mode restored while the node is visible.
    #[must_use]
    pub const fn visible_display(mut self, display: Display) -> Self {
        self.style.display = display;
        self
    }
}

animated_driver_builder!(AnimatedVisibility);

impl IntoUiElement for AnimatedVisibility {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            visible,
            mut style,
            children,
            driver,
            emit_on_end,
            reverse_duration_secs,
            switch_out_curve,
        } = self;
        let visible_display = style.display;
        let base_opacity = style.opacity.unwrap_or(1.0);
        style.opacity = None;
        if !visible {
            style.display = Display::None;
        }
        let entity = style.spawn_node_entity(commands, parent);
        let mut progress = SpringScalar::new(if visible { 1.0 } else { 0.0 });
        driver.apply_spring(&mut progress);
        let state = AnimatedVisibilityState {
            visible,
            progress,
            visible_display,
        };
        let opacity = UiStyle::sanitize_opacity(progress.value * base_opacity);
        commands.entity(entity).insert((
            UiOpacity(opacity),
            state,
            AnimatedVisibilityStyle { base_opacity },
        ));
        if driver.is_timed() || reverse_duration_secs.is_some() || switch_out_curve.is_some() {
            commands.entity(entity).insert(AnimatedVisibilityTimed {
                curve: None,
                reverse_duration_secs,
                switch_out_curve,
                driver,
                emit_on_end,
                tracked_visible: Some(visible),
                timed_pending: false,
            });
        }
        spawn_children(children, commands, entity);
        entity
    }
}

#[cfg(test)]
mod tests {
    use super::{AnimatedOpacityState, AnimatedVisibilityTimed};
    use crate::motion::curve::EasingCurve;
    use crate::motion::spring::ReducedMotionStyle;

    #[test]
    fn opacity_zero_duration_reports_on_end_exactly_once() {
        // WP-23-2/ANIM-02 (Flutter `animation_controller.dart:672-682`):
        // a duration-0 opacity retarget is born completed; the pending
        // flag makes the step report it exactly once — previously the
        // completion edge never fired for it.
        let mut state = AnimatedOpacityState::default();
        state.set_timed(0.0, 0.0, EasingCurve::Linear);
        assert_eq!(state.value(), 0.0);
        assert!(state.step(0.016, false, ReducedMotionStyle::Snap));
        assert!(!state.step(0.016, false, ReducedMotionStyle::Snap));

        // A normal retarget reports at its settle, also exactly once.
        state.set_timed(1.0, 1.0, EasingCurve::Linear);
        assert!(!state.step(0.5, false, ReducedMotionStyle::Snap));
        assert!(state.step(0.5, false, ReducedMotionStyle::Snap));
        assert!(!state.step(0.5, false, ReducedMotionStyle::Snap));
    }

    #[test]
    fn visibility_timed_zero_duration_reports_on_end_exactly_once() {
        // WP-23-2/ANIM-02 for the visibility timed override.
        let mut timed = AnimatedVisibilityTimed::default();
        timed.set_visible(false, 1.0, 0.0, EasingCurve::Linear);
        assert_eq!(timed.value(), Some(0.0));
        assert!(timed.step(0.016, false, ReducedMotionStyle::Snap));
        assert!(!timed.step(0.016, false, ReducedMotionStyle::Snap));
    }
}
