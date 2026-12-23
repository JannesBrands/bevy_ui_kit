//! Implicit `AnimatedContainer`-style animation for [`AnimatedBox`].
//!
//! [`AnimatedBoxState`] keeps one spring or timed curve per animatable property
//! (size, corner radius, background colour, padding, margin) and is advanced by
//! the chained step systems, mirroring Flutter's implicit animation widgets.

use super::curve::EasingCurve;
use super::driver::{MotionDriver, SpringDescription};
use super::helpers::animated_driver_builder;
use super::helpers::{
    SpringTimedSlot, attach_local_opacity, channel_spring, px_spring, px_value, radius_spring,
    reseed_existing_timed_curve, reseed_timed_curve, reseed_timed_target_or_existing,
    set_spring_target, spawn_children, timed_or_auto, timed_target_changed, timed_then_spring,
};
use super::spring::{ReducedMotionStyle, SpringScalar};
use super::timed::{TimedColor, TimedCurve};
use crate::core::{AnyUiElement, IntoUiElement, UiStyle};
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::event::EntityEvent;
use bevy::ecs::system::Commands;
use bevy::ui::{UiRect, Val};

/// Emitted on an animated primitive entity when a **timed** transition reaches its target.
///
/// Implicit-widget springs never emit this: they settle asymptotically.
/// The one spring exception is a controller spring run (a `fling` or an
/// `animate_with` spring simulation), whose settle edge the controller
/// step system reports with this event on the controller entity
/// (WP-2, ANIM-07).
///
/// This is the `onEnd` equivalent of Flutter's
/// `AnimatedContainer(onEnd: ...)` and `AnimatedOpacity(onEnd: ...)`.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AnimatedPrimitiveCompleted {
    /// The entity whose timed transition finished.
    pub entity: Entity,
}

/// Spring- or timed-curve-driven layout and fill animation for an [`AnimatedBox`].
///
/// Every field is optional: springs/curves only exist for properties that had an
/// animatable value when the node was spawned or that were retargeted later.
///
/// Two animation drivers coexist per property:
///
/// * [`SpringScalar`] (the default) for interruptible, physics-based motion, and
/// * [`TimedCurve`] / [`TimedColor`] for Flutter-style `Duration` + `Curve`
///   transitions with a deterministic completion flag
///   ([`AnimatedPrimitiveCompleted`]).
///
/// A timed curve takes precedence while it exists; the spring setters clear the
/// corresponding timed curve so the latest call always wins.
///
/// [`AnimatedBoxState`] and [`crate::motion::AnimatedOpacityState`] may live on the same
/// entity (`AnimatedContainer` + `AnimatedOpacity` composition): they drive disjoint
/// components (`Node` vs [`crate::display::UiOpacity`]) and are advanced by the chained
/// step systems.
///
/// Only [`crate::motion::AnimatedVisibilityState`] is exclusive with the box state,
/// because both write `Node`.
#[derive(Component, Debug, Clone)]
// The `bg_*` fields describe one parallel colour group on purpose.
#[allow(
    clippy::struct_field_names,
    reason = "spring and timed-override fields form parallel per-property groups (`bg_*`, `padding_*`, `margin_*`, `*_timed`) mirroring the `Node`/`BackgroundColor` properties they drive"
)]
pub struct AnimatedBoxState {
    /// Spring driving `Node::width` in logical pixels.
    pub width: Option<SpringScalar>,
    /// Spring driving `Node::height` in logical pixels.
    pub height: Option<SpringScalar>,
    /// Spring driving the uniform corner radius in logical pixels.
    pub border_radius: Option<SpringScalar>,
    /// Spring driving the red channel of `BackgroundColor`.
    pub bg_r: Option<SpringScalar>,
    /// Spring driving the green channel of `BackgroundColor`.
    pub bg_g: Option<SpringScalar>,
    /// Spring driving the blue channel of `BackgroundColor`.
    pub bg_b: Option<SpringScalar>,
    /// Spring driving the alpha channel of `BackgroundColor`.
    pub bg_a: Option<SpringScalar>,
    /// Timed curve overriding the width spring.
    pub width_timed: Option<TimedCurve>,
    /// Timed curve overriding the height spring.
    pub height_timed: Option<TimedCurve>,
    /// Timed curve overriding the corner-radius spring.
    pub border_radius_timed: Option<TimedCurve>,
    /// Timed color curve overriding the background springs.
    pub bg_timed: Option<TimedColor>,
    /// Spring driving the left padding in logical pixels.
    pub padding_left: Option<SpringScalar>,
    /// Spring driving the top padding in logical pixels.
    pub padding_top: Option<SpringScalar>,
    /// Spring driving the right padding in logical pixels.
    pub padding_right: Option<SpringScalar>,
    /// Spring driving the bottom padding in logical pixels.
    pub padding_bottom: Option<SpringScalar>,
    /// Spring driving the left margin in logical pixels.
    pub margin_left: Option<SpringScalar>,
    /// Spring driving the top margin in logical pixels.
    pub margin_top: Option<SpringScalar>,
    /// Spring driving the right margin in logical pixels.
    pub margin_right: Option<SpringScalar>,
    /// Spring driving the bottom margin in logical pixels.
    pub margin_bottom: Option<SpringScalar>,
    /// Timed curve overriding the left padding spring.
    pub padding_left_timed: Option<TimedCurve>,
    /// Timed curve overriding the top padding spring.
    pub padding_top_timed: Option<TimedCurve>,
    /// Timed curve overriding the right padding spring.
    pub padding_right_timed: Option<TimedCurve>,
    /// Timed curve overriding the bottom padding spring.
    pub padding_bottom_timed: Option<TimedCurve>,
    /// Timed curve overriding the left margin spring.
    pub margin_left_timed: Option<TimedCurve>,
    /// Timed curve overriding the top margin spring.
    pub margin_top_timed: Option<TimedCurve>,
    /// Timed curve overriding the right margin spring.
    pub margin_right_timed: Option<TimedCurve>,
    /// Timed curve overriding the bottom margin spring.
    pub margin_bottom_timed: Option<TimedCurve>,
    /// Builder-selected driver (WP-1): timed setters start timed
    /// transitions, spring setters retarget springs shaped by the
    /// driver's [`SpringDescription`].
    pub driver: MotionDriver,
    /// Pure completion-emission flag (`onEnd`): whether a config-driven
    /// timed transition emits [`AnimatedPrimitiveCompleted`] on
    /// completion. Setting it never changes the driver.
    pub emit_on_end: bool,
    /// `true` while at least one timed transition of the current group has
    /// not been reported yet; the completion event fires once, when every
    /// timed property of the group has completed.
    pub timed_pending: bool,
}

impl Default for AnimatedBoxState {
    fn default() -> Self {
        Self {
            width: None,
            height: None,
            border_radius: None,
            bg_r: None,
            bg_g: None,
            bg_b: None,
            bg_a: None,
            width_timed: None,
            height_timed: None,
            border_radius_timed: None,
            bg_timed: None,
            padding_left: None,
            padding_top: None,
            padding_right: None,
            padding_bottom: None,
            margin_left: None,
            margin_top: None,
            margin_right: None,
            margin_bottom: None,
            padding_left_timed: None,
            padding_top_timed: None,
            padding_right_timed: None,
            padding_bottom_timed: None,
            margin_left_timed: None,
            margin_top_timed: None,
            margin_right_timed: None,
            margin_bottom_timed: None,
            driver: MotionDriver::default(),
            emit_on_end: true,
            timed_pending: false,
        }
    }
}

impl AnimatedBoxState {
    /// Installs a timed driver used by the spring setters.
    ///
    /// Afterwards [`Self::set_target_size`]/[`Self::set_target_radius`]/
    /// [`Self::set_target_bg`] start [`TimedCurve`] transitions (full
    /// restart, like Flutter's implicit widgets) and emit
    /// [`AnimatedPrimitiveCompleted`] on completion unless
    /// [`Self::emit_on_end`] is `false`. Retargets to the unchanged target
    /// are ignored (no restart).
    pub const fn set_duration_curve(&mut self, duration_secs: f32, curve: EasingCurve) {
        self.driver = MotionDriver::timed(duration_secs, curve);
    }

    /// Installs the builder-selected [`MotionDriver`]; see
    /// [`Self::set_duration_curve`] for the timed form.
    ///
    /// Switching to a spring driver first pins every spring that a timed
    /// curve currently overrides (background channels included) to its
    /// rendered timed value and clears the timed curves, so the next
    /// spring retarget starts from the rendered pose instead of snapping
    /// back to the stale spring value seeded at spawn.
    ///
    /// Springs without a timed curve keep their value, target, and
    /// velocity untouched.
    pub fn set_driver(&mut self, driver: MotionDriver) {
        self.driver = driver;
        if driver.is_spring() {
            self.pin_springs_to_rendered_values(true);
        }
    }

    /// Restores the spring driver and pins the springs to the currently
    /// rendered (timed) values, so later spring setters animate from here.
    pub fn clear_duration_curve(&mut self) {
        self.driver = MotionDriver::default();
        self.pin_springs_to_rendered_values(false);
    }

    /// Pins existing springs to their rendered values and clears every
    /// timed curve. With `only_timed_channels`, only properties a timed
    /// curve currently overrides are pinned (mid-flight springs without
    /// one keep their trajectory); otherwise every existing spring is
    /// pinned to its rendered value.
    fn pin_springs_to_rendered_values(&mut self, only_timed_channels: bool) {
        /// Puts the spring at rest on `value`, if there is one.
        const fn pin(spring: &mut Option<SpringScalar>, value: f32) {
            if let Some(spring) = spring.as_mut() {
                spring.value = value;
                spring.target = value;
                spring.velocity = 0.0;
            }
        }
        // Capture the rendered values before any slot is mutated.
        let pin_width = !only_timed_channels || self.width_timed.is_some();
        let pin_height = !only_timed_channels || self.height_timed.is_some();
        let pin_radius = !only_timed_channels || self.border_radius_timed.is_some();
        let pin_bg = !only_timed_channels || self.bg_timed.is_some();
        let width = pin_width.then(|| self.width_value()).flatten();
        let height = pin_height.then(|| self.height_value()).flatten();
        let radius = pin_radius.then(|| self.border_radius_value()).flatten();
        let bg = pin_bg.then(|| self.bg_value()).flatten();
        let padding = self.padding_value();
        let margin = self.margin_value();
        let pin_edge = |timed: bool| !only_timed_channels || timed;

        if let Some(width) = width {
            pin(&mut self.width, width);
        }
        if let Some(height) = height {
            pin(&mut self.height, height);
        }
        if let Some(radius) = radius {
            pin(&mut self.border_radius, radius);
        }
        if let Some(bg) = bg {
            let srgba = bg.to_srgba();
            pin(&mut self.bg_r, srgba.red.clamp(0.0, 1.0));
            pin(&mut self.bg_g, srgba.green.clamp(0.0, 1.0));
            pin(&mut self.bg_b, srgba.blue.clamp(0.0, 1.0));
            pin(&mut self.bg_a, srgba.alpha.clamp(0.0, 1.0));
        }
        for (spring, edge, timed) in [
            (
                &mut self.padding_left,
                padding.left,
                self.padding_left_timed.is_some(),
            ),
            (
                &mut self.padding_top,
                padding.top,
                self.padding_top_timed.is_some(),
            ),
            (
                &mut self.padding_right,
                padding.right,
                self.padding_right_timed.is_some(),
            ),
            (
                &mut self.padding_bottom,
                padding.bottom,
                self.padding_bottom_timed.is_some(),
            ),
            (
                &mut self.margin_left,
                margin.left,
                self.margin_left_timed.is_some(),
            ),
            (
                &mut self.margin_top,
                margin.top,
                self.margin_top_timed.is_some(),
            ),
            (
                &mut self.margin_right,
                margin.right,
                self.margin_right_timed.is_some(),
            ),
            (
                &mut self.margin_bottom,
                margin.bottom,
                self.margin_bottom_timed.is_some(),
            ),
        ] {
            if pin_edge(timed)
                && let Val::Px(px) = edge
            {
                pin(spring, px);
            }
        }
        self.width_timed = None;
        self.height_timed = None;
        self.border_radius_timed = None;
        self.bg_timed = None;
        self.padding_left_timed = None;
        self.padding_top_timed = None;
        self.padding_right_timed = None;
        self.padding_bottom_timed = None;
        self.margin_left_timed = None;
        self.margin_top_timed = None;
        self.margin_right_timed = None;
        self.margin_bottom_timed = None;
        self.timed_pending = false;
    }

    /// Retargets the animated width and height in logical pixels.
    ///
    /// Non-finite values are ignored. Missing springs are created settled at the
    /// requested value, so the first call establishes the start colour or size
    /// instead of animating from zero. Any timed size curve is cleared —
    /// unless a timed driver is installed (see [`Self::set_duration_curve`]),
    /// in which case a timed transition is started instead.
    pub fn set_target_size(&mut self, width: f32, height: f32) {
        if !width.is_finite() || !height.is_finite() {
            return;
        }
        if let MotionDriver::Timed {
            duration_secs,
            curve,
        } = self.driver
        {
            self.set_timed_size(width, height, duration_secs, curve);
            return;
        }
        self.width_timed = None;
        self.height_timed = None;
        self.timed_pending = false;
        set_spring_target(&mut self.width, width, self.driver);
        set_spring_target(&mut self.height, height, self.driver);
    }

    /// Retargets the animated uniform corner radius in logical pixels.
    ///
    /// Non-finite values are ignored; see [`Self::set_target_size`] for the
    /// lazy-initialization behaviour.
    pub fn set_target_radius(&mut self, radius: f32) {
        if !radius.is_finite() {
            return;
        }
        if let MotionDriver::Timed {
            duration_secs,
            curve,
        } = self.driver
        {
            self.set_timed_radius(radius, duration_secs, curve);
            return;
        }
        self.border_radius_timed = None;
        self.timed_pending = false;
        set_spring_target(&mut self.border_radius, radius, self.driver);
    }

    /// Retargets the animated background colour in `sRGB` space.
    ///
    /// Channels are clamped into `0.0..=1.0`; see [`Self::set_target_size`] for
    /// the lazy-initialization behaviour.
    pub fn set_target_bg(&mut self, color: Color) {
        if let MotionDriver::Timed {
            duration_secs,
            curve,
        } = self.driver
        {
            self.set_timed_bg(color, duration_secs, curve);
            return;
        }
        self.bg_timed = None;
        self.timed_pending = false;
        let srgba = color.to_srgba();
        set_spring_target(&mut self.bg_r, srgba.red.clamp(0.0, 1.0), self.driver);
        set_spring_target(&mut self.bg_g, srgba.green.clamp(0.0, 1.0), self.driver);
        set_spring_target(&mut self.bg_b, srgba.blue.clamp(0.0, 1.0), self.driver);
        set_spring_target(&mut self.bg_a, srgba.alpha.clamp(0.0, 1.0), self.driver);
    }

    /// Re-seeds every **existing** timed slot at the full duration.
    ///
    /// The slots are size, radius, background colour, padding and margin. Each
    /// is re-based from its rendered value towards its own target.
    ///
    /// WP-23-2/ANIM-01: Flutter's implicit widgets share one controller
    /// (`implicit_animations.dart:365-410`). When **any** property changes
    /// target, every tween re-bases on the current evaluation and the
    /// controller restarts from `0.0`, so the whole group stays synchronised
    /// on one clock and `onEnd` fires once at the group settle.
    ///
    /// Setters call this first, then re-seed the addressed slots towards their
    /// new targets. Re-seeding an addressed slot twice in a row is
    /// value-idempotent because no time passes between the calls.
    ///
    /// They only call it after verifying that at least one addressed target
    /// actually changed, so an all-unchanged retarget remains a no-op exactly
    /// as in Flutter.
    fn reseed_all_existing_timed(&mut self, duration_secs: f32, curve: EasingCurve) {
        reseed_existing_timed_curve(
            &mut self.width_timed,
            self.width.as_ref(),
            duration_secs,
            curve,
        );
        reseed_existing_timed_curve(
            &mut self.height_timed,
            self.height.as_ref(),
            duration_secs,
            curve,
        );
        reseed_existing_timed_curve(
            &mut self.border_radius_timed,
            self.border_radius.as_ref(),
            duration_secs,
            curve,
        );
        if let Some(bg) = self.bg_timed {
            self.bg_timed = Some(TimedColor::new(bg.value(), bg.to, duration_secs, curve));
        }
        for (timed, spring) in [
            (&mut self.padding_left_timed, self.padding_left.as_ref()),
            (&mut self.padding_top_timed, self.padding_top.as_ref()),
            (&mut self.padding_right_timed, self.padding_right.as_ref()),
            (&mut self.padding_bottom_timed, self.padding_bottom.as_ref()),
            (&mut self.margin_left_timed, self.margin_left.as_ref()),
            (&mut self.margin_top_timed, self.margin_top.as_ref()),
            (&mut self.margin_right_timed, self.margin_right.as_ref()),
            (&mut self.margin_bottom_timed, self.margin_bottom.as_ref()),
        ] {
            reseed_existing_timed_curve(timed, spring, duration_secs, curve);
        }
    }

    /// Animates width and height with a `Duration` + [`EasingCurve`] transition.
    ///
    /// This is the `AnimatedContainer(duration: ..., curve: ...)` equivalent.
    /// Missing springs/curves start from `width`/`height`, so the first call pins
    /// the authored size instead of animating from zero. When either dimension
    /// changes target the whole timed group re-seeds (WP-23-2/ANIM-01);
    /// retargeting both to their unchanged targets is a no-op.
    pub fn set_timed_size(
        &mut self,
        width: f32,
        height: f32,
        duration_secs: f32,
        curve: EasingCurve,
    ) {
        if !timed_target_changed(self.width_timed.as_ref(), width)
            && !timed_target_changed(self.height_timed.as_ref(), height)
        {
            return;
        }
        self.reseed_all_existing_timed(duration_secs, curve);
        reseed_timed_target_or_existing(
            &mut self.width_timed,
            self.width.as_ref(),
            width,
            duration_secs,
            curve,
        );
        reseed_timed_target_or_existing(
            &mut self.height_timed,
            self.height.as_ref(),
            height,
            duration_secs,
            curve,
        );
        // Unconditional (WP-23-2/ANIM-02): a zero-duration retarget is
        // born completed, so only this flag lets the step report it.
        self.timed_pending = true;
    }

    /// Animates the uniform corner radius with a `Duration` + [`EasingCurve`] transition.
    ///
    /// A changed radius re-seeds the whole timed group (WP-23-2/ANIM-01);
    /// an unchanged radius is a no-op.
    pub fn set_timed_radius(&mut self, radius: f32, duration_secs: f32, curve: EasingCurve) {
        if !timed_target_changed(self.border_radius_timed.as_ref(), radius) {
            return;
        }
        self.reseed_all_existing_timed(duration_secs, curve);
        reseed_timed_curve(
            &mut self.border_radius_timed,
            self.border_radius.as_ref(),
            radius,
            duration_secs,
            curve,
        );
        self.timed_pending = true;
    }

    /// Animates the background colour with a `Duration` + [`EasingCurve`] transition.
    ///
    /// A changed colour re-seeds the whole timed group (WP-23-2/ANIM-01);
    /// an unchanged colour is a no-op.
    pub fn set_timed_bg(&mut self, color: Color, duration_secs: f32, curve: EasingCurve) {
        if self
            .bg_timed
            .as_ref()
            .is_some_and(|timed| timed.targets_same(color))
        {
            return;
        }
        self.reseed_all_existing_timed(duration_secs, curve);
        let from = self.bg_value().unwrap_or(color);
        self.bg_timed = Some(TimedColor::new(from, color, duration_secs, curve));
        self.timed_pending = true;
    }

    /// Retargets padding (pixel edges only; non-pixel edges are ignored).
    ///
    /// This is `AnimatedContainer.padding`: with a timed config installed the
    /// edges tween with it, otherwise the springs retarget and any timed
    /// padding curves are cleared (see [`Self::set_target_size`]).
    pub fn set_target_padding(&mut self, padding: UiRect) {
        if let MotionDriver::Timed {
            duration_secs,
            curve,
        } = self.driver
        {
            self.set_timed_padding(padding, duration_secs, curve);
            return;
        }
        self.padding_left_timed = None;
        self.padding_top_timed = None;
        self.padding_right_timed = None;
        self.padding_bottom_timed = None;
        self.timed_pending = false;
        set_spring_target(&mut self.padding_left, px_value(padding.left), self.driver);
        set_spring_target(&mut self.padding_top, px_value(padding.top), self.driver);
        set_spring_target(
            &mut self.padding_right,
            px_value(padding.right),
            self.driver,
        );
        set_spring_target(
            &mut self.padding_bottom,
            px_value(padding.bottom),
            self.driver,
        );
    }

    /// Retargets margin (pixel edges only; non-pixel edges are ignored).
    ///
    /// This is `AnimatedContainer.margin`; see [`Self::set_target_padding`].
    pub fn set_target_margin(&mut self, margin: UiRect) {
        if let MotionDriver::Timed {
            duration_secs,
            curve,
        } = self.driver
        {
            self.set_timed_margin(margin, duration_secs, curve);
            return;
        }
        self.margin_left_timed = None;
        self.margin_top_timed = None;
        self.margin_right_timed = None;
        self.margin_bottom_timed = None;
        self.timed_pending = false;
        set_spring_target(&mut self.margin_left, px_value(margin.left), self.driver);
        set_spring_target(&mut self.margin_top, px_value(margin.top), self.driver);
        set_spring_target(&mut self.margin_right, px_value(margin.right), self.driver);
        set_spring_target(
            &mut self.margin_bottom,
            px_value(margin.bottom),
            self.driver,
        );
    }

    /// Animates padding edges with a `Duration` + [`EasingCurve`] transition.
    ///
    /// Any changed edge re-seeds the whole timed group (WP-23-2/ANIM-01);
    /// all edges unchanged is a no-op.
    pub fn set_timed_padding(&mut self, padding: UiRect, duration_secs: f32, curve: EasingCurve) {
        if !timed_target_changed(self.padding_left_timed.as_ref(), px_value(padding.left))
            && !timed_target_changed(self.padding_top_timed.as_ref(), px_value(padding.top))
            && !timed_target_changed(self.padding_right_timed.as_ref(), px_value(padding.right))
            && !timed_target_changed(self.padding_bottom_timed.as_ref(), px_value(padding.bottom))
        {
            return;
        }
        self.reseed_all_existing_timed(duration_secs, curve);
        for (timed, spring, target) in [
            (
                &mut self.padding_left_timed,
                self.padding_left.as_ref(),
                px_value(padding.left),
            ),
            (
                &mut self.padding_top_timed,
                self.padding_top.as_ref(),
                px_value(padding.top),
            ),
            (
                &mut self.padding_right_timed,
                self.padding_right.as_ref(),
                px_value(padding.right),
            ),
            (
                &mut self.padding_bottom_timed,
                self.padding_bottom.as_ref(),
                px_value(padding.bottom),
            ),
        ] {
            reseed_timed_target_or_existing(timed, spring, target, duration_secs, curve);
        }
        self.timed_pending = true;
    }

    /// Animates margin edges with a `Duration` + [`EasingCurve`] transition.
    ///
    /// Any changed edge re-seeds the whole timed group (WP-23-2/ANIM-01);
    /// all edges unchanged is a no-op.
    pub fn set_timed_margin(&mut self, margin: UiRect, duration_secs: f32, curve: EasingCurve) {
        if !timed_target_changed(self.margin_left_timed.as_ref(), px_value(margin.left))
            && !timed_target_changed(self.margin_top_timed.as_ref(), px_value(margin.top))
            && !timed_target_changed(self.margin_right_timed.as_ref(), px_value(margin.right))
            && !timed_target_changed(self.margin_bottom_timed.as_ref(), px_value(margin.bottom))
        {
            return;
        }
        self.reseed_all_existing_timed(duration_secs, curve);
        for (timed, spring, target) in [
            (
                &mut self.margin_left_timed,
                self.margin_left.as_ref(),
                px_value(margin.left),
            ),
            (
                &mut self.margin_top_timed,
                self.margin_top.as_ref(),
                px_value(margin.top),
            ),
            (
                &mut self.margin_right_timed,
                self.margin_right.as_ref(),
                px_value(margin.right),
            ),
            (
                &mut self.margin_bottom_timed,
                self.margin_bottom.as_ref(),
                px_value(margin.bottom),
            ),
        ] {
            reseed_timed_target_or_existing(timed, spring, target, duration_secs, curve);
        }
        self.timed_pending = true;
    }

    /// Current rendered padding for the seeded edges (`Val::Auto` otherwise,
    /// meaning the authored edge is left untouched).
    #[must_use]
    pub fn padding_value(&self) -> UiRect {
        UiRect {
            left: timed_or_auto(self.padding_left_timed, self.padding_left),
            top: timed_or_auto(self.padding_top_timed, self.padding_top),
            right: timed_or_auto(self.padding_right_timed, self.padding_right),
            bottom: timed_or_auto(self.padding_bottom_timed, self.padding_bottom),
        }
    }

    /// Current rendered margin for the seeded edges (`Val::Auto` otherwise,
    /// meaning the authored edge is left untouched).
    #[must_use]
    pub fn margin_value(&self) -> UiRect {
        UiRect {
            left: timed_or_auto(self.margin_left_timed, self.margin_left),
            top: timed_or_auto(self.margin_top_timed, self.margin_top),
            right: timed_or_auto(self.margin_right_timed, self.margin_right),
            bottom: timed_or_auto(self.margin_bottom_timed, self.margin_bottom),
        }
    }

    /// Current rendered width in logical pixels, preferring the timed curve.
    #[must_use]
    pub fn width_value(&self) -> Option<f32> {
        timed_then_spring(self.width_timed, self.width)
    }

    /// Current rendered height in logical pixels, preferring the timed curve.
    #[must_use]
    pub fn height_value(&self) -> Option<f32> {
        timed_then_spring(self.height_timed, self.height)
    }

    /// Current rendered corner radius in logical pixels, preferring the timed curve.
    #[must_use]
    pub fn border_radius_value(&self) -> Option<f32> {
        timed_then_spring(self.border_radius_timed, self.border_radius)
    }

    /// Current rendered background colour, preferring the timed color curve.
    #[must_use]
    pub fn bg_value(&self) -> Option<Color> {
        if let Some(timed) = &self.bg_timed {
            return Some(timed.value());
        }
        Some(Color::srgba(
            self.bg_r?.value.clamp(0.0, 1.0),
            self.bg_g?.value.clamp(0.0, 1.0),
            self.bg_b?.value.clamp(0.0, 1.0),
            self.bg_a?.value.clamp(0.0, 1.0),
        ))
    }

    /// The one slot list over all fifteen scalar/box properties.
    ///
    /// Built by exhaustively destructuring the state (no `..`), so a new
    /// field fails to compile here until it is registered as a slot.
    /// Background channels are `SpringOnly`: their timed driver is the
    /// single group-level `bg_timed` colour curve stepped in [`Self::step`].
    const fn scalar_slots(&mut self) -> [SpringTimedSlot<'_>; 15] {
        let Self {
            width,
            height,
            border_radius,
            bg_r,
            bg_g,
            bg_b,
            bg_a,
            width_timed,
            height_timed,
            border_radius_timed,
            bg_timed: _,
            padding_left,
            padding_top,
            padding_right,
            padding_bottom,
            margin_left,
            margin_top,
            margin_right,
            margin_bottom,
            padding_left_timed,
            padding_top_timed,
            padding_right_timed,
            padding_bottom_timed,
            margin_left_timed,
            margin_top_timed,
            margin_right_timed,
            margin_bottom_timed,
            driver: _,
            emit_on_end: _,
            timed_pending: _,
        } = self;
        [
            SpringTimedSlot::Scalar {
                spring: width,
                timed: width_timed,
            },
            SpringTimedSlot::Scalar {
                spring: height,
                timed: height_timed,
            },
            SpringTimedSlot::Scalar {
                spring: border_radius,
                timed: border_radius_timed,
            },
            SpringTimedSlot::SpringOnly(bg_r),
            SpringTimedSlot::SpringOnly(bg_g),
            SpringTimedSlot::SpringOnly(bg_b),
            SpringTimedSlot::SpringOnly(bg_a),
            SpringTimedSlot::Scalar {
                spring: padding_left,
                timed: padding_left_timed,
            },
            SpringTimedSlot::Scalar {
                spring: padding_top,
                timed: padding_top_timed,
            },
            SpringTimedSlot::Scalar {
                spring: padding_right,
                timed: padding_right_timed,
            },
            SpringTimedSlot::Scalar {
                spring: padding_bottom,
                timed: padding_bottom_timed,
            },
            SpringTimedSlot::Scalar {
                spring: margin_left,
                timed: margin_left_timed,
            },
            SpringTimedSlot::Scalar {
                spring: margin_top,
                timed: margin_top_timed,
            },
            SpringTimedSlot::Scalar {
                spring: margin_right,
                timed: margin_right_timed,
            },
            SpringTimedSlot::Scalar {
                spring: margin_bottom,
                timed: margin_bottom_timed,
            },
        ]
    }

    /// Advances every configured spring and timed curve.
    ///
    /// Returns `true` exactly once per timed group: when the group was
    /// pending and every timed property present has completed (the
    /// transitioning→settled edge), so size+colour transitions seeded
    /// together emit one completion even if their durations differ.
    pub(super) fn step(
        &mut self,
        dt_secs: f32,
        reduced_motion: bool,
        style: ReducedMotionStyle,
    ) -> bool {
        // ONE slot list drives the was-incomplete probe, the stepping pass,
        // and the present/complete accounting. The group colour curve's
        // pre-step state is captured before the slots borrow the state.
        let bg_was_incomplete = self.bg_timed.as_ref().is_some_and(|color| !color.completed);
        let mut any_present = self.bg_timed.is_some();
        let slots = self.scalar_slots();
        let was_incomplete = slots.iter().any(|slot| {
            matches!(slot, SpringTimedSlot::Scalar { timed, .. }
                if timed.as_ref().is_some_and(|curve| !curve.completed))
        }) || bg_was_incomplete;

        // Start `true` and fold each stepped curve in below (including the
        // group colour curve after its step) — seeding it with the
        // pre-step colour state would latch `false` on the settling frame.
        let mut all_complete = true;
        for slot in slots {
            match slot {
                SpringTimedSlot::Scalar { spring, timed } => {
                    if let Some(spring) = spring.as_mut() {
                        let _ = spring.step(dt_secs, reduced_motion);
                    }
                    if let Some(curve) = timed.as_mut() {
                        any_present = true;
                        let _ = curve.step_styled(dt_secs, reduced_motion, style);
                        all_complete &= curve.completed;
                    }
                }
                SpringTimedSlot::SpringOnly(spring) => {
                    if let Some(spring) = spring.as_mut() {
                        let _ = spring.step(dt_secs, reduced_motion);
                    }
                }
            }
        }
        if let Some(color) = self.bg_timed.as_mut() {
            let _ = color.step_styled(dt_secs, reduced_motion, style);
            all_complete &= color.completed;
        }

        // Fire on the transitioning→settled edge. `timed_pending` also covers
        // zero-duration curves (already complete when seeded) and groups
        // whose properties complete on different frames; the was-incomplete
        // term preserves the legacy edge for directly assigned curves.
        if any_present && all_complete && (was_incomplete || self.timed_pending) {
            self.timed_pending = false;
            return true;
        }
        false
    }

    /// Accrues muted elapsed time without completing anything
    /// (WP-27-3/C-L16, ANIM-15): springs advance internally (their
    /// analytic step composes exactly, so the resume frame writes the
    /// wall-clock value) and timed curves accrue elapsed via
    /// [`TimedCurve::accrue_muted`]; the step system suppresses all
    /// writes/events while gated.
    pub(super) fn accrue_muted(
        &mut self,
        dt_secs: f32,
        reduced_motion: bool,
        style: ReducedMotionStyle,
    ) {
        for slot in self.scalar_slots() {
            match slot {
                SpringTimedSlot::Scalar { spring, timed } => {
                    if let Some(spring) = spring.as_mut() {
                        let _ = spring.step(dt_secs, reduced_motion);
                    }
                    if let Some(curve) = timed.as_mut() {
                        curve.accrue_muted(dt_secs, reduced_motion, style);
                    }
                }
                SpringTimedSlot::SpringOnly(spring) => {
                    if let Some(spring) = spring.as_mut() {
                        let _ = spring.step(dt_secs, reduced_motion);
                    }
                }
            }
        }
        if let Some(color) = self.bg_timed.as_mut() {
            color.accrue_muted(dt_secs, reduced_motion, style);
        }
    }

    /// Seeds springs from the authored style so retargeting animates from the
    /// rendered value instead of jumping.
    fn from_style(style: &UiStyle) -> Self {
        let background = style.background.as_ref().map(Color::to_srgba);
        Self {
            width: px_spring(style.width),
            height: px_spring(style.height),
            border_radius: radius_spring(style.border_radius),
            bg_r: background.and_then(|srgba| channel_spring(srgba.red)),
            bg_g: background.and_then(|srgba| channel_spring(srgba.green)),
            bg_b: background.and_then(|srgba| channel_spring(srgba.blue)),
            bg_a: background.and_then(|srgba| channel_spring(srgba.alpha)),
            width_timed: None,
            height_timed: None,
            border_radius_timed: None,
            bg_timed: None,
            padding_left: px_spring(style.padding.left),
            padding_top: px_spring(style.padding.top),
            padding_right: px_spring(style.padding.right),
            padding_bottom: px_spring(style.padding.bottom),
            margin_left: px_spring(style.margin.left),
            margin_top: px_spring(style.margin.top),
            margin_right: px_spring(style.margin.right),
            margin_bottom: px_spring(style.margin.bottom),
            padding_left_timed: None,
            padding_top_timed: None,
            padding_right_timed: None,
            padding_bottom_timed: None,
            margin_left_timed: None,
            margin_top_timed: None,
            margin_right_timed: None,
            margin_bottom_timed: None,
            driver: MotionDriver::default(),
            emit_on_end: true,
            timed_pending: false,
        }
    }
}

/// Spring-animated box mirroring Flutter's `AnimatedContainer` widget.
///
/// Springs are seeded from the [`UiStyle`], so values authored through `Styled`
/// (for example `Styled::size_px`, `Styled::rounded`, or `Styled::bg`) act as
/// the start state and animate when retargeted on the spawned entity.
///
/// Animated properties: size, uniform corner radius, background colour
/// (the `decoration` shorthand), and the pixel `padding`/`margin` edges
/// ([`AnimatedBoxState::set_target_padding`]/[`AnimatedBoxState::set_target_margin`],
/// seeded from `Styled::padding`/`Styled::margin`). Not animated here:
///
/// * `transform` — co-locate an [`crate::motion::AnimatedTransformState`] on the same entity
///   (the `AnimatedBox` + `AnimatedOpacity` composition pattern); the scale,
///   rotation, and slide setters live there.
/// * `alignment` — Bevy alignment is the discrete nine-way [`crate::layout::Alignment`]
///   enum, so Flutter's continuous `AlignmentGeometry` tween has no
///   layout-true equivalent (see the module-level blocker note).
/// * `clipBehavior` — Flutter itself applies clip changes immediately rather
///   than animating them; set it through `Styled` at spawn instead.
pub struct AnimatedBox {
    /// Layout and visual style applied to the underlying `Node`.
    style: UiStyle,
    /// Queued children rendered under this node.
    children: Vec<AnyUiElement>,
    /// Builder-selected motion driver installed on the spawned state.
    driver: MotionDriver,
    /// Pure completion-emission flag (`onEnd`); never changes the driver.
    emit_on_end: bool,
}

impl Default for AnimatedBox {
    /// Instant timed driver (`duration = 0.0`): the composition-friendly
    /// default. Prefer [`Self::new`] with an explicit duration (Flutter
    /// requires one) or [`Self::new_spring`].
    fn default() -> Self {
        Self::new(0.0)
    }
}

impl AnimatedBox {
    /// Creates an animated box whose later retargets run timed
    /// transitions over `duration_secs` with Flutter's default linear
    /// curve (`AnimatedContainer.duration`, required in Flutter).
    #[must_use]
    pub fn new(duration_secs: f32) -> Self {
        Self {
            style: UiStyle::default(),
            children: Vec::new(),
            driver: MotionDriver::timed(duration_secs, EasingCurve::Linear),
            emit_on_end: true,
        }
    }

    /// Creates an animated box whose later retargets run on the given
    /// spring description instead of a timed transition.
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

animated_driver_builder!(AnimatedBox);

impl IntoUiElement for AnimatedBox {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            style,
            children,
            driver,
            emit_on_end,
        } = self;
        let mut state = AnimatedBoxState::from_style(&style);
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
    use super::AnimatedBoxState;
    use crate::motion::curve::EasingCurve;
    use crate::motion::spring::{ReducedMotionStyle, SpringScalar};

    fn settled_box() -> AnimatedBoxState {
        AnimatedBoxState {
            width: Some(SpringScalar::new(0.0)),
            height: Some(SpringScalar::new(0.0)),
            ..AnimatedBoxState::default()
        }
    }

    #[test]
    fn retarget_reseeds_whole_group_and_reports_on_end_once_at_settle() {
        // WP-23-2/ANIM-01+02 (Flutter `implicit_animations.dart:365-410`):
        // changing only the height target re-bases the width tween too —
        // both restart at the full duration from their rendered values,
        // stay synchronised, and completion fires exactly once, at the
        // group settle (not when the width's original leg would end).
        let mut state = settled_box();
        state.set_timed_size(100.0, 100.0, 1.0, EasingCurve::Linear);
        assert!(!state.step(0.25, false, ReducedMotionStyle::Snap));
        assert!((state.width_value().unwrap_or(-1.0) - 25.0).abs() < 1e-4);

        state.set_timed_size(100.0, 200.0, 1.0, EasingCurve::Linear);
        assert!(!state.step(0.25, false, ReducedMotionStyle::Snap));
        // Width restarted from 25 towards 100 (not held/continued to
        // completion on the old leg): 25 + 0.25 * 75 = 43.75.
        assert!(
            (state.width_value().unwrap_or(-1.0) - 43.75).abs() < 1e-4,
            "width {}",
            state.width_value().unwrap_or(-1.0)
        );
        assert!(
            (state.height_value().unwrap_or(-1.0) - 68.75).abs() < 1e-4,
            "height {}",
            state.height_value().unwrap_or(-1.0)
        );
        assert!(!state.step(0.25, false, ReducedMotionStyle::Snap));
        assert!(!state.step(0.25, false, ReducedMotionStyle::Snap));
        assert!(
            state.step(0.25, false, ReducedMotionStyle::Snap),
            "single onEnd at the group settle"
        );
        assert!(!state.step(0.25, false, ReducedMotionStyle::Snap));
        assert_eq!(state.width_value(), Some(100.0));
        assert_eq!(state.height_value(), Some(200.0));

        // An all-unchanged retarget is a no-op: no second onEnd.
        state.set_timed_size(100.0, 200.0, 1.0, EasingCurve::Linear);
        assert!(!state.step(0.25, false, ReducedMotionStyle::Snap));
    }

    #[test]
    fn zero_duration_retarget_reports_on_end_exactly_once() {
        // WP-23-2/ANIM-02: a duration-0 curve is born completed; the
        // step must still report it exactly once (Flutter sets the
        // completed status synchronously in its zero branch,
        // `animation/animation_controller.dart:672-682`).
        let mut state = settled_box();
        state.set_timed_size(50.0, 60.0, 0.0, EasingCurve::Linear);
        assert_eq!(state.width_value(), Some(50.0));
        assert_eq!(state.height_value(), Some(60.0));
        assert!(state.step(0.016, false, ReducedMotionStyle::Snap));
        assert!(!state.step(0.016, false, ReducedMotionStyle::Snap));
    }
}
