//! Physical-model animation: `AnimatedPhysicalModel` tweens elevation, fill
//! colour, shadow colour and corner radius, mirroring Flutter's widget of the
//! same name.

use super::curve::EasingCurve;
use super::helpers::animated_builder_traits;
use super::helpers::{attach_local_opacity, non_negative_or, sanitize_duration, spawn_children};
use super::spring::ReducedMotionStyle;
use super::timed::{TimedColor, TimedCurve};
use crate::core::{AnyUiElement, IntoUiElement, UiStyle};
use crate::display::UiClipBehavior;
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::ui::{BackgroundColor, BorderRadius, BoxShadow, Overflow, Val};

/// Visual target of an [`AnimatedPhysicalModel`] (Flutter's `PhysicalModel`
/// properties): elevation, fill and shadow colours, and the uniform corner
/// radius in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhysicalModelStyle {
    /// Target elevation in logical pixels (`>= 0.0`).
    pub elevation: f32,
    /// Target fill colour (`BackgroundColor`).
    pub color: Color,
    /// Target shadow colour.
    pub shadow_color: Color,
    /// Target uniform corner radius in logical pixels.
    pub border_radius: f32,
}

impl PhysicalModelStyle {
    /// Creates a style target.
    #[must_use]
    pub const fn new(
        elevation: f32,
        color: Color,
        shadow_color: Color,
        border_radius: f32,
    ) -> Self {
        Self {
            elevation: non_negative_or(elevation, 0.0),
            color,
            shadow_color,
            border_radius: non_negative_or(border_radius, 0.0),
        }
    }
}

impl Default for PhysicalModelStyle {
    fn default() -> Self {
        Self {
            elevation: 0.0,
            color: Color::WHITE,
            shadow_color: Color::BLACK,
            border_radius: 0.0,
        }
    }
}

/// Shape of an [`AnimatedPhysicalModel`] (`PhysicalModel.shape`).
///
/// Like Flutter, `shape` is not animated; it is applied at spawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum PhysicalModelShape {
    /// Rounded rectangle using the animated border radius (default).
    #[default]
    Rectangle,
    /// Circle (`BorderRadius::MAX` at spawn; the animated radius is ignored).
    Circle,
}

/// Timed elevation/colour/radius animation for an [`AnimatedPhysicalModel`],
/// mirroring Flutter's widget: `elevation`, `color`, `shadowColor`, and
/// `borderRadius` tween together with the state's duration and curve.
///
/// Elevation maps onto Flutter's `PhysicalModel` shadow:
/// `RenderPhysicalModel` paints it with `Canvas.drawShadow`, so the
/// shadow is Skia's ambient + spot pair
/// ([`crate::flutter_draw_shadow`]) in the animated shadow colour.
/// Elevation `0.0` renders no shadow (empty [`BoxShadow`]), matching
/// how level-0 elevations paint nothing. When `animate_color` /
/// `animate_shadow_color` are `false`, the corresponding colour snaps to its
/// target at retarget time while the other properties keep animating,
/// exactly like Flutter.
#[derive(Component, Debug, Clone)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "the fields are independent flags mirroring Flutter's public state API; grouping them into enums would break downstream field access"
)]
pub struct AnimatedPhysicalModelState {
    /// Timed elevation in logical pixels.
    pub elevation: TimedCurve,
    /// Timed fill colour.
    pub color: TimedColor,
    /// Timed shadow colour.
    pub shadow_color: TimedColor,
    /// Timed uniform corner radius in logical pixels.
    pub border_radius: TimedCurve,
    /// Transition duration in seconds used by [`Self::set_target`].
    pub duration_secs: f32,
    /// Easing used by [`Self::set_target`].
    pub curve: EasingCurve,
    /// Whether completion emits [`crate::motion::AnimatedPrimitiveCompleted`] (`onEnd`).
    pub emit_on_end: bool,
    /// Whether the fill colour tweens (otherwise it snaps on retarget).
    pub animate_color: bool,
    /// Whether the shadow colour tweens (otherwise it snaps on retarget).
    pub animate_shadow_color: bool,
    /// Whether the shape is a circle (radius writes are then suppressed).
    pub is_circle: bool,
    /// `true` while a timed group awaits its single completion report.
    pub timed_pending: bool,
}

impl AnimatedPhysicalModelState {
    /// Creates a settled state pinned at `style`.
    #[must_use]
    pub fn new(style: PhysicalModelStyle) -> Self {
        Self {
            elevation: TimedCurve::settled_at(non_negative_or(style.elevation, 0.0)),
            color: TimedColor::settled_at(style.color),
            shadow_color: TimedColor::settled_at(style.shadow_color),
            border_radius: TimedCurve::settled_at(non_negative_or(style.border_radius, 0.0)),
            duration_secs: 0.0,
            curve: EasingCurve::Linear,
            emit_on_end: true,
            animate_color: true,
            animate_shadow_color: true,
            is_circle: false,
            timed_pending: false,
        }
    }

    /// Sets the duration and curve used by [`Self::set_target`].
    pub const fn set_duration_curve(&mut self, duration_secs: f32, curve: EasingCurve) {
        self.duration_secs = sanitize_duration(duration_secs);
        self.curve = curve;
    }

    /// Retargets to `style` over the state's duration and curve.
    pub fn set_target(&mut self, style: PhysicalModelStyle) {
        let (duration_secs, curve) = (self.duration_secs, self.curve);
        self.apply(style, duration_secs, curve);
    }

    /// Retargets to `style` with an explicit duration and curve.
    pub fn set_timed(&mut self, style: PhysicalModelStyle, duration_secs: f32, curve: EasingCurve) {
        self.apply(style, sanitize_duration(duration_secs), curve);
    }

    /// Retargets only the elevation.
    pub fn set_target_elevation(&mut self, elevation: f32) {
        let mut style = self.style_value();
        style.elevation = elevation;
        self.set_target(style);
    }

    /// Retargets only the fill colour.
    pub fn set_target_color(&mut self, color: Color) {
        let mut style = self.style_value();
        style.color = color;
        self.set_target(style);
    }

    /// Retargets only the shadow colour.
    pub fn set_target_shadow_color(&mut self, shadow_color: Color) {
        let mut style = self.style_value();
        style.shadow_color = shadow_color;
        self.set_target(style);
    }

    /// Retargets only the uniform corner radius.
    pub fn set_target_border_radius(&mut self, border_radius: f32) {
        let mut style = self.style_value();
        style.border_radius = border_radius;
        self.set_target(style);
    }

    /// Retargets the timed properties to `style`, re-seeding the shared group
    /// when any animated target changed and snapping colours whose animation
    /// is disabled.
    fn apply(&mut self, style: PhysicalModelStyle, duration_secs: f32, curve: EasingCurve) {
        let elevation = non_negative_or(style.elevation, 0.0);
        let border_radius = non_negative_or(style.border_radius, 0.0);
        // WP-23-2/ANIM-01: the timed properties share one controller —
        // when any of them changes target, every timed property
        // re-bases from its rendered value at the full duration, so the
        // group stays synchronised and completion reports once at the
        // settle. Colours with `animate_*_color == false` snap instead
        // and neither trigger nor join the timed group (as in Flutter).
        let timed_changed = !self.elevation.targets_same(elevation)
            || !self.border_radius.targets_same(border_radius)
            || (self.animate_color && !self.color.targets_same(style.color))
            || (self.animate_shadow_color && !self.shadow_color.targets_same(style.shadow_color));
        if timed_changed {
            let from = self.elevation.value();
            self.elevation = TimedCurve::new(from, elevation, duration_secs, curve);
            let from = self.border_radius.value();
            self.border_radius = TimedCurve::new(from, border_radius, duration_secs, curve);
            if self.animate_color {
                let (from, to) = (self.color.value(), self.color.to);
                let to = if self.color.targets_same(style.color) {
                    to
                } else {
                    style.color
                };
                self.color = TimedColor::new(from, to, duration_secs, curve);
            }
            if self.animate_shadow_color {
                let (from, to) = (self.shadow_color.value(), self.shadow_color.to);
                let to = if self.shadow_color.targets_same(style.shadow_color) {
                    to
                } else {
                    style.shadow_color
                };
                self.shadow_color = TimedColor::new(from, to, duration_secs, curve);
            }
            // Unconditional (WP-23-2/ANIM-02): a zero-duration group is
            // born completed; only this flag lets the step report it.
            self.timed_pending = true;
        }
        if !self.animate_color {
            self.color = TimedColor::settled_at(style.color);
        }
        if !self.animate_shadow_color {
            self.shadow_color = TimedColor::settled_at(style.shadow_color);
        }
    }

    /// Current rendered elevation in logical pixels.
    #[must_use]
    pub fn elevation_value(&self) -> f32 {
        self.elevation.value().max(0.0)
    }

    /// Current rendered fill colour.
    #[must_use]
    pub fn color_value(&self) -> Color {
        self.color.value()
    }

    /// Current rendered shadow colour.
    #[must_use]
    pub fn shadow_color_value(&self) -> Color {
        self.shadow_color.value()
    }

    /// Current rendered uniform corner radius in logical pixels.
    #[must_use]
    pub fn border_radius_value(&self) -> f32 {
        self.border_radius.value().max(0.0)
    }

    /// Current rendered style target.
    #[must_use]
    pub fn style_value(&self) -> PhysicalModelStyle {
        PhysicalModelStyle {
            elevation: self.elevation_value(),
            color: self.color_value(),
            shadow_color: self.shadow_color_value(),
            border_radius: self.border_radius_value(),
        }
    }

    /// Current rendered shadow (empty at elevation `0.0`); see the type docs
    /// for the elevation mapping.
    #[must_use]
    pub fn shadow_value(&self) -> BoxShadow {
        crate::flutter_draw_shadow(self.elevation_value(), self.shadow_color_value())
    }

    /// Advances every timed curve; returns `true` exactly once per group, on
    /// the transitioning→settled edge (see `AnimatedBoxState::step`).
    pub(super) fn step(
        &mut self,
        dt_secs: f32,
        reduced_motion: bool,
        style: ReducedMotionStyle,
    ) -> bool {
        let was_incomplete = !self.elevation.completed
            || !self.color.completed
            || !self.shadow_color.completed
            || !self.border_radius.completed;
        let _ = self.elevation.step_styled(dt_secs, reduced_motion, style);
        let _ = self.color.step_styled(dt_secs, reduced_motion, style);
        let _ = self
            .shadow_color
            .step_styled(dt_secs, reduced_motion, style);
        let _ = self
            .border_radius
            .step_styled(dt_secs, reduced_motion, style);
        let all_complete = self.elevation.completed
            && self.color.completed
            && self.shadow_color.completed
            && self.border_radius.completed;
        if all_complete && (was_incomplete || self.timed_pending) {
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
        self.elevation.accrue_muted(dt_secs, reduced_motion, style);
        self.color.accrue_muted(dt_secs, reduced_motion, style);
        self.shadow_color
            .accrue_muted(dt_secs, reduced_motion, style);
        self.border_radius
            .accrue_muted(dt_secs, reduced_motion, style);
    }
}

/// Physical-model container mirroring Flutter's `AnimatedPhysicalModel`.
///
/// The initial `target` is applied at spawn (fill colour, corner radius —
/// or `BorderRadius::MAX` for [`PhysicalModelShape::Circle`] — clip policy,
/// and shadow); retarget with
/// [`AnimatedPhysicalModelState::set_target`] afterwards. `shape` and
/// `clip_behavior` are static, as in Flutter.
pub struct AnimatedPhysicalModel {
    target: PhysicalModelStyle,
    shape: PhysicalModelShape,
    clip_behavior: UiClipBehavior,
    animate_color: bool,
    animate_shadow_color: bool,
    duration_secs: f32,
    curve: EasingCurve,
    emit_on_end: bool,
    style: UiStyle,
    children: Vec<AnyUiElement>,
}

impl AnimatedPhysicalModel {
    /// Creates a physical model starting at `target` whose retargets run
    /// timed transitions over `duration_secs` (Flutter's
    /// `AnimatedPhysicalModel.duration` is required) with the default
    /// linear curve; set the curve with [`Self::curve`].
    #[must_use]
    pub fn new(target: PhysicalModelStyle, duration_secs: f32) -> Self {
        Self {
            target: PhysicalModelStyle::new(
                target.elevation,
                target.color,
                target.shadow_color,
                target.border_radius,
            ),
            shape: PhysicalModelShape::Rectangle,
            clip_behavior: UiClipBehavior::None,
            animate_color: true,
            animate_shadow_color: true,
            duration_secs: sanitize_duration(duration_secs),
            curve: EasingCurve::Linear,
            emit_on_end: true,
            style: UiStyle::default(),
            children: Vec::new(),
        }
    }

    /// Sets the transition duration used by later retargets
    /// (`AnimatedPhysicalModel.duration`).
    #[must_use]
    pub const fn duration(mut self, duration_secs: f32) -> Self {
        self.duration_secs = sanitize_duration(duration_secs);
        self
    }

    /// Sets the transition easing curve (`AnimatedPhysicalModel.curve`);
    /// defaults to [`EasingCurve::Linear`].
    #[must_use]
    pub const fn curve(mut self, curve: EasingCurve) -> Self {
        self.curve = curve;
        self
    }

    /// Sets whether completion emits [`crate::motion::AnimatedPrimitiveCompleted`] (`onEnd`);
    /// defaults to `true`.
    #[must_use]
    pub const fn on_end(mut self, on_end: bool) -> Self {
        self.emit_on_end = on_end;
        self
    }

    /// Sets the shape (`PhysicalModel.shape`; static, applied at spawn).
    #[must_use]
    pub const fn shape(mut self, shape: PhysicalModelShape) -> Self {
        self.shape = shape;
        self
    }

    /// Sets the clipping policy (`PhysicalModel.clipBehavior`; static).
    #[must_use]
    pub const fn clip_behavior(mut self, clip_behavior: UiClipBehavior) -> Self {
        self.clip_behavior = clip_behavior;
        self
    }

    /// Sets whether the fill colour tweens on retarget (`animateColor`).
    #[must_use]
    pub const fn animate_color(mut self, animate: bool) -> Self {
        self.animate_color = animate;
        self
    }

    /// Sets whether the shadow colour tweens on retarget (`animateShadowColor`).
    #[must_use]
    pub const fn animate_shadow_color(mut self, animate: bool) -> Self {
        self.animate_shadow_color = animate;
        self
    }
}

animated_builder_traits!(AnimatedPhysicalModel);

impl IntoUiElement for AnimatedPhysicalModel {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            target,
            shape,
            clip_behavior,
            animate_color,
            animate_shadow_color,
            duration_secs,
            curve,
            emit_on_end,
            mut style,
            children,
        } = self;
        let is_circle = shape == PhysicalModelShape::Circle;
        style.border_radius = if is_circle {
            BorderRadius::MAX
        } else {
            BorderRadius::all(Val::Px(non_negative_or(target.border_radius, 0.0)))
        };
        style.overflow = match clip_behavior {
            UiClipBehavior::None => Overflow::DEFAULT,
            UiClipBehavior::HardEdge => Overflow::clip(),
        };
        let entity = style.spawn_node_entity(commands, parent);
        let mut state = AnimatedPhysicalModelState::new(target);
        state.duration_secs = duration_secs;
        state.curve = curve;
        state.emit_on_end = emit_on_end;
        state.animate_color = animate_color;
        state.animate_shadow_color = animate_shadow_color;
        state.is_circle = is_circle;
        let shadow = state.shadow_value();
        commands
            .entity(entity)
            .insert(BackgroundColor(target.color));
        if !shadow.0.is_empty() {
            commands.entity(entity).insert(shadow);
        }
        commands.entity(entity).insert(state);
        attach_local_opacity(commands, entity, &style);
        spawn_children(children, commands, entity);
        entity
    }
}

#[cfg(test)]
mod tests {
    use super::{AnimatedPhysicalModelState, PhysicalModelStyle};
    use crate::flutter_draw_shadow;
    use crate::motion::curve::EasingCurve;
    use crate::motion::spring::ReducedMotionStyle;
    use bevy::color::Color;
    use bevy::ui::Val;

    #[test]
    fn zero_duration_group_reports_on_end_exactly_once() {
        // WP-23-2/ANIM-02: a duration-0 physical retarget is born
        // completed on every property; pending was previously derived
        // from `!all_completed()` (false here), losing the report.
        let mut state = AnimatedPhysicalModelState::new(PhysicalModelStyle::new(
            0.0,
            Color::WHITE,
            Color::BLACK,
            0.0,
        ));
        state.set_timed(
            PhysicalModelStyle::new(10.0, Color::srgb(1.0, 0.0, 0.0), Color::BLACK, 4.0),
            0.0,
            EasingCurve::Linear,
        );
        assert_eq!(state.elevation_value(), 10.0);
        assert!(state.step(0.016, false, ReducedMotionStyle::Snap));
        assert!(!state.step(0.016, false, ReducedMotionStyle::Snap));
    }

    #[test]
    fn retarget_reseeds_whole_timed_group_and_reports_once_at_settle() {
        // WP-23-2/ANIM-01: changing only the radius target re-bases the
        // elevation leg onto the same clock.
        let mut state = AnimatedPhysicalModelState::new(PhysicalModelStyle::new(
            0.0,
            Color::WHITE,
            Color::BLACK,
            0.0,
        ));
        state.set_timed(
            PhysicalModelStyle::new(100.0, Color::WHITE, Color::BLACK, 100.0),
            1.0,
            EasingCurve::Linear,
        );
        assert!(!state.step(0.5, false, ReducedMotionStyle::Snap));
        state.set_timed(
            PhysicalModelStyle::new(100.0, Color::WHITE, Color::BLACK, 200.0),
            1.0,
            EasingCurve::Linear,
        );
        assert!(!state.step(0.5, false, ReducedMotionStyle::Snap));
        assert_eq!(state.elevation_value(), 75.0);
        assert_eq!(state.border_radius_value(), 125.0);
        assert!(state.step(0.5, false, ReducedMotionStyle::Snap));
        assert!(!state.step(0.5, false, ReducedMotionStyle::Snap));
        assert_eq!(state.elevation_value(), 100.0);
        assert_eq!(state.border_radius_value(), 200.0);
    }

    #[test]
    #[allow(
        clippy::panic,
        reason = "unit-test helper extracts pixel geometry; a non-pixel variant must fail the test"
    )]
    fn shadow_value_paints_the_draw_shadow_model() {
        // Flutter's `RenderPhysicalModel` paints elevation with
        // `Canvas.drawShadow` (ambient + spot), not the former single
        // generic layer at `elevation * 0.5` / `elevation * 1.5`.
        let px = |value: &Val| match value {
            Val::Px(px) => *px,
            other => panic!("expected pixel geometry, got {other:?}"),
        };
        let mut state = AnimatedPhysicalModelState::new(PhysicalModelStyle::new(
            0.0,
            Color::WHITE,
            Color::BLACK,
            0.0,
        ));
        assert_eq!(
            state.shadow_value().0.len(),
            0,
            "elevation 0 paints nothing"
        );
        state.set_timed(
            PhysicalModelStyle::new(6.0, Color::WHITE, Color::BLACK, 0.0),
            1.0,
            EasingCurve::Linear,
        );
        // Mid-tween (3 dp) the shadow is the drawShadow model at the
        // interpolated elevation, between the 0 dp and 6 dp endpoints:
        // intermediate heights are continuous, never snapped.
        assert!(!state.step(0.5, false, ReducedMotionStyle::Snap));
        assert_eq!(state.elevation_value(), 3.0);
        assert_eq!(state.shadow_value(), flutter_draw_shadow(3.0, Color::BLACK));
        let spot_y = px(&state.shadow_value().0[1].y_offset);
        assert!(
            (spot_y - 3.8958).abs() < 1e-3,
            "mid-tween spot offset: {spot_y}"
        );
        assert!(state.step(0.5, false, ReducedMotionStyle::Snap));
        assert_eq!(state.shadow_value(), flutter_draw_shadow(6.0, Color::BLACK));
        assert_eq!(state.shadow_value().0.len(), 2, "ambient + spot");
    }
}
