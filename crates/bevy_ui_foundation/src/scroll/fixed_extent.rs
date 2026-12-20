//! Fixed-extent snapping configuration and ballistic step (Flutter
//! `ListWheelScrollView` / `FixedExtentScrollPhysics`).
//!
//! The scroll offset stays a plain pixel offset on
//! [`super::state::ScrollViewState`]/`ScrollPosition`: drags and wheel
//! input write it through the existing foundation paths
//! (`apply_user_offset` for drags/pans, `scroll_by` for wheel notches),
//! and the moment the activity ends this policy picks the settling item
//! — Flutter's `FixedExtentScrollPhysics.createBallisticSimulation`
//! (`widgets/list_wheel_scroll_view.dart:500-573`): project the natural
//! landing with the iOS friction simulation (`FrictionSimulation.final_x`
//! at drag `0.135`), round that landing to the nearest item
//! (`_getItemFromOffset`, `:370-382`), then either spring back to the
//! current item (scenario 4, `:553-561`) or run a friction simulation
//! that lands exactly on the settling item (scenario 5, `:566-571`).
//! Scenarios 1–2 (at/past an edge, or projecting past an edge) defer to
//! the parent ballistics; the sync pass mirrors that by advancing the
//! view's own momentum instead of stopping it (see
//! [`FixedExtentSnap::defers_to_parent_ballistics`]).
//!
//! `total_count: None` is the unbounded case (Flutter's builder
//! delegate without a child count: `rendering/list_wheel_viewport.dart:518-535`
//! reports `-∞/+∞` scroll extents and builds children on demand,
//! including at negative indices). [`FixedExtentSnap::index_offset`]
//! rebases the pixel origin onto any logical index (the logical
//! index at pixel offset `0`), so an unbounded wheel whose logical
//! indices start far from zero — the date picker's medium column,
//! whose first representable day sits millions of rows before the
//! initial date — keeps its spawn offset near `0` instead of at
//! `index * item_extent` (≈140M px, where `f32` spacing reaches
//! half an item). `looping` with a finite count is the
//! wheel extension the Cupertino picker needs: logical indices may run
//! past the ends and are *represented* modulo the count (the current
//! Cupertino wheel's slot-pool mapping), so hosts that paint through a
//! finite spacer normalize with
//! [`FixedExtentSnap::normalized_offset`] and report
//! [`FixedExtentSnap::selected_index`].
//!
//! Alignment note: Flutter's wheel viewport centers the selected item
//! (`_topScrollMarginExtent`, `rendering/list_wheel_viewport.dart:542-553`);
//! this foundation policy works on the raw start-aligned pixel offset
//! like [`super::page_snap::PageSnap`] works on raw page offsets. Center compensation is
//! the paint layer's job (the Cupertino drum in WP-3), which keeps this
//! policy usable for plain fixed-extent lists as well.

use super::constants::SCROLL_MOMENTUM_TOTAL_DT_CAP_SECS;
use super::constants::SCROLL_OFFSET_EPSILON;
use super::physics::ScrollAxis;
use super::physics_primitives::FrictionSimulation;
use super::physics_primitives::Tolerance;
use super::simulations::ScrollSpringDescription;
use super::simulations::ScrollSpringSimulation;
use super::state::ScrollViewState;
use crate::motion::EasingCurve;
use crate::numeric::f32_to_i64;
use crate::numeric::usize_to_f32;
use bevy::ecs::component::Component;
use bevy::math::Vec2;
use bevy::ui::ComputedNode;
use std::cmp::Ordering;

/// iOS friction drag of the parent ballistic simulation a wheel release
/// projects through (Flutter `BouncingScrollSimulation`'s in-range
/// `FrictionSimulation(0.135, ...)`, `widgets/scroll_simulation.dart`;
/// the same constant [`super::simulations::BouncingScrollSimulation`]
/// uses for its friction leg).
const FIXED_EXTENT_FRICTION_DRAG: f32 = 0.135;

/// Converts a signed item index into an `f32` layout quantity.
///
/// Item indices are counts of rows, far below `f32`'s exact-integer
/// range in any representable layout; larger magnitudes lose precision
/// harmlessly (they are unbounded-wheel laps, not pixel geometry).
#[allow(
    clippy::cast_precision_loss,
    reason = "item indices are row counts far below f32's exact-integer range"
)]
const fn index_to_f32(index: i64) -> f32 {
    index as f32
}

/// Representative of `logical` under a count/looping policy: modulo the
/// count when looping, clamped into `0..count` when bounded, the value
/// itself when unbounded, and `None` for an empty (`Some(0)`) count.
/// Shared by [`FixedExtentSnap`] and the virtual-list mapping.
pub(super) fn representative_logical_index(
    logical: i64,
    total_count: Option<usize>,
    looping: bool,
) -> Option<i64> {
    match total_count {
        Some(0) => None,
        Some(count) => {
            let count = i64::try_from(count).unwrap_or(i64::MAX);
            if looping {
                Some(logical.rem_euclid(count))
            } else {
                Some(logical.clamp(0, count - 1))
            }
        }
        None => Some(logical),
    }
}

/// Fixed-extent snapping configuration for a scroll view (Flutter
/// `FixedExtentScrollPhysics` on a `ListWheelScrollView`).
///
/// Attach it with [`super::view::ScrollView::fixed_extent_snap`] or
/// [`super::virtual_list::VirtualListView::fixed_extent_snap`], or insert
/// it directly on a [`ScrollViewState`] root. The moment the scroll
/// activity ends (a fling velocity is reported, or the offset stops
/// changing between frames) the settling item is projected and reached
/// by spring or exact-landing friction — exactly like [`super::page_snap::PageSnap`]
/// steps pages, but on the item-index raster:
/// `offset = index * item_extent_px` is the sole snap lattice, and
/// [`ScrollViewState`] remains the sole offset owner
/// ([`Self::jump_to_item`]/[`Self::animate_to_item`], Flutter's
/// `FixedExtentScrollController.jumpToItem`/`animateToItem`,
/// `widgets/list_wheel_scroll_view.dart:278-303`).
/// [`crate::motion::UiMotionConfig::reduced_motion`] snaps immediately.
///
/// When both a [`super::page_snap::PageSnap`] and a `FixedExtentSnap` sit on one view the
/// fixed-extent policy wins (it is the more specific raster); do not
/// stack the two.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct FixedExtentSnap {
    /// Uniform item extent in logical pixels; non-finite or
    /// non-positive values make every geometry helper inert (`0`/`None`)
    /// and disable stepping, mirroring [`super::page_snap::PageSnap::page_extent_px`].
    pub item_extent_px: f32,
    /// Total item count: `Some(n)` bounds the wheel to items
    /// `0..n` (their centers span `(n - 1) * item_extent_px` of scroll
    /// range, `rendering/list_wheel_viewport.dart:534`), `None` is
    /// unbounded — indices grow without materializing anything
    /// (`Some(0)` is an empty wheel that never selects or snaps).
    pub total_count: Option<usize>,
    /// Whether logical indices wrap modulo [`Self::total_count`]
    /// (only meaningful with a finite count; unbounded indices are
    /// already distinct forever). Looping targets settle on the
    /// representative nearest the current offset so a flight never
    /// spins whole extra laps.
    pub looping: bool,
    /// Logical index sitting at pixel offset `0` (the rebase pivot):
    /// `offset = (logical_index - index_offset) * item_extent_px`.
    /// Defaults to `0` (the historical origin). Hosts whose logical
    /// indices live far from zero (e.g. an epoch-day column) pivot
    /// the pixel origin onto the spawn selection so live offsets
    /// stay small and `f32`-precise; representative/clamp reporting
    /// stays in logical-index space.
    pub index_offset: i64,
    /// Whether ballistic snapping is active.
    pub enabled: bool,
    /// Seconds since the last user movement.
    pub idle_secs: f32,
    /// Last observed scroll offset, used to detect user movement.
    pub last_offset: f32,
    /// Start offset of the running snap animation.
    anim_from: f32,
    /// Target offset of the running snap animation.
    anim_target: Option<f32>,
    /// Elapsed time of the running snap animation.
    anim_elapsed: f32,
    /// Initial velocity the running snap animation started with.
    anim_velocity: f32,
    /// Exact-landing friction flight of scenario 5, when running;
    /// `None` runs the scenario-4 spring instead.
    anim_friction: Option<FrictionSimulation>,
    /// Pending initial item applied once the snap first steps
    /// (Flutter `FixedExtentScrollController.initialItem`).
    pub(super) initial_item: Option<i64>,
}

impl Default for FixedExtentSnap {
    fn default() -> Self {
        Self::new(0.0)
    }
}

impl FixedExtentSnap {
    /// Creates an unbounded snap policy for `item_extent_px` logical
    /// pixels per item (Flutter's infinite builder delegate).
    #[must_use]
    pub const fn new(item_extent_px: f32) -> Self {
        Self {
            item_extent_px,
            total_count: None,
            looping: false,
            index_offset: 0,
            enabled: true,
            idle_secs: 0.0,
            last_offset: 0.0,
            anim_from: 0.0,
            anim_target: None,
            anim_elapsed: 0.0,
            anim_velocity: 0.0,
            anim_friction: None,
            initial_item: None,
        }
    }

    /// Creates a bounded snap policy for `total_count` items.
    #[must_use]
    pub const fn bounded(item_extent_px: f32, total_count: usize) -> Self {
        Self {
            total_count: Some(total_count),
            ..Self::new(item_extent_px)
        }
    }

    /// Overrides the item count (`None` = unbounded).
    #[must_use]
    pub const fn with_total_count(mut self, total_count: Option<usize>) -> Self {
        self.total_count = total_count;
        self
    }

    /// Enables or disables looping representatives.
    #[must_use]
    pub const fn with_looping(mut self, looping: bool) -> Self {
        self.looping = looping;
        self
    }

    /// Sets the logical index at pixel offset `0` (see
    /// [`Self::index_offset`]): offsets, jumps, and animations are
    /// rebased so `index_offset` itself sits at `0.0` px.
    #[must_use]
    pub const fn with_index_offset(mut self, index_offset: i64) -> Self {
        self.index_offset = index_offset;
        self
    }

    /// Enables or disables snapping without removing the component.
    #[must_use]
    pub const fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Sets a pending initial item, applied on the first step
    /// (mirrors `FixedExtentScrollController.initialItem`,
    /// `widgets/list_wheel_scroll_view.dart:234-245`).
    #[must_use]
    pub const fn with_initial_item(mut self, item: i64) -> Self {
        self.initial_item = Some(item);
        self
    }

    /// The usable item extent, or `0.0` when the configured extent is
    /// non-finite or non-positive.
    fn valid_item_extent(&self) -> f32 {
        if self.item_extent_px.is_finite() && self.item_extent_px > 0.0 {
            self.item_extent_px
        } else {
            0.0
        }
    }

    /// Item count as `i64`, or `None` when unbounded.
    fn total_count_i64(&self) -> Option<i64> {
        self.total_count
            .map(|count| i64::try_from(count).unwrap_or(i64::MAX))
    }

    /// Effective pixel range `(min, max)` of the non-looping snap:
    /// for a finite count the first-to-last item offsets
    /// (`offset_for_index(0)`..=`offset_for_index(count - 1)`, so a
    /// rebased pivot shifts both bounds), narrowed above by a finite
    /// host `max_scroll`; for an unbounded policy `-∞` below and the
    /// host max above (`+∞` when the host range is itself unbounded).
    /// A `NaN` host max reads as the count bound (or `+∞` when
    /// unbounded). The bounds are ordered (`min <= max`) unless the
    /// policy is inert/empty, where both read `0.0`.
    fn pixel_range(&self, max_scroll: f32) -> (f32, f32) {
        match self.total_count {
            Some(0) => (0.0, 0.0),
            Some(count) => {
                let min_px = self.offset_for_index(0);
                let bound = self.offset_for_index(i64::try_from(count - 1).unwrap_or(i64::MAX));
                let hi = if max_scroll.is_finite() {
                    bound.min(max_scroll.max(min_px))
                } else {
                    bound
                };
                (min_px, hi.max(min_px))
            }
            None => {
                let hi = if max_scroll.is_finite() {
                    max_scroll
                } else {
                    f32::INFINITY
                };
                (f32::NEG_INFINITY, hi)
            }
        }
    }

    /// Clamps `offset` into the non-looping snap range; looping offsets
    /// pass through (their lap is unwrapped by construction).
    fn clamp_to_range(&self, offset: f32, max_scroll: f32) -> f32 {
        if self.looping {
            return if offset.is_finite() { offset } else { 0.0 };
        }
        if !offset.is_finite() {
            return 0.0;
        }
        let (min_px, max_px) = self.pixel_range(max_scroll);
        offset.clamp(min_px, max_px)
    }

    /// Fractional item index of `offset` (`pixels / itemExtent`): `2.5`
    /// sits exactly between items 2 and 3. `0.0` for an invalid extent
    /// or a non-finite offset.
    #[must_use]
    pub fn fractional_index(&self, offset: f32) -> f32 {
        let extent = self.valid_item_extent();
        if extent > 0.0 && offset.is_finite() {
            offset / extent
        } else {
            0.0
        }
    }

    /// Signed logical item nearest to `offset`, before any clamping or
    /// wrapping: `index_offset + round(offset / extent)`, ties away
    /// from zero in pixel space, exactly Flutter's
    /// `_getItemFromOffset` rounding without its range clip
    /// (`widgets/list_wheel_scroll_view.dart:370-378`; the clip is
    /// [`Self::ballistic_target_index`]'s job). May be negative or past
    /// the last item. The pivot itself for an invalid extent or a
    /// non-finite offset.
    #[must_use]
    pub fn logical_index_for_offset(&self, offset: f32) -> i64 {
        self.index_offset
            .saturating_add(f32_to_i64(self.fractional_index(offset).round()))
    }

    /// Representative of logical `index` for reporting: modulo the
    /// count when looping, clamped into `0..count` when bounded, the
    /// index itself when unbounded, `None` for an empty wheel. Pure
    /// index math — it does not read the extent, so it stays meaningful
    /// even while snapping is disabled.
    #[must_use]
    pub fn representative_index(&self, index: i64) -> Option<i64> {
        representative_logical_index(index, self.total_count, self.looping)
    }

    /// Currently selected representative item for `offset` (Flutter
    /// `itemIndex`, `widgets/list_wheel_scroll_view.dart:408-425`):
    /// the logical index of `offset` mapped through
    /// [`Self::representative_index`]. `None` for an invalid extent or
    /// an empty wheel.
    #[must_use]
    pub fn selected_index(&self, offset: f32) -> Option<i64> {
        if self.valid_item_extent() <= 0.0 {
            return None;
        }
        self.representative_index(self.logical_index_for_offset(offset))
    }

    /// Offset of logical `index`
    /// (`(index - index_offset) * itemExtent`, Flutter's
    /// `jumpToItem`/`animateToItem` pixel form,
    /// `widgets/list_wheel_scroll_view.dart:290,301`). Deliberately
    /// unclamped and unwrapped — callers resolve bounded/looping
    /// representatives first ([`Self::representative_index`],
    /// [`Self::nearest_representative_index`]). `0.0` for an invalid
    /// extent.
    #[must_use]
    pub fn offset_for_index(&self, index: i64) -> f32 {
        let extent = self.valid_item_extent();
        if extent > 0.0 {
            index_to_f32(index.saturating_sub(self.index_offset)) * extent
        } else {
            0.0
        }
    }

    /// Equivalent of `value` shifted by whole laps to lie nearest
    /// `near` (looping finite counts only; the identity otherwise).
    /// Ties break away from zero, matching the fractional rounding.
    #[must_use]
    pub fn nearest_representative_index(&self, value: i64, near: i64) -> i64 {
        let Some(count) = self.total_count_i64() else {
            return value;
        };
        if !self.looping || count <= 0 {
            return value;
        }
        let delta = near.saturating_sub(value);
        let half = count / 2;
        let laps = if delta >= 0 {
            (delta + half) / count
        } else {
            -((delta.saturating_neg() + half) / count)
        };
        value.saturating_add(laps.saturating_mul(count))
    }

    /// [`Self::nearest_representative_index`] in pixel space: `target`
    /// shifted by whole laps (`count * extent` each) to lie nearest
    /// `near`. Returns the sanitized target unchanged when looping does
    /// not apply.
    #[must_use]
    pub fn nearest_representative_offset(&self, target: f32, near: f32) -> f32 {
        let sanitized = if target.is_finite() { target } else { 0.0 };
        let extent = self.valid_item_extent();
        let Some(count) = self.total_count_i64() else {
            return sanitized;
        };
        if !self.looping || count <= 0 || extent <= 0.0 || !near.is_finite() {
            return sanitized;
        }
        let lap = index_to_f32(count) * extent;
        if !lap.is_finite() || lap <= 0.0 {
            return sanitized;
        }
        let shifted = ((near - sanitized) / lap).round().mul_add(lap, sanitized);
        if shifted.is_finite() {
            shifted
        } else {
            sanitized
        }
    }

    /// Wraps or clamps `offset` into the canonical finite range:
    /// modulo one lap when looping, clamped to the last item's offset
    /// when bounded, the offset itself when unbounded. Hosts painting
    /// through a finite spacer normalize settled offsets with this so
    /// the lap choice never shows.
    #[must_use]
    pub fn normalized_offset(&self, offset: f32) -> f32 {
        let sanitized = if offset.is_finite() { offset } else { 0.0 };
        let extent = self.valid_item_extent();
        if extent <= 0.0 {
            return sanitized;
        }
        match self.total_count {
            Some(0) => 0.0,
            Some(count) => {
                if self.looping {
                    let lap = usize_to_f32(count) * extent;
                    let min_px = self.offset_for_index(0);
                    if lap.is_finite() && lap > 0.0 {
                        (sanitized - min_px).rem_euclid(lap) + min_px
                    } else {
                        sanitized
                    }
                } else {
                    sanitized.clamp(
                        self.offset_for_index(0),
                        self.offset_for_index(i64::try_from(count - 1).unwrap_or(i64::MAX)),
                    )
                }
            }
            None => sanitized,
        }
    }

    /// Main-axis viewport extent in logical pixels read from a laid-out
    /// node's [`ComputedNode`] (physical `size * inverse_scale_factor`),
    /// the C25 drum-height basis: `150.0` parents measured at DPR 2
    /// report `75.0` logical pixels of drum. `0.0` until layout produced
    /// a usable scale.
    #[must_use]
    pub fn viewport_extent_from_computed(computed: &ComputedNode, axis: ScrollAxis) -> f32 {
        let inverse_scale = computed.inverse_scale_factor;
        if !inverse_scale.is_finite() || inverse_scale <= 0.0 {
            return 0.0;
        }
        let size = computed.size();
        let main = match axis {
            ScrollAxis::Horizontal => size.x,
            _ => size.y,
        };
        let logical = main * inverse_scale;
        if logical.is_nan() || logical < 0.0 {
            0.0
        } else {
            logical
        }
    }

    /// Natural ballistic landing of a release at `offset` moving with
    /// `velocity` (logical px/s): the iOS friction simulation's
    /// `finalX` (`offset - velocity / ln(0.135)`), Flutter's
    /// `testFrictionSimulation.x(infinity)` of scenario 2
    /// (`widgets/list_wheel_scroll_view.dart:517-529`) with the bouncing
    /// parent `ListWheelScrollView` uses on iOS. A non-finite velocity
    /// lands at `offset`.
    #[must_use]
    pub fn projected_offset(&self, offset: f32, velocity: f32) -> f32 {
        let start = if offset.is_finite() { offset } else { 0.0 };
        if !velocity.is_finite() || velocity.total_cmp(&0.0) == Ordering::Equal {
            return start;
        }
        let landing =
            FrictionSimulation::new(FIXED_EXTENT_FRICTION_DRAG, start, velocity).final_x();
        if landing.is_finite() { landing } else { start }
    }

    /// Settling logical item for a release at `offset` with `velocity`
    /// against the host range `max_scroll` (logical px; `+∞` when the
    /// host range is unbounded): the friction projection of
    /// [`Self::projected_offset`], clipped into the range and rounded
    /// to its nearest item (`_getItemFromOffset`,
    /// `widgets/list_wheel_scroll_view.dart:533-538`); looping results
    /// are re-based onto the lap nearest `offset` so flights stay
    /// local. `None` for an invalid extent or an empty wheel.
    #[must_use]
    pub fn ballistic_target_index(
        &self,
        offset: f32,
        max_scroll: f32,
        velocity: f32,
    ) -> Option<i64> {
        if self.valid_item_extent() <= 0.0 || self.total_count == Some(0) {
            return None;
        }
        let projected = self.projected_offset(offset, velocity);
        let logical = if self.looping {
            self.logical_index_for_offset(projected)
        } else {
            let (min_px, max_px) = self.pixel_range(max_scroll);
            let clipped = projected.clamp(min_px, max_px);
            self.logical_index_for_offset(clipped)
        };
        if self.looping {
            Some(self.nearest_representative_index(logical, self.logical_index_for_offset(offset)))
        } else {
            Some(logical)
        }
    }

    /// Offset of [`Self::ballistic_target_index`], clamped into the
    /// non-looping range (looping targets stay unwrapped).
    #[must_use]
    pub fn ballistic_target_offset(&self, offset: f32, max_scroll: f32, velocity: f32) -> f32 {
        self.ballistic_target_index(offset, max_scroll, velocity)
            .map_or_else(
                || if offset.is_finite() { offset } else { 0.0 },
                |index| self.clamp_to_range(self.offset_for_index(index), max_scroll),
            )
    }

    /// Whether an activity ending at `offset` moving with `velocity`
    /// must be left to the parent ballistics instead of item snapping
    /// (`FixedExtentScrollPhysics.createBallisticSimulation` scenarios
    /// 1–2, `widgets/list_wheel_scroll_view.dart:509-529`): at (or past)
    /// an edge moving away from the range, or projecting (scenario 2's
    /// test simulation) past an edge. The sync pass mirrors Flutter by
    /// advancing the view's own momentum and skipping the snap that
    /// frame. Looping and unbounded ranges never defer.
    #[must_use]
    pub fn defers_to_parent_ballistics(&self, offset: f32, max_scroll: f32, velocity: f32) -> bool {
        if !self.enabled || self.looping || !offset.is_finite() || !velocity.is_finite() {
            return false;
        }
        let (min_px, max_px) = self.pixel_range(max_scroll);
        if !max_px.is_finite() || self.valid_item_extent() <= 0.0 {
            return false;
        }
        if (velocity <= 0.0 && offset <= min_px) || (velocity >= 0.0 && offset >= max_px) {
            return true;
        }
        let projected = self.projected_offset(offset, velocity);
        (velocity > 0.0 && projected > max_px) || (velocity < 0.0 && projected < min_px)
    }

    /// Currently selected representative item of a live scroll state
    /// (Flutter `FixedExtentScrollController.selectedItem`).
    #[must_use]
    pub fn selected_item(&self, state: &ScrollViewState) -> Option<i64> {
        self.selected_index(state_main_offset(state))
    }

    /// Jumps `state` to `index` instantly (Flutter
    /// `FixedExtentScrollController.jumpToItem` → `jumpTo`, unclamped
    /// `forcePixels` semantics on the state). Indices resolve to their
    /// canonical representative: clamped into `0..count` when bounded,
    /// modulo the count when looping (so a jump always lands inside
    /// the finite spacer a host paints), the index itself when
    /// unbounded. No-op for an invalid extent. Returns the offset the
    /// state settled at.
    #[must_use]
    pub fn jump_to_item(&self, state: &mut ScrollViewState, index: i64) -> Vec2 {
        if self.valid_item_extent() <= 0.0 {
            return state.offset;
        }
        let resolved = self.representative_index(index).unwrap_or(0);
        state.jump_to(state_offset_with_main(
            state,
            self.offset_for_index(resolved),
        ))
    }

    /// Animates `state` to `index` over `duration_secs` with `curve`
    /// (Flutter `animateToItem`, `widgets/list_wheel_scroll_view.dart:278-292`).
    /// Looping targets re-base onto the lap nearest the current offset
    /// so the flight takes the short way around the wheel; bounded and
    /// unbounded targets resolve like [`Self::jump_to_item`]. Returns
    /// the target offset handed to [`ScrollViewState::animate_to`].
    #[must_use]
    pub fn animate_to_item(
        &self,
        state: &mut ScrollViewState,
        index: i64,
        duration_secs: f32,
        curve: EasingCurve,
    ) -> Vec2 {
        if self.valid_item_extent() <= 0.0 {
            return state.offset;
        }
        let resolved = if self.looping {
            self.nearest_representative_index(
                index,
                self.logical_index_for_offset(state_main_offset(state)),
            )
        } else {
            self.representative_index(index).unwrap_or(0)
        };
        let offset = state_offset_with_main(state, self.offset_for_index(resolved));
        state.animate_to(offset, duration_secs, curve);
        offset
    }

    /// Advances the ballistic snap (velocity unknown, treated as a
    /// stationary release) and returns the offset to apply. Prefer
    /// [`Self::step_with_velocity`] when the ending velocity is known.
    #[must_use]
    pub fn step(
        &mut self,
        dt_secs: f32,
        offset: f32,
        max_scroll: f32,
        reduced_motion: bool,
    ) -> f32 {
        self.step_with_velocity(dt_secs, offset, max_scroll, 0.0, reduced_motion)
    }

    /// Advances the ballistic snap for an activity that ended at
    /// `offset` with main-axis `velocity`, against host range
    /// `max_scroll`, and returns the offset to apply. Mirrors
    /// [`super::page_snap::PageSnap::step_with_velocity`]'s activity-end detection: the
    /// settle starts in the very call that reports the activity end (a
    /// fling beyond tolerance, or the first frame with an unchanged
    /// offset) and is already advanced by `dt_secs`.
    #[must_use]
    pub fn step_with_velocity(
        &mut self,
        dt_secs: f32,
        offset: f32,
        max_scroll: f32,
        velocity: f32,
        reduced_motion: bool,
    ) -> f32 {
        self.step_with_velocity_and_tolerance(
            dt_secs,
            offset,
            max_scroll,
            velocity,
            Tolerance::for_dpr(1.0),
            reduced_motion,
        )
    }

    /// [`Self::step_with_velocity`] against an explicit tolerance (the
    /// sync pass threads the view's DPR tolerance through): the fling
    /// gate and the scenario-5 friction end-velocity both read
    /// `tolerance.velocity` (Flutter `toleranceFor(position)`,
    /// `widgets/list_wheel_scroll_view.dart:545-571`).
    #[must_use]
    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors step_with_velocity's parameter shape plus the tolerance the sync pass threads through"
    )]
    pub fn step_with_velocity_and_tolerance(
        &mut self,
        dt_secs: f32,
        offset: f32,
        max_scroll: f32,
        velocity: f32,
        tolerance: Tolerance,
        reduced_motion: bool,
    ) -> f32 {
        // Integrate up to the shared total cap instead of discarding
        // everything past 0.25 s (S-26); both settle simulations are
        // analytic, so feeding them the full elapsed time lands on the
        // substepped trajectory.
        let dt = if dt_secs.is_finite() && dt_secs > 0.0 {
            dt_secs.min(SCROLL_MOMENTUM_TOTAL_DT_CAP_SECS)
        } else {
            0.0
        };
        if !self.enabled || self.valid_item_extent() <= 0.0 || self.total_count == Some(0) {
            self.clear_animation();
            self.last_offset = offset;
            return offset;
        }
        let (range_min, range_max) = self.pixel_range(max_scroll);
        if !self.looping
            && range_min.is_finite()
            && range_max.is_finite()
            && range_max - range_min <= 0.0
        {
            self.clear_animation();
            self.last_offset = offset;
            return offset;
        }

        // `initialItem`: applied on the first step, like
        // `PageSnap`'s pending initial page.
        if let Some(item) = self.initial_item.take() {
            let logical = self.logical_index_for_offset(offset);
            let resolved = if self.looping {
                self.nearest_representative_index(item, logical)
            } else {
                self.representative_index(item).unwrap_or(0)
            };
            let target = self.clamp_to_range(self.offset_for_index(resolved), max_scroll);
            self.clear_animation();
            self.idle_secs = 0.0;
            self.last_offset = target;
            return target;
        }

        // Scenarios 1–2: leave the edge to the parent ballistics (the
        // sync pass runs the view's momentum for this frame).
        if self.defers_to_parent_ballistics(offset, max_scroll, velocity) {
            self.clear_animation();
            self.idle_secs = 0.0;
            self.last_offset = offset;
            return offset;
        }

        if let Some(next) =
            self.advance_running_animation(dt, offset, max_scroll, tolerance, reduced_motion)
        {
            return next;
        }

        let moved = (offset - self.last_offset).abs() > SCROLL_OFFSET_EPSILON;
        self.last_offset = offset;
        if moved {
            self.idle_secs = 0.0;
        } else {
            self.idle_secs += dt;
        }

        // Activity end: an explicit fling velocity, or the first frame
        // the offset stopped changing. No idle timer either way —
        // Flutter creates its ballistic simulation synchronously.
        let fling_velocity = velocity.is_finite() && velocity.abs() > tolerance.velocity;
        if moved && !fling_velocity {
            return offset;
        }

        let effective_velocity = if fling_velocity { velocity } else { 0.0 };
        let Some(target_index) =
            self.ballistic_target_index(offset, max_scroll, effective_velocity)
        else {
            return offset;
        };
        let target = self.clamp_to_range(self.offset_for_index(target_index), max_scroll);
        if (target - offset).abs() <= SCROLL_OFFSET_EPSILON {
            self.idle_secs = 0.0;
            return offset;
        }
        if reduced_motion {
            self.last_offset = target;
            self.idle_secs = 0.0;
            return target;
        }

        self.begin_settle(
            offset,
            target,
            target_index,
            effective_velocity,
            fling_velocity,
            dt,
            tolerance,
        );

        // Advance within the same call so the offset is already moving
        // in the first frame after the activity ended.
        if let Some(position) = self.anim_position(target, self.anim_elapsed, tolerance) {
            let next = self.clamp_to_range(position, max_scroll);
            self.last_offset = next;
            return next;
        }
        self.clear_animation();
        self.last_offset = target;
        target
    }

    /// Advances a settle left running by an earlier step, returning the
    /// offset to apply; `None` when no settle is running. A jump not
    /// explained by our own animation means the user scrolled again,
    /// which cancels the settle (Flutter's new activity takes over).
    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors step_with_velocity_and_tolerance's parameter shape"
    )]
    fn advance_running_animation(
        &mut self,
        dt: f32,
        offset: f32,
        max_scroll: f32,
        tolerance: Tolerance,
        reduced_motion: bool,
    ) -> Option<f32> {
        if self.anim_target.is_some() && (offset - self.last_offset).abs() > SCROLL_OFFSET_EPSILON {
            self.clear_animation();
            self.idle_secs = 0.0;
        }
        let target = self.anim_target?;
        self.anim_elapsed += dt;
        if !reduced_motion
            && let Some(position) = self.anim_position(target, self.anim_elapsed, tolerance)
        {
            let next = self.clamp_to_range(position, max_scroll);
            self.last_offset = next;
            return Some(next);
        }
        self.clear_animation();
        let settled = self.clamp_to_range(target, max_scroll);
        self.idle_secs = 0.0;
        self.last_offset = settled;
        Some(settled)
    }

    /// Starts the settle animation towards `target` (already advanced
    /// by `dt` in the calling step): scenario 4's spring, or scenario
    /// 5's exact-landing friction flight when a fling carries past the
    /// current item towards the target. A stationary release between
    /// items (no fling to seed Flutter's `through`) takes the spring
    /// like `PageSnap` — documented deviation where Flutter's friction
    /// construction degenerates at velocity 0. A looping target
    /// re-based behind the velocity direction also springs: the
    /// `through` construction degenerates there, while the spring
    /// carries the velocity naturally.
    #[allow(
        clippy::too_many_arguments,
        reason = "the settle start mirrors the step's own parameter shape"
    )]
    fn begin_settle(
        &mut self,
        offset: f32,
        target: f32,
        target_index: i64,
        velocity: f32,
        fling_velocity: bool,
        dt: f32,
        tolerance: Tolerance,
    ) {
        self.anim_from = offset;
        self.anim_target = Some(target);
        self.anim_velocity = velocity;
        self.anim_elapsed = dt;
        self.idle_secs = 0.0;
        let current_index = self.logical_index_for_offset(offset);
        let toward_target =
            (velocity > 0.0 && target > offset) || (velocity < 0.0 && target < offset);
        self.anim_friction = if fling_velocity
            && target_index != current_index
            && toward_target
            && tolerance.velocity.is_finite()
            && tolerance.velocity > 0.0
        {
            Some(
                FrictionSimulation::through(
                    offset,
                    target,
                    velocity,
                    tolerance.velocity * velocity.signum(),
                )
                .with_tolerance(tolerance),
            )
        } else {
            None
        };
    }

    /// Drops any running settle animation.
    const fn clear_animation(&mut self) {
        self.anim_target = None;
        self.anim_friction = None;
        self.anim_elapsed = 0.0;
        self.anim_velocity = 0.0;
    }

    /// Position of the running settle at `elapsed`, or `None` once the
    /// simulation reports done (the caller then settles on `target`).
    fn anim_position(&self, target: f32, elapsed: f32, tolerance: Tolerance) -> Option<f32> {
        if let Some(friction) = self.anim_friction {
            return (!friction.is_done_at(elapsed)).then(|| friction.position_at(elapsed));
        }
        let sim = ScrollSpringSimulation::new(
            ScrollSpringDescription::DEFAULT,
            self.anim_from,
            target,
            self.anim_velocity,
        )
        .with_tolerance(tolerance);
        (!sim.is_done_at(elapsed)).then(|| sim.position_at(elapsed))
    }

    /// Offset the running snap animation is heading to, if any.
    #[must_use]
    pub const fn snapping_target(&self) -> Option<f32> {
        self.anim_target
    }
}

/// Main-axis component of a state's offset for its axis (`Both` reads
/// the dominant axis, like the page-snap sync helper).
fn state_main_offset(state: &ScrollViewState) -> f32 {
    match state.axis {
        ScrollAxis::Horizontal => state.offset.x,
        ScrollAxis::Vertical => state.offset.y,
        ScrollAxis::Both => {
            let max = state.finite_max_offset();
            if max.x > max.y {
                state.offset.x
            } else {
                state.offset.y
            }
        }
    }
}

/// `state`'s offset with its main-axis component replaced by `main`
/// (the cross axis keeps its current value).
fn state_offset_with_main(state: &ScrollViewState, main: f32) -> Vec2 {
    match state.axis {
        ScrollAxis::Horizontal => Vec2::new(main, state.offset.y),
        ScrollAxis::Vertical => Vec2::new(state.offset.x, main),
        ScrollAxis::Both => {
            let max = state.finite_max_offset();
            if max.x > max.y {
                Vec2::new(main, state.offset.y)
            } else {
                Vec2::new(state.offset.x, main)
            }
        }
    }
}
