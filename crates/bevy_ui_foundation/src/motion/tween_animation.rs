//! Scalar and colour tween animation builders mirroring Flutter's
//! `TweenAnimationBuilder`, plus the running state components they spawn.

use super::curve::EasingCurve;
use super::helpers::animated_builder_traits;
use super::helpers::{
    SAME_TARGET_EPSILON, attach_local_opacity, sanitize_duration, spawn_children,
};
use super::spring::ReducedMotionStyle;
use super::timed::{ColorTween, TimedColor, TimedCurve, Tween};
use crate::core::{AnyUiElement, IntoUiElement, UiStyle};
use crate::numeric::finite_or;
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;

/// Marks `timed` completed at its (already reached) target without
/// running the duration (`begin == end` tweens never start).
const fn complete_now(timed: &mut TimedCurve) {
    timed.completed = true;
    timed.elapsed_secs = timed.duration_secs;
}

/// Running `TweenAnimationBuilder` state (scalar): the implicit-animation
/// counterpart of Flutter's `TweenAnimationBuilder<T>`.
///
/// Bevy has no builder callback, so the animated value is exposed through
/// [`Self::value`] for the host's own systems to consume; the step system
/// advances it and emits [`crate::motion::AnimatedPrimitiveCompleted`] once on completion.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct TweenAnimationState {
    /// Current tween range (`begin` is re-based on every retarget).
    pub tween: Tween,
    /// Active timed transition.
    pub timed: TimedCurve,
    /// Full transition duration in seconds.
    pub duration_secs: f32,
    /// Easing applied to transitions.
    pub curve: EasingCurve,
}

impl TweenAnimationState {
    /// Creates a state animating `begin → end` over `duration_secs`.
    ///
    /// A `begin == end` tween starts completed and never animates
    /// (Flutter's `TweenAnimationBuilder` does not start a tween
    /// whose endpoints match,
    /// `widgets/tween_animation_builder.dart:124-131`), so no
    /// spurious completion fires after the duration.
    #[must_use]
    pub fn new(begin: f32, end: f32, duration_secs: f32, curve: EasingCurve) -> Self {
        let mut timed = TimedCurve::new(begin, end, duration_secs, curve);
        if (begin - end).abs() <= SAME_TARGET_EPSILON {
            complete_now(&mut timed);
        }
        Self {
            tween: Tween::new(begin, end),
            timed,
            duration_secs: sanitize_duration(duration_secs),
            curve,
        }
    }

    /// Current animated value.
    #[must_use]
    pub fn value(&self) -> f32 {
        self.timed.value()
    }

    /// Retargets to `end` from the currently rendered value, restarting the
    /// full duration — but only when `end` actually changed (Flutter's
    /// `didUpdateWidget` guard).
    pub fn set_end(&mut self, end: f32) {
        if !end.is_finite() || (end - self.tween.end).abs() <= SAME_TARGET_EPSILON {
            return;
        }
        let current = self.value();
        self.tween = Tween::new(current, end);
        self.timed = TimedCurve::new(current, end, self.duration_secs, self.curve);
        if (current - end).abs() <= SAME_TARGET_EPSILON {
            complete_now(&mut self.timed);
        }
    }

    /// Proportional retarget (see [`TimedCurve::set_target_proportional`]).
    ///
    /// The proportional duration is computed from the *old* tween
    /// range (`|tween.end - tween.begin|` before rebasing) and the
    /// immutable full duration: rebasing first (the former
    /// behaviour) made range and remaining distance identical, so
    /// the proportionality always cancelled to the full duration.
    ///
    /// A settled old tween (`begin == end`) has no range to scale
    /// by and takes the full duration, like Flutter's infinite-range
    /// fraction.
    pub fn set_end_proportional(&mut self, end: f32) {
        if !end.is_finite() {
            return;
        }
        let current = self.value();
        let old_range = (self.tween.end - self.tween.begin).abs();
        let remaining = (end - current).abs();
        let full = sanitize_duration(self.duration_secs);
        let duration = if remaining <= SAME_TARGET_EPSILON || old_range <= SAME_TARGET_EPSILON {
            full
        } else {
            full * (remaining / old_range)
        };
        self.tween = Tween::new(current, end);
        self.timed = TimedCurve::new(current, end, duration, self.curve);
        self.timed.full_duration_secs = full;
        if remaining <= SAME_TARGET_EPSILON {
            complete_now(&mut self.timed);
        }
    }

    /// Advances and reports the completion edge.
    pub(super) fn step(
        &mut self,
        dt_secs: f32,
        reduced_motion: bool,
        style: ReducedMotionStyle,
    ) -> bool {
        let was_complete = self.timed.completed;
        let _ = self.timed.step_styled(dt_secs, reduced_motion, style);
        !was_complete && self.timed.completed
    }

    /// Accrues muted elapsed time without completing anything
    /// (WP-27-3/C-L16, ANIM-15); see `AnimatedBoxState::accrue_muted`.
    pub(super) fn accrue_muted(
        &mut self,
        dt_secs: f32,
        reduced_motion: bool,
        style: ReducedMotionStyle,
    ) {
        self.timed.accrue_muted(dt_secs, reduced_motion, style);
    }
}

/// Scalar `TweenAnimationBuilder` container mirroring Flutter's widget.
///
/// Spawns a plain node carrying [`TweenAnimationState`] (plus any children);
/// read the animated value from that component each frame.
pub struct TweenAnimationBuilder {
    begin: f32,
    end: f32,
    duration_secs: f32,
    curve: EasingCurve,
    style: UiStyle,
    children: Vec<AnyUiElement>,
}

impl TweenAnimationBuilder {
    /// Creates a builder animating `begin → end` over the duration.
    #[must_use]
    pub fn new(begin: f32, end: f32, duration_secs: f32, curve: EasingCurve) -> Self {
        Self {
            begin: finite_or(begin, 0.0),
            end: if end.is_finite() {
                end
            } else if begin.is_finite() {
                begin
            } else {
                0.0
            },
            duration_secs: sanitize_duration(duration_secs),
            curve,
            style: UiStyle::default(),
            children: Vec::new(),
        }
    }
}

animated_builder_traits!(TweenAnimationBuilder);

impl IntoUiElement for TweenAnimationBuilder {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            begin,
            end,
            duration_secs,
            curve,
            style,
            children,
        } = self;
        let entity = style.spawn_node_entity(commands, parent);
        commands
            .entity(entity)
            .insert(TweenAnimationState::new(begin, end, duration_secs, curve));
        attach_local_opacity(commands, entity, &style);
        spawn_children(children, commands, entity);
        entity
    }
}

/// Running colour tween-animation state (the `TweenAnimationBuilder<Color>`
/// analogue); see [`TweenAnimationState`].
#[derive(Component, Debug, Clone, PartialEq)]
pub struct TweenColorAnimationState {
    /// Current tween range.
    pub tween: ColorTween,
    /// Active timed transition.
    pub timed: TimedColor,
    /// Full transition duration in seconds.
    pub duration_secs: f32,
    /// Easing applied to transitions.
    pub curve: EasingCurve,
}

impl TweenColorAnimationState {
    /// Creates a state animating `begin → end` over `duration_secs`.
    ///
    /// A `begin == end` tween starts completed, like the scalar
    /// analogue ([`TweenAnimationState::new`]).
    #[must_use]
    pub fn new(begin: Color, end: Color, duration_secs: f32, curve: EasingCurve) -> Self {
        let mut timed = TimedColor::new(begin, end, duration_secs, curve);
        if begin == end {
            timed.completed = true;
            timed.elapsed_secs = timed.duration_secs;
        }
        Self {
            tween: ColorTween::new(begin, end),
            timed,
            duration_secs: sanitize_duration(duration_secs),
            curve,
        }
    }

    /// Current animated colour.
    #[must_use]
    pub fn value(&self) -> Color {
        self.timed.value()
    }

    /// Retargets to `end` from the rendered colour (same-target guarded).
    pub fn set_end(&mut self, end: Color) {
        if self.timed.targets_same(end) && (end == self.tween.end) {
            return;
        }
        let current = self.value();
        self.tween = ColorTween::new(current, end);
        self.timed = TimedColor::new(current, end, self.duration_secs, self.curve);
        if current == end {
            self.timed.completed = true;
            self.timed.elapsed_secs = self.timed.duration_secs;
        }
    }

    /// Advances and reports the completion edge.
    pub(super) fn step(
        &mut self,
        dt_secs: f32,
        reduced_motion: bool,
        style: ReducedMotionStyle,
    ) -> bool {
        let was_complete = self.timed.completed;
        let _ = self.timed.step_styled(dt_secs, reduced_motion, style);
        !was_complete && self.timed.completed
    }

    /// Accrues muted elapsed time without completing anything
    /// (WP-27-3/C-L16, ANIM-15); see `AnimatedBoxState::accrue_muted`.
    pub(super) fn accrue_muted(
        &mut self,
        dt_secs: f32,
        reduced_motion: bool,
        style: ReducedMotionStyle,
    ) {
        self.timed.accrue_muted(dt_secs, reduced_motion, style);
    }
}

/// Colour `TweenAnimationBuilder` container; see [`TweenAnimationBuilder`].
pub struct TweenColorAnimationBuilder {
    begin: Color,
    end: Color,
    duration_secs: f32,
    curve: EasingCurve,
    style: UiStyle,
    children: Vec<AnyUiElement>,
}

impl TweenColorAnimationBuilder {
    /// Creates a builder animating `begin → end` over the duration.
    #[must_use]
    pub fn new(begin: Color, end: Color, duration_secs: f32, curve: EasingCurve) -> Self {
        Self {
            begin,
            end,
            duration_secs: sanitize_duration(duration_secs),
            curve,
            style: UiStyle::default(),
            children: Vec::new(),
        }
    }
}

animated_builder_traits!(TweenColorAnimationBuilder);

impl IntoUiElement for TweenColorAnimationBuilder {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            begin,
            end,
            duration_secs,
            curve,
            style,
            children,
        } = self;
        let entity = style.spawn_node_entity(commands, parent);
        commands
            .entity(entity)
            .insert(TweenColorAnimationState::new(
                begin,
                end,
                duration_secs,
                curve,
            ));
        attach_local_opacity(commands, entity, &style);
        spawn_children(children, commands, entity);
        entity
    }
}
