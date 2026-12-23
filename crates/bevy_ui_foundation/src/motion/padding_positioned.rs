//! Padding and absolute-inset animations: `AnimatedPadding` and
//! `AnimatedPositioned`, mirroring Flutter's widgets of the same names.
//!
//! Each container keeps one spring per edge plus optional timed curves, and
//! all edges of a container share a single completion report once the last
//! edge settles.

use super::curve::EasingCurve;
use super::driver::{MotionDriver, SpringDescription};
use super::helpers::animated_driver_builder;
use super::helpers::{
    attach_local_opacity, px_spring, px_value, reseed_existing_timed_curve, reseed_timed_curve,
    reseed_timed_target_or_existing, set_spring_target, spawn_children, timed_or_auto,
    timed_target_changed, timed_then_spring,
};
use super::spring::{ReducedMotionStyle, SpringScalar};
use super::timed::TimedCurve;
use crate::core::{AnyUiElement, IntoUiElement, UiStyle};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::ui::{PositionType, UiRect, Val};

/// Spring/timed `Node::padding` animation mirroring Flutter's
/// `AnimatedPadding` (pixel edges only; non-pixel `Val`s are ignored).
#[derive(Component, Debug, Clone)]
pub struct AnimatedPaddingState {
    /// Spring driving the left padding.
    pub left: Option<SpringScalar>,
    /// Spring driving the top padding.
    pub top: Option<SpringScalar>,
    /// Spring driving the right padding.
    pub right: Option<SpringScalar>,
    /// Spring driving the bottom padding.
    pub bottom: Option<SpringScalar>,
    /// Timed curve overriding the left spring.
    pub left_timed: Option<TimedCurve>,
    /// Timed curve overriding the top spring.
    pub top_timed: Option<TimedCurve>,
    /// Timed curve overriding the right spring.
    pub right_timed: Option<TimedCurve>,
    /// Timed curve overriding the bottom spring.
    pub bottom_timed: Option<TimedCurve>,
    /// Builder-selected driver (WP-1) for the spring setter.
    pub driver: MotionDriver,
    /// Pure completion-emission flag (`onEnd`); never changes the driver.
    pub emit_on_end: bool,
    /// `true` while a timed edge group awaits its single completion
    /// report (WP-23-2/ANIM-02: set unconditionally on every timed
    /// retarget, including zero-duration ones born completed).
    pub timed_pending: bool,
}

impl Default for AnimatedPaddingState {
    fn default() -> Self {
        Self {
            left: None,
            top: None,
            right: None,
            bottom: None,
            left_timed: None,
            top_timed: None,
            right_timed: None,
            bottom_timed: None,
            driver: MotionDriver::default(),
            emit_on_end: true,
            timed_pending: false,
        }
    }
}

impl AnimatedPaddingState {
    /// The springs and curves of all edges, and the pending flag.
    const fn edges_mut(&mut self) -> EdgesMut<'_> {
        (
            [
                &mut self.left,
                &mut self.top,
                &mut self.right,
                &mut self.bottom,
            ],
            [
                &mut self.left_timed,
                &mut self.top_timed,
                &mut self.right_timed,
                &mut self.bottom_timed,
            ],
            &mut self.timed_pending,
        )
    }

    /// Installs a timed driver used by [`Self::set_target_padding`].
    pub const fn set_duration_curve(&mut self, duration_secs: f32, curve: EasingCurve) {
        self.driver = MotionDriver::timed(duration_secs, curve);
    }

    /// Installs the builder-selected [`MotionDriver`].
    pub const fn set_driver(&mut self, driver: MotionDriver) {
        self.driver = driver;
    }

    /// Retargets padding (pixel edges). With a timed driver installed this
    /// starts timed transitions; otherwise it retargets the springs and
    /// clears any timed curves.
    pub fn set_target_padding(&mut self, padding: UiRect) {
        if let MotionDriver::Timed {
            duration_secs,
            curve,
        } = self.driver
        {
            self.set_timed_padding(padding, duration_secs, curve);
            return;
        }
        self.left_timed = None;
        self.top_timed = None;
        self.right_timed = None;
        self.bottom_timed = None;
        self.timed_pending = false;
        set_spring_target(&mut self.left, px_value(padding.left), self.driver);
        set_spring_target(&mut self.top, px_value(padding.top), self.driver);
        set_spring_target(&mut self.right, px_value(padding.right), self.driver);
        set_spring_target(&mut self.bottom, px_value(padding.bottom), self.driver);
    }

    /// Animates padding with a `Duration` + [`EasingCurve`] transition.
    ///
    /// WP-23-2/ANIM-01: when any pixel edge changes target, every
    /// existing edge curve re-seeds from its rendered value at the full
    /// duration (Flutter's single shared controller), so the edges stay
    /// synchronised and completion fires once at the group settle — not
    /// when the first edge finishes. All edges unchanged is a no-op.
    pub fn set_timed_padding(&mut self, padding: UiRect, duration_secs: f32, curve: EasingCurve) {
        if !timed_target_changed(self.left_timed.as_ref(), px_value(padding.left))
            && !timed_target_changed(self.top_timed.as_ref(), px_value(padding.top))
            && !timed_target_changed(self.right_timed.as_ref(), px_value(padding.right))
            && !timed_target_changed(self.bottom_timed.as_ref(), px_value(padding.bottom))
        {
            return;
        }
        self.reseed_all_existing_timed(duration_secs, curve);
        for (timed, spring, target) in [
            (
                &mut self.left_timed,
                self.left.as_ref(),
                px_value(padding.left),
            ),
            (
                &mut self.top_timed,
                self.top.as_ref(),
                px_value(padding.top),
            ),
            (
                &mut self.right_timed,
                self.right.as_ref(),
                px_value(padding.right),
            ),
            (
                &mut self.bottom_timed,
                self.bottom.as_ref(),
                px_value(padding.bottom),
            ),
        ] {
            reseed_timed_target_or_existing(timed, spring, target, duration_secs, curve);
        }
        // Unconditional (WP-23-2/ANIM-02): zero-duration curves are born
        // completed; only this flag lets the step report them once.
        self.timed_pending = true;
    }

    /// Re-seeds every existing padding edge curve from its rendered
    /// value towards its own target at the full duration (see
    /// [`Self::set_timed_padding`]).
    fn reseed_all_existing_timed(&mut self, duration_secs: f32, curve: EasingCurve) {
        let (springs, curves, _) = self.edges_mut();
        reseed_all_existing_timed_edges(springs, curves, duration_secs, curve);
    }

    /// Current rendered padding for the seeded edges (`Val::Auto` otherwise
    /// is resolved by the caller keeping the authored edge).
    #[must_use]
    pub fn padding_value(&self) -> UiRect {
        UiRect {
            left: timed_or_auto(self.left_timed, self.left),
            top: timed_or_auto(self.top_timed, self.top),
            right: timed_or_auto(self.right_timed, self.right),
            bottom: timed_or_auto(self.bottom_timed, self.bottom),
        }
    }

    /// Advances springs/curves; returns `true` exactly once per timed
    /// group: when every timed edge present has completed and the group
    /// was pending (or was incomplete before this step, the legacy edge
    /// for directly assigned curves). WP-23-2/ANIM-01: completion waits
    /// for the **last** edge, not the first.
    pub(super) fn step(
        &mut self,
        dt_secs: f32,
        reduced_motion: bool,
        style: ReducedMotionStyle,
    ) -> bool {
        let (springs, curves, timed_pending) = self.edges_mut();
        step_edges(
            springs,
            curves,
            timed_pending,
            dt_secs,
            reduced_motion,
            style,
        )
    }

    /// Accrues muted elapsed time without completing anything
    /// (WP-27-3/C-L16, ANIM-15); see `AnimatedBoxState::accrue_muted`.
    pub(super) fn accrue_muted(
        &mut self,
        dt_secs: f32,
        reduced_motion: bool,
        style: ReducedMotionStyle,
    ) {
        let (springs, curves, _) = self.edges_mut();
        accrue_muted_edges(springs, curves, dt_secs, reduced_motion, style);
    }

    /// Seeds springs from an authored padding rect.
    fn from_padding(padding: UiRect) -> Self {
        Self {
            left: px_spring(padding.left),
            top: px_spring(padding.top),
            right: px_spring(padding.right),
            bottom: px_spring(padding.bottom),
            left_timed: None,
            top_timed: None,
            right_timed: None,
            bottom_timed: None,
            driver: MotionDriver::default(),
            emit_on_end: true,
            timed_pending: false,
        }
    }
}

/// `AnimatedPadding` container mirroring Flutter's widget. Author padding
/// through `Styled::padding`/`Styled::padding_xy`/`Styled::padding_rect`
/// to seed the start state.
pub struct AnimatedPadding {
    style: UiStyle,
    children: Vec<AnyUiElement>,
    driver: MotionDriver,
    emit_on_end: bool,
}

impl AnimatedPadding {
    /// Creates an animated padding container whose retargets run timed
    /// transitions over `duration_secs` (Flutter's required duration)
    /// with the default linear curve.
    #[must_use]
    pub fn new(duration_secs: f32) -> Self {
        Self {
            style: UiStyle::default(),
            children: Vec::new(),
            driver: MotionDriver::timed(duration_secs, EasingCurve::Linear),
            emit_on_end: true,
        }
    }

    /// Creates a container whose retargets run on the given spring
    /// description instead of a timed transition.
    #[must_use]
    pub fn new_spring(spring: SpringDescription) -> Self {
        Self {
            style: UiStyle::default(),
            children: Vec::new(),
            driver: MotionDriver::spring(spring),
            emit_on_end: true,
        }
    }
}

impl Default for AnimatedPadding {
    /// Instant timed driver; prefer [`Self::new`] with a duration.
    fn default() -> Self {
        Self::new(0.0)
    }
}

animated_driver_builder!(AnimatedPadding);

impl IntoUiElement for AnimatedPadding {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            style,
            children,
            driver,
            emit_on_end,
        } = self;
        let mut state = AnimatedPaddingState::from_padding(style.padding);
        state.driver = driver;
        state.emit_on_end = emit_on_end;
        let entity = style.spawn_node_entity(commands, parent);
        commands.entity(entity).insert(state);
        attach_local_opacity(commands, entity, &style);
        spawn_children(children, commands, entity);
        entity
    }
}

/// Spring/timed absolute-inset animation mirroring Flutter's
/// `AnimatedPositioned` (pixel insets only; `Val::Auto` edges stay auto).
#[derive(Component, Debug, Clone)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "the fields are independent flags mirroring Flutter's public state API; grouping them into enums would break downstream field access"
)]
pub struct AnimatedPositionedState {
    /// Spring driving the left inset.
    pub left: Option<SpringScalar>,
    /// Spring driving the top inset.
    pub top: Option<SpringScalar>,
    /// Spring driving the right inset.
    pub right: Option<SpringScalar>,
    /// Spring driving the bottom inset.
    pub bottom: Option<SpringScalar>,
    /// Timed curve overriding the left spring.
    pub left_timed: Option<TimedCurve>,
    /// Timed curve overriding the top spring.
    pub top_timed: Option<TimedCurve>,
    /// Timed curve overriding the right spring.
    pub right_timed: Option<TimedCurve>,
    /// Timed curve overriding the bottom spring.
    pub bottom_timed: Option<TimedCurve>,
    /// Builder-selected driver (WP-1) for the spring setters.
    pub driver: MotionDriver,
    /// Pure completion-emission flag (`onEnd`); never changes the driver.
    pub emit_on_end: bool,
    /// Whether the left edge was explicitly cleared to `Val::Auto` (as
    /// opposed to never seeded, which leaves the authored edge untouched).
    pub left_cleared: bool,
    /// Whether the top edge was explicitly cleared to `Val::Auto`.
    pub top_cleared: bool,
    /// Whether the right edge was explicitly cleared to `Val::Auto`.
    pub right_cleared: bool,
    /// Whether the bottom edge was explicitly cleared to `Val::Auto`.
    pub bottom_cleared: bool,
    /// `true` while a timed edge group awaits its single completion
    /// report (WP-23-2/ANIM-02: set unconditionally on every timed
    /// retarget, including zero-duration ones born completed).
    pub timed_pending: bool,
}

impl Default for AnimatedPositionedState {
    fn default() -> Self {
        Self {
            left: None,
            top: None,
            right: None,
            bottom: None,
            left_timed: None,
            top_timed: None,
            right_timed: None,
            bottom_timed: None,
            driver: MotionDriver::default(),
            emit_on_end: true,
            left_cleared: false,
            top_cleared: false,
            right_cleared: false,
            bottom_cleared: false,
            timed_pending: false,
        }
    }
}

impl AnimatedPositionedState {
    /// The springs and curves of all edges, and the pending flag.
    const fn edges_mut(&mut self) -> EdgesMut<'_> {
        (
            [
                &mut self.left,
                &mut self.top,
                &mut self.right,
                &mut self.bottom,
            ],
            [
                &mut self.left_timed,
                &mut self.top_timed,
                &mut self.right_timed,
                &mut self.bottom_timed,
            ],
            &mut self.timed_pending,
        )
    }

    /// Installs a timed driver used by the `set_target_*` setters.
    pub const fn set_duration_curve(&mut self, duration_secs: f32, curve: EasingCurve) {
        self.driver = MotionDriver::timed(duration_secs, curve);
    }

    /// Installs the builder-selected [`MotionDriver`].
    pub const fn set_driver(&mut self, driver: MotionDriver) {
        self.driver = driver;
    }

    /// Retargets the left inset (`None` restores `Val::Auto`).
    pub fn set_target_left(&mut self, left: Option<f32>) {
        if self.retarget_timed_if_driver(0, left) {
            return;
        }
        set_positioned_edge(
            &mut self.left,
            &mut self.left_timed,
            &mut self.left_cleared,
            left,
            self.driver,
        );
    }

    /// Retargets the top inset (`None` restores `Val::Auto`).
    pub fn set_target_top(&mut self, top: Option<f32>) {
        if self.retarget_timed_if_driver(1, top) {
            return;
        }
        set_positioned_edge(
            &mut self.top,
            &mut self.top_timed,
            &mut self.top_cleared,
            top,
            self.driver,
        );
    }

    /// Retargets the right inset (`None` restores `Val::Auto`).
    pub fn set_target_right(&mut self, right: Option<f32>) {
        if self.retarget_timed_if_driver(2, right) {
            return;
        }
        set_positioned_edge(
            &mut self.right,
            &mut self.right_timed,
            &mut self.right_cleared,
            right,
            self.driver,
        );
    }

    /// Retargets the bottom inset (`None` restores `Val::Auto`).
    pub fn set_target_bottom(&mut self, bottom: Option<f32>) {
        if self.retarget_timed_if_driver(3, bottom) {
            return;
        }
        set_positioned_edge(
            &mut self.bottom,
            &mut self.bottom_timed,
            &mut self.bottom_cleared,
            bottom,
            self.driver,
        );
    }

    /// Animates the left inset with a timed transition.
    pub fn set_timed_left(&mut self, left: f32, duration_secs: f32, curve: EasingCurve) {
        self.left_cleared = false;
        self.retarget_timed_edge(0, left, duration_secs, curve);
    }

    /// Animates the top inset with a timed transition.
    pub fn set_timed_top(&mut self, top: f32, duration_secs: f32, curve: EasingCurve) {
        self.top_cleared = false;
        self.retarget_timed_edge(1, top, duration_secs, curve);
    }

    /// Animates the right inset with a timed transition.
    pub fn set_timed_right(&mut self, right: f32, duration_secs: f32, curve: EasingCurve) {
        self.right_cleared = false;
        self.retarget_timed_edge(2, right, duration_secs, curve);
    }

    /// Animates the bottom inset with a timed transition.
    pub fn set_timed_bottom(&mut self, bottom: f32, duration_secs: f32, curve: EasingCurve) {
        self.bottom_cleared = false;
        self.retarget_timed_edge(3, bottom, duration_secs, curve);
    }

    /// Routes a finite inset through the installed **timed** driver
    /// (the group re-seed); returns `false` when the spring/clear path
    /// in [`set_positioned_edge`] owns the retarget.
    fn retarget_timed_if_driver(&mut self, edge: usize, value: Option<f32>) -> bool {
        let Some(value) = value.filter(|value| value.is_finite()) else {
            return false;
        };
        let MotionDriver::Timed {
            duration_secs,
            curve,
        } = self.driver
        else {
            return false;
        };
        match edge {
            0 => self.left_cleared = false,
            1 => self.top_cleared = false,
            2 => self.right_cleared = false,
            _ => self.bottom_cleared = false,
        }
        self.retarget_timed_edge(edge, value, duration_secs, curve);
        true
    }

    /// Timed group retarget for one edge (WP-23-2/ANIM-01): a changed
    /// edge re-seeds every existing timed edge at the full duration and
    /// marks the group pending; an unchanged edge is a no-op.
    fn retarget_timed_edge(
        &mut self,
        edge: usize,
        target: f32,
        duration_secs: f32,
        curve: EasingCurve,
    ) {
        let changed = match edge {
            0 => timed_target_changed(self.left_timed.as_ref(), target),
            1 => timed_target_changed(self.top_timed.as_ref(), target),
            2 => timed_target_changed(self.right_timed.as_ref(), target),
            _ => timed_target_changed(self.bottom_timed.as_ref(), target),
        };
        if !changed {
            return;
        }
        self.reseed_all_existing_timed(duration_secs, curve);
        match edge {
            0 => {
                reseed_timed_curve(
                    &mut self.left_timed,
                    self.left.as_ref(),
                    target,
                    duration_secs,
                    curve,
                );
            }
            1 => {
                reseed_timed_curve(
                    &mut self.top_timed,
                    self.top.as_ref(),
                    target,
                    duration_secs,
                    curve,
                );
            }
            2 => {
                reseed_timed_curve(
                    &mut self.right_timed,
                    self.right.as_ref(),
                    target,
                    duration_secs,
                    curve,
                );
            }
            _ => {
                reseed_timed_curve(
                    &mut self.bottom_timed,
                    self.bottom.as_ref(),
                    target,
                    duration_secs,
                    curve,
                );
            }
        }
        self.timed_pending = true;
    }

    /// Re-seeds every existing positioned edge curve from its rendered
    /// value towards its own target at the full duration.
    fn reseed_all_existing_timed(&mut self, duration_secs: f32, curve: EasingCurve) {
        let (springs, curves, _) = self.edges_mut();
        reseed_all_existing_timed_edges(springs, curves, duration_secs, curve);
    }

    /// Current rendered left inset in pixels.
    #[must_use]
    pub fn left_value(&self) -> Option<f32> {
        timed_then_spring(self.left_timed, self.left)
    }

    /// Current rendered top inset in pixels.
    #[must_use]
    pub fn top_value(&self) -> Option<f32> {
        timed_then_spring(self.top_timed, self.top)
    }

    /// Current rendered right inset in pixels.
    #[must_use]
    pub fn right_value(&self) -> Option<f32> {
        timed_then_spring(self.right_timed, self.right)
    }

    /// Current rendered bottom inset in pixels.
    #[must_use]
    pub fn bottom_value(&self) -> Option<f32> {
        timed_then_spring(self.bottom_timed, self.bottom)
    }

    /// Advances springs/curves; returns `true` exactly once per timed
    /// group, when every timed edge present has completed (see
    /// `AnimatedPaddingState::step`).
    pub(super) fn step(
        &mut self,
        dt_secs: f32,
        reduced_motion: bool,
        style: ReducedMotionStyle,
    ) -> bool {
        let (springs, curves, timed_pending) = self.edges_mut();
        step_edges(
            springs,
            curves,
            timed_pending,
            dt_secs,
            reduced_motion,
            style,
        )
    }

    /// Accrues muted elapsed time without completing anything
    /// (WP-27-3/C-L16, ANIM-15); see `AnimatedBoxState::accrue_muted`.
    pub(super) fn accrue_muted(
        &mut self,
        dt_secs: f32,
        reduced_motion: bool,
        style: ReducedMotionStyle,
    ) {
        let (springs, curves, _) = self.edges_mut();
        accrue_muted_edges(springs, curves, dt_secs, reduced_motion, style);
    }

    /// Seeds springs from authored insets.
    fn from_insets(left: Val, top: Val, right: Val, bottom: Val) -> Self {
        Self {
            left: px_spring(left),
            top: px_spring(top),
            right: px_spring(right),
            bottom: px_spring(bottom),
            left_timed: None,
            top_timed: None,
            right_timed: None,
            bottom_timed: None,
            driver: MotionDriver::default(),
            emit_on_end: true,
            left_cleared: false,
            top_cleared: false,
            right_cleared: false,
            bottom_cleared: false,
            timed_pending: false,
        }
    }
}

/// See `edges_mut` of the two states.
type EdgesMut<'a> = (
    [&'a mut Option<SpringScalar>; 4],
    [&'a mut Option<TimedCurve>; 4],
    &'a mut bool,
);

/// Advances the four edge channels and reports whether any is still moving.
#[must_use]
fn step_edges(
    springs: [&mut Option<SpringScalar>; 4],
    curves: [&mut Option<TimedCurve>; 4],
    timed_pending: &mut bool,
    dt_secs: f32,
    reduced_motion: bool,
    style: ReducedMotionStyle,
) -> bool {
    for spring in springs.into_iter().flatten() {
        let _ = spring.step(dt_secs, reduced_motion);
    }
    let was_incomplete = curves
        .iter()
        .any(|timed| timed.as_ref().is_some_and(|curve| !curve.completed));
    let mut any_present = false;
    let mut all_complete = true;
    for curve in curves.into_iter().flatten() {
        any_present = true;
        let _ = curve.step_styled(dt_secs, reduced_motion, style);
        all_complete &= curve.completed;
    }
    if any_present && all_complete && (was_incomplete || *timed_pending) {
        *timed_pending = false;
        return true;
    }
    false
}

/// Lets time pass on the four edge channels while their motion is muted.
fn accrue_muted_edges(
    springs: [&mut Option<SpringScalar>; 4],
    curves: [&mut Option<TimedCurve>; 4],
    dt_secs: f32,
    reduced_motion: bool,
    style: ReducedMotionStyle,
) {
    for spring in springs.into_iter().flatten() {
        let _ = spring.step(dt_secs, reduced_motion);
    }
    for curve in curves.into_iter().flatten() {
        curve.accrue_muted(dt_secs, reduced_motion, style);
    }
}

/// Restarts the timed curve of every existing edge with a new duration and
/// curve.
fn reseed_all_existing_timed_edges(
    springs: [&mut Option<SpringScalar>; 4],
    curves: [&mut Option<TimedCurve>; 4],
    duration_secs: f32,
    curve: EasingCurve,
) {
    for (timed, spring) in curves.into_iter().zip(springs) {
        reseed_existing_timed_curve(timed, spring.as_ref(), duration_secs, curve);
    }
}

/// Spring/clear retarget helper for one [`AnimatedPositionedState`]
/// edge. The timed-driver path is handled at state level by
/// `AnimatedPositionedState::retarget_timed_if_driver` (it needs the
/// whole edge group); a timed driver reaching this helper therefore
/// only occurs for `None`/non-finite values, which keep their
/// spring/clear semantics here.
fn set_positioned_edge(
    spring: &mut Option<SpringScalar>,
    timed: &mut Option<TimedCurve>,
    cleared: &mut bool,
    value: Option<f32>,
    driver: MotionDriver,
) {
    match value {
        Some(value) if value.is_finite() => {
            *cleared = false;
            *timed = None;
            set_spring_target(spring, value, driver);
        }
        Some(_) => {}
        None => {
            *spring = None;
            *timed = None;
            *cleared = true;
        }
    }
}

/// `AnimatedPositioned` container mirroring Flutter's widget. Author insets
/// through [`Self::left`]/[`Self::top`]/[`Self::right`]/[`Self::bottom`]
/// (pixel values seed the animation).
pub struct AnimatedPositioned {
    style: UiStyle,
    children: Vec<AnyUiElement>,
    driver: MotionDriver,
    emit_on_end: bool,
}

impl AnimatedPositioned {
    /// Creates an absolutely-positioned animated container whose
    /// retargets run timed transitions over `duration_secs` (Flutter's
    /// required duration) with the default linear curve.
    #[must_use]
    pub fn new(duration_secs: f32) -> Self {
        Self {
            style: UiStyle {
                position_type: PositionType::Absolute,
                ..UiStyle::default()
            },
            children: Vec::new(),
            driver: MotionDriver::timed(duration_secs, EasingCurve::Linear),
            emit_on_end: true,
        }
    }

    /// Creates a container whose retargets run on the given spring
    /// description instead of a timed transition.
    #[must_use]
    pub fn new_spring(spring: SpringDescription) -> Self {
        Self {
            style: UiStyle {
                position_type: PositionType::Absolute,
                ..UiStyle::default()
            },
            children: Vec::new(),
            driver: MotionDriver::spring(spring),
            emit_on_end: true,
        }
    }

    /// Sets the left inset.
    #[must_use]
    pub const fn left(mut self, left: Val) -> Self {
        self.style.left = left;
        self
    }

    /// Sets the top inset.
    #[must_use]
    pub const fn top(mut self, top: Val) -> Self {
        self.style.top = top;
        self
    }

    /// Sets the right inset.
    #[must_use]
    pub const fn right(mut self, right: Val) -> Self {
        self.style.right = right;
        self
    }

    /// Sets the bottom inset.
    #[must_use]
    pub const fn bottom(mut self, bottom: Val) -> Self {
        self.style.bottom = bottom;
        self
    }
}

impl Default for AnimatedPositioned {
    /// Instant timed driver; prefer [`Self::new`] with a duration.
    fn default() -> Self {
        Self::new(0.0)
    }
}

animated_driver_builder!(AnimatedPositioned);

impl IntoUiElement for AnimatedPositioned {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            style,
            children,
            driver,
            emit_on_end,
        } = self;
        let mut state =
            AnimatedPositionedState::from_insets(style.left, style.top, style.right, style.bottom);
        state.driver = driver;
        state.emit_on_end = emit_on_end;
        let entity = style.spawn_node_entity(commands, parent);
        commands.entity(entity).insert(state);
        attach_local_opacity(commands, entity, &style);
        spawn_children(children, commands, entity);
        entity
    }
}

#[cfg(test)]
mod tests {
    use super::{AnimatedPaddingState, AnimatedPositionedState};
    use crate::motion::curve::EasingCurve;
    use crate::motion::spring::{ReducedMotionStyle, SpringScalar};
    use bevy::ui::{UiRect, Val};

    fn px_rect(left: f32, right: f32) -> UiRect {
        UiRect {
            left: Val::Px(left),
            top: Val::Auto,
            right: Val::Px(right),
            bottom: Val::Auto,
        }
    }

    #[test]
    fn padding_retarget_reseeds_group_and_completes_once_at_last_edge() {
        // WP-23-2/ANIM-01: retargeting only the right edge re-bases the
        // left edge onto the same clock; completion fires when the LAST
        // edge settles, exactly once (previously the first finished
        // edge already reported completion).
        let mut state = AnimatedPaddingState {
            left: Some(SpringScalar::new(0.0)),
            right: Some(SpringScalar::new(0.0)),
            ..AnimatedPaddingState::default()
        };
        state.set_timed_padding(px_rect(100.0, 100.0), 1.0, EasingCurve::Linear);
        assert!(!state.step(0.25, false, ReducedMotionStyle::Snap));
        state.set_timed_padding(px_rect(100.0, 200.0), 1.0, EasingCurve::Linear);
        assert!(!state.step(0.25, false, ReducedMotionStyle::Snap));
        assert_eq!(state.padding_value().left, Val::Px(43.75));
        assert_eq!(state.padding_value().right, Val::Px(68.75));
        assert!(!state.step(0.25, false, ReducedMotionStyle::Snap));
        assert!(!state.step(0.25, false, ReducedMotionStyle::Snap));
        assert!(
            state.step(0.25, false, ReducedMotionStyle::Snap),
            "single onEnd at the last edge's settle"
        );
        assert!(!state.step(0.25, false, ReducedMotionStyle::Snap));
        assert_eq!(state.padding_value().left, Val::Px(100.0));
        assert_eq!(state.padding_value().right, Val::Px(200.0));
    }

    #[test]
    fn padding_zero_duration_reports_on_end_exactly_once() {
        // WP-23-2/ANIM-02: duration-0 edges are born completed; the
        // pending flag reports them exactly once.
        let mut state = AnimatedPaddingState {
            left: Some(SpringScalar::new(0.0)),
            ..AnimatedPaddingState::default()
        };
        state.set_timed_padding(px_rect(30.0, 40.0), 0.0, EasingCurve::Linear);
        assert_eq!(state.padding_value().left, Val::Px(30.0));
        assert!(state.step(0.016, false, ReducedMotionStyle::Snap));
        assert!(!state.step(0.016, false, ReducedMotionStyle::Snap));
    }

    #[test]
    fn positioned_edge_retarget_reseeds_group_and_zero_duration_fires_once() {
        // WP-23-2/ANIM-01+02 for the per-edge setters: changing the
        // right inset re-bases the left inset onto the same clock.
        let mut state = AnimatedPositionedState {
            left: Some(SpringScalar::new(0.0)),
            right: Some(SpringScalar::new(0.0)),
            ..AnimatedPositionedState::default()
        };
        state.set_timed_left(100.0, 1.0, EasingCurve::Linear);
        state.set_timed_right(100.0, 1.0, EasingCurve::Linear);
        assert!(!state.step(0.5, false, ReducedMotionStyle::Snap));
        state.set_timed_right(200.0, 1.0, EasingCurve::Linear);
        assert!(!state.step(0.5, false, ReducedMotionStyle::Snap));
        assert_eq!(state.left_value(), Some(75.0));
        assert_eq!(state.right_value(), Some(125.0));
        assert!(
            state.step(0.5, false, ReducedMotionStyle::Snap),
            "single onEnd at the group settle"
        );
        assert!(!state.step(0.5, false, ReducedMotionStyle::Snap));

        state.set_timed_left(10.0, 0.0, EasingCurve::Linear);
        assert_eq!(state.left_value(), Some(10.0));
        assert!(state.step(0.016, false, ReducedMotionStyle::Snap));
        assert!(!state.step(0.016, false, ReducedMotionStyle::Snap));
    }
}
