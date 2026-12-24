//! Shared helpers for the animated primitives: duration sanitizing,
//! timed/spring slot bookkeeping, and the builder impl macros.

use super::curve::EasingCurve;
use super::driver::MotionDriver;
use super::spring::SpringScalar;
use super::timed::TimedCurve;
use crate::core::{AnyUiElement, IntoUiElement, UiStyle};
use crate::display::UiOpacity;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::math::Vec2;
use bevy::ui::{BorderRadius, Val};

/// Distance below which a retarget counts as "same target" (no restart).
pub(super) const SAME_TARGET_EPSILON: f32 = 1e-6;

/// Progress below which a hidden [`AnimatedVisibility`] collapses to `Display::None`.
pub(super) const VISIBILITY_EPSILON: f32 = 0.001;

pub(super) use crate::numeric::{finite_or, non_negative_or};

/// Normalizes a duration in seconds, mapping non-finite and negative values to zero.
pub(super) const fn sanitize_duration(duration_secs: f32) -> f32 {
    non_negative_or(duration_secs, 0.0)
}

/// Sanitizes a fractional offset to finite components.
pub(super) const fn sanitize_offset(offset: Vec2) -> Vec2 {
    Vec2::new(finite_or(offset.x, 0.0), finite_or(offset.y, 0.0))
}

// WP-1 (ANIM-01): there is deliberately no `install_timed_config` /
// `set_timed_config_on_end` helper any more. Builders store a
// `MotionDriver` plus a pure `emit_on_end` flag, so `on_end(false)`
// without a duration can no longer install a 0 s timed config and flip
// a spring builder to instant timed behaviour.

/// Extracts a pixel value (other units map to `NaN`, which setters ignore).
pub(super) const fn px_value(value: Val) -> f32 {
    match value {
        Val::Px(px) => px,
        _ => f32::NAN,
    }
}

/// Renders an edge as `Val::Px` when seeded, else `Val::Auto`.
pub(super) fn timed_or_auto(timed: Option<TimedCurve>, spring: Option<SpringScalar>) -> Val {
    timed_then_spring(timed, spring).map_or(Val::Auto, Val::Px)
}

/// Returns `true` when `target` would start a new timed curve in `slot`:
/// the target is finite and no curve exists yet, or the existing curve
/// heads to a different target.
///
/// This is the per-property half of Flutter's `_constructTweens` guard
/// (`implicit_animations.dart:419-440`): hosts test the addressed
/// properties with it first, and only when at least one of them changed
/// do they re-seed the whole timed group (see
/// [`reseed_timed_curve`]/[`reseed_existing_timed_curve`]).
pub(super) fn timed_target_changed(slot: Option<&TimedCurve>, target: f32) -> bool {
    target.is_finite() && slot.is_none_or(|timed| !timed.targets_same(target))
}

/// Re-seeds a timed curve unconditionally from the currently rendered
/// value (existing timed value, else spring value, else the target)
/// towards `target` at the full duration.
///
/// Returns `true` when a curve was created (finite target). This is the
/// group-retarget primitive: when any property of an implicit widget
/// changes target, Flutter re-bases **every** tween on the current
/// evaluation and restarts the shared controller from `0.0`
/// (`implicit_animations.dart:390-410`), so unchanged properties restart
/// towards their existing target on the same clock instead of finishing
/// on their original schedule.
pub(super) fn reseed_timed_curve(
    slot: &mut Option<TimedCurve>,
    spring: Option<&SpringScalar>,
    target: f32,
    duration_secs: f32,
    curve: EasingCurve,
) -> bool {
    if !target.is_finite() {
        return false;
    }
    let from = slot.as_ref().map_or_else(
        || spring.map_or(target, |spring| spring.value),
        TimedCurve::value,
    );
    *slot = Some(TimedCurve::new(from, target, duration_secs, curve));
    true
}

/// Re-seeds a slot towards `target` when finite, else towards its own
/// existing target (a non-finite addressed target is ignored as a
/// destination but still joins the group re-seed).
pub(super) fn reseed_timed_target_or_existing(
    slot: &mut Option<TimedCurve>,
    spring: Option<&SpringScalar>,
    target: f32,
    duration_secs: f32,
    curve: EasingCurve,
) -> bool {
    if target.is_finite() {
        reseed_timed_curve(slot, spring, target, duration_secs, curve)
    } else {
        reseed_existing_timed_curve(slot, spring, duration_secs, curve)
    }
}

/// Re-seeds an existing timed slot towards its own current target at the
/// full duration (the non-addressed members of a group retarget).
///
/// Returns `true` when a curve existed and was re-seeded; a missing slot
/// stays missing — group retargets never spawn properties the host did
/// not address.
pub(super) fn reseed_existing_timed_curve(
    slot: &mut Option<TimedCurve>,
    spring: Option<&SpringScalar>,
    duration_secs: f32,
    curve: EasingCurve,
) -> bool {
    let Some(existing) = *slot else {
        return false;
    };
    reseed_timed_curve(slot, spring, existing.to, duration_secs, curve)
}

/// Returns the timed value when present, otherwise the spring value.
pub(super) fn timed_then_spring(
    timed: Option<TimedCurve>,
    spring: Option<SpringScalar>,
) -> Option<f32> {
    timed
        .map(|timed| timed.value())
        .or_else(|| spring.map(|spring| spring.value))
}

/// One animatable scalar property as a single `(spring, timed)` unit.
///
/// State `step` implementations build ONE slot list per state (by
/// exhaustively destructuring the state fields, so a new field fails to
/// compile until it is registered as a slot) and run every pass — the
/// was-incomplete probe, the stepping pass, and the present/complete
/// accounting — over that same list.
///
/// A property can therefore no longer be forgotten in one of several
/// parallel field arrays.
pub(super) enum SpringTimedSlot<'a> {
    /// Property with its own spring and timed override.
    Scalar {
        /// Spring driver of the property.
        spring: &'a mut Option<SpringScalar>,
        /// Timed override of the property.
        timed: &'a mut Option<TimedCurve>,
    },
    /// Spring-only property whose timed driver is a group-level curve
    /// owned by the state itself (background colour channels).
    SpringOnly(
        /// Spring driver of the property.
        &'a mut Option<SpringScalar>,
    ),
}

/// Retargets `slot`, creating a settled spring when it does not exist yet.
///
/// When `driver` is a spring driver its description is applied to the
/// (new or existing) spring, so a builder-chosen
/// [`crate::motion::SpringDescription`] actually shapes the motion
/// instead of the primitive defaults; timed drivers leave the spring
/// parameters untouched (the timed curve owns the transition).
pub(super) fn set_spring_target(slot: &mut Option<SpringScalar>, next: f32, driver: MotionDriver) {
    if let Some(spring) = slot.as_mut() {
        spring.set_target(next);
        driver.apply_spring(spring);
    } else if next.is_finite() {
        let mut spring = SpringScalar::new(next);
        driver.apply_spring(&mut spring);
        *slot = Some(spring);
    }
}

/// Builds a spring from an absolute `Val::Px` length, ignoring other units.
pub(super) fn px_spring(value: Val) -> Option<SpringScalar> {
    let Val::Px(px) = value else {
        return None;
    };
    px.is_finite().then_some(SpringScalar::new(px))
}

/// Builds a spring from a uniform circular corner radius in logical pixels.
///
/// Elliptical corners yield `None`: one scalar spring cannot hold both axes.
pub(super) fn radius_spring(radius: BorderRadius) -> Option<SpringScalar> {
    let corner = radius.top_left;
    let uniform = corner.x == corner.y
        && radius.top_right == corner
        && radius.bottom_right == corner
        && radius.bottom_left == corner;
    if uniform { px_spring(corner.x) } else { None }
}

/// Builds a spring from a finite `sRGB` colour channel.
pub(super) fn channel_spring(value: f32) -> Option<SpringScalar> {
    value.is_finite().then_some(SpringScalar::new(value))
}

/// Inserts a [`UiOpacity`] component when the style requested a local opacity.
///
/// Canonical implementation shared with the display module, which calls
/// `attach_local_opacity` directly, so the two builder families cannot
/// drift apart.
#[allow(
    clippy::redundant_pub_crate,
    reason = "canonical helper shared with the display module via a crate-visible re-export; the pub(crate) module alone does not surface it there"
)]
pub(crate) fn attach_local_opacity(commands: &mut Commands, entity: Entity, style: &UiStyle) {
    if let Some(local) = style.opacity {
        commands.entity(entity).insert(UiOpacity(local));
    }
}

/// Spawns all queued children under `parent`.
///
/// Canonical implementation shared with the display module, which calls
/// `spawn_children` directly.
#[allow(
    clippy::redundant_pub_crate,
    reason = "canonical helper shared with the display module via a crate-visible re-export; the pub(crate) module alone does not surface it there"
)]
pub(crate) fn spawn_children(children: Vec<AnyUiElement>, commands: &mut Commands, parent: Entity) {
    for child in children {
        child.spawn_into(commands, Some(parent));
    }
}

/// Generates the `Styled` + `ParentElement` impls shared by every
/// animated builder struct (`style: UiStyle` + `children:
/// Vec<AnyUiElement>` fields). Builders whose duration/curve state
/// lives in plain fields (not a `MotionDriver`) use this fragment
/// alone; the driver-shaped builders use the driver-builder
/// fragment instead.
macro_rules! animated_builder_traits {
    ($ty:ty) => {
        impl $crate::core::Styled for $ty {
            fn style_mut(&mut self) -> &mut $crate::core::UiStyle {
                &mut self.style
            }
        }

        impl $crate::core::ParentElement for $ty {
            fn children_mut(&mut self) -> &mut Vec<$crate::core::AnyUiElement> {
                &mut self.children
            }
        }
    };
}

pub(super) use animated_builder_traits;

/// Generates the driver-shaped builder surface shared by the
/// `Animated*` containers: the `duration`/`curve` setters over the
/// builder's `MotionDriver` field, the pure-emission `on_end` flag,
/// and the `Styled` + `ParentElement` impls (via the same shapes as
/// the traits fragment, inlined because macros cannot invoke macros
/// by path across modules).
///
/// Only for builders whose fields are exactly `driver: MotionDriver` +
/// `emit_on_end: bool` + `style` + `children`; field-shaped builders
/// (`AnimatedPhysicalModel`, `AnimatedSize`, …) keep hand-written setters
/// and use the traits fragment only.
macro_rules! animated_driver_builder {
    ($ty:ty) => {
        impl $ty {
            /// Sets the timed transition duration. Converts a spring
            /// builder to timed-linear; see `MotionDriver::with_duration`.
            #[must_use]
            pub const fn duration(mut self, duration_secs: f32) -> Self {
                self.driver = self.driver.with_duration(duration_secs);
                self
            }

            /// Sets the timed easing curve; defaults to linear.
            /// Converts a spring builder to timed at the spring's
            /// perceptual duration; see `MotionDriver::with_curve`.
            #[must_use]
            pub fn curve(mut self, curve: $crate::motion::curve::EasingCurve) -> Self {
                self.driver = self.driver.with_curve(curve);
                self
            }

            /// Sets whether timed transitions emit
            /// `AnimatedPrimitiveCompleted` (`onEnd`); defaults to
            /// `true`. Pure emission flag: it never changes the driver.
            #[must_use]
            pub const fn on_end(mut self, on_end: bool) -> Self {
                self.emit_on_end = on_end;
                self
            }
        }

        impl $crate::core::Styled for $ty {
            fn style_mut(&mut self) -> &mut $crate::core::UiStyle {
                &mut self.style
            }
        }

        impl $crate::core::ParentElement for $ty {
            fn children_mut(&mut self) -> &mut Vec<$crate::core::AnyUiElement> {
                &mut self.children
            }
        }
    };
}

pub(super) use animated_driver_builder;
