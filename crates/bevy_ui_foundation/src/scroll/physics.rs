//! Scroll axes, deceleration rates, and scroll-physics policies.

use super::constants::BOUNCING_DRAG_START_THRESHOLD_PX;
use super::constants::BOUNCING_FRICTION_FAST;
use super::constants::BOUNCING_FRICTION_NORMAL;
use super::constants::SCROLL_MAX_VELOCITY_PX_PER_SEC;
use super::constants::SCROLL_MIN_FLING_VELOCITY_PX_PER_SEC;
use super::simulations::ScrollSpringDescription;
use super::simulations::apply_bouncing_friction;
use bevy::ecs::component::Component;
use bevy::math::Vec2;
use bevy::ui::Overflow;
use bevy::ui::OverflowAxis;

/// Axis or axes along which a [`super::state::ScrollViewState`] may scroll.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum ScrollAxis {
    /// Content scrolls vertically only.
    #[default]
    Vertical,
    /// Content scrolls horizontally only.
    Horizontal,
    /// Content scrolls along both axes.
    Both,
}

impl ScrollAxis {
    /// Returns `true` when vertical scrolling is enabled.
    #[must_use]
    pub const fn allows_vertical(self) -> bool {
        matches!(self, Self::Vertical | Self::Both)
    }

    /// Returns `true` when horizontal scrolling is enabled.
    #[must_use]
    pub const fn allows_horizontal(self) -> bool {
        matches!(self, Self::Horizontal | Self::Both)
    }

    /// Returns the matching `bevy_ui` [`Overflow`] configuration.
    ///
    /// Flutter's `ScrollView` clips both axes (`Clip.hardEdge`), so the axis that
    /// is not scrolled is clipped as well: a vertical view clips horizontally and
    /// scrolls vertically, a horizontal view clips vertically and scrolls
    /// horizontally. Clipping the cross axis keeps wide content from blowing out
    /// the parent flex layout.
    #[must_use]
    pub const fn overflow(self) -> Overflow {
        match self {
            Self::Vertical => Overflow {
                x: OverflowAxis::Clip,
                y: OverflowAxis::Scroll,
            },
            Self::Horizontal => Overflow {
                x: OverflowAxis::Scroll,
                y: OverflowAxis::Clip,
            },
            Self::Both => Overflow::scroll(),
        }
    }

    /// `bevy_ui` [`Overflow`] for a [`ScrollClipBehavior`]
    /// (found-scroll-sliver WP-3/S-28).
    ///
    /// `HardEdge` is the axis mapping of [`Self::overflow`]; `None` additionally
    /// leaves the non-scrolled cross axis [`OverflowAxis::Visible`] so cross-axis
    /// overhang (shadows, popovers) paints instead of clipping. Flutter's
    /// `Clip.antiAlias` collapses to `Visible` here — Bevy has no anti-aliased
    /// clip mode.
    #[must_use]
    pub const fn overflow_with_clip(self, clip: ScrollClipBehavior) -> Overflow {
        match clip {
            ScrollClipBehavior::HardEdge => self.overflow(),
            ScrollClipBehavior::None => match self {
                Self::Vertical => Overflow {
                    x: OverflowAxis::Visible,
                    y: OverflowAxis::Scroll,
                },
                Self::Horizontal => Overflow {
                    x: OverflowAxis::Scroll,
                    y: OverflowAxis::Visible,
                },
                Self::Both => Overflow::scroll(),
            },
        }
    }

    /// Removes movement on axes this scroll view does not scroll.
    #[must_use]
    pub const fn mask(self, delta: Vec2) -> Vec2 {
        Vec2::new(
            if self.allows_horizontal() {
                delta.x
            } else {
                0.0
            },
            if self.allows_vertical() { delta.y } else { 0.0 },
        )
    }
}

/// Clipping behaviour of a scroll view's viewport (Flutter
/// `clipBehavior`, `widgets/scroll_view.dart:129,417-420`; S-28).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum ScrollClipBehavior {
    /// Clip to the viewport on both axes (`Clip.hardEdge`, the
    /// Flutter default).
    #[default]
    HardEdge,
    /// Do not clip the cross axis (`Clip.none`): content overhanging
    /// the cross axis paints outside the viewport. The scroll axis
    /// itself obviously stays a scroll container.
    None,
}

/// Deceleration mode of the bouncing scroll model.
///
/// Mirrors Flutter's `ScrollDecelerationRate`: [`Self::Normal`] is the regular
/// iOS-like feel, while [`Self::Fast`] raises the overscroll friction and is
/// meant for short, snappy scrollables.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum ScrollDecelerationRate {
    /// Regular deceleration (`ScrollDecelerationRate.normal`).
    #[default]
    Normal,
    /// Faster deceleration (`ScrollDecelerationRate.fast`).
    Fast,
}

impl ScrollDecelerationRate {
    /// Overscroll friction multiplier used by
    /// [`ScrollPhysics::friction_factor`].
    #[must_use]
    pub const fn friction_multiplier(self) -> f32 {
        match self {
            Self::Normal => BOUNCING_FRICTION_NORMAL,
            Self::Fast => BOUNCING_FRICTION_FAST,
        }
    }
}

/// Platform scroll physics policy for a [`super::state::ScrollViewState`].
///
/// This is the small, data-driven subset of Flutter's `ScrollPhysics`
/// hierarchy that a `bevy_ui` scroll position can honour:
///
/// * [`Self::Clamping`] is the Android-style default: the offset never leaves
///   `0..=max_offset` and boundary excess is reported as overscroll.
/// * [`Self::Bouncing`] is the iOS-style policy: boundary excess is permitted
///   by the physics (zero overscroll) and user deltas past the edge are
///   rubber-banded by [`Self::apply_physics_to_user_offset`].
/// * [`Self::NeverScrollable`] rejects all user input while programmatic
///   [`super::state::ScrollViewState::jump_to`] and
///   [`super::state::ScrollViewState::animate_to`] keep working
///   (`NeverScrollableScrollPhysics`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum ScrollPhysics {
    /// Hard-clamped scrolling (`ClampingScrollPhysics`).
    #[default]
    Clamping,
    /// Rubber-banded overscroll (`BouncingScrollPhysics`).
    Bouncing,
    /// User scrolling disabled (`NeverScrollableScrollPhysics`).
    NeverScrollable,
}

impl ScrollPhysics {
    /// Drag-start distance-motion threshold in logical pixels, or `None`
    /// when no threshold is enforced
    /// (`ScrollPhysics.dragStartDistanceMotionThreshold`,
    /// `widgets/scroll_physics.dart:511`).
    ///
    /// Only [`Self::Bouncing`] sets one (`3.5 px`,
    /// `widgets/scroll_physics.dart:929`; SCROLL-03). A
    /// [`super::policy::ScrollPhysicsPolicy`] override replaces this
    /// default when set.
    #[must_use]
    pub const fn drag_start_distance_motion_threshold(self) -> Option<f32> {
        match self {
            Self::Bouncing => Some(BOUNCING_DRAG_START_THRESHOLD_PX),
            Self::Clamping | Self::NeverScrollable => None,
        }
    }

    /// Whether the viewport may change its scroll position implicitly in
    /// response to a reveal request (`ScrollPhysics.allowImplicitScrolling`,
    /// `widgets/scroll_physics.dart:520`): only
    /// [`Self::NeverScrollable`] forbids it (`false`,
    /// `widgets/scroll_physics.dart:1113`). A policy override replaces this
    /// default when set.
    #[must_use]
    pub const fn allow_implicit_scrolling(self) -> bool {
        !matches!(self, Self::NeverScrollable)
    }

    /// Whether a selection gesture may scroll the viewport to reveal more
    /// content (`ScrollPhysics.allowSelectionEdgeScrolling`,
    /// `widgets/scroll_physics.dart:533`): the default physics allows it;
    /// a [`super::policy::ScrollPhysicsPolicy`] override can forbid it
    /// (paged physics does, for example).
    #[must_use]
    pub const fn allow_selection_edge_scrolling(self) -> bool {
        true
    }

    /// Whether user input may move the scroll position
    /// (`ScrollPhysics.allowUserScrolling`).
    #[must_use]
    pub const fn allows_user_scrolling(self) -> bool {
        !matches!(self, Self::NeverScrollable)
    }

    /// Whether a user offset should be accepted for the given metrics
    /// (`ScrollPhysics.shouldAcceptUserOffset`).
    ///
    /// The default physics accepts input when the position is not at the
    /// origin or when there is content outside the viewport. Flutter's
    /// `AlwaysScrollableScrollPhysics` is the "ignore content" variant; callers
    /// can pass `always_scrollable: true` for it.
    #[must_use]
    #[allow(
        clippy::float_cmp,
        reason = "const fn: total_cmp is not const-stable, and exact extent equality is the sentinel check"
    )]
    pub const fn should_accept_user_offset(
        self,
        pixels: f32,
        min_scroll_extent: f32,
        max_scroll_extent: f32,
        always_scrollable: bool,
    ) -> bool {
        if !self.allows_user_scrolling() {
            return false;
        }
        always_scrollable || pixels != 0.0 || min_scroll_extent != max_scroll_extent
    }

    /// Amount of `value` that lies outside `min..=max`
    /// (`ScrollPhysics.applyBoundaryConditions`).
    ///
    /// [`Self::Clamping`] returns the excess (negative before the start,
    /// positive past the end), exactly like `ClampingScrollPhysics`.
    /// [`Self::Bouncing`] and [`Self::NeverScrollable`] return `0.0`: the
    /// bouncing physics permits the overscroll, and the never-scrollable one
    /// never receives user movement.
    #[must_use]
    pub const fn apply_boundary_conditions(
        self,
        pixels: f32,
        min_scroll_extent: f32,
        max_scroll_extent: f32,
        value: f32,
    ) -> f32 {
        if !matches!(self, Self::Clamping) {
            return 0.0;
        }
        if value < pixels && pixels <= min_scroll_extent {
            // Underscroll.
            return value - pixels;
        }
        if max_scroll_extent <= pixels && pixels < value {
            // Overscroll.
            return value - pixels;
        }
        if value < min_scroll_extent && min_scroll_extent < pixels {
            // Hit the top edge.
            return value - min_scroll_extent;
        }
        if pixels < max_scroll_extent && max_scroll_extent < value {
            // Hit the bottom edge.
            return value - max_scroll_extent;
        }
        0.0
    }

    /// Overscroll friction for a normalized overscroll fraction
    /// (`BouncingScrollPhysics.frictionFactor`).
    ///
    /// Only [`Self::Bouncing`] applies friction; the other policies return
    /// `1.0`. The curve is quadratic: further dragging past the edge gets
    /// progressively harder.
    #[must_use]
    pub fn friction_factor(
        self,
        overscroll_fraction: f32,
        deceleration_rate: ScrollDecelerationRate,
    ) -> f32 {
        if self != Self::Bouncing || !overscroll_fraction.is_finite() {
            return 1.0;
        }
        let remaining = 1.0 - overscroll_fraction;
        remaining * remaining * deceleration_rate.friction_multiplier()
    }

    /// Converts a raw user offset into the effective offset
    /// (`ScrollPhysics.applyPhysicsToUserOffset`).
    ///
    /// Inside the scroll range every policy returns `offset` unchanged.
    /// Outside it, [`Self::Bouncing`] applies the rubber-band friction from
    /// Flutter's `BouncingScrollPhysics`; clamping and never-scrollable keep
    /// the raw value (the clamping position rejects it afterwards).
    ///
    /// # Sign convention — read before porting Flutter calls directly
    ///
    /// This function's `offset` is a *pixels-space* delta: positive moves
    /// the scroll position towards larger pixel values (towards the end
    /// of the content), and the returned value is added to `pixels` by
    /// the caller.
    ///
    /// Flutter's `applyPhysicsToUserOffset` instead takes a finger-space
    /// delta and the caller *subtracts* the result:
    /// `setPixels(pixels - physics.applyPhysicsToUserOffset(this, delta))`
    /// (`widgets/scroll_position_with_single_context.dart:129-131`), so a
    /// positive Flutter argument moves the position *backwards*.
    ///
    /// The easing test below is therefore mirrored relative to Flutter's
    /// (`offset < 0` past the start / `offset > 0` past the end here vs.
    /// `scroll_physics.dart:846-847` there) and the end-to-end behaviour
    /// is identical.
    ///
    /// This crate's drag path feeds the already-negated pixels delta
    /// (`ScrollViewState::apply_user_offset` documents the convention,
    /// mirroring Flutter negating the drag delta).
    ///
    /// Direct ports must negate their Flutter delta on the way in (or
    /// negate the result); feeding a raw finger delta mixes up easing and
    /// tensioning and swaps the rubber-band fractions.
    #[must_use]
    pub fn apply_physics_to_user_offset(
        self,
        pixels: f32,
        min_scroll_extent: f32,
        max_scroll_extent: f32,
        viewport_dimension: f32,
        offset: f32,
        deceleration_rate: ScrollDecelerationRate,
    ) -> f32 {
        if self != Self::Bouncing
            || !offset.is_finite()
            || offset == 0.0
            || !viewport_dimension.is_finite()
            || viewport_dimension <= 0.0
            || (pixels >= min_scroll_extent && pixels <= max_scroll_extent)
        {
            return offset;
        }

        let overscroll_past_start = (min_scroll_extent - pixels).max(0.0);
        let overscroll_past_end = (pixels - max_scroll_extent).max(0.0);
        let overscroll_past = overscroll_past_start.max(overscroll_past_end);
        let easing = (overscroll_past_start > 0.0 && offset > 0.0)
            || (overscroll_past_end > 0.0 && offset < 0.0);
        let friction_fraction = if easing {
            // Less resistance while easing the overscroll back in.
            (overscroll_past - offset.abs()) / viewport_dimension
        } else {
            overscroll_past / viewport_dimension
        };
        let friction = self.friction_factor(friction_fraction, deceleration_rate);
        let direction = offset.signum();

        if easing && deceleration_rate == ScrollDecelerationRate::Fast {
            return offset;
        }
        direction * apply_bouncing_friction(overscroll_past, offset.abs(), friction)
    }

    /// Spring used to return an overscrolled position to its edge
    /// (`ScrollPhysics.spring`, `widgets/scroll_physics.dart:434-441,938-945`).
    ///
    /// [`Self::Bouncing`] with [`ScrollDecelerationRate::Fast`] uses the fast
    /// spring (mass `0.3`, stiffness `75`, damping ratio `1.3`); every other
    /// combination uses the default spring (mass `0.5`, stiffness `100`,
    /// damping ratio `1.1`).
    #[must_use]
    pub const fn spring_description(
        self,
        deceleration_rate: ScrollDecelerationRate,
    ) -> ScrollSpringDescription {
        match self {
            Self::Bouncing => ScrollSpringDescription::for_deceleration_rate(deceleration_rate),
            Self::Clamping | Self::NeverScrollable => ScrollSpringDescription::DEFAULT,
        }
    }

    /// Minimum release velocity for a drag fling, in logical pixels per
    /// second (`ScrollPhysics.minFlingVelocity`).
    ///
    /// [`Self::Bouncing`] requires a more deliberate gesture:
    /// `kMinFlingVelocity * 2.0 = 100 px/s`
    /// (`widgets/scroll_physics.dart:905`); every other policy uses
    /// `kMinFlingVelocity = 50 px/s` (`gestures/constants.dart:90`).
    #[must_use]
    pub const fn min_fling_velocity(self) -> f32 {
        match self {
            Self::Bouncing => SCROLL_MIN_FLING_VELOCITY_PX_PER_SEC * 2.0,
            Self::Clamping | Self::NeverScrollable => SCROLL_MIN_FLING_VELOCITY_PX_PER_SEC,
        }
    }

    /// Maximum fling velocity a drag release may seed, in logical pixels per
    /// second (`ScrollPhysics.maxFlingVelocity`).
    ///
    /// Base `kMaxFlingVelocity = 8000 px/s` (`gestures/constants.dart:95`);
    /// [`Self::Bouncing`] with [`ScrollDecelerationRate::Fast`] allows
    /// `kMaxFlingVelocity * 8.0 = 64000 px/s`
    /// (`widgets/scroll_physics.dart:932-935`).
    #[must_use]
    pub const fn max_fling_velocity(self, deceleration_rate: ScrollDecelerationRate) -> f32 {
        match self {
            Self::Bouncing if matches!(deceleration_rate, ScrollDecelerationRate::Fast) => {
                SCROLL_MAX_VELOCITY_PX_PER_SEC * 8.0
            }
            Self::Bouncing | Self::Clamping | Self::NeverScrollable => {
                SCROLL_MAX_VELOCITY_PX_PER_SEC
            }
        }
    }

    /// Velocity carried into a repeated drag fling
    /// (`ScrollPhysics.carriedMomentum`).
    ///
    /// Only [`Self::Bouncing`] carries momentum (the other policies return
    /// `0.0`): `sign(v) * min(0.000_816 * |v|^1.967, 40000)`
    /// (`widgets/scroll_physics.dart:921-924`).
    ///
    /// The drag-end handler adds this to the release velocity when the fling
    /// continues in the same direction fast enough (see
    /// `ScrollDragController.end`, `widgets/scroll_activity.dart:429-441`).
    #[must_use]
    pub fn carried_momentum(self, existing_velocity: f32) -> f32 {
        if self != Self::Bouncing || !existing_velocity.is_finite() || existing_velocity == 0.0 {
            return 0.0;
        }
        existing_velocity.signum() * (0.000_816 * existing_velocity.abs().powf(1.967)).min(40_000.0)
    }
}
