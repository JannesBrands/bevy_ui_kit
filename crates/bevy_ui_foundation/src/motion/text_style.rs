//! Animated default text style host and its timed animation state.
use super::curve::EasingCurve;
use super::helpers::animated_builder_traits;
use super::helpers::{attach_local_opacity, non_negative_or, sanitize_duration, spawn_children};
use super::spring::ReducedMotionStyle;
use super::timed::{TimedColor, TimedCurve};
use crate::core::{AnyUiElement, IntoUiElement, UiStyle};
use crate::display::DEFAULT_TEXT_FONT_SIZE;
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::text::{FontStyle, FontWeight, FontWidth};

/// Opts an entity (and its subtree) out of an animated host.
///
/// The step system skips the marked entity and does not descend into
/// its children, so an explicitly authored label inside an
/// [`AnimatedDefaultTextStyle`] keeps its style (WP-4/M05).
///
/// `UiText` authors reach this through
/// `UiText::ignore_animated_text_style(true)`; imperative spawns insert
/// the marker directly. Flutter has no such marker — its
/// `DefaultTextStyle` *merges* instead of overriding (see the
/// override-semantics note on [`AnimatedDefaultTextStyleState`]) — so
/// this is the documented Bevy-side escape hatch for that gap.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct IgnoreAnimatedTextStyle;

/// Text style target of an [`AnimatedDefaultTextStyle`] (the animatable
/// subset of Flutter's `TextStyle`): font size, fill colour, and weight
/// always drive; the remaining fields are optional drives.
///
/// `None` for an optional field means *not driven*: descendants keep whatever
/// letter spacing, line height, background, underline colour, slant or width
/// they already have, so existing three-field targets behave exactly as before.
///
/// `Some` lerps (or, for the discrete slant/width/weight, flips at the eased
/// midpoint) following Flutter's `TextStyle.lerp`
/// (`painting/text_style.dart:1147-1333`): colours and the numeric fields
/// interpolate, everything else is discrete at `t < 0.5`. A drive that starts
/// from `None` lerps from the Bevy default for that property (0 px letter
/// spacing, 1.2 relative line height, transparent colour) — the documented
/// substitute for Flutter's null-field lerp rules.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnimatedTextStyle {
    /// Font size in logical pixels.
    pub font_size: f32,
    /// Text fill colour.
    pub color: Color,
    /// Font weight.
    ///
    /// Weights are discrete in Flutter's `TextStyle.lerp`, so the rendered
    /// weight flips from the start weight to the target weight once the
    /// eased progress reaches `0.5` (see
    /// [`AnimatedDefaultTextStyleState::weight_value`]).
    pub weight: FontWeight,
    /// Letter spacing in logical pixels (`TextStyle.letterSpacing`),
    /// or `None` to not drive it.
    pub letter_spacing: Option<f32>,
    /// Line height as a relative-to-font-size factor
    /// (`TextStyle.height`), or `None` to not drive it. Rendered as
    /// `LineHeight::RelativeToFont`.
    pub line_height: Option<f32>,
    /// Text background colour (`TextStyle.backgroundColor`), or
    /// `None` to not drive it.
    pub background_color: Option<Color>,
    /// Underline colour (`TextStyle.decorationColor` for underlines),
    /// or `None` to not drive it.
    pub underline_color: Option<Color>,
    /// Font slant (`TextStyle.fontStyle`), discrete at the midpoint,
    /// or `None` to not drive it.
    pub font_style: Option<FontStyle>,
    /// Font width (`TextFont.width`), discrete at the midpoint, or
    /// `None` to not drive it.
    pub width: Option<FontWidth>,
}

impl AnimatedTextStyle {
    /// Creates a text style target driving size, colour, and weight
    /// (the historical three-field form; the optional drives default
    /// to `None` — set them with the builder methods below).
    #[must_use]
    pub const fn new(font_size: f32, color: Color, weight: FontWeight) -> Self {
        Self {
            font_size: non_negative_or(font_size, 0.0),
            color,
            weight,
            letter_spacing: None,
            line_height: None,
            background_color: None,
            underline_color: None,
            font_style: None,
            width: None,
        }
    }

    /// Drives letter spacing (logical pixels). Non-finite values are
    /// ignored (the previous drive, if any, stands).
    #[must_use]
    pub const fn letter_spacing(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.letter_spacing = Some(px);
        }
        self
    }

    /// Drives the line height as a relative-to-font-size factor.
    /// Non-finite or negative factors are ignored.
    #[must_use]
    pub const fn line_height(mut self, factor: f32) -> Self {
        if factor.is_finite() && factor >= 0.0 {
            self.line_height = Some(factor);
        }
        self
    }

    /// Drives the text background colour.
    #[must_use]
    pub const fn background_color(mut self, color: Color) -> Self {
        self.background_color = Some(color);
        self
    }

    /// Drives the underline colour.
    #[must_use]
    pub const fn underline_color(mut self, color: Color) -> Self {
        self.underline_color = Some(color);
        self
    }

    /// Drives the font slant (discrete flip at the eased midpoint).
    #[must_use]
    pub const fn font_style(mut self, style: FontStyle) -> Self {
        self.font_style = Some(style);
        self
    }

    /// Drives the font width (discrete flip at the eased midpoint).
    #[must_use]
    pub const fn font_width(mut self, width: FontWidth) -> Self {
        self.width = Some(width);
        self
    }
}

impl Default for AnimatedTextStyle {
    fn default() -> Self {
        Self {
            font_size: DEFAULT_TEXT_FONT_SIZE,
            color: Color::WHITE,
            weight: FontWeight::NORMAL,
            letter_spacing: None,
            line_height: None,
            background_color: None,
            underline_color: None,
            font_style: None,
            width: None,
        }
    }
}

/// Sanitises an optional letter-spacing drive: finite passes,
/// non-finite collapses to not-driven.
const fn sanitized_letter_spacing(value: Option<f32>) -> Option<f32> {
    match value {
        Some(px) if px.is_finite() => Some(px),
        _ => None,
    }
}

/// Sanitises an optional line-height factor drive: finite and
/// `>= 0.0` passes, anything else collapses to not-driven.
const fn sanitized_line_height(value: Option<f32>) -> Option<f32> {
    match value {
        Some(factor) if factor.is_finite() && factor >= 0.0 => Some(factor),
        _ => None,
    }
}

/// Whether an optional timed-curve drive already targets `target`
/// (the `None`/not-driven case matches only a `None` target).
fn curve_targets_same(curve: Option<&TimedCurve>, target: Option<f32>) -> bool {
    match (curve, target) {
        (Some(curve), Some(target)) => curve.targets_same(target),
        (None, None) => true,
        _ => false,
    }
}

/// Whether an optional timed-colour drive already targets `target`.
fn color_targets_same(curve: Option<&TimedColor>, target: Option<Color>) -> bool {
    match (curve, target) {
        (Some(curve), Some(target)) => curve.targets_same(target),
        (None, None) => true,
        _ => false,
    }
}

/// Retargets one optional scalar drive: a `None` target stops driving
/// (descendants keep their current value from then on); a `Some` target
/// always re-seeds from the currently rendered value — or
/// `fallback_from` (the Bevy default for the property) when the field
/// was not driven before.
///
/// WP-23-2/ANIM-01: this helper is only called from `apply` after the
/// all-unchanged early return, i.e. on a genuine group retarget, so a
/// `Some` target that matches the existing curve's target still
/// re-bases onto the shared clock (Flutter re-bases every tween,
/// `implicit_animations.dart:390-410`) instead of keeping its
/// half-elapsed curve.
fn retarget_curve(
    target: Option<f32>,
    current_rendered: Option<f32>,
    fallback_from: f32,
    duration_secs: f32,
    curve: EasingCurve,
) -> Option<TimedCurve> {
    let target = target?;
    Some(TimedCurve::new(
        current_rendered.unwrap_or(fallback_from),
        target,
        duration_secs,
        curve,
    ))
}

/// Retargets one optional colour drive (same rules as
/// [`retarget_curve`], with transparent as the `None`-start fallback).
fn retarget_color(
    target: Option<Color>,
    current_rendered: Option<Color>,
    duration_secs: f32,
    curve: EasingCurve,
) -> Option<TimedColor> {
    let target = target?;
    Some(TimedColor::new(
        current_rendered.unwrap_or(Color::NONE),
        target,
        duration_secs,
        curve,
    ))
}

/// Timed text-style animation for an [`AnimatedDefaultTextStyle`].
///
/// Mirrors Flutter's `TextStyleTween`: font size (rendered as
/// `FontSize::Px`), colour, letter spacing, line height, background
/// and underline colours tween continuously; weight, slant, and width
/// flip at the eased midpoint (Flutter's discrete `t < 0.5` rule for
/// non-lerpable fields, `painting/text_style.dart:1287-1332`).
///
/// Optional fields (`None` in the target) are not driven at all.
///
/// The step system applies the rendered style to every descendant carrying
/// [`bevy::text::TextFont`]/[`bevy::text::TextColor`] while the animation
/// runs (and once more on the settling frame) — including descendants
/// added after spawn, as long as they arrive before settle. Two subtrees are
/// skipped:
///
/// - subtrees rooted at a nested [`AnimatedDefaultTextStyleState`], whose own
///   animation wins there (Flutter's nested `DefaultTextStyle` shadowing);
/// - subtrees marked [`IgnoreAnimatedTextStyle`].
///
/// Once settled, the descendant walk stops entirely: descendants added later
/// keep their authored style, and host edits to descendant fonts after settle
/// are no longer overridden.
///
/// Bevy has no inherited text style, so unlike Flutter this host *overrides*
/// explicit per-text styles in its subtree rather than only filling in unset
/// ones (the documented simplified semantics, decision M05). Authors who need
/// a fixed label inside should mark it [`IgnoreAnimatedTextStyle`] (for
/// `UiText`, `ignore_animated_text_style(true)`), place it outside the host, or
/// use a nested host.
///
/// Non-pixel [`bevy::text::FontSize`] values on descendants are overwritten
/// with pixel sizes. `textAlign`, `softWrap`, `overflow`, and `maxLines` are
/// not animated (Flutter does not animate them either) and are not modelled
/// here.
#[derive(Component, Debug, Clone)]
pub struct AnimatedDefaultTextStyleState {
    /// Timed font size in logical pixels.
    pub font_size: TimedCurve,
    /// Timed fill colour.
    pub color: TimedColor,
    /// Letter-spacing drive (`Some` only while the target drives it).
    pub letter_spacing: Option<TimedCurve>,
    /// Line-height (relative factor) drive.
    pub line_height: Option<TimedCurve>,
    /// Background-colour drive.
    pub background_color: Option<TimedColor>,
    /// Underline-colour drive.
    pub underline_color: Option<TimedColor>,
    /// Weight rendered before the eased midpoint.
    pub begin_weight: FontWeight,
    /// Weight rendered from the eased midpoint on.
    pub end_weight: FontWeight,
    /// Slant rendered before the eased midpoint (`None` = not driven).
    pub begin_font_style: Option<FontStyle>,
    /// Slant rendered from the eased midpoint on.
    pub end_font_style: Option<FontStyle>,
    /// Width rendered before the eased midpoint (`None` = not driven).
    pub begin_width: Option<FontWidth>,
    /// Width rendered from the eased midpoint on.
    pub end_width: Option<FontWidth>,
    /// Transition duration in seconds used by [`Self::set_target_style`].
    pub duration_secs: f32,
    /// Easing used by [`Self::set_target_style`].
    pub curve: EasingCurve,
    /// Whether completion emits [`crate::motion::AnimatedPrimitiveCompleted`] (`onEnd`).
    pub emit_on_end: bool,
    /// `true` while a timed group awaits its single completion report.
    pub timed_pending: bool,
    /// `true` once the settled style has been applied to descendants at
    /// least once. While an animation is running this stays `false`;
    /// retargeting to a different style resets it. The step system uses
    /// it to skip the descendant walk for an already-applied settled
    /// style instead of re-walking the subtree every frame.
    pub(super) style_applied: bool,
}

impl AnimatedDefaultTextStyleState {
    /// Creates a settled state pinned at `style`.
    #[must_use]
    pub fn new(style: AnimatedTextStyle) -> Self {
        Self {
            font_size: TimedCurve::settled_at(non_negative_or(style.font_size, 0.0)),
            color: TimedColor::settled_at(style.color),
            letter_spacing: sanitized_letter_spacing(style.letter_spacing)
                .map(TimedCurve::settled_at),
            line_height: sanitized_line_height(style.line_height).map(TimedCurve::settled_at),
            background_color: style.background_color.map(TimedColor::settled_at),
            underline_color: style.underline_color.map(TimedColor::settled_at),
            begin_weight: style.weight,
            end_weight: style.weight,
            begin_font_style: style.font_style,
            end_font_style: style.font_style,
            begin_width: style.width,
            end_width: style.width,
            duration_secs: 0.0,
            curve: EasingCurve::Linear,
            emit_on_end: true,
            timed_pending: false,
            style_applied: false,
        }
    }

    /// Sets the duration and curve used by [`Self::set_target_style`].
    pub const fn set_duration_curve(&mut self, duration_secs: f32, curve: EasingCurve) {
        self.duration_secs = sanitize_duration(duration_secs);
        self.curve = curve;
    }

    /// Retargets to `style` over the state's duration and curve, starting
    /// from the currently rendered style (no jump).
    pub fn set_target_style(&mut self, style: AnimatedTextStyle) {
        let (duration_secs, curve) = (self.duration_secs, self.curve);
        self.apply(style, duration_secs, curve);
    }

    /// Retargets to `style` with an explicit duration and curve.
    pub fn set_timed_style(
        &mut self,
        style: AnimatedTextStyle,
        duration_secs: f32,
        curve: EasingCurve,
    ) {
        self.apply(style, sanitize_duration(duration_secs), curve);
    }

    /// Retargets every driven field from the rendered style onto a new clock.
    fn apply(&mut self, style: AnimatedTextStyle, duration_secs: f32, curve: EasingCurve) {
        let font_size = non_negative_or(style.font_size, 0.0);
        let letter_target = sanitized_letter_spacing(style.letter_spacing);
        let line_height_target = sanitized_line_height(style.line_height);
        let size_same = self.font_size.targets_same(font_size);
        let color_same = self.color.targets_same(style.color);
        let weight_same = self.end_weight == style.weight;
        let letter_same = curve_targets_same(self.letter_spacing.as_ref(), letter_target);
        let line_height_same = curve_targets_same(self.line_height.as_ref(), line_height_target);
        let background_same =
            color_targets_same(self.background_color.as_ref(), style.background_color);
        let underline_same =
            color_targets_same(self.underline_color.as_ref(), style.underline_color);
        let font_style_same = self.end_font_style == style.font_style;
        let width_same = self.end_width == style.width;
        if size_same
            && color_same
            && weight_same
            && letter_same
            && line_height_same
            && background_same
            && underline_same
            && font_style_same
            && width_same
        {
            return;
        }
        let current = self.style_value();
        self.begin_weight = current.weight;
        self.end_weight = style.weight;
        self.begin_font_style = current.font_style;
        self.end_font_style = style.font_style;
        self.begin_width = current.width;
        self.end_width = style.width;
        // WP-23-2/ANIM-01: every driven curve re-bases from the rendered
        // style onto the new clock — including curves whose target did
        // not change. The font-size curve also drives the discrete
        // midpoint flips (`eased_progress`), so an unchanged-size
        // retarget still runs the full duration towards the (unchanged)
        // size target instead of freezing mid-flight.
        self.font_size = TimedCurve::new(current.font_size, font_size, duration_secs, curve);
        self.color = TimedColor::new(current.color, style.color, duration_secs, curve);
        self.letter_spacing = retarget_curve(
            letter_target,
            current.letter_spacing,
            0.0,
            duration_secs,
            curve,
        );
        self.line_height = retarget_curve(
            line_height_target,
            current.line_height,
            1.2,
            duration_secs,
            curve,
        );
        self.background_color = retarget_color(
            style.background_color,
            current.background_color,
            duration_secs,
            curve,
        );
        self.underline_color = retarget_color(
            style.underline_color,
            current.underline_color,
            duration_secs,
            curve,
        );
        // The new target has not reached any descendant yet: the next
        // settled frame must walk the subtree again.
        self.style_applied = false;
        // Unconditional (WP-23-2/ANIM-02): a zero-duration retarget is
        // born completed; only this flag lets the step report it once.
        self.timed_pending = true;
    }

    /// Whether every driven curve is settled (the step system's
    /// settled-skip and completion edge share this check).
    #[must_use]
    pub(crate) fn is_completed(&self) -> bool {
        self.all_completed()
    }

    /// Whether every driven curve (font size, colour, and each optional drive)
    /// has settled.
    fn all_completed(&self) -> bool {
        self.font_size.completed
            && self.color.completed
            && self
                .letter_spacing
                .as_ref()
                .is_none_or(|curve| curve.completed)
            && self
                .line_height
                .as_ref()
                .is_none_or(|curve| curve.completed)
            && self
                .background_color
                .as_ref()
                .is_none_or(|curve| curve.completed)
            && self
                .underline_color
                .as_ref()
                .is_none_or(|curve| curve.completed)
    }

    /// Eased progress of the driving (font-size) curve in `0.0..=1.0`;
    /// `1.0` once that curve has settled. Discrete fields flip at
    /// `>= 0.5`, Flutter's `t < 0.5` rule (`text_style.dart:1288`).
    fn eased_progress(&self) -> f32 {
        if self.font_size.completed {
            return 1.0;
        }
        self.curve.ease(self.font_size.progress())
    }

    /// Current rendered font size in logical pixels.
    #[must_use]
    pub fn font_size_value(&self) -> f32 {
        self.font_size.value().max(0.0)
    }

    /// Current rendered fill colour.
    #[must_use]
    pub fn color_value(&self) -> Color {
        self.color.value()
    }

    /// Current rendered weight: the start weight below the eased midpoint,
    /// the target weight from there on.
    #[must_use]
    pub fn weight_value(&self) -> FontWeight {
        if self.eased_progress() >= 0.5 {
            self.end_weight
        } else {
            self.begin_weight
        }
    }

    /// Current rendered letter spacing, or `None` when not driven.
    #[must_use]
    pub fn letter_spacing_value(&self) -> Option<f32> {
        self.letter_spacing.as_ref().map(TimedCurve::value)
    }

    /// Current rendered line-height factor, or `None` when not driven.
    #[must_use]
    pub fn line_height_value(&self) -> Option<f32> {
        self.line_height.as_ref().map(TimedCurve::value)
    }

    /// Current rendered background colour, or `None` when not driven.
    #[must_use]
    pub fn background_color_value(&self) -> Option<Color> {
        self.background_color.as_ref().map(TimedColor::value)
    }

    /// Current rendered underline colour, or `None` when not driven.
    #[must_use]
    pub fn underline_color_value(&self) -> Option<Color> {
        self.underline_color.as_ref().map(TimedColor::value)
    }

    /// Current rendered font slant: the start slant below the eased
    /// midpoint, the target slant from there on; `None` when not driven.
    #[must_use]
    pub fn font_style_value(&self) -> Option<FontStyle> {
        if self.eased_progress() >= 0.5 {
            self.end_font_style
        } else {
            self.begin_font_style
        }
    }

    /// Current rendered font width (same midpoint rule as the slant).
    #[must_use]
    pub fn width_value(&self) -> Option<FontWidth> {
        if self.eased_progress() >= 0.5 {
            self.end_width
        } else {
            self.begin_width
        }
    }

    /// Current rendered style.
    #[must_use]
    pub fn style_value(&self) -> AnimatedTextStyle {
        AnimatedTextStyle {
            font_size: self.font_size_value(),
            color: self.color_value(),
            weight: self.weight_value(),
            letter_spacing: self.letter_spacing_value(),
            line_height: self.line_height_value(),
            background_color: self.background_color_value(),
            underline_color: self.underline_color_value(),
            font_style: self.font_style_value(),
            width: self.width_value(),
        }
    }

    /// Advances the timed curves; returns `true` exactly once per group, on
    /// the transitioning→settled edge (see `AnimatedBoxState::step`).
    pub(super) fn step(
        &mut self,
        dt_secs: f32,
        reduced_motion: bool,
        style: ReducedMotionStyle,
    ) -> bool {
        let was_incomplete = !self.all_completed();
        let _ = self.font_size.step_styled(dt_secs, reduced_motion, style);
        let _ = self.color.step_styled(dt_secs, reduced_motion, style);
        if let Some(curve) = &mut self.letter_spacing {
            let _ = curve.step_styled(dt_secs, reduced_motion, style);
        }
        if let Some(curve) = &mut self.line_height {
            let _ = curve.step_styled(dt_secs, reduced_motion, style);
        }
        if let Some(curve) = &mut self.background_color {
            let _ = curve.step_styled(dt_secs, reduced_motion, style);
        }
        if let Some(curve) = &mut self.underline_color {
            let _ = curve.step_styled(dt_secs, reduced_motion, style);
        }
        let all_complete = self.all_completed();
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
        self.font_size.accrue_muted(dt_secs, reduced_motion, style);
        self.color.accrue_muted(dt_secs, reduced_motion, style);
        if let Some(curve) = &mut self.letter_spacing {
            curve.accrue_muted(dt_secs, reduced_motion, style);
        }
        if let Some(curve) = &mut self.line_height {
            curve.accrue_muted(dt_secs, reduced_motion, style);
        }
        if let Some(curve) = &mut self.background_color {
            curve.accrue_muted(dt_secs, reduced_motion, style);
        }
        if let Some(curve) = &mut self.underline_color {
            curve.accrue_muted(dt_secs, reduced_motion, style);
        }
    }
}

/// Default-text-style container mirroring Flutter's
/// `AnimatedDefaultTextStyle`.
///
/// The `target` style is applied to descendants from the first stepped
/// frame; retarget with
/// [`AnimatedDefaultTextStyleState::set_target_style`] afterwards. See
/// [`AnimatedDefaultTextStyleState`] for the override semantics in Bevy.
pub struct AnimatedDefaultTextStyle {
    target: AnimatedTextStyle,
    duration_secs: f32,
    curve: EasingCurve,
    emit_on_end: bool,
    style: UiStyle,
    children: Vec<AnyUiElement>,
}

impl AnimatedDefaultTextStyle {
    /// Creates a host starting at `target` whose retargets run timed
    /// transitions over `duration_secs` (Flutter's
    /// `AnimatedDefaultTextStyle.duration` is required) with the default
    /// linear curve; set the curve with [`Self::curve`].
    #[must_use]
    pub fn new(target: AnimatedTextStyle, duration_secs: f32) -> Self {
        // Sanitize only the size (the historical constructor contract);
        // every optional drive on `target` carries through verbatim.
        let mut target = target;
        target.font_size = non_negative_or(target.font_size, 0.0);
        Self {
            target,
            duration_secs: sanitize_duration(duration_secs),
            curve: EasingCurve::Linear,
            emit_on_end: true,
            style: UiStyle::default(),
            children: Vec::new(),
        }
    }

    /// Sets the transition duration used by later retargets
    /// (`AnimatedDefaultTextStyle.duration`).
    #[must_use]
    pub const fn duration(mut self, duration_secs: f32) -> Self {
        self.duration_secs = sanitize_duration(duration_secs);
        self
    }

    /// Sets the transition easing curve
    /// (`AnimatedDefaultTextStyle.curve`); defaults to
    /// [`EasingCurve::Linear`].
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
}

animated_builder_traits!(AnimatedDefaultTextStyle);

impl IntoUiElement for AnimatedDefaultTextStyle {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            target,
            duration_secs,
            curve,
            emit_on_end,
            style,
            children,
        } = self;
        let entity = style.spawn_node_entity(commands, parent);
        let mut state = AnimatedDefaultTextStyleState::new(target);
        state.duration_secs = duration_secs;
        state.curve = curve;
        state.emit_on_end = emit_on_end;
        commands.entity(entity).insert(state);
        attach_local_opacity(commands, entity, &style);
        spawn_children(children, commands, entity);
        entity
    }
}

#[cfg(test)]
mod tests {
    use super::{AnimatedDefaultTextStyleState, AnimatedTextStyle};
    use crate::motion::curve::EasingCurve;
    use bevy::color::Color;
    use bevy::text::{FontStyle, FontWeight, FontWidth};

    #[test]
    fn optional_fields_lerp_and_discrete_fields_flip_at_the_midpoint() {
        // Flutter `TextStyle.lerp` (`painting/text_style.dart:1287-1332`):
        // letter spacing / line height interpolate, font style flips
        // at t = 0.5 like the weight.
        let start = AnimatedTextStyle::new(14.0, Color::WHITE, FontWeight::NORMAL)
            .letter_spacing(0.0)
            .line_height(1.2)
            .font_style(FontStyle::Normal)
            .font_width(FontWidth::NORMAL);
        let mut state = AnimatedDefaultTextStyleState::new(start);
        state.set_duration_curve(0.3, EasingCurve::Linear);
        let target = AnimatedTextStyle::new(14.0, Color::WHITE, FontWeight::NORMAL)
            .letter_spacing(2.0)
            .line_height(2.2)
            .font_style(FontStyle::Italic)
            .font_width(FontWidth::EXPANDED);
        state.set_target_style(target);
        let _ = state.step(0.1, false, crate::motion::ReducedMotionStyle::Snap);
        let midway = state.style_value();
        assert!((midway.letter_spacing.unwrap_or(-1.0) - 2.0 / 3.0).abs() < 1e-4);
        assert_eq!(
            midway.font_style,
            Some(FontStyle::Normal),
            "before midpoint"
        );
        assert_eq!(midway.width, Some(FontWidth::NORMAL));
        let _ = state.step(0.1, false, crate::motion::ReducedMotionStyle::Snap);
        let past = state.style_value();
        assert_eq!(past.font_style, Some(FontStyle::Italic), "past midpoint");
        assert_eq!(past.width, Some(FontWidth::EXPANDED));
        assert!((past.line_height.unwrap_or(-1.0) - (1.2 + 2.0 / 3.0)).abs() < 1e-4);
        let completed = state.step(0.1, false, crate::motion::ReducedMotionStyle::Snap);
        assert!(completed, "completion fires once at settle");
        assert!(state.is_completed());
        assert_eq!(state.letter_spacing_value(), Some(2.0));
        assert_eq!(state.line_height_value(), Some(2.2));
    }

    #[test]
    fn zero_duration_retarget_reports_completion_exactly_once() {
        // WP-23-2/ANIM-02: pending was previously derived from
        // `!all_completed()` (false for a born-completed duration-0
        // group), losing the onEnd report.
        let mut state = AnimatedDefaultTextStyleState::new(AnimatedTextStyle::new(
            14.0,
            Color::WHITE,
            FontWeight::NORMAL,
        ));
        state.set_duration_curve(0.0, EasingCurve::Linear);
        state.set_target_style(AnimatedTextStyle::new(20.0, Color::BLACK, FontWeight::BOLD));
        assert_eq!(state.font_size_value(), 20.0);
        assert!(
            state.step(0.016, false, crate::motion::ReducedMotionStyle::Snap),
            "completion fires once at the duration-0 settle"
        );
        assert!(!state.step(0.016, false, crate::motion::ReducedMotionStyle::Snap));
        assert!(state.is_completed());
    }

    #[test]
    fn undriven_optional_fields_stay_undriven_through_retargets() {
        // The historical three-field target must not suddenly drive
        // letter spacing / line height on descendants.
        let mut state = AnimatedDefaultTextStyleState::new(AnimatedTextStyle::new(
            14.0,
            Color::WHITE,
            FontWeight::NORMAL,
        ));
        assert_eq!(state.letter_spacing_value(), None);
        state.set_duration_curve(0.3, EasingCurve::Linear);
        state.set_target_style(AnimatedTextStyle::new(20.0, Color::BLACK, FontWeight::BOLD));
        let _ = state.step(0.3, false, crate::motion::ReducedMotionStyle::Snap);
        assert_eq!(state.style_value().letter_spacing, None);
        assert_eq!(state.style_value().line_height, None);
        assert_eq!(state.style_value().font_style, None);
        assert_eq!(state.style_value().width, None);
        assert!(state.is_completed());
    }
}
