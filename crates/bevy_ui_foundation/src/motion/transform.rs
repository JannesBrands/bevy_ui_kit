//! Animated transform widgets and their spring/timed state.
use super::curve::EasingCurve;
use super::driver::{MotionDriver, SpringDescription};
use super::helpers::animated_driver_builder;
use super::helpers::{
    SpringTimedSlot, attach_local_opacity, finite_or, reseed_existing_timed_curve,
    reseed_timed_curve, reseed_timed_target_or_existing, sanitize_offset, set_spring_target,
    spawn_children, timed_target_changed, timed_then_spring,
};
use super::spring::{ReducedMotionStyle, SpringScalar};
use super::timed::TimedCurve;
use crate::core::{AnyUiElement, IntoUiElement, UiStyle};
use crate::numeric::percent_translation;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::math::{Rot2, Vec2};
use bevy::ui::UiTransform;

/// Spring- and curve-driven `UiTransform` animation for the three Flutter
/// implicit transform widgets ([`AnimatedScale`], [`AnimatedRotation`], and
/// [`AnimatedSlide`]).
///
/// Each property has a spring (physics, interruptible) and an optional
/// [`TimedCurve`] (Flutter's `Duration` + `Curve`, emits
/// [`crate::motion::AnimatedPrimitiveCompleted`]). Only the properties that were seeded or
/// retargeted are written back, so a missing property leaves the authored
/// [`bevy::ui::UiTransform`] value untouched.
#[derive(Component, Debug, Clone)]
#[allow(
    clippy::struct_field_names,
    reason = "the `scale_*`, `offset_*`, and `*_timed` fields are parallel per-property spring/timed groups mirroring the `UiTransform` properties they drive"
)]
pub struct AnimatedTransformState {
    /// Spring driving the x scale factor.
    pub scale_x: Option<SpringScalar>,
    /// Spring driving the y scale factor.
    pub scale_y: Option<SpringScalar>,
    /// Spring driving clockwise rotation in turns (`1.0` = 360°).
    pub turns: Option<SpringScalar>,
    /// Spring driving the horizontal fractional offset (`0.5` = half the node width).
    pub offset_x: Option<SpringScalar>,
    /// Spring driving the vertical fractional offset (`0.5` = half the node height).
    pub offset_y: Option<SpringScalar>,
    /// Timed curve overriding the x scale spring.
    pub scale_x_timed: Option<TimedCurve>,
    /// Timed curve overriding the y scale spring.
    pub scale_y_timed: Option<TimedCurve>,
    /// Timed curve overriding the rotation spring.
    pub turns_timed: Option<TimedCurve>,
    /// Timed curve overriding the horizontal offset spring.
    pub offset_x_timed: Option<TimedCurve>,
    /// Timed curve overriding the vertical offset spring.
    pub offset_y_timed: Option<TimedCurve>,
    /// Builder-selected driver (WP-1): timed setters start timed
    /// transitions, spring setters retarget springs shaped by the
    /// driver's [`SpringDescription`].
    pub driver: MotionDriver,
    /// Pure completion-emission flag (`onEnd`); never changes the driver.
    pub emit_on_end: bool,
    /// `true` while a timed group awaits its single completion report.
    pub timed_pending: bool,
}

impl Default for AnimatedTransformState {
    fn default() -> Self {
        Self {
            scale_x: None,
            scale_y: None,
            turns: None,
            offset_x: None,
            offset_y: None,
            scale_x_timed: None,
            scale_y_timed: None,
            turns_timed: None,
            offset_x_timed: None,
            offset_y_timed: None,
            driver: MotionDriver::default(),
            emit_on_end: true,
            timed_pending: false,
        }
    }
}

impl AnimatedTransformState {
    /// Installs a timed driver used by the spring setters.
    pub const fn set_duration_curve(&mut self, duration_secs: f32, curve: EasingCurve) {
        self.driver = MotionDriver::timed(duration_secs, curve);
    }

    /// Installs the builder-selected [`MotionDriver`]; see
    /// [`Self::set_duration_curve`] for the timed form.
    pub const fn set_driver(&mut self, driver: MotionDriver) {
        self.driver = driver;
    }

    /// Restores the spring driver and pins springs to the rendered values.
    pub fn clear_duration_curve(&mut self) {
        self.driver = MotionDriver::default();
        // Same single slot list as `step`: pin each spring to its rendered
        // (timed-first) value, then drop every timed override. A missing
        // spring stays missing, exactly as the former parallel arrays did.
        for slot in self.scalar_slots() {
            let SpringTimedSlot::Scalar { spring, timed } = slot else {
                continue;
            };
            let rendered = timed_then_spring(*timed, *spring);
            if let (Some(spring), Some(value)) = (spring.as_mut(), rendered) {
                spring.value = value;
                spring.target = value;
                spring.velocity = 0.0;
            }
            *timed = None;
        }
        self.timed_pending = false;
    }

    /// The one slot list over all five scalar transform properties.
    ///
    /// Built by exhaustively destructuring the state (no `..`), so a new
    /// field fails to compile here until it is registered as a slot.
    const fn scalar_slots(&mut self) -> [SpringTimedSlot<'_>; 5] {
        let Self {
            scale_x,
            scale_y,
            turns,
            offset_x,
            offset_y,
            scale_x_timed,
            scale_y_timed,
            turns_timed,
            offset_x_timed,
            offset_y_timed,
            driver: _,
            emit_on_end: _,
            timed_pending: _,
        } = self;
        [
            SpringTimedSlot::Scalar {
                spring: scale_x,
                timed: scale_x_timed,
            },
            SpringTimedSlot::Scalar {
                spring: scale_y,
                timed: scale_y_timed,
            },
            SpringTimedSlot::Scalar {
                spring: turns,
                timed: turns_timed,
            },
            SpringTimedSlot::Scalar {
                spring: offset_x,
                timed: offset_x_timed,
            },
            SpringTimedSlot::Scalar {
                spring: offset_y,
                timed: offset_y_timed,
            },
        ]
    }

    /// Retargets a uniform scale factor.
    ///
    /// Non-finite values are ignored; any timed scale curve is cleared —
    /// unless a timed config is installed, in which case a timed transition
    /// is started instead.
    pub fn set_target_scale(&mut self, scale: f32) {
        self.set_target_scale_xy(scale, scale);
    }

    /// Retargets non-uniform scale factors.
    pub fn set_target_scale_xy(&mut self, scale_x: f32, scale_y: f32) {
        if let MotionDriver::Timed {
            duration_secs,
            curve,
        } = self.driver
        {
            self.set_timed_scale_xy(scale_x, scale_y, duration_secs, curve);
            return;
        }
        self.scale_x_timed = None;
        self.scale_y_timed = None;
        self.timed_pending = false;
        set_spring_target(&mut self.scale_x, scale_x, self.driver);
        set_spring_target(&mut self.scale_y, scale_y, self.driver);
    }

    /// Retargets the clockwise rotation in turns (`1.0` = one full turn).
    pub fn set_target_turns(&mut self, turns: f32) {
        if let MotionDriver::Timed {
            duration_secs,
            curve,
        } = self.driver
        {
            self.set_timed_turns(turns, duration_secs, curve);
            return;
        }
        self.turns_timed = None;
        self.timed_pending = false;
        set_spring_target(&mut self.turns, turns, self.driver);
    }

    /// Retargets the fractional translation (`AnimatedSlide.offset`).
    pub fn set_target_offset(&mut self, offset: Vec2) {
        if let MotionDriver::Timed {
            duration_secs,
            curve,
        } = self.driver
        {
            self.set_timed_offset(offset, duration_secs, curve);
            return;
        }
        self.offset_x_timed = None;
        self.offset_y_timed = None;
        self.timed_pending = false;
        set_spring_target(&mut self.offset_x, offset.x, self.driver);
        set_spring_target(&mut self.offset_y, offset.y, self.driver);
    }

    /// Re-seeds every **existing** timed transform slot from its rendered
    /// value towards its own target at the full duration.
    ///
    /// WP-23-2/ANIM-01: Flutter's implicit transform widgets share one
    /// controller per state (`implicit_animations.dart:365-410`); when any
    /// property changes target the whole group re-bases and restarts.
    ///
    /// Setters call this first and then re-seed the addressed slots
    /// towards their new targets (value-idempotent double re-seed), but
    /// only when at least one addressed target actually changed.
    fn reseed_all_existing_timed(&mut self, duration_secs: f32, curve: EasingCurve) {
        for slot in self.scalar_slots() {
            let SpringTimedSlot::Scalar { spring, timed } = slot else {
                continue;
            };
            reseed_existing_timed_curve(timed, spring.as_ref(), duration_secs, curve);
        }
    }

    /// Animates a uniform scale with a `Duration` + [`EasingCurve`] transition.
    pub fn set_timed_scale(&mut self, scale: f32, duration_secs: f32, curve: EasingCurve) {
        self.set_timed_scale_xy(scale, scale, duration_secs, curve);
    }

    /// Animates non-uniform scale with a `Duration` + [`EasingCurve`] transition.
    pub fn set_timed_scale_xy(
        &mut self,
        scale_x: f32,
        scale_y: f32,
        duration_secs: f32,
        curve: EasingCurve,
    ) {
        if !timed_target_changed(self.scale_x_timed.as_ref(), scale_x)
            && !timed_target_changed(self.scale_y_timed.as_ref(), scale_y)
        {
            return;
        }
        self.reseed_all_existing_timed(duration_secs, curve);
        reseed_timed_target_or_existing(
            &mut self.scale_x_timed,
            self.scale_x.as_ref(),
            scale_x,
            duration_secs,
            curve,
        );
        reseed_timed_target_or_existing(
            &mut self.scale_y_timed,
            self.scale_y.as_ref(),
            scale_y,
            duration_secs,
            curve,
        );
        // Unconditional (WP-23-2/ANIM-02): zero-duration curves are born
        // completed; only this flag lets the step report them once.
        self.timed_pending = true;
    }

    /// Animates the rotation with a `Duration` + [`EasingCurve`] transition.
    pub fn set_timed_turns(&mut self, turns: f32, duration_secs: f32, curve: EasingCurve) {
        if !timed_target_changed(self.turns_timed.as_ref(), turns) {
            return;
        }
        self.reseed_all_existing_timed(duration_secs, curve);
        reseed_timed_curve(
            &mut self.turns_timed,
            self.turns.as_ref(),
            turns,
            duration_secs,
            curve,
        );
        self.timed_pending = true;
    }

    /// Animates the fractional translation with a `Duration` + [`EasingCurve`] transition.
    pub fn set_timed_offset(&mut self, offset: Vec2, duration_secs: f32, curve: EasingCurve) {
        if !timed_target_changed(self.offset_x_timed.as_ref(), offset.x)
            && !timed_target_changed(self.offset_y_timed.as_ref(), offset.y)
        {
            return;
        }
        self.reseed_all_existing_timed(duration_secs, curve);
        reseed_timed_target_or_existing(
            &mut self.offset_x_timed,
            self.offset_x.as_ref(),
            offset.x,
            duration_secs,
            curve,
        );
        reseed_timed_target_or_existing(
            &mut self.offset_y_timed,
            self.offset_y.as_ref(),
            offset.y,
            duration_secs,
            curve,
        );
        self.timed_pending = true;
    }

    /// Current uniform scale, preferring timed curves (`None` when unseeded).
    #[must_use]
    pub fn scale_value(&self) -> Option<Vec2> {
        let x = timed_then_spring(self.scale_x_timed, self.scale_x);
        let y = timed_then_spring(self.scale_y_timed, self.scale_y);
        if x.is_none() && y.is_none() {
            None
        } else {
            Some(Vec2::new(x.unwrap_or(1.0), y.unwrap_or(1.0)))
        }
    }

    /// Current rotation in turns, preferring the timed curve.
    #[must_use]
    pub fn turns_value(&self) -> Option<f32> {
        timed_then_spring(self.turns_timed, self.turns)
    }

    /// Current fractional translation, preferring timed curves (`None` when unseeded).
    #[must_use]
    pub fn offset_value(&self) -> Option<Vec2> {
        let x = timed_then_spring(self.offset_x_timed, self.offset_x);
        let y = timed_then_spring(self.offset_y_timed, self.offset_y);
        if x.is_none() && y.is_none() {
            None
        } else {
            Some(Vec2::new(x.unwrap_or(0.0), y.unwrap_or(0.0)))
        }
    }

    /// Advances every configured spring and timed curve.
    ///
    /// Returns `true` exactly once per timed group, on the
    /// transitioning→settled edge (see `AnimatedBoxState::step`).
    pub(super) fn step(
        &mut self,
        dt_secs: f32,
        reduced_motion: bool,
        style: ReducedMotionStyle,
    ) -> bool {
        // ONE slot list drives the was-incomplete probe, the stepping pass,
        // and the present/complete accounting (see `scalar_slots`).
        let slots = self.scalar_slots();
        let was_incomplete = slots.iter().any(|slot| {
            matches!(slot, SpringTimedSlot::Scalar { timed, .. }
                if timed.as_ref().is_some_and(|curve| !curve.completed))
        });

        let mut any_present = false;
        let mut all_complete = true;
        for slot in slots {
            let SpringTimedSlot::Scalar { spring, timed } = slot else {
                continue;
            };
            if let Some(spring) = spring.as_mut() {
                let _ = spring.step(dt_secs, reduced_motion);
            }
            if let Some(curve) = timed.as_mut() {
                any_present = true;
                let _ = curve.step_styled(dt_secs, reduced_motion, style);
                all_complete &= curve.completed;
            }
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
        for slot in self.scalar_slots() {
            let SpringTimedSlot::Scalar { spring, timed } = slot else {
                continue;
            };
            if let Some(spring) = spring.as_mut() {
                let _ = spring.step(dt_secs, reduced_motion);
            }
            if let Some(curve) = timed.as_mut() {
                curve.accrue_muted(dt_secs, reduced_motion, style);
            }
        }
    }
}

/// Scale-animated container mirroring Flutter's `AnimatedScale`.
pub struct AnimatedScale {
    scale: f32,
    style: UiStyle,
    children: Vec<AnyUiElement>,
    driver: MotionDriver,
    emit_on_end: bool,
}

impl AnimatedScale {
    /// Creates a container that starts at `scale` (Flutter's `AnimatedScale.scale`).
    #[must_use]
    pub fn new(scale: f32, duration_secs: f32) -> Self {
        Self {
            scale: finite_or(scale, 1.0),
            style: UiStyle::default(),
            children: Vec::new(),
            driver: MotionDriver::timed(duration_secs, EasingCurve::Linear),
            emit_on_end: true,
        }
    }

    /// Creates a container whose later retargets run on the given
    /// spring description instead of a timed transition.
    #[must_use]
    pub fn new_spring(scale: f32, spring: SpringDescription) -> Self {
        Self {
            scale: finite_or(scale, 1.0),
            style: UiStyle::default(),
            children: Vec::new(),
            driver: MotionDriver::spring(spring),
            emit_on_end: true,
        }
    }

    /// Sets the current scale factor.
    #[must_use]
    pub const fn scale(mut self, scale: f32) -> Self {
        self.scale = finite_or(scale, 1.0);
        self
    }
}

animated_driver_builder!(AnimatedScale);

impl IntoUiElement for AnimatedScale {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            scale,
            style,
            children,
            driver,
            emit_on_end,
        } = self;
        let mut state = AnimatedTransformState::default();
        state.set_target_scale(scale);
        state.driver = driver;
        state.emit_on_end = emit_on_end;
        spawn_transform(
            commands,
            parent,
            style,
            children,
            state,
            UiTransform::from_scale(Vec2::splat(scale)),
        )
    }
}

/// Rotation-animated container mirroring Flutter's `AnimatedRotation`.
///
/// `alignment` is not modelled: Bevy rotates around the node centre, which is
/// Flutter's default `Alignment.center`.
pub struct AnimatedRotation {
    turns: f32,
    style: UiStyle,
    children: Vec<AnyUiElement>,
    driver: MotionDriver,
    emit_on_end: bool,
}

impl AnimatedRotation {
    /// Creates a container that starts at `turns` (`AnimatedRotation.turns`).
    #[must_use]
    pub fn new(turns: f32, duration_secs: f32) -> Self {
        Self {
            turns: finite_or(turns, 0.0),
            style: UiStyle::default(),
            children: Vec::new(),
            driver: MotionDriver::timed(duration_secs, EasingCurve::Linear),
            emit_on_end: true,
        }
    }

    /// Creates a container whose later retargets run on the given
    /// spring description instead of a timed transition.
    #[must_use]
    pub fn new_spring(turns: f32, spring: SpringDescription) -> Self {
        Self {
            turns: finite_or(turns, 0.0),
            style: UiStyle::default(),
            children: Vec::new(),
            driver: MotionDriver::spring(spring),
            emit_on_end: true,
        }
    }

    /// Sets the current rotation in turns (`1.0` = 360°).
    #[must_use]
    pub const fn turns(mut self, turns: f32) -> Self {
        self.turns = finite_or(turns, 0.0);
        self
    }
}

animated_driver_builder!(AnimatedRotation);

impl IntoUiElement for AnimatedRotation {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            turns,
            style,
            children,
            driver,
            emit_on_end,
        } = self;
        let mut state = AnimatedTransformState::default();
        state.set_target_turns(turns);
        state.driver = driver;
        state.emit_on_end = emit_on_end;
        spawn_transform(
            commands,
            parent,
            style,
            children,
            state,
            UiTransform::from_rotation(Rot2::radians(turns * std::f32::consts::TAU)),
        )
    }
}

/// Translation-animated container mirroring Flutter's `AnimatedSlide`.
///
/// The offset is a fraction of the node's own size, matching
/// `SlideTransition`/`FractionalTranslation`; it is expressed as a percentage
/// [`bevy::ui::Val2`] translation so it stays resolution independent.
pub struct AnimatedSlide {
    offset: Vec2,
    style: UiStyle,
    children: Vec<AnyUiElement>,
    driver: MotionDriver,
    emit_on_end: bool,
}

impl AnimatedSlide {
    /// Creates a container that starts at `offset` (`AnimatedSlide.offset`).
    #[must_use]
    pub fn new(offset: Vec2, duration_secs: f32) -> Self {
        Self {
            offset: sanitize_offset(offset),
            style: UiStyle::default(),
            children: Vec::new(),
            driver: MotionDriver::timed(duration_secs, EasingCurve::Linear),
            emit_on_end: true,
        }
    }

    /// Creates a container whose later retargets run on the given
    /// spring description instead of a timed transition.
    #[must_use]
    pub fn new_spring(offset: Vec2, spring: SpringDescription) -> Self {
        Self {
            offset: sanitize_offset(offset),
            style: UiStyle::default(),
            children: Vec::new(),
            driver: MotionDriver::spring(spring),
            emit_on_end: true,
        }
    }

    /// Sets the current fractional offset.
    #[must_use]
    pub const fn offset(mut self, offset: Vec2) -> Self {
        self.offset = sanitize_offset(offset);
        self
    }
}

animated_driver_builder!(AnimatedSlide);

impl IntoUiElement for AnimatedSlide {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            offset,
            style,
            children,
            driver,
            emit_on_end,
        } = self;
        let mut state = AnimatedTransformState::default();
        state.set_target_offset(offset);
        state.driver = driver;
        state.emit_on_end = emit_on_end;
        spawn_transform(
            commands,
            parent,
            style,
            children,
            state,
            percent_translation(offset.x, offset.y),
        )
    }
}

/// Spawns a node carrying a seeded transform state and its initial transform.
fn spawn_transform(
    commands: &mut Commands,
    parent: Option<Entity>,
    style: UiStyle,
    children: Vec<AnyUiElement>,
    state: AnimatedTransformState,
    transform: UiTransform,
) -> Entity {
    let entity = style.spawn_node_entity(commands, parent);
    commands.entity(entity).insert((state, transform));
    attach_local_opacity(commands, entity, &style);
    spawn_children(children, commands, entity);
    entity
}
