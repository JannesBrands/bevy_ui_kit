//! Cross-fade and size animations: `AnimatedCrossFade`, mirroring Flutter's
//! widget of the same name, and `AnimatedSize`, which tweens a container to the
//! measured size of its children.

use super::curve::EasingCurve;
use super::helpers::animated_builder_traits;
use super::helpers::{attach_local_opacity, sanitize_duration, spawn_children};
use super::spring::ReducedMotionStyle;
use super::timed::TimedCurve;
use crate::core::{AnyUiElement, IntoUiElement, Styled, UiStyle};
use crate::display::{UiClipBehavior, UiOpacity};
use crate::layout::Alignment;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::math::Vec2;
use bevy::ui::{Display, GridPlacement, JustifyItems, Overflow};

/// Marker on the two opacity layers owned by an [`AnimatedCrossFade`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CrossFadeLayer;

/// How an [`AnimatedCrossFade`]'s layers are laid out while both exist.
///
/// Only the stack arrangement is modelled (Flutter's default
/// `Stack`-based `layoutBuilder`, both layers in the same grid cell);
/// custom layout-builder callbacks are not supported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum CrossFadeLayoutBuilder {
    /// Layers stacked on top of each other (Flutter's default builder).
    #[default]
    Stack,
}

/// Duration- and curve-driven cross-fade between two children, mirroring
/// Flutter's `AnimatedCrossFade`.
///
/// Both layers live in the same grid cell, so the container sizes itself to the
/// larger child exactly like Flutter's default `Stack`-based layout builder
/// (see [`CrossFadeLayoutBuilder`]; custom `layoutBuilder` callbacks and
/// `excludeBottomFocus` are not modelled).
#[derive(Component, Debug, Clone)]
pub struct AnimatedCrossFadeState {
    /// `true` while the first child is the visible one.
    pub show_first: bool,
    /// Opacity layer wrapping the first child.
    pub first_entity: Entity,
    /// Opacity layer wrapping the second child.
    pub second_entity: Entity,
    /// Single progress controller (`0.0` = first child shown, `1.0` =
    /// second; Flutter's `AnimatedCrossFade` controller). Switching
    /// retargets it proportionally, so interrupting a fade at `p`
    /// reaches the opposite end in the remaining fraction of the full
    /// duration instead of restarting it.
    pub progress: TimedCurve,
    /// Mirror of the first child's current opacity, rewritten per step
    /// from [`Self::progress`] as `1 - firstCurve(p)` (settled curves;
    /// read the rendered value through [`Self::first_value`]).
    pub first_opacity: TimedCurve,
    /// Mirror of the second child's current opacity, rewritten per step
    /// from [`Self::progress`] as `secondCurve(p)` (settled curves; read
    /// the rendered value through [`Self::second_value`]).
    pub second_opacity: TimedCurve,
    /// Forward duration (switching to the second child), in seconds.
    pub duration_secs: f32,
    /// Reverse duration (switching back to the first child); `None` reuses the forward duration.
    pub reverse_duration_secs: Option<f32>,
    /// Easing of the first child's fade.
    pub first_curve: EasingCurve,
    /// Easing of the second child's fade.
    pub second_curve: EasingCurve,
    /// Container-size tween curve (`AnimatedCrossFade.sizeCurve`);
    /// defaults to `Some(Linear)` like Flutter (the container size
    /// tweens between the measured child sizes). `None` — via
    /// `AnimatedCrossFade::size_curve_none` — keeps the container
    /// layout-driven (no `Node` writes).
    pub size_curve: Option<EasingCurve>,
    /// Animated container width (only written when `size_curve` is set).
    pub size_width: TimedCurve,
    /// Animated container height (only written when `size_curve` is set).
    pub size_height: TimedCurve,
    /// Last measured extent of the first layer, in logical pixels.
    pub measured_first: Vec2,
    /// Last measured extent of the second layer, in logical pixels.
    pub measured_second: Vec2,
    /// Whether the size tween was pinned by a first measurement.
    pub size_initialized: bool,
    /// Layout arrangement (currently only [`CrossFadeLayoutBuilder::Stack`]).
    pub layout_builder: CrossFadeLayoutBuilder,
}

impl AnimatedCrossFadeState {
    /// Toggles between the first and second child.
    pub fn toggle(&mut self) {
        self.show_first.toggle();
        self.set_show_first(self.show_first);
    }

    /// Switches to the first (`true`) or second (`false`) child.
    ///
    /// The single [`Self::progress`] controller retargets from its current
    /// value over the direction's full duration scaled by the remaining
    /// fraction (`|target - p|`), so interrupting a fade at `p = 0.3` still
    /// reaches the far end in `0.7 ×` the full duration and the transition
    /// never jumps.
    ///
    /// The [`Self::first_opacity`] / [`Self::second_opacity`] mirrors are
    /// rewritten immediately.
    pub fn set_show_first(&mut self, show_first: bool) {
        self.show_first = show_first;
        let target_progress = if show_first { 0.0 } else { 1.0 };
        let full_duration_secs = if show_first {
            self.reverse_duration_secs.unwrap_or(self.duration_secs)
        } else {
            self.duration_secs
        };
        let current_progress = self.progress.value();
        let duration_secs = full_duration_secs * (target_progress - current_progress).abs();
        self.progress = TimedCurve::new(
            current_progress,
            target_progress,
            duration_secs,
            EasingCurve::Linear,
        );
        self.write_opacity_mirrors();
    }

    /// Rewrites the opacity mirrors from the current progress:
    /// `first = 1 - firstCurve(p)`, `second = secondCurve(p)`.
    fn write_opacity_mirrors(&mut self) {
        let progress = self.progress.value();
        self.first_opacity = TimedCurve::settled_at(1.0 - self.first_curve.ease(progress));
        self.second_opacity = TimedCurve::settled_at(self.second_curve.ease(progress));
    }

    /// Current opacity of the first layer.
    #[must_use]
    pub fn first_value(&self) -> f32 {
        UiStyle::sanitize_opacity(self.first_opacity.value())
    }

    /// Current opacity of the second layer.
    #[must_use]
    pub fn second_value(&self) -> f32 {
        UiStyle::sanitize_opacity(self.second_opacity.value())
    }

    /// Advances the progress controller and rewrites the opacity mirrors.
    ///
    /// Returns `true` when the cross-fade completed during this step.
    pub(super) fn step(
        &mut self,
        dt_secs: f32,
        reduced_motion: bool,
        style: ReducedMotionStyle,
    ) -> bool {
        let was_complete = self.progress.completed;
        let _ = self.progress.step_styled(dt_secs, reduced_motion, style);
        self.write_opacity_mirrors();
        !was_complete && self.progress.completed
    }

    /// Accrues muted elapsed time without completing anything
    /// (WP-27-3/C-L16, ANIM-15): only the progress curve accrues;
    /// the opacity mirrors are rewritten on the resume step.
    pub(super) fn accrue_muted(
        &mut self,
        dt_secs: f32,
        reduced_motion: bool,
        style: ReducedMotionStyle,
    ) {
        self.progress.accrue_muted(dt_secs, reduced_motion, style);
    }
}

/// Cross-fade container mirroring Flutter's `AnimatedCrossFade`.
pub struct AnimatedCrossFade {
    first: Option<AnyUiElement>,
    second: Option<AnyUiElement>,
    show_first: bool,
    duration_secs: f32,
    reverse_duration_secs: Option<f32>,
    first_curve: EasingCurve,
    second_curve: EasingCurve,
    size_curve: Option<EasingCurve>,
    alignment: Alignment,
    clip_behavior: UiClipBehavior,
    layout_builder: CrossFadeLayoutBuilder,
    style: UiStyle,
}

impl AnimatedCrossFade {
    /// Creates a cross-fade that starts on the first (`true`) or second (`false`) child.
    #[must_use]
    pub fn new(show_first: bool, duration_secs: f32) -> Self {
        Self {
            first: None,
            second: None,
            show_first,
            duration_secs: sanitize_duration(duration_secs),
            reverse_duration_secs: None,
            first_curve: EasingCurve::Linear,
            second_curve: EasingCurve::Linear,
            size_curve: Some(EasingCurve::Linear),
            alignment: Alignment::TopCenter,
            clip_behavior: UiClipBehavior::HardEdge,
            layout_builder: CrossFadeLayoutBuilder::Stack,
            style: UiStyle::default(),
        }
    }

    /// Interpolates the container size between the measured child sizes
    /// (`AnimatedCrossFade.sizeCurve`) over the fade duration. This is the
    /// default (`Linear`, as in Flutter); call [`Self::size_curve_none`] to
    /// keep the layout-driven container size (the larger child).
    #[must_use]
    pub const fn size_curve(mut self, curve: EasingCurve) -> Self {
        self.size_curve = Some(curve);
        self
    }

    /// Disables container-size interpolation: the container keeps its
    /// layout-driven size (the larger child) and no `Node` size is written.
    #[must_use]
    pub const fn size_curve_none(mut self) -> Self {
        self.size_curve = None;
        self
    }

    /// Sets the first child (`firstChild`).
    #[must_use]
    pub fn first(mut self, child: impl IntoUiElement) -> Self {
        self.first = Some(child.into_any());
        self
    }

    /// Sets the second child (`secondChild`).
    #[must_use]
    pub fn second(mut self, child: impl IntoUiElement) -> Self {
        self.second = Some(child.into_any());
        self
    }

    /// Sets the curve applied to both children (`firstCurve`/`secondCurve`).
    #[must_use]
    pub const fn curve(mut self, curve: EasingCurve) -> Self {
        self.first_curve = curve;
        self.second_curve = curve;
        self
    }

    /// Sets the curve applied to the outgoing first child (`firstCurve`).
    #[must_use]
    pub const fn first_curve(mut self, curve: EasingCurve) -> Self {
        self.first_curve = curve;
        self
    }

    /// Sets the curve applied to the incoming second child (`secondCurve`).
    #[must_use]
    pub const fn second_curve(mut self, curve: EasingCurve) -> Self {
        self.second_curve = curve;
        self
    }

    /// Sets the reverse duration used when switching back to the first child.
    #[must_use]
    pub const fn reverse_duration(mut self, duration_secs: f32) -> Self {
        self.reverse_duration_secs = Some(sanitize_duration(duration_secs));
        self
    }

    /// Sets how the two layers are aligned in the container (`AnimatedCrossFade.alignment`).
    #[must_use]
    pub const fn alignment(mut self, alignment: Alignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// Sets the clipping policy of the container (`AnimatedCrossFade.clipBehavior`).
    #[must_use]
    pub const fn clip_behavior(mut self, clip_behavior: UiClipBehavior) -> Self {
        self.clip_behavior = clip_behavior;
        self
    }

    /// Records the layout builder choice (`AnimatedCrossFade.layoutBuilder`);
    /// only [`CrossFadeLayoutBuilder::Stack`] exists, so this is currently a
    /// documentation-only parameter kept for API parity.
    #[must_use]
    pub const fn layout_builder(mut self, layout_builder: CrossFadeLayoutBuilder) -> Self {
        self.layout_builder = layout_builder;
        self
    }
}

impl Styled for AnimatedCrossFade {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl IntoUiElement for AnimatedCrossFade {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            first,
            second,
            show_first,
            duration_secs,
            reverse_duration_secs,
            first_curve,
            second_curve,
            size_curve,
            alignment,
            clip_behavior,
            layout_builder,
            mut style,
        } = self;

        style.display = Display::Grid;
        style.align_items = alignment.align_items();
        style.justify_items = cross_fade_justify_items(alignment);
        style.justify_content = alignment.justify_content();
        style.overflow = match clip_behavior {
            UiClipBehavior::None => Overflow::DEFAULT,
            UiClipBehavior::HardEdge => Overflow::clip(),
        };
        let entity = style.spawn_node_entity(commands, parent);

        let (first_start, second_start) = if show_first { (1.0, 0.0) } else { (0.0, 1.0) };
        // Both layers share grid cell (1, 1); the placement is declared on
        // the style itself now that `UiStyle` mirrors the grid fields.
        let layer_style = UiStyle {
            grid_row: GridPlacement::start(1),
            grid_column: GridPlacement::start(1),
            flex_shrink: 0.0,
            ..UiStyle::default()
        };
        let first_layer = commands
            .spawn((
                layer_style.to_node(),
                UiOpacity(first_start),
                CrossFadeLayer,
                ChildOf(entity),
            ))
            .id();
        let second_layer = commands
            .spawn((
                layer_style.to_node(),
                UiOpacity(second_start),
                CrossFadeLayer,
                ChildOf(entity),
            ))
            .id();

        if let Some(child) = first {
            child.spawn_into(commands, Some(first_layer));
        }
        if let Some(child) = second {
            child.spawn_into(commands, Some(second_layer));
        }

        commands.entity(entity).insert(AnimatedCrossFadeState {
            show_first,
            first_entity: first_layer,
            second_entity: second_layer,
            progress: TimedCurve::settled_at(if show_first { 0.0 } else { 1.0 }),
            first_opacity: TimedCurve::new(first_start, first_start, 0.0, first_curve),
            second_opacity: TimedCurve::new(second_start, second_start, 0.0, second_curve),
            duration_secs,
            reverse_duration_secs,
            first_curve,
            second_curve,
            size_curve,
            size_width: TimedCurve::settled_at(0.0),
            size_height: TimedCurve::settled_at(0.0),
            measured_first: Vec2::ZERO,
            measured_second: Vec2::ZERO,
            size_initialized: false,
            layout_builder,
        });
        attach_local_opacity(commands, entity, &style);
        entity
    }
}

/// Maps a Flutter-style alignment onto the cross-fade grid's inline-axis item
/// alignment.
const fn cross_fade_justify_items(alignment: Alignment) -> JustifyItems {
    // Derived from the continuous factors so a `Custom` alignment snaps
    // to its nearest discrete edge.
    let x = alignment.factors().x;
    if x < -0.5 {
        JustifyItems::Start
    } else if x > 0.5 {
        JustifyItems::End
    } else {
        JustifyItems::Center
    }
}

/// Child-measured size animation mirroring Flutter's `AnimatedSize`.
///
/// The container measures all of its children through
/// [`bevy::ui::ComputedNode`] (the per-axis maximum extent, like a stack) and
/// interpolates its own width/height towards that size with a [`TimedCurve`],
/// using [`Self::reverse_duration`] per axis when that axis shrinks.
///
/// Size the children independently (for example with an explicit width/height)
/// so the measured extent does not simply echo the animated container. The
/// width or height axis can be excluded with [`Self::animate_width`] /
/// [`Self::animate_height`].
pub struct AnimatedSize {
    duration_secs: f32,
    reverse_duration_secs: Option<f32>,
    curve: EasingCurve,
    alignment: Alignment,
    clip_behavior: UiClipBehavior,
    /// Whether the width axis animates / is written (default `true`).
    animate_width: bool,
    /// Whether the height axis animates / is written (default `true`).
    animate_height: bool,
    style: UiStyle,
    children: Vec<AnyUiElement>,
}

impl AnimatedSize {
    /// Creates a size animation with the given forward duration.
    #[must_use]
    pub fn new(duration_secs: f32) -> Self {
        Self {
            duration_secs: sanitize_duration(duration_secs),
            reverse_duration_secs: None,
            curve: EasingCurve::Linear,
            alignment: Alignment::Center,
            clip_behavior: UiClipBehavior::HardEdge,
            animate_width: true,
            animate_height: true,
            style: UiStyle::default(),
            children: Vec::new(),
        }
    }

    /// Enables/disables width animation; a disabled axis tracks the measured
    /// width instantly instead of tweening.
    #[must_use]
    pub const fn animate_width(mut self, animate: bool) -> Self {
        self.animate_width = animate;
        self
    }

    /// Enables/disables height animation; a disabled axis tracks the
    /// measured height instantly instead of tweening.
    #[must_use]
    pub const fn animate_height(mut self, animate: bool) -> Self {
        self.animate_height = animate;
        self
    }

    /// Sets the easing applied to both size axes (`AnimatedSize.curve`).
    #[must_use]
    pub const fn curve(mut self, curve: EasingCurve) -> Self {
        self.curve = curve;
        self
    }

    /// Sets the duration used when the child shrinks (`AnimatedSize.reverseDuration`).
    #[must_use]
    pub const fn reverse_duration(mut self, duration_secs: f32) -> Self {
        self.reverse_duration_secs = Some(sanitize_duration(duration_secs));
        self
    }

    /// Sets the child alignment while the size interpolates (`AnimatedSize.alignment`).
    #[must_use]
    pub const fn alignment(mut self, alignment: Alignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// Sets the clipping policy (`AnimatedSize.clipBehavior`).
    #[must_use]
    pub const fn clip_behavior(mut self, clip_behavior: UiClipBehavior) -> Self {
        self.clip_behavior = clip_behavior;
        self
    }
}

animated_builder_traits!(AnimatedSize);

/// Width/height animation driven by a child's measured size for [`AnimatedSize`].
#[derive(Component, Debug, Clone)]
pub struct AnimatedSizeState {
    /// Animated width in logical pixels.
    pub width: TimedCurve,
    /// Animated height in logical pixels.
    pub height: TimedCurve,
    /// Forward duration in seconds.
    pub duration_secs: f32,
    /// Duration used while shrinking; `None` reuses the forward duration.
    pub reverse_duration_secs: Option<f32>,
    /// Easing applied to both axes.
    pub curve: EasingCurve,
    /// Last measured child size in logical pixels.
    pub measured: Vec2,
    /// Whether the first measurement already pinned the size.
    pub initialized: bool,
    /// Whether the width axis tweens (otherwise it tracks instantly).
    pub animate_width: bool,
    /// Whether the height axis tweens (otherwise it tracks instantly).
    pub animate_height: bool,
}

impl IntoUiElement for AnimatedSize {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            duration_secs,
            reverse_duration_secs,
            curve,
            alignment,
            clip_behavior,
            animate_width,
            animate_height,
            mut style,
            children,
        } = self;
        style.align_items = alignment.align_items();
        style.justify_content = alignment.justify_content();
        style.overflow = match clip_behavior {
            UiClipBehavior::None => Overflow::DEFAULT,
            UiClipBehavior::HardEdge => Overflow::clip(),
        };
        let entity = style.spawn_node_entity(commands, parent);
        commands.entity(entity).insert(AnimatedSizeState {
            width: TimedCurve::settled_at(0.0),
            height: TimedCurve::settled_at(0.0),
            duration_secs,
            reverse_duration_secs,
            curve,
            measured: Vec2::ZERO,
            initialized: false,
            animate_width,
            animate_height,
        });
        attach_local_opacity(commands, entity, &style);
        spawn_children(children, commands, entity);
        entity
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AnimatedCrossFade, AnimatedCrossFadeState, CrossFadeLayoutBuilder, ReducedMotionStyle,
    };
    use crate::motion::curve::EasingCurve;
    use crate::motion::timed::TimedCurve;
    use bevy::ecs::entity::Entity;
    use bevy::math::Vec2;

    /// Settled cross-fade state: `show_first` picks the settled progress
    /// (`0.0`/`1.0`), mirrors match the linear start values.
    fn settled_state(
        show_first: bool,
        duration_secs: f32,
        reverse: Option<f32>,
    ) -> AnimatedCrossFadeState {
        let progress = if show_first { 0.0 } else { 1.0 };
        AnimatedCrossFadeState {
            show_first,
            first_entity: Entity::PLACEHOLDER,
            second_entity: Entity::PLACEHOLDER,
            progress: TimedCurve::settled_at(progress),
            first_opacity: TimedCurve::settled_at(1.0 - progress),
            second_opacity: TimedCurve::settled_at(progress),
            duration_secs,
            reverse_duration_secs: reverse,
            first_curve: EasingCurve::Linear,
            second_curve: EasingCurve::Linear,
            size_curve: Some(EasingCurve::Linear),
            size_width: TimedCurve::settled_at(0.0),
            size_height: TimedCurve::settled_at(0.0),
            measured_first: Vec2::ZERO,
            measured_second: Vec2::ZERO,
            size_initialized: false,
            layout_builder: CrossFadeLayoutBuilder::Stack,
        }
    }

    #[test]
    fn interrupt_at_p_03_reaches_far_end_in_remaining_fraction() {
        // Forward 1 s, reverse 2 s. From settled-second (p = 1) reverse
        // towards first; at p = 0.3 flip back: the remaining 0.7 of the
        // range takes 0.7 × the 1 s forward duration.
        let mut state = settled_state(false, 1.0, Some(2.0));
        state.set_show_first(true);
        assert!((state.progress.duration_secs - 2.0).abs() < 1e-6);
        let _ = state.step(1.4, false, ReducedMotionStyle::Snap);
        assert!(
            (state.progress.value() - 0.3).abs() < 1e-6,
            "p = {}",
            state.progress.value()
        );

        state.set_show_first(false);
        assert!(
            (state.progress.duration_secs - 0.7).abs() < 1e-6,
            "remaining-leg duration {}",
            state.progress.duration_secs
        );
        assert!(
            !state.step(0.69, false, ReducedMotionStyle::Snap),
            "must not complete early"
        );
        assert!(
            state.step(0.02, false, ReducedMotionStyle::Snap),
            "completes at 0.7 x duration"
        );
        assert!((state.progress.value() - 1.0).abs() < 1e-6);
        assert!((state.first_value()).abs() < 1e-6);
        assert!((state.second_value() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn non_linear_curves_shape_the_mirrors() {
        // first = 1 - firstCurve(p), second = secondCurve(p): at p = 0.5
        // Decelerate(0.5) = 0.75 exactly, so first = 0.25 while the linear
        // second curve reads 0.5.
        let mut state = settled_state(true, 1.0, None);
        state.first_curve = EasingCurve::Decelerate;
        state.set_show_first(false);
        let _ = state.step(0.5, false, ReducedMotionStyle::Snap);
        assert!((state.progress.value() - 0.5).abs() < 1e-6);
        assert!(
            (state.first_value() - 0.25).abs() < 1e-6,
            "first {}",
            state.first_value()
        );
        assert!(
            (state.second_value() - 0.5).abs() < 1e-6,
            "second {}",
            state.second_value()
        );
        // The published mirrors carry the same values per step.
        assert!((state.first_opacity.value() - 0.25).abs() < 1e-6);
        assert!((state.second_opacity.value() - 0.5).abs() < 1e-6);
    }

    #[test]
    fn size_curve_defaults_to_linear_with_none_opt_out() {
        assert_eq!(
            AnimatedCrossFade::new(true, 0.2).size_curve,
            Some(EasingCurve::Linear)
        );
        assert_eq!(
            AnimatedCrossFade::new(true, 0.2)
                .size_curve_none()
                .size_curve,
            None
        );
        assert_eq!(
            AnimatedCrossFade::new(true, 0.2)
                .size_curve(EasingCurve::EaseOut)
                .size_curve,
            Some(EasingCurve::EaseOut)
        );
    }
}
