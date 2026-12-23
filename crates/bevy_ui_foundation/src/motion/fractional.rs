//! `AnimatedFractionallySizedBox`: animates its child's size as a fraction
//! of the parent box, mirroring Flutter's widget of the same name.

use super::curve::EasingCurve;
use super::driver::{MotionDriver, SpringDescription};
use super::helpers::animated_driver_builder;
use super::helpers::{
    attach_local_opacity, non_negative_or, reseed_existing_timed_curve, reseed_timed_curve,
    set_spring_target, timed_target_changed, timed_then_spring,
};
use super::spring::{ReducedMotionStyle, SpringScalar};
use super::timed::TimedCurve;
use crate::core::{AnyUiElement, IntoUiElement, UiStyle};
use crate::layout::{Alignment, FractionalSizedBoxNode};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::ui::{Node, Overflow, PositionType, Val};

/// Marker on the inner fractional node owned by an
/// [`AnimatedFractionallySizedBox`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FractionallySizedLayer;

/// Spring/timed factor animation for an [`AnimatedFractionallySizedBox`].
///
/// Mirrors [`crate::motion::AnimatedPaddingState`]: each axis carries a spring and an
/// optional timed override, and the inner node ([`Self::inner`]) is
/// written as a percentage size. A `None` factor is pass-through (`100%`
/// of the outer box), exactly like Flutter's nullable
/// `widthFactor`/`heightFactor`.
///
/// `alignment` is *not* animated: it is the discrete nine-way
/// [`crate::layout::Alignment`] applied to the outer node at spawn (Flutter's
/// continuous `AlignmentGeometry` tween has no layout-true Bevy equivalent),
/// see the module-level blocker note.
#[derive(Component, Debug, Clone)]
pub struct AnimatedFractionallySizedBoxState {
    /// Inner fractional node written by the step system (percentage size).
    pub inner: Entity,
    /// Spring driving the width factor.
    pub width_factor: Option<SpringScalar>,
    /// Spring driving the height factor.
    pub height_factor: Option<SpringScalar>,
    /// Timed curve overriding the width-factor spring.
    pub width_timed: Option<TimedCurve>,
    /// Timed curve overriding the height-factor spring.
    pub height_timed: Option<TimedCurve>,
    /// Builder-selected driver (WP-1) for the spring setters.
    pub driver: MotionDriver,
    /// Pure completion-emission flag (`onEnd`); never changes the driver.
    pub emit_on_end: bool,
    /// `true` while a timed factor group awaits its single completion
    /// report (WP-23-2/ANIM-02: set unconditionally on every timed
    /// retarget, including zero-duration ones born completed).
    pub timed_pending: bool,
}

impl AnimatedFractionallySizedBoxState {
    /// Creates a state for `inner` with both factors pass-through.
    #[must_use]
    pub const fn new(inner: Entity) -> Self {
        Self {
            inner,
            width_factor: None,
            height_factor: None,
            width_timed: None,
            height_timed: None,
            driver: MotionDriver::LEGACY_DEFAULT,
            emit_on_end: true,
            timed_pending: false,
        }
    }

    /// Installs a timed driver used by the `set_target_*` setters.
    pub const fn set_duration_curve(&mut self, duration_secs: f32, curve: EasingCurve) {
        self.driver = MotionDriver::timed(duration_secs, curve);
    }

    /// Installs the builder-selected [`MotionDriver`]; see
    /// [`Self::set_duration_curve`] for the timed form.
    pub const fn set_driver(&mut self, driver: MotionDriver) {
        self.driver = driver;
    }

    /// Retargets both factors (`None` restores pass-through on that axis).
    ///
    /// Factors are clamped to `>= 0.0`, like Flutter's asserts; non-finite
    /// values are ignored. With a timed config installed this starts timed
    /// transitions; otherwise the springs retarget.
    pub fn set_target_factors(&mut self, width_factor: Option<f32>, height_factor: Option<f32>) {
        self.set_target_width_factor(width_factor);
        self.set_target_height_factor(height_factor);
    }

    /// Retargets the width factor (`None` restores pass-through).
    pub fn set_target_width_factor(&mut self, width_factor: Option<f32>) {
        if self.retarget_timed_if_driver(0, width_factor) {
            return;
        }
        set_fractional_edge(
            &mut self.width_factor,
            &mut self.width_timed,
            width_factor,
            self.driver,
        );
        self.clear_pending_if_no_timed();
    }

    /// Retargets the height factor (`None` restores pass-through).
    pub fn set_target_height_factor(&mut self, height_factor: Option<f32>) {
        if self.retarget_timed_if_driver(1, height_factor) {
            return;
        }
        set_fractional_edge(
            &mut self.height_factor,
            &mut self.height_timed,
            height_factor,
            self.driver,
        );
        self.clear_pending_if_no_timed();
    }

    /// Routes a finite factor through the installed **timed** driver
    /// (the group re-seed); returns `false` when the spring/clear path
    /// owns the retarget.
    fn retarget_timed_if_driver(&mut self, axis: usize, factor: Option<f32>) -> bool {
        let Some(factor) = factor.filter(|factor| factor.is_finite()) else {
            return false;
        };
        let MotionDriver::Timed {
            duration_secs,
            curve,
        } = self.driver
        else {
            return false;
        };
        self.retarget_timed_factor(axis, Some(factor), duration_secs, curve);
        true
    }

    /// Drops the group pending flag when no timed curve remains (a
    /// clear/spring retarget removed the last timed axis).
    const fn clear_pending_if_no_timed(&mut self) {
        if self.width_timed.is_none() && self.height_timed.is_none() {
            self.timed_pending = false;
        }
    }

    /// Animates both factors with a `Duration` + [`EasingCurve`] transition
    /// (`None` restores pass-through on that axis immediately).
    pub fn set_timed_factors(
        &mut self,
        width_factor: Option<f32>,
        height_factor: Option<f32>,
        duration_secs: f32,
        curve: EasingCurve,
    ) {
        self.set_timed_width_factor_opt(width_factor, duration_secs, curve);
        self.set_timed_height_factor_opt(height_factor, duration_secs, curve);
    }

    /// Animates the width factor with a timed transition.
    pub fn set_timed_width_factor(
        &mut self,
        width_factor: f32,
        duration_secs: f32,
        curve: EasingCurve,
    ) {
        self.set_timed_width_factor_opt(Some(width_factor), duration_secs, curve);
    }

    /// Animates the height factor with a timed transition.
    pub fn set_timed_height_factor(
        &mut self,
        height_factor: f32,
        duration_secs: f32,
        curve: EasingCurve,
    ) {
        self.set_timed_height_factor_opt(Some(height_factor), duration_secs, curve);
    }

    /// Timed width retarget that accepts `None` to clear the axis
    /// (pass-through); shared by [`Self::set_timed_width_factor`] and
    /// [`Self::set_timed_factors`].
    fn set_timed_width_factor_opt(
        &mut self,
        width_factor: Option<f32>,
        duration_secs: f32,
        curve: EasingCurve,
    ) {
        self.retarget_timed_factor(0, width_factor, duration_secs, curve);
    }

    /// Timed height retarget that accepts `None` to clear the axis
    /// (pass-through); shared by [`Self::set_timed_height_factor`] and
    /// [`Self::set_timed_factors`].
    fn set_timed_height_factor_opt(
        &mut self,
        height_factor: Option<f32>,
        duration_secs: f32,
        curve: EasingCurve,
    ) {
        self.retarget_timed_factor(1, height_factor, duration_secs, curve);
    }

    /// Timed group retarget for one axis (WP-23-2/ANIM-01): a changed
    /// factor re-seeds every existing timed axis at the full duration
    /// and marks the group pending; an unchanged factor is a no-op.
    /// `None` clears the axis (pass-through) without re-seeding the
    /// other axis.
    fn retarget_timed_factor(
        &mut self,
        axis: usize,
        factor: Option<f32>,
        duration_secs: f32,
        curve: EasingCurve,
    ) {
        match factor {
            Some(factor) if factor.is_finite() => {
                let target = factor.max(0.0);
                let changed = match axis {
                    0 => timed_target_changed(self.width_timed.as_ref(), target),
                    _ => timed_target_changed(self.height_timed.as_ref(), target),
                };
                if !changed {
                    return;
                }
                self.reseed_all_existing_timed(duration_secs, curve);
                match axis {
                    0 => {
                        reseed_timed_curve(
                            &mut self.width_timed,
                            self.width_factor.as_ref(),
                            target,
                            duration_secs,
                            curve,
                        );
                    }
                    _ => {
                        reseed_timed_curve(
                            &mut self.height_timed,
                            self.height_factor.as_ref(),
                            target,
                            duration_secs,
                            curve,
                        );
                    }
                }
                self.timed_pending = true;
            }
            Some(_) => {}
            None => {
                if axis == 0 {
                    self.width_factor = None;
                    self.width_timed = None;
                } else {
                    self.height_factor = None;
                    self.height_timed = None;
                }
                self.clear_pending_if_no_timed();
            }
        }
    }

    /// Re-seeds every existing timed factor curve from its rendered
    /// value towards its own target at the full duration.
    fn reseed_all_existing_timed(&mut self, duration_secs: f32, curve: EasingCurve) {
        reseed_existing_timed_curve(
            &mut self.width_timed,
            self.width_factor.as_ref(),
            duration_secs,
            curve,
        );
        reseed_existing_timed_curve(
            &mut self.height_timed,
            self.height_factor.as_ref(),
            duration_secs,
            curve,
        );
    }

    /// Current rendered width factor (`None` = pass-through).
    #[must_use]
    pub fn width_factor_value(&self) -> Option<f32> {
        timed_then_spring(self.width_timed, self.width_factor)
    }

    /// Current rendered height factor (`None` = pass-through).
    #[must_use]
    pub fn height_factor_value(&self) -> Option<f32> {
        timed_then_spring(self.height_timed, self.height_factor)
    }

    /// Advances springs/curves; returns `true` exactly once per timed
    /// group, when every timed axis present has completed (see
    /// `AnimatedPaddingState::step`).
    pub(super) fn step(
        &mut self,
        dt_secs: f32,
        reduced_motion: bool,
        style: ReducedMotionStyle,
    ) -> bool {
        for spring in [&mut self.width_factor, &mut self.height_factor]
            .into_iter()
            .flatten()
        {
            let _ = spring.step(dt_secs, reduced_motion);
        }
        let was_incomplete = [&self.width_timed, &self.height_timed]
            .iter()
            .any(|timed| timed.as_ref().is_some_and(|curve| !curve.completed));
        let mut any_present = false;
        let mut all_complete = true;
        for curve in [&mut self.width_timed, &mut self.height_timed]
            .into_iter()
            .flatten()
        {
            any_present = true;
            let _ = curve.step_styled(dt_secs, reduced_motion, style);
            all_complete &= curve.completed;
        }
        if any_present && all_complete && (was_incomplete || self.timed_pending) {
            self.timed_pending = false;
            return true;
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
        for spring in [&mut self.width_factor, &mut self.height_factor]
            .into_iter()
            .flatten()
        {
            let _ = spring.step(dt_secs, reduced_motion);
        }
        for curve in [&mut self.width_timed, &mut self.height_timed]
            .into_iter()
            .flatten()
        {
            curve.accrue_muted(dt_secs, reduced_motion, style);
        }
    }

    /// Seeds springs from the authored factors for `inner`.
    fn from_factors(inner: Entity, width_factor: Option<f32>, height_factor: Option<f32>) -> Self {
        Self {
            inner,
            width_factor: width_factor.map(|factor| SpringScalar::new(factor.max(0.0))),
            height_factor: height_factor.map(|factor| SpringScalar::new(factor.max(0.0))),
            width_timed: None,
            height_timed: None,
            driver: MotionDriver::default(),
            emit_on_end: true,
            timed_pending: false,
        }
    }
}

/// Spring/clear retarget helper for one
/// [`AnimatedFractionallySizedBoxState`] axis. The timed-driver path is
/// handled at state level by
/// `AnimatedFractionallySizedBoxState::retarget_timed_if_driver` (it
/// needs the whole axis group).
fn set_fractional_edge(
    spring: &mut Option<SpringScalar>,
    timed: &mut Option<TimedCurve>,
    factor: Option<f32>,
    driver: MotionDriver,
) {
    match factor {
        Some(factor) if factor.is_finite() => {
            let factor = factor.max(0.0);
            *timed = None;
            set_spring_target(spring, factor, driver);
        }
        Some(_) => {}
        None => {
            *spring = None;
            *timed = None;
        }
    }
}

/// Converts a factor into a percentage [`Val`] (mirrors the layout crate's
/// `fraction_val`).
fn fraction_percent(factor: f32) -> Val {
    if factor.is_finite() {
        Val::Percent(factor.max(0.0) * 100.0)
    } else {
        Val::Px(0.0)
    }
}

/// Fractionally-sized container mirroring Flutter's
/// `AnimatedFractionallySizedBox`.
///
/// Author the start factors through
/// [`Self::width_factor`]/[`Self::height_factor`] (or [`Self::uniform`])
/// to seed the animation; retarget with
/// [`AnimatedFractionallySizedBoxState::set_target_factors`] afterwards.
///
/// Unlike the static `FractionallySizedBox` (which spawns children directly
/// when no factor is set), the animated box always creates its inner
/// fractional node so factors can be retargeted later; a pass-through axis
/// renders the inner node at `100%`, which is layout-identical.
///
/// Like the static box, fractional axes keep an `auto` outer extent that
/// shrink-wraps the inner node (sized in pixels by
/// `sync_sizing_boxes_system` in definite parents, reading the current
/// animated factors from the state component).
///
/// The fractional step runs in `UiSystems::PostLayout` immediately before
/// that sizing pass (WP-13/A-18), which supersedes its inner percentage on
/// definite axes.
pub struct AnimatedFractionallySizedBox {
    width_factor: Option<f32>,
    height_factor: Option<f32>,
    style: UiStyle,
    children: Vec<AnyUiElement>,
    driver: MotionDriver,
    emit_on_end: bool,
}

impl AnimatedFractionallySizedBox {
    /// Creates a fractionally sized box with pass-through factors whose
    /// retargets run timed transitions over `duration_secs` (Flutter's
    /// required duration) with the default linear curve.
    #[must_use]
    pub fn new(duration_secs: f32) -> Self {
        Self {
            width_factor: None,
            height_factor: None,
            style: UiStyle {
                align_items: bevy::ui::AlignItems::Center,
                justify_content: bevy::ui::JustifyContent::Center,
                ..UiStyle::default()
            },
            children: Vec::new(),
            driver: MotionDriver::timed(duration_secs, EasingCurve::Linear),
            emit_on_end: true,
        }
    }

    /// Creates a box whose retargets run on the given spring description.
    #[must_use]
    pub fn new_spring(spring: SpringDescription) -> Self {
        Self {
            driver: MotionDriver::spring(spring),
            ..Self::new(0.0)
        }
    }

    /// Creates a box that uses the same factor on both axes (timed).
    #[must_use]
    pub fn uniform(factor: f32, duration_secs: f32) -> Self {
        Self::new(duration_secs)
            .width_factor(factor)
            .height_factor(factor)
    }

    /// Creates a box that uses the same factor on both axes (spring).
    #[must_use]
    pub fn uniform_spring(factor: f32, spring: SpringDescription) -> Self {
        Self::new_spring(spring)
            .width_factor(factor)
            .height_factor(factor)
    }

    /// Sets the starting width fraction.
    #[must_use]
    pub const fn width_factor(mut self, factor: f32) -> Self {
        self.width_factor = Some(non_negative_or(factor, 0.0));
        self
    }

    /// Sets the starting height fraction.
    #[must_use]
    pub const fn height_factor(mut self, factor: f32) -> Self {
        self.height_factor = Some(non_negative_or(factor, 0.0));
        self
    }

    /// Sets the (static) alignment of the child within the box. A
    /// continuous [`Alignment::Custom`] snaps to the nearest discrete
    /// alignment here (WP-7 scope boundary; only `Align`/`Center`
    /// position fractionally).
    #[must_use]
    pub const fn alignment(mut self, alignment: Alignment) -> Self {
        self.style.align_items = alignment.align_items();
        self.style.justify_content = alignment.justify_content();
        self
    }
}

impl Default for AnimatedFractionallySizedBox {
    /// Instant timed driver; prefer [`Self::new`] with a duration.
    fn default() -> Self {
        Self::new(0.0)
    }
}

animated_driver_builder!(AnimatedFractionallySizedBox);

impl IntoUiElement for AnimatedFractionallySizedBox {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            width_factor,
            height_factor,
            style,
            children,
            driver,
            emit_on_end,
        } = self;
        // Mirror the static `FractionallySizedBox` (WP-6): fractional axes
        // keep their `auto` outer extent so the outer box shrink-wraps
        // the inner node, which `sync_sizing_boxes_system` sizes in
        // pixels against a definite parent; the step system (in
        // `PostLayout`, immediately before the sizing pass, WP-13)
        // stays authoritative for the inner percentage factors. An explicitly
        // sized outer axis drops out of the runtime marker.
        let marker_width_factor = if style.width == Val::Auto {
            width_factor
        } else {
            None
        };
        let marker_height_factor = if style.height == Val::Auto {
            height_factor
        } else {
            None
        };
        let mut style = style;
        // Mirror the static box: a fractional child may overflow the
        // outer box (factor above `1`), so show overflow unless the
        // host chose an explicit overflow style.
        if (width_factor.is_some() || height_factor.is_some())
            && style.overflow == Overflow::DEFAULT
        {
            style.overflow = Overflow::visible();
        }
        let root = style.spawn_node_entity(commands, parent);
        if marker_width_factor.is_some() || marker_height_factor.is_some() {
            commands.entity(root).insert(FractionalSizedBoxNode {
                width_factor: marker_width_factor,
                height_factor: marker_height_factor,
                applied_outer_max_width: None,
                applied_outer_max_height: None,
            });
        }
        let inner = UiStyle {
            width: width_factor.map_or(Val::Percent(100.0), fraction_percent),
            height: height_factor.map_or(Val::Percent(100.0), fraction_percent),
            flex_shrink: 0.0,
            ..UiStyle::default()
        }
        .spawn_node_entity(commands, Some(root));
        commands.entity(inner).insert(FractionallySizedLayer);
        let mut state =
            AnimatedFractionallySizedBoxState::from_factors(inner, width_factor, height_factor);
        state.driver = driver;
        state.emit_on_end = emit_on_end;
        commands.entity(root).insert(state);
        attach_local_opacity(commands, root, &style);
        for child in children {
            let entity = child.spawn_into(commands, Some(inner));
            // Flutter hands the child tight constraints sized to the
            // fraction; see `FractionallySizedBox` for why `100%` is forced.
            commands
                .entity(entity)
                .entry::<Node>()
                .and_modify(|mut node| {
                    if node.position_type == PositionType::Relative {
                        if node.width == Val::Auto {
                            node.width = Val::Percent(100.0);
                        }
                        if node.height == Val::Auto {
                            node.height = Val::Percent(100.0);
                        }
                    }
                });
        }
        root
    }
}

#[cfg(test)]
mod tests {
    use super::AnimatedFractionallySizedBoxState;
    use crate::motion::curve::EasingCurve;
    use crate::motion::spring::ReducedMotionStyle;
    use bevy::ecs::entity::Entity;

    #[test]
    fn factor_retarget_reseeds_group_and_zero_duration_fires_once() {
        // WP-23-2/ANIM-01+02: changing only the height factor re-bases
        // the width factor onto the same clock; a duration-0 retarget
        // reports exactly once.
        let mut state = AnimatedFractionallySizedBoxState::from_factors(
            Entity::PLACEHOLDER,
            Some(0.0),
            Some(0.0),
        );
        state.set_timed_factors(Some(1.0), Some(1.0), 1.0, EasingCurve::Linear);
        assert!(!state.step(0.5, false, ReducedMotionStyle::Snap));
        state.set_timed_factors(Some(1.0), Some(2.0), 1.0, EasingCurve::Linear);
        assert!(!state.step(0.5, false, ReducedMotionStyle::Snap));
        assert_eq!(state.width_factor_value(), Some(0.75));
        assert_eq!(state.height_factor_value(), Some(1.25));
        assert!(state.step(0.5, false, ReducedMotionStyle::Snap));
        assert!(!state.step(0.5, false, ReducedMotionStyle::Snap));

        state.set_timed_factors(Some(0.5), Some(1.0), 0.0, EasingCurve::Linear);
        assert_eq!(state.width_factor_value(), Some(0.5));
        assert!(state.step(0.016, false, ReducedMotionStyle::Snap));
        assert!(!state.step(0.016, false, ReducedMotionStyle::Snap));
    }
}
