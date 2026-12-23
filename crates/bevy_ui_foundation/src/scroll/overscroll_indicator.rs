//! Overscroll indicators (Flutter `GlowingOverscrollIndicator` /
//! `StretchingOverscrollIndicator`,
//! `widgets/overscroll_indicator.dart:85-1107`; found-scroll-sliver
//! WP-24-9/SCROLL-02, original WP-14/FEHL-05).
//!
//! Flutter paints an overscroll indication when a scroll activity reports
//! overscroll past an edge (`OverscrollNotification`,
//! `widgets/scroll_notification.dart:301-317`).
//!
//! * Android's glow is an edge light whose opacity/size follow the pull
//!   distance or the impact velocity (`_GlowController.pull`/`absorbImpact`,
//!   `overscroll_indicator.dart:413-479`).
//! * The Material 3 stretch scales the content by a normalized amount
//!   (`_StretchController.pull`, `:1022-1039`, applied through
//!   `StretchEffect`, `widgets/stretch_effect.dart:91-114`).
//!
//! The Bevy painting here stays on existing node paints, no shader and no
//! parallel engine:
//!
//! * **Glow** is an absolutely positioned edge node per edge/axis
//!   ([`ScrollOverscrollGlowEdge`], [`IgnoreScroll`](bevy::ui::IgnoreScroll)
//!   so it pins to the viewport), painted by
//!   [`sync_overscroll_indicators_system`] with a
//!   [`BackgroundColor`](bevy::ui::BackgroundColor) whose alpha is the
//!   Flutter glow opacity.
//!
//!   Its main-axis size is the Flutter glow size fraction of the glow
//!   height. A flat edge band stands in for Flutter's clipped circle
//!   gradient (the Android shader result cannot be reproduced with a solid
//!   node paint) — the amount curve is Flutter's exact one.
//! * **Stretch** scales the content wrapper's
//!   [`UiTransform`](bevy::ui::UiTransform) in the sync pass
//!   (`paint_past_edge_wrapper`), anchored at the pulled edge by a
//!   compensating translation, mirroring `StretchEffect`'s fallback
//!   diagonal transform (`stretch_effect.dart:108-113`).
//!
//! Which paint runs is the per-root [`OverscrollIndicator`] spec (builder
//! [`super::view::ScrollView::overscroll_indicator`], a directly inserted
//! component, or the inherited
//! [`super::behavior::ScrollBehaviorResource::overscroll`] switch).
//!
//! The curves feed from the same `Overscroll` emissions the sync pass
//! already produces — clamping views report their rejected excess, bouncing
//! views their past-edge travel — recorded onto the state in
//! `emit_notifications`, plus the live bouncing excess while a rubber-band
//! is held.
//!
//! The design-system crates pick the mode and color (Material: glow in the
//! scheme secondary, see `bevy_ui_material::material_overscroll_indicator`);
//! `None` (the default) paints nothing, exactly as before.

use super::physics::ScrollAxis;
use super::physics::ScrollPhysics;
use super::state::ScrollViewState;
use crate::motion::UiMotionConfig;
use crate::numeric::{fraction_or, positive_or};
use bevy::color::Alpha;
use bevy::color::Color;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::change_detection::Mut;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::ecs::system::Local;
use bevy::ecs::system::Query;
use bevy::ecs::system::Res;
use bevy::math::BVec2;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::time::Time;
use bevy::ui::BackgroundColor;
use bevy::ui::IgnoreScroll;
use bevy::ui::Node;
use bevy::ui::PositionType;
use bevy::ui::Val;
use bevy::ui::ZIndex;
use std::collections::HashMap;

/// Maximum glow opacity (`_maxOpacity=0.5`,
/// `overscroll_indicator.dart:391`).
pub const OVERSCROLL_GLOW_MAX_OPACITY: f32 = 0.5;

/// Opacity gained per viewport fraction of pull
/// (`_pullOpacityGlowFactor=0.8`, `overscroll_indicator.dart:392`).
pub const OVERSCROLL_GLOW_PULL_FACTOR: f32 = 0.8;

/// Opacity per unit of absorbed impact velocity
/// (`_velocityGlowFactor=0.00006`, `overscroll_indicator.dart:393`).
pub const OVERSCROLL_GLOW_VELOCITY_FACTOR: f32 = 0.00006;

/// Lower clamp for absorbed impact velocities, px/s
/// (`_minVelocity=100.0`, `overscroll_indicator.dart:398`).
pub const OVERSCROLL_GLOW_MIN_VELOCITY_PX_PER_SEC: f32 = 100.0;

/// Upper clamp for absorbed impact velocities, px/s
/// (`_maxVelocity=10000.0`, `overscroll_indicator.dart:399`).
pub const OVERSCROLL_GLOW_MAX_VELOCITY_PX_PER_SEC: f32 = 10_000.0;

/// Glow band height factor for the cross axis
/// (`_widthToHeightFactor=(3/4)(2-sqrt(3)) ≈ 0.20096`,
/// `overscroll_indicator.dart:395`).
pub const OVERSCROLL_GLOW_WIDTH_TO_HEIGHT_FACTOR: f32 = (3.0 / 4.0) * (2.0 - 1.732_050_8);

/// Stretch intensity (`_stretchIntensity=0.016`,
/// `overscroll_indicator.dart:873`).
pub const OVERSCROLL_STRETCH_INTENSITY: f32 = 0.016;

/// Exponential scalar of the stretch pull curve (`e/0.33`,
/// `overscroll_indicator.dart:872`).
pub const OVERSCROLL_STRETCH_EXPONENTIAL_SCALAR: f32 = core::f32::consts::E / 0.33;

/// Default glow color: Flutter's base `ScrollBehavior` glow is white
/// (`_kDefaultGlowColor=Color(0xFFFFFFFF)`,
/// `widgets/scroll_configuration.dart:26`; Material overrides it
/// with the scheme secondary).
pub const DEFAULT_OVERSCROLL_GLOW_COLOR: Color = Color::WHITE;

/// Seconds a pull glow holds before it recedes when no fresh
/// overscroll arrives (Flutter's `_pullHoldTime=167 ms`,
/// `overscroll_indicator.dart:385`).
pub(super) const OVERSCROLL_PULL_HOLD_SECS: f32 = 0.167;

/// Local [`ZIndex`] of the glow edges: above the scroll content,
/// below the scrollbar track (`SCROLLBAR_TRACK_Z_INDEX=1000`).
pub(super) const OVERSCROLL_GLOW_Z_INDEX: i32 = 900;

/// Fully transparent paint for idle glow edges.
const GLOW_TRANSPARENT: Color = Color::srgba(0.0, 0.0, 0.0, 0.0);

/// Glow opacity after one pull step (Flutter `_GlowController.pull`:
/// the tween end grows by `overscroll / extent * 0.8`, capped at
/// `0.5`, `overscroll_indicator.dart:447-451`).
///
/// `current` is the opacity already showing, `overscroll_px` the
/// (absolute) pull distance of this step and `extent_px` the
/// viewport main-axis dimension. A non-positive or non-finite
/// extent keeps `current` (clamped into range).
#[must_use]
pub fn glow_opacity_for_pull(current: f32, overscroll_px: f32, extent_px: f32) -> f32 {
    let current = fraction_or(current, 0.0);
    if !extent_px.is_finite() || extent_px <= 0.0 || !overscroll_px.is_finite() {
        return current;
    }
    (overscroll_px.abs() / extent_px)
        .mul_add(OVERSCROLL_GLOW_PULL_FACTOR, current)
        .min(OVERSCROLL_GLOW_MAX_OPACITY)
}

/// Pull-distance accumulation per step (`_pullDistance +=
/// overscroll / 200.0`, `overscroll_indicator.dart:445-446`).
#[must_use]
pub fn glow_pull_distance_increment(overscroll_px: f32) -> f32 {
    if overscroll_px.is_finite() {
        overscroll_px.abs() / 200.0
    } else {
        0.0
    }
}

/// Glow height in logical pixels for a viewport: Flutter paints the
/// glow circle clipped to `min(main, cross * widthToHeightFactor)`
/// (`overscroll_indicator.dart:452,542`).
#[must_use]
pub fn glow_height_px(viewport_main_px: f32, viewport_cross_px: f32) -> f32 {
    let main = positive_or(viewport_main_px, 0.0);
    let cross = positive_or(viewport_cross_px, 0.0);
    main.min(cross * OVERSCROLL_GLOW_WIDTH_TO_HEIGHT_FACTOR)
}

/// Glow size fraction for an accumulated pull distance:
/// `1 - 1 / (0.7 * sqrt(pullDistance * height))`
/// (`overscroll_indicator.dart:454-457`; the controller keeps the
/// maximum, as Flutter's tween end does).
#[must_use]
pub fn glow_size_for_pull(pull_distance: f32, height_px: f32) -> f32 {
    let scaled = pull_distance * height_px;
    if !scaled.is_finite() || scaled <= 0.0 {
        return 0.0;
    }
    (1.0 - 1.0 / (0.7 * scaled.sqrt())).clamp(0.0, 1.0)
}

/// Clamps an impact velocity into Flutter's absorb range
/// (`clampDouble(velocity, _minVelocity, _maxVelocity)`,
/// `overscroll_indicator.dart:417`).
#[must_use]
pub const fn glow_velocity_clamped(velocity_px_per_sec: f32) -> f32 {
    if velocity_px_per_sec.is_finite() {
        velocity_px_per_sec.abs().clamp(
            OVERSCROLL_GLOW_MIN_VELOCITY_PX_PER_SEC,
            OVERSCROLL_GLOW_MAX_VELOCITY_PX_PER_SEC,
        )
    } else {
        0.0
    }
}

/// Glow opacity of an absorbed impact: the tween end is
/// `clamp(velocity * 0.00006, begin, 0.5)` where `begin` is `0.3`
/// from idle and the current opacity otherwise
/// (`overscroll_indicator.dart:418-423`).
#[must_use]
pub fn glow_opacity_for_velocity(velocity_px_per_sec: f32, begin: f32) -> f32 {
    let begin = fraction_or(begin, 0.0).min(OVERSCROLL_GLOW_MAX_OPACITY);
    (glow_velocity_clamped(velocity_px_per_sec) * OVERSCROLL_GLOW_VELOCITY_FACTOR)
        .clamp(begin, OVERSCROLL_GLOW_MAX_OPACITY)
}

/// Glow size fraction of an absorbed impact:
/// `min(0.025 + 7.5e-7 * velocity^2, 1.0)` over the clamped velocity
/// (`overscroll_indicator.dart:425`).
#[must_use]
pub fn glow_size_for_velocity(velocity_px_per_sec: f32) -> f32 {
    let velocity = glow_velocity_clamped(velocity_px_per_sec);
    (7.5e-7 * velocity).mul_add(velocity, 0.025).min(1.0)
}

/// Stretch strength for a normalized pull distance.
///
/// (`_StretchController.pull`: linear plus exponential intensity,
/// `0.016 * |n| + 0.016 * (1 - exp(-|n| * e/0.33))`, signed and
/// clamped to `[-1, 1]`, `overscroll_indicator.dart:1022-1039`.)
///
/// `normalized_overscroll` is the signed total overscroll divided
/// by the viewport main extent (Flutter clamps that pull distance
/// to `[-1, 1]` before calling `pull`, `:753-755`).
#[must_use]
pub fn stretch_for_pull(normalized_overscroll: f32) -> f32 {
    if !normalized_overscroll.is_finite() {
        return 0.0;
    }
    let clamped = normalized_overscroll.clamp(-1.0, 1.0);
    let magnitude = clamped.abs();
    let linear = OVERSCROLL_STRETCH_INTENSITY * magnitude;
    let exponential = OVERSCROLL_STRETCH_INTENSITY
        * (1.0 - (-magnitude * OVERSCROLL_STRETCH_EXPONENTIAL_SCALAR).exp());
    (linear + exponential)
        .mul_add(clamped.signum(), 0.0)
        .clamp(-1.0, 1.0)
}

/// Main-axis scale of the stretch transform for a stretch strength
/// (`StretchEffect`'s fallback diagonal: the pulled axis scales by
/// `1 + |strength|`, `stretch_effect.dart:101-113`).
#[must_use]
pub fn stretch_scale_for(stretch_strength: f32) -> f32 {
    if stretch_strength.is_finite() {
        1.0 + stretch_strength.abs()
    } else {
        1.0
    }
}

/// Normalized velocity of an absorbed stretch impact
/// (`velocity * (1/3000)` clamped to `[-1.25, 1.25]`,
/// `overscroll_indicator.dart:884,964-968`).
#[must_use]
pub fn stretch_absorb_velocity(velocity_px_per_sec: f32) -> f32 {
    if velocity_px_per_sec.is_finite() {
        (velocity_px_per_sec / 3_000.0).clamp(-1.25, 1.25)
    } else {
        0.0
    }
}

/// Returns the `x` component of `value` when `horizontal`, else `y`.
const fn component(value: Vec2, horizontal: bool) -> f32 {
    if horizontal { value.x } else { value.y }
}

/// Writes `next` into the `x` component of `value` when `horizontal`, else `y`.
const fn set_component(value: &mut Vec2, horizontal: bool, next: f32) {
    if horizontal {
        value.x = next;
    } else {
        value.y = next;
    }
}

/// Which overscroll paint a scroll root runs (Flutter's
/// `ScrollBehavior.buildOverscrollIndicator` choice,
/// `widgets/scroll_configuration.dart:178-195`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OverscrollIndicatorMode {
    /// No indicator (the historical behavior; iOS/macOS/Linux/
    /// Windows in Flutter paint nothing).
    #[default]
    None,
    /// Edge glow (`GlowingOverscrollIndicator`).
    Glow,
    /// Content stretch (`StretchingOverscrollIndicator`).
    Stretch,
}

/// Per-root overscroll indicator spec (the paint half of Flutter's
/// `buildOverscrollIndicator` override).
///
/// Insert it on a scroll root (or use the
/// [`ScrollView`](super::view::ScrollView) builder), and the
/// foundation paints the chosen indicator from the root's
/// overscroll emissions. `color` is the glow color (Flutter's
/// glow ignores the color's own alpha,
/// `overscroll_indicator.dart:135`); stretch ignores it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub struct OverscrollIndicator {
    /// Which paint runs.
    pub mode: OverscrollIndicatorMode,
    /// Glow color (alpha ignored, replaced by the glow opacity).
    pub color: Color,
    /// Whether the leading edge paints (Flutter `showLeading`).
    pub show_leading: bool,
    /// Whether the trailing edge paints (Flutter `showTrailing`).
    pub show_trailing: bool,
}

impl OverscrollIndicator {
    /// A spec with `mode`, the default glow color and both edges on.
    #[must_use]
    pub const fn new(mode: OverscrollIndicatorMode) -> Self {
        Self {
            mode,
            color: DEFAULT_OVERSCROLL_GLOW_COLOR,
            show_leading: true,
            show_trailing: true,
        }
    }

    /// A glow spec in `color` with both edges on.
    #[must_use]
    pub const fn glow(color: Color) -> Self {
        Self {
            mode: OverscrollIndicatorMode::Glow,
            color,
            show_leading: true,
            show_trailing: true,
        }
    }

    /// The glow spec the inherited
    /// [`super::behavior::ScrollBehaviorResource::overscroll`]
    /// switch spawns: Flutter's base-behavior glow (default color,
    /// both edges).
    #[must_use]
    pub const fn glow_default() -> Self {
        Self::new(OverscrollIndicatorMode::Glow)
    }

    /// Sets the glow color (fluent).
    #[must_use]
    pub const fn with_color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    /// Sets whether the leading edge paints (fluent).
    #[must_use]
    pub const fn with_show_leading(mut self, show: bool) -> Self {
        self.show_leading = show;
        self
    }

    /// Sets whether the trailing edge paints (fluent).
    #[must_use]
    pub const fn with_show_trailing(mut self, show: bool) -> Self {
        self.show_trailing = show;
        self
    }
}

/// Marker on one glow edge node.
///
/// Which edge of which scroll axis it paints; the node is an
/// absolutely positioned, scroll-pinned band whose main-axis size
/// and background alpha the indicator sync drives each frame.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrollOverscrollGlowEdge {
    /// Whether this is the leading (start) edge.
    pub leading: bool,
    /// The scroll axis this edge belongs to.
    pub axis: ScrollAxis,
}

/// Per-root animated indicator state (the `_GlowController` /
/// `_StretchController` pair of `overscroll_indicator.dart`,
/// collapsed to one record/degrade state machine over the sync
/// pass's overscroll emissions).
///
/// `glow_opacity`/`glow_size`/`pull_distance` are indexed
/// `[leading, trailing]` with a component per axis; `stretch` and
/// `total_overscroll` are per axis.
///
/// The Flutter controllers animate tweens/springs over wall time; here the
/// values are already the tween *endpoints* (painted directly, since the
/// endpoints are what the curves above pin).
///
/// After the pull hold they recede exponentially (`Flutter` recede phases,
/// `overscroll_indicator.dart:481-516`; the stretch spring return is
/// approximated by the same decay instead of `SpringSimulation`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct OverscrollIndicatorState {
    /// Current glow opacity per edge/axis.
    pub(super) glow_opacity: [Vec2; 2],
    /// Current glow size fraction per edge/axis.
    pub(super) glow_size: [Vec2; 2],
    /// Accumulated pull distance per edge/axis (Flutter
    /// `_pullDistance`).
    pub(super) pull_distance: [Vec2; 2],
    /// Current signed stretch strength per axis.
    pub(super) stretch: Vec2,
    /// Signed overscroll accumulated this activity, per axis (the
    /// stretch pull input).
    pub(super) total_overscroll: Vec2,
    /// Seconds since the last recorded overscroll.
    pub(super) since_input_secs: f32,
    /// Whether the current spec came from the inherited
    /// `overscroll` switch (WP-24-9): the inheritance pass removes
    /// exactly these again when the switch flips off, never a
    /// host-owned spec.
    pub(super) inherited: bool,
}

impl OverscrollIndicatorState {
    /// Whether any paint value is currently non-zero.
    #[must_use]
    pub(super) fn is_active(&self) -> bool {
        self.glow_opacity.iter().any(|edge| *edge != Vec2::ZERO)
            || self.glow_size.iter().any(|edge| *edge != Vec2::ZERO)
            || self.stretch != Vec2::ZERO
    }

    /// Clears every animated value, keeping the `inherited` flag.
    fn reset_animation(&mut self) {
        let inherited = self.inherited;
        *self = Self {
            inherited,
            ..Self::default()
        };
    }

    /// Records one overscroll emission (the `Overscroll` amount and
    /// hit velocity, in logical pixels / px per second) against the
    /// viewport extents: a velocity hit absorbs (Flutter
    /// `absorbImpact`), a zero-velocity hit pulls (Flutter `pull`).
    pub(super) fn record(&mut self, amount: Vec2, velocity: Vec2, viewport: Vec2) {
        for horizontal in [true, false] {
            let amt = component(amount, horizontal);
            let vel = component(velocity, horizontal);
            if amt == 0.0 || !amt.is_finite() {
                continue;
            }
            let main = component(viewport, horizontal);
            let cross = if horizontal { viewport.y } else { viewport.x };
            let leading = amt < 0.0;
            let edge = usize::from(!leading);
            if vel != 0.0 && vel.is_finite() {
                let current = component(self.glow_opacity[edge], horizontal);
                let begin = if current == 0.0 { 0.3 } else { current };
                let opacity = glow_opacity_for_velocity(vel, begin);
                set_component(&mut self.glow_opacity[edge], horizontal, opacity);
                let size =
                    component(self.glow_size[edge], horizontal).max(glow_size_for_velocity(vel));
                set_component(&mut self.glow_size[edge], horizontal, size);
            } else if main > 0.0 && main.is_finite() {
                let current = component(self.glow_opacity[edge], horizontal);
                let opacity = glow_opacity_for_pull(current, amt, main);
                set_component(&mut self.glow_opacity[edge], horizontal, opacity);
                let distance = component(self.pull_distance[edge], horizontal)
                    + glow_pull_distance_increment(amt);
                set_component(&mut self.pull_distance[edge], horizontal, distance);
                let size = component(self.glow_size[edge], horizontal)
                    .max(glow_size_for_pull(distance, glow_height_px(main, cross)));
                set_component(&mut self.glow_size[edge], horizontal, size);
            }
            let total = component(self.total_overscroll, horizontal) + amt;
            set_component(&mut self.total_overscroll, horizontal, total);
            if main > 0.0 && main.is_finite() {
                let mut stretch = stretch_for_pull(total / main);
                if vel != 0.0 && vel.is_finite() {
                    // Absorbed stretch impact: Flutter springs from
                    // the scaled velocity (`overscroll_indicator.dart:
                    // 960-971`); the peak is approximated by the pull
                    // curve at that scaled velocity.
                    let absorbed = stretch_for_pull(stretch_absorb_velocity(vel.abs()));
                    let magnitude = stretch.abs().max(absorbed.abs());
                    stretch = magnitude.mul_add(amt.signum(), 0.0);
                }
                set_component(&mut self.stretch, horizontal, stretch);
            }
            self.since_input_secs = 0.0;
        }
    }

    /// Advances the recede phase by `dt_secs`, refreshing the glow
    /// from a live (bouncing) past-edge `excess` first: while the
    /// content sits past an edge the glow stays up; without fresh
    /// overscroll it recedes after the pull hold. Reduced motion
    /// clears the indicator outright.
    pub(super) fn advance(
        &mut self,
        dt_secs: f32,
        reduced_motion: bool,
        viewport: Vec2,
        excess: Vec2,
    ) {
        if reduced_motion {
            self.reset_animation();
            return;
        }
        let mut refreshed = false;
        for horizontal in [true, false] {
            let past = component(excess, horizontal);
            if past == 0.0 || !past.is_finite() {
                continue;
            }
            let main = component(viewport, horizontal);
            if main <= 0.0 || !main.is_finite() {
                continue;
            }
            let cross = if horizontal { viewport.y } else { viewport.x };
            let edge = usize::from(past > 0.0);
            // Absolute excess, not an incremental step: the refresh
            // is idempotent across held frames (recorded pull steps
            // may legitimately sit above it, hence the max).
            let current = component(self.glow_opacity[edge], horizontal);
            let opacity = current.max(glow_opacity_for_pull(0.0, past, main));
            set_component(&mut self.glow_opacity[edge], horizontal, opacity);
            let distance = component(self.pull_distance[edge], horizontal)
                .max(glow_pull_distance_increment(past));
            set_component(&mut self.pull_distance[edge], horizontal, distance);
            let size = component(self.glow_size[edge], horizontal)
                .max(glow_size_for_pull(distance, glow_height_px(main, cross)));
            set_component(&mut self.glow_size[edge], horizontal, size);
            refreshed = true;
        }
        if refreshed {
            self.since_input_secs = 0.0;
            return;
        }
        let dt = positive_or(dt_secs, 0.0);
        self.since_input_secs += dt;
        if self.since_input_secs <= OVERSCROLL_PULL_HOLD_SECS {
            return;
        }
        let factor = (-dt / 0.18).exp();
        for edge in &mut self.glow_opacity {
            *edge *= factor;
        }
        for edge in &mut self.glow_size {
            *edge *= factor;
        }
        for edge in &mut self.pull_distance {
            *edge *= factor;
        }
        self.stretch *= factor;
        self.total_overscroll *= factor;
        if !self.is_active() || self.max_glow() < 0.002 {
            self.reset_animation();
        }
    }

    /// Largest glow opacity over all edges and axes.
    fn max_glow(&self) -> f32 {
        self.glow_opacity
            .iter()
            .flat_map(|edge| [edge.x, edge.y])
            .fold(0.0_f32, f32::max)
    }
}

impl ScrollViewState {
    /// Current glow opacity per axis on the leading (`true`) or
    /// trailing (`false`) edge (WP-24-9/SCROLL-02): the value the
    /// glow paint writes into its edge node alpha this frame.
    #[must_use]
    pub fn overscroll_glow_opacity(&self, leading: bool) -> Vec2 {
        self.overscroll_indicator.glow_opacity[usize::from(!leading)]
    }

    /// Current signed stretch strength per axis (WP-24-9/SCROLL-02):
    /// negative past the leading edge, positive past the trailing
    /// edge, zero when no stretch indicator is driven.
    #[must_use]
    pub const fn overscroll_stretch(&self) -> Vec2 {
        self.overscroll_indicator.stretch
    }
}

/// The stretch transform the sync paint applies for one root: the
/// wrapper scale (`1 + |stretch|` on the stretched axes) and the
/// anchor point (content coordinate kept fixed, in px) — the
/// pulled edge's content coordinate, clamped into the content.
pub(super) fn stretch_paint_for(state: &ScrollViewState) -> (Vec2, Vec2) {
    let stretch = state.overscroll_indicator.stretch;
    let scale = match state.axis {
        ScrollAxis::Horizontal => Vec2::new(stretch_scale_for(stretch.x), 1.0),
        ScrollAxis::Vertical => Vec2::new(1.0, stretch_scale_for(stretch.y)),
        ScrollAxis::Both => Vec2::new(stretch_scale_for(stretch.x), stretch_scale_for(stretch.y)),
    };
    let content = state.content_extent;
    let anchor_for = |offset: f32, viewport: f32, strength: f32, extent: f32| {
        let point = if strength < 0.0 {
            offset
        } else {
            offset + viewport
        };
        point.clamp(0.0, positive_or(extent, 0.0))
    };
    let anchor = Vec2::new(
        anchor_for(
            state.offset.x,
            state.viewport_extent.x,
            stretch.x,
            content.x,
        ),
        anchor_for(
            state.offset.y,
            state.viewport_extent.y,
            stretch.y,
            content.y,
        ),
    );
    (scale, anchor)
}

/// Spawns one glow edge node under `root` (see
/// [`ScrollOverscrollGlowEdge`]); starts at zero size/alpha, the
/// indicator sync paints it.
pub(super) fn spawn_glow_edge(
    commands: &mut Commands,
    root: Entity,
    axis: ScrollAxis,
    leading: bool,
) {
    let mut node = Node {
        position_type: PositionType::Absolute,
        ..Node::default()
    };
    match (axis, leading) {
        (ScrollAxis::Horizontal, true) => {
            node.left = Val::Px(0.0);
            node.top = Val::Px(0.0);
            node.width = Val::Px(0.0);
            node.height = Val::Percent(100.0);
        }
        (ScrollAxis::Horizontal, false) => {
            node.right = Val::Px(0.0);
            node.top = Val::Px(0.0);
            node.width = Val::Px(0.0);
            node.height = Val::Percent(100.0);
        }
        (_, true) => {
            node.top = Val::Px(0.0);
            node.left = Val::Px(0.0);
            node.width = Val::Percent(100.0);
            node.height = Val::Px(0.0);
        }
        (_, false) => {
            node.bottom = Val::Px(0.0);
            node.left = Val::Px(0.0);
            node.width = Val::Percent(100.0);
            node.height = Val::Px(0.0);
        }
    }
    commands.spawn((
        node,
        ScrollOverscrollGlowEdge { leading, axis },
        BackgroundColor(GLOW_TRANSPARENT),
        IgnoreScroll(BVec2::TRUE),
        Pickable {
            should_block_lower: false,
            is_hoverable: false,
        },
        ZIndex(OVERSCROLL_GLOW_Z_INDEX),
        ChildOf(root),
    ));
}

/// Spawns the glow edge nodes for a spec under `root`: both edges
/// ([`OverscrollIndicator::show_leading`]/
/// [`OverscrollIndicator::show_trailing`] permitting) for the view
/// axis, four edges for a both-axes view.
pub fn spawn_overscroll_glow_edges(
    commands: &mut Commands,
    root: Entity,
    axis: ScrollAxis,
    spec: OverscrollIndicator,
) {
    for edge_axis in spec_edge_axes(axis).into_iter().flatten() {
        spawn_edges_for_axis(commands, root, edge_axis, spec);
    }
}

/// The concrete edge axes a view axis paints (one entry, or two for
/// a both-axes view).
const fn spec_edge_axes(axis: ScrollAxis) -> [Option<ScrollAxis>; 2] {
    match axis {
        ScrollAxis::Both => [Some(ScrollAxis::Vertical), Some(ScrollAxis::Horizontal)],
        single => [Some(single), None],
    }
}

/// Spawns the leading and trailing glow edges of `axis` the spec shows.
fn spawn_edges_for_axis(
    commands: &mut Commands,
    root: Entity,
    axis: ScrollAxis,
    spec: OverscrollIndicator,
) {
    if spec.show_leading {
        spawn_glow_edge(commands, root, axis, true);
    }
    if spec.show_trailing {
        spawn_glow_edge(commands, root, axis, false);
    }
}

/// Installs `spec` on `root` and spawns its paint nodes (glow edges
/// for [`OverscrollIndicatorMode::Glow`]; stretch paints through
/// the content wrapper, so it needs no nodes).
pub fn spawn_overscroll_indicator(
    commands: &mut Commands,
    root: Entity,
    axis: ScrollAxis,
    spec: OverscrollIndicator,
) {
    if spec.mode == OverscrollIndicatorMode::Glow {
        spawn_overscroll_glow_edges(commands, root, axis, spec);
    }
    commands.entity(root).insert(spec);
}

/// One root's resolved glow paint inputs for the sync pass
/// (system-private scratch state; public only because the system
/// signature names it in its `Local`).
#[derive(Debug, Clone, Copy)]
pub struct GlowPaint {
    color: Color,
    show_leading: bool,
    show_trailing: bool,
    viewport: Vec2,
    indicator: OverscrollIndicatorState,
}

impl GlowPaint {
    /// Whether the spec paints `edge`.
    const fn edge_visible(&self, edge: ScrollOverscrollGlowEdge) -> bool {
        if edge.leading {
            self.show_leading
        } else {
            self.show_trailing
        }
    }

    /// Writes `edge`'s glow alpha and main-axis size into its node and background.
    fn paint_edge(
        &self,
        edge: ScrollOverscrollGlowEdge,
        mut node: Mut<'_, Node>,
        mut background: Mut<'_, BackgroundColor>,
    ) {
        let horizontal_edge = edge.axis == ScrollAxis::Horizontal;
        if !self.edge_visible(edge) {
            paint_zero(node, background, horizontal_edge);
            return;
        }
        let values = self.indicator.glow_opacity[usize::from(!edge.leading)];
        let sizes = self.indicator.glow_size[usize::from(!edge.leading)];
        let opacity = component(values, horizontal_edge);
        let (main, cross) = if horizontal_edge {
            (self.viewport.x, self.viewport.y)
        } else {
            (self.viewport.y, self.viewport.x)
        };
        let size_px = component(sizes, horizontal_edge) * glow_height_px(main, cross);
        let color = self.color.with_alpha(opacity);
        background
            .reborrow()
            .map_unchanged(|background| &mut background.0)
            .set_if_neq(color);
        if horizontal_edge {
            node.reborrow()
                .map_unchanged(|node| &mut node.width)
                .set_if_neq(Val::Px(size_px));
        } else {
            node.reborrow()
                .map_unchanged(|node| &mut node.height)
                .set_if_neq(Val::Px(size_px));
        }
    }
}

/// Resets an edge node to zero main-axis size and a transparent background.
fn paint_zero(
    mut node: Mut<'_, Node>,
    mut background: Mut<'_, BackgroundColor>,
    horizontal_edge: bool,
) {
    background
        .reborrow()
        .map_unchanged(|background| &mut background.0)
        .set_if_neq(GLOW_TRANSPARENT);
    if horizontal_edge {
        node.reborrow()
            .map_unchanged(|node| &mut node.width)
            .set_if_neq(Val::Px(0.0));
    } else {
        node.reborrow()
            .map_unchanged(|node| &mut node.height)
            .set_if_neq(Val::Px(0.0));
    }
}

/// Advances every scroll root's indicator state and paints its
/// glow edges (WP-24-9/SCROLL-02).
///
/// Registered after [`super::sync::sync_scroll_views_system`],
/// which records the overscroll emissions this pass consumes;
/// stretch painting rides the sync pass's wrapper paint instead
/// (it shares the wrapper translation).
///
/// Glow edges whose host reconciliation despawned them (windowed
/// lists diff their children) are respawned here when the spec
/// asks for them, so the paint self-heals instead of depending on
/// spawn order. Roots whose spec left [`OverscrollIndicatorMode::Glow`]
/// have their leftover edges despawned.
#[allow(
    clippy::implicit_hasher,
    reason = "the Local HashMap is system-private scratch state, not a caller-facing hasher-generic API"
)]
pub fn sync_overscroll_indicators_system(
    time: Option<Res<Time>>,
    motion: Option<Res<UiMotionConfig>>,
    mut commands: Commands,
    mut views: Query<(Entity, &mut ScrollViewState, Option<&OverscrollIndicator>)>,
    mut edges: Query<(
        Entity,
        &ChildOf,
        &ScrollOverscrollGlowEdge,
        &mut Node,
        &mut BackgroundColor,
    )>,
    mut scratch: Local<(
        HashMap<Entity, GlowPaint>,
        HashMap<Entity, Vec<(bool, ScrollAxis)>>,
    )>,
) {
    let dt_secs = time.as_deref().map_or(0.0, Time::delta_secs);
    let reduced_motion = motion
        .as_deref()
        .is_some_and(|motion| motion.reduced_motion);
    let (paints, present) = &mut *scratch;
    paints.clear();
    present.clear();
    for (_, child_of, edge, _, _) in &edges {
        present
            .entry(child_of.parent())
            .or_default()
            .push((edge.leading, edge.axis));
    }
    for (entity, mut state, spec) in &mut views {
        let axis = state.axis;
        let excess = if state.physics == ScrollPhysics::Bouncing {
            state.overscroll_excess()
        } else {
            Vec2::ZERO
        };
        // Deliberate bypass (ARCH-FND-01 ownership convention on
        // `ScrollViewState`): the indicator advance is a per-frame
        // animation clock owned by this system — `since_input_secs`
        // ticks on every call, so flagging the state here would make
        // `sync_scroll_views_system` (a different system, run before
        // this one) misread the clock as an external write every
        // frame and block auto-measure/adoption. Paint-relevant
        // indicator values are consumed directly below this pass.
        let raw = state.bypass_change_detection();
        raw.overscroll_indicator
            .advance(dt_secs, reduced_motion, raw.viewport_extent, excess);
        let Some(spec) = spec.copied() else {
            continue;
        };
        if spec.mode != OverscrollIndicatorMode::Glow {
            continue;
        }
        paints.insert(
            entity,
            GlowPaint {
                color: spec.color,
                show_leading: spec.show_leading,
                show_trailing: spec.show_trailing,
                viewport: raw.viewport_extent,
                indicator: raw.overscroll_indicator,
            },
        );
        // Self-heal: respawn edges a host reconciliation despawned.
        let have = present.get(&entity);
        for edge_axis in spec_edge_axes(axis).into_iter().flatten() {
            for leading in [true, false] {
                let wanted = if leading {
                    spec.show_leading
                } else {
                    spec.show_trailing
                };
                let exists = have.is_some_and(|edges| edges.contains(&(leading, edge_axis)));
                if wanted && !exists {
                    spawn_glow_edge(&mut commands, entity, edge_axis, leading);
                }
            }
        }
    }
    for (edge_entity, child_of, edge, node, background) in &mut edges {
        match paints.get(&child_of.parent()) {
            Some(paint) => paint.paint_edge(*edge, node, background),
            None if views.contains(child_of.parent()) => {
                // The root no longer asks for glow (spec removed or
                // switched to stretch): the leftover edges go away.
                commands.entity(edge_entity).despawn();
            }
            None => paint_zero(node, background, edge.axis == ScrollAxis::Horizontal),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 1e-4,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn glow_pull_opacity_matches_flutter_curve() {
        // `_GlowController.pull`: end grows by
        // `overscroll / extent * 0.8`, capped at `0.5`
        // (`overscroll_indicator.dart:448-451`).
        close(glow_opacity_for_pull(0.0, 50.0, 200.0), 0.2);
        close(glow_opacity_for_pull(0.2, 50.0, 200.0), 0.4);
        close(glow_opacity_for_pull(0.0, 1_000.0, 200.0), 0.5);
        close(glow_opacity_for_pull(0.3, 50.0, 0.0), 0.3);
        // `_pullDistance += overscroll / 200.0` (`:445-446`).
        close(glow_pull_distance_increment(50.0), 0.25);
    }

    #[test]
    fn glow_size_matches_flutter_curve() {
        // `height = min(extent, cross * (3/4)(2 - sqrt(3)))`
        // (`:452,395`): `min(200, 400 * 0.200962) = 80.385`.
        close(OVERSCROLL_GLOW_WIDTH_TO_HEIGHT_FACTOR, 0.200_962);
        close(glow_height_px(200.0, 400.0), 80.384_8);
        // `1 - 1 / (0.7 * sqrt(pullDistance * height))` (`:454-457`).
        close(glow_size_for_pull(0.25, 80.385), 0.681_327);
        close(glow_size_for_pull(0.5, 80.385), 0.774_664);
        close(glow_size_for_pull(0.0, 80.385), 0.0);
    }

    #[test]
    fn glow_absorb_matches_flutter_velocity_curve() {
        // Velocity clamped to `100..=10000` (`:417`), opacity end
        // `clamp(v * 0.00006, begin, 0.5)` with idle begin `0.3`
        // (`:418-423`), size `min(0.025 + 7.5e-7 v^2, 1)` (`:425`).
        close(glow_opacity_for_velocity(1_000.0, 0.3), 0.3);
        close(glow_opacity_for_velocity(10_000.0, 0.3), 0.5);
        close(glow_opacity_for_velocity(10_000.0, 0.45), 0.5);
        close(glow_size_for_velocity(1_000.0), 0.775);
        close(glow_size_for_velocity(10_000.0), 1.0);
        close(glow_velocity_clamped(50.0), 100.0);
        close(glow_velocity_clamped(50_000.0), 10_000.0);
    }

    #[test]
    fn stretch_pull_matches_flutter_curve() {
        // `_StretchController.pull`: `0.016|n| + 0.016(1 -
        // exp(-|n| * e/0.33))`, signed (`:1031-1038`).
        close(stretch_for_pull(0.0), 0.0);
        close(stretch_for_pull(1.0), 0.031_996);
        close(stretch_for_pull(0.5), 0.023_740);
        close(stretch_for_pull(-0.25), -0.017_959);
        close(stretch_for_pull(4.0), 0.031_996);
        // `StretchEffect` fallback diagonal `1 + |strength|`
        // (`stretch_effect.dart:101-113`).
        close(stretch_scale_for(0.031_996), 1.031_996);
        close(stretch_scale_for(-0.5), 1.5);
        // Absorb velocity scaling `v / 3000` clamped `[-1.25, 1.25]`
        // (`overscroll_indicator.dart:964-968`).
        close(stretch_absorb_velocity(3_000.0), 1.0);
        close(stretch_absorb_velocity(30_000.0), 1.25);
    }

    #[test]
    fn record_pull_drives_glow_and_stretch() {
        let mut state = OverscrollIndicatorState::default();
        state.record(Vec2::new(0.0, -50.0), Vec2::ZERO, Vec2::new(400.0, 200.0));
        // Leading edge: opacity `50/200 * 0.8 = 0.2`, pull distance
        // `50/200 = 0.25`, stretch from normalized `-50/200`.
        close(state.glow_opacity[0].y, 0.2);
        close(state.pull_distance[0].y, 0.25);
        close(state.stretch.y, -0.017_959);
        assert_eq!(state.glow_opacity[1], Vec2::ZERO);
    }

    #[test]
    fn record_velocity_absorbs() {
        let mut state = OverscrollIndicatorState::default();
        state.record(
            Vec2::new(0.0, 10.0),
            Vec2::new(0.0, 1_000.0),
            Vec2::new(400.0, 200.0),
        );
        close(state.glow_opacity[1].y, 0.3);
        close(state.glow_size[1].y, 0.775);
    }

    #[test]
    fn advance_holds_then_recedes_and_reduced_motion_clears() {
        let mut state = OverscrollIndicatorState::default();
        state.record(Vec2::new(0.0, -50.0), Vec2::ZERO, Vec2::new(400.0, 200.0));
        // Inside the 167 ms pull hold nothing recedes.
        state.advance(0.1, false, Vec2::new(400.0, 200.0), Vec2::ZERO);
        close(state.glow_opacity[0].y, 0.2);
        // A held bouncing excess keeps the glow up indefinitely.
        state.advance(2.0, false, Vec2::new(400.0, 200.0), Vec2::new(0.0, -50.0));
        close(state.glow_opacity[0].y, 0.2);
        // Past the hold the recede decays to (snapped) zero.
        state.advance(2.0, false, Vec2::new(400.0, 200.0), Vec2::ZERO);
        assert_eq!(state, OverscrollIndicatorState::default());
        // Reduced motion clears immediately.
        state.record(Vec2::new(0.0, -50.0), Vec2::ZERO, Vec2::new(400.0, 200.0));
        state.advance(0.016, true, Vec2::new(400.0, 200.0), Vec2::new(0.0, -50.0));
        assert_eq!(state, OverscrollIndicatorState::default());
    }
}
