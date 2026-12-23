//! Carousel item sizing: Flutter `itemExtent` / `flexWeights` resolution.
//!
//! Flutter's `CarouselView` selects its sizing through the constructor:
//! the default constructor takes a required fixed `itemExtent`
//! (`carousel.dart:150`), while `CarouselView.weighted` takes required
//! `flexWeights` (`carousel.dart:216`).
//!
//! The length of `flexWeights` encodes how many items are visible at a
//! time, and each visible item's extent is its weight's share of the
//! viewport extent. The integers must be greater than zero
//! (`carousel.dart:448-457`).
//!
//! Flutter's weighted layout is *dynamic*: item extents morph while
//! scrolling (`consumeMaxWeight`, `shrinkExtent`). At spawn the crate
//! resolves static proportions once (item `i` gets
//! `weight[i % len] / sum(weights)` of the viewport minus the gaps
//! between one visible cycle, repeated per cycle).
//!
//! At runtime [`morphing_extent_at`] applies Flutter's
//! `_buildItemExtent` formulas (`carousel.dart:1074-1120`) per frame
//! from the logical scroll offset (WP-21-2), so visible items
//! grow/shrink as the leading item leaves the viewport.
//!
//! The crate's flex-row positioning stays the WP-7 simplification:
//! only the extents follow Flutter, layout offsets are still the
//! cumulative flex positions shifted by the scroll offset.

use crate::usize_to_f32;

/// Maximum number of retained [`Md3CarouselSizing::FlexWeights`] entries.
///
/// Flutter places no cap on `flexWeights`, but the list length is the
/// number of simultaneously visible items (`carousel.dart:450-453`), so
/// realistic carousels stay far below this bound. Longer lists are
/// truncated to the first entries; the fixed-capacity storage keeps
/// [`super::carousel::Md3CarouselState`] `Copy`.
pub const MAX_CAROUSEL_FLEX_WEIGHTS: usize = 16;

/// How carousel item extents are determined, mirroring Flutter's
/// `CarouselView` constructors.
///
/// The six M3 layout presets ([`super::carousel::Md3CarouselLayout`])
/// stay orthogonal: [`Self::Preset`] keeps their percentage widths,
/// while [`Self::ItemExtent`] and [`Self::FlexWeights`] override the
/// preset sizing (Flutter's `itemExtent`/`flexWeights` constructors).
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub enum Md3CarouselSizing {
    /// M3 layout-preset percentage widths (the default).
    #[default]
    Preset,
    /// Fixed extent per item in dp (Flutter `itemExtent`,
    /// `carousel.dart:150`).
    ///
    /// A non-positive or non-finite value is the unset sentinel and
    /// resolves exactly like [`Self::Preset`], preserving the pre-WP-7
    /// meaning of `item_extent(0.0)`.
    ItemExtent(f32),
    /// Relative weights cycling over the items (Flutter `flexWeights`,
    /// `carousel.dart:216,448-457`). Only the first
    /// [`MAX_CAROUSEL_FLEX_WEIGHTS`] entries are retained.
    FlexWeights {
        /// Retained weights in declaration order; slots beyond `len`
        /// are zero padding.
        weights: [i32; MAX_CAROUSEL_FLEX_WEIGHTS],
        /// Number of valid entries in `weights`
        /// (`0..=MAX_CAROUSEL_FLEX_WEIGHTS`).
        len: usize,
    },
}

impl Md3CarouselSizing {
    /// Creates an [`Self::ItemExtent`] sizing for `dp`.
    #[must_use]
    pub const fn item_extent(dp: f32) -> Self {
        Self::ItemExtent(dp)
    }

    /// Creates a [`Self::FlexWeights`] sizing from `weights`, retaining
    /// at most [`MAX_CAROUSEL_FLEX_WEIGHTS`] entries.
    #[must_use]
    pub const fn flex_weights(weights: &[i32]) -> Self {
        let mut stored = [0; MAX_CAROUSEL_FLEX_WEIGHTS];
        let mut len = 0_usize;
        while len < weights.len() && len < MAX_CAROUSEL_FLEX_WEIGHTS {
            stored[len] = weights[len];
            len += 1;
        }
        Self::FlexWeights {
            weights: stored,
            len,
        }
    }

    /// The fixed extent in dp, or `0.0` unless this is a positive,
    /// finite [`Self::ItemExtent`].
    #[must_use]
    pub const fn fixed_dp(&self) -> f32 {
        match self {
            Self::ItemExtent(dp) => {
                if dp.is_finite() && *dp > 0.0 {
                    *dp
                } else {
                    0.0
                }
            }
            Self::Preset | Self::FlexWeights { .. } => 0.0,
        }
    }

    /// The retained flex weights, or an empty slice unless this is
    /// [`Self::FlexWeights`].
    #[must_use]
    pub fn flex_slice(&self) -> &[i32] {
        match self {
            Self::FlexWeights { weights, len } => &weights[..*len],
            Self::Preset | Self::ItemExtent(_) => &[],
        }
    }

    /// Number of retained flex weights (0 unless [`Self::FlexWeights`]).
    #[must_use]
    pub const fn flex_len(&self) -> usize {
        match self {
            Self::FlexWeights { len, .. } => *len,
            Self::Preset | Self::ItemExtent(_) => 0,
        }
    }

    /// Whether this sizing leaves widths to the M3 layout preset.
    #[must_use]
    pub const fn is_preset(&self) -> bool {
        match self {
            Self::Preset => true,
            Self::ItemExtent(_) | Self::FlexWeights { .. } => false,
        }
    }

    /// Resolved extent of item `index`, or `None` when this sizing
    /// leaves the width to the layout preset.
    ///
    /// [`Self::ItemExtent`] with a non-positive or non-finite extent
    /// also yields `None` (the unset sentinel). An empty
    /// [`Self::FlexWeights`] yields `None` here because equal-splitting
    /// needs the item count; [`resolve_item_extents`] handles it.
    pub(super) const fn extent_at(
        &self,
        index: usize,
        viewport_dp: f32,
        gap_dp: f32,
    ) -> Option<f32> {
        match self {
            Self::Preset => None,
            Self::ItemExtent(_) => {
                let dp = self.fixed_dp();
                if dp > 0.0 { Some(dp) } else { None }
            }
            Self::FlexWeights { weights, len } => {
                if *len == 0 {
                    None
                } else {
                    Some(flex_extent_at(weights, *len, viewport_dp, gap_dp, index))
                }
            }
        }
    }
}

/// Resolves the per-item extents for `item_count` items.
///
/// Returns an empty vector for [`Md3CarouselSizing::Preset`] (and for a
/// non-positive [`Md3CarouselSizing::ItemExtent`] sentinel): callers
/// keep the layout-preset percentage widths in that case. Otherwise the
/// vector holds exactly `item_count` extents in dp:
///
/// - `ItemExtent(dp)`: `dp` for every item.
/// - `FlexWeights`: item `i` receives
///   `weights[i % len] / sum(weights)` of one visible cycle's share of
///   the viewport (`viewport_dp` minus the `len - 1` gaps inside one
///   cycle), so one cycle's extents plus its gaps fill the viewport.
///   Weights cycle when `item_count` exceeds the list length — the
///   static-proportion simplification of Flutter's dynamic weighted
///   layout documented at the top of this module.
///
/// Invalid weights (Flutter asserts every weight is greater than zero,
/// `carousel.dart:456`) fall back to an equal distribution over one
/// cycle instead of panicking; an empty weight list equal-splits the
/// whole item count. Negative viewports and gaps clamp to zero.
#[must_use]
pub fn resolve_item_extents(
    sizing: Md3CarouselSizing,
    viewport_dp: f32,
    gap_dp: f32,
    item_count: usize,
) -> Vec<f32> {
    if item_count == 0 {
        return Vec::new();
    }
    match sizing {
        Md3CarouselSizing::Preset => Vec::new(),
        Md3CarouselSizing::ItemExtent(_) => {
            let dp = sizing.fixed_dp();
            if dp > 0.0 {
                vec![dp; item_count]
            } else {
                Vec::new()
            }
        }
        Md3CarouselSizing::FlexWeights { weights, len } => {
            if len == 0 {
                let gap = gap_dp.max(0.0);
                let viewport = viewport_dp.max(0.0);
                let available = usize_to_f32(item_count - 1)
                    .mul_add(-gap, viewport)
                    .max(0.0);
                let each = available / usize_to_f32(item_count);
                return vec![each; item_count];
            }
            (0..item_count)
                .map(|index| flex_extent_at(&weights, len, viewport_dp, gap_dp, index))
                .collect()
        }
    }
}

/// Static-proportion extent of item `index` for one visible weight
/// cycle (see [`resolve_item_extents`]).
///
/// An empty cycle yields `0.0`; a cycle containing a non-positive
/// weight yields the equal share for every position.
#[allow(
    clippy::cast_precision_loss,
    reason = "weights are validated positive first; only their proportions matter, so float rounding is irrelevant"
)]
pub(super) const fn flex_extent_at(
    weights: &[i32; MAX_CAROUSEL_FLEX_WEIGHTS],
    len: usize,
    viewport_dp: f32,
    gap_dp: f32,
    index: usize,
) -> f32 {
    if len == 0 {
        return 0.0;
    }
    let gap = gap_dp.max(0.0);
    let viewport = viewport_dp.max(0.0);
    let available = usize_to_f32(len - 1).mul_add(-gap, viewport).max(0.0);
    let mut valid = true;
    let mut sum = 0.0_f32;
    let mut i = 0_usize;
    while i < len {
        let weight = weights[i];
        if weight <= 0 {
            valid = false;
        } else {
            sum += weight as f32;
        }
        i += 1;
    }
    if !valid || sum <= 0.0 {
        return available / usize_to_f32(len);
    }
    available * (weights[index % len] as f32) / sum
}

/// Index of the first maximum entry in `weights[..len]`, or `0` for an
/// empty list.
///
/// Mirrors Flutter's `weights.indexOf(weights.max)`
/// (`carousel.dart:595,1722,1999`): the max-weight deduction applied
/// to `initialItem`/`leadingItem` when `consumeMaxWeight` is on.
pub(super) const fn first_max_weight_index(
    weights: &[i32; MAX_CAROUSEL_FLEX_WEIGHTS],
    len: usize,
) -> usize {
    if len == 0 {
        return 0;
    }
    let mut best = 0_usize;
    let mut i = 1_usize;
    while i < len {
        if weights[i] > weights[best] {
            best = i;
        }
        i += 1;
    }
    best
}

/// Whether `weights[..len]` is a usable Flutter weight list: non-empty
/// and every entry positive.
///
/// Flutter asserts this at `carousel.dart:456,699-701`; the crate falls
/// back to static proportions for invalid lists instead of morphing.
pub(super) const fn weights_are_valid(
    weights: &[i32; MAX_CAROUSEL_FLEX_WEIGHTS],
    len: usize,
) -> bool {
    if len == 0 {
        return false;
    }
    let mut i = 0_usize;
    while i < len {
        if weights[i] <= 0 {
            return false;
        }
        i += 1;
    }
    true
}

/// The retained flex weights of `sizing` when they form a valid
/// morphing list, else `None`.
pub(super) const fn valid_flex_weights(sizing: &Md3CarouselSizing) -> Option<(&[i32], usize)> {
    match sizing {
        Md3CarouselSizing::FlexWeights { weights, len } => {
            if weights_are_valid(weights, *len) {
                Some((weights, *len))
            } else {
                None
            }
        }
        Md3CarouselSizing::Preset | Md3CarouselSizing::ItemExtent(_) => None,
    }
}

/// One flex cycle's extent unit in dp: the viewport minus the gaps
/// inside one cycle, shared proportionally by the weights
/// (`extentUnit`, `carousel.dart:1123-1125`).
///
/// Returns `0.0` for non-flex or invalid-weight sizings.
#[allow(
    clippy::cast_precision_loss,
    reason = "weights are validated positive first; only their proportions matter, so float rounding is irrelevant"
)]
pub(super) fn flex_extent_unit(sizing: &Md3CarouselSizing, viewport_dp: f32, gap_dp: f32) -> f32 {
    let Some((weights, len)) = valid_flex_weights(sizing) else {
        return 0.0;
    };
    let gap = gap_dp.max(0.0);
    let viewport = viewport_dp.max(0.0);
    let available = usize_to_f32(len - 1).mul_add(-gap, viewport).max(0.0);
    let mut total = 0.0_f32;
    for weight in weights.iter().take(len) {
        total += *weight as f32;
    }
    if total <= 0.0 { 0.0 } else { available / total }
}

/// Flutter's per-item scroll step for weighted carousels in crate units.
///
/// The step is the first weight's extent (`firstChildExtent`,
/// `carousel.dart:1127`) plus one gap: the crate's pitch includes the
/// gap, so with `gap_dp == 0` this is exactly Flutter's step.
#[must_use]
pub(super) fn flex_first_child_step(
    sizing: &Md3CarouselSizing,
    viewport_dp: f32,
    gap_dp: f32,
) -> f32 {
    let Some((weights, _len)) = valid_flex_weights(sizing) else {
        return 0.0;
    };
    #[allow(
        clippy::cast_precision_loss,
        reason = "weights are validated positive first; only their proportions matter, so float rounding is irrelevant"
    )]
    let first = weights[0] as f32 * flex_extent_unit(sizing, viewport_dp, gap_dp);
    first + gap_dp.max(0.0)
}

/// Raw (pre-deduction) item index for `scroll_offset_dp` at `step`.
///
/// This is Flutter's `floor(pixels / firstChildExtent)` with the
/// precision-tolerance snap to the nearest integer
/// (`carousel.dart:1154-1160,1173-1179`, tolerance widened to f32
/// epsilon scale). Negative scroll offsets clamp to item 0.
#[must_use]
pub(super) fn flex_raw_index_for_scroll(scroll_offset_dp: f32, step_dp: f32) -> usize {
    if step_dp <= 0.0 || !step_dp.is_finite() || !scroll_offset_dp.is_finite() {
        return 0;
    }
    let actual = scroll_offset_dp.max(0.0) / step_dp;
    let rounded = actual.round();
    let raw = if (actual - rounded).abs() < 1e-6 {
        rounded
    } else {
        actual.floor()
    };
    crate::f32_to_usize(raw.max(0.0))
}

/// Leading item for a controller `initialItem` under `sizing`.
///
/// Mirrors Flutter's `_getInitialLeadingItem` (`carousel.dart:592-599`):
/// for flex weights the first maximum-weight slot is deducted
/// (`initialItem - firstMaxWeightIndex`), clamped at 0 (and at the
/// last item). Non-flex sizings lead with the item itself.
///
/// Returns `None` for non-flex sizings so callers keep their own
/// resolution.
#[must_use]
pub(super) fn flex_initial_leading_index(
    sizing: &Md3CarouselSizing,
    initial_item: usize,
    item_count: usize,
) -> Option<usize> {
    let _weights = valid_flex_weights(sizing)?;
    let first_max = match sizing {
        Md3CarouselSizing::FlexWeights { weights, len } => first_max_weight_index(weights, *len),
        Md3CarouselSizing::Preset | Md3CarouselSizing::ItemExtent(_) => 0,
    };
    let leading = initial_item.saturating_sub(first_max);
    Some(if item_count == 0 {
        0
    } else {
        leading.min(item_count - 1)
    })
}

/// Flutter `CarouselController.animateToItem` target leading index for
/// flex weights (`carousel.dart:1999-2007`).
///
/// With `consumeMaxWeight` the target item itself occupies the max slot
/// (leading index = item), without it the max slot is deducted. The
/// result clamps into `0..item_count`. Returns `None` for non-flex
/// sizings.
#[must_use]
pub(super) fn flex_controller_leading_index(
    sizing: &Md3CarouselSizing,
    consume_max_weight: bool,
    index: usize,
    item_count: usize,
) -> Option<usize> {
    let _weights = valid_flex_weights(sizing)?;
    let first_max = match sizing {
        Md3CarouselSizing::FlexWeights { weights, len } => first_max_weight_index(weights, *len),
        Md3CarouselSizing::Preset | Md3CarouselSizing::ItemExtent(_) => 0,
    };
    let leading = if consume_max_weight {
        index
    } else {
        index.saturating_sub(first_max)
    };
    Some(if item_count == 0 {
        0
    } else {
        leading.min(item_count - 1)
    })
}

/// Dynamic weighted extent of item `index` at `scroll_offset_dp`,
/// following Flutter's `_RenderSliverWeightedCarousel._buildItemExtent`
/// (`carousel.dart:1074-1120`) in crate units:
///
/// - the available extent is the viewport minus one cycle of gaps,
///   shared by `extentUnit = available / sum(weights)`;
/// - the scroll step is `firstChildExtent + gap` (Flutter's
///   `firstChildExtent`; the gap is the crate's pitch adaptation);
/// - the first visible item keeps `max(distanceToLeadingEdge,
///   effectiveShrinkExtent)` of its extent
///   (`effectiveShrinkExtent` clamps `shrink_extent_dp` to the minimum
///   child extent, `carousel.dart:1133`);
/// - items inside the weight window morph by
///   `weight * unit + (prevWeight - weight) * unit * progress`, where
///   `progress` is the first item's off-screen fraction — Flutter's
///   `finalIncrease * progress * maxChildExtent` term
///   (`carousel.dart:1098-1099`) simplified by `maxChildExtent =
///   maxWeight * unit`;
/// - items beyond the window take the remaining extent (floored at
///   `effectiveShrinkExtent`), and items before the window keep the
///   minimum child extent.
///
/// With `consume_max_weight` the window's first visible index is
/// deducted by the first maximum-weight index
/// (`carousel.dart:1145-1161`), so virtual leading items before item
/// 0 let the first real items occupy the later (larger) slots.
///
/// Infinite carousels map the logical `index` into the window modulo
/// the item count (Flutter wraps the built item as
/// `index % itemCount`, `carousel.dart:602-605`).
///
/// Returns `None` when `sizing` is not a valid flex-weight list
/// (callers keep the static/fixed extents), and `Some(0.0)` for a
/// zero viewport (Flutter's division guard, `carousel.dart:1076`).
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_wrap,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "weights and item indices are small; conversions into the i64 window math are range-checked by construction (slots are < len <= 16 where cast to usize)"
)]
#[must_use]
pub fn morphing_extent_at(
    sizing: &Md3CarouselSizing,
    consume_max_weight: bool,
    shrink_extent_dp: f32,
    scroll_offset_dp: f32,
    index: usize,
    viewport_dp: f32,
    gap_dp: f32,
    item_count: usize,
    infinite: bool,
) -> Option<f32> {
    let (weights, len) = valid_flex_weights(sizing)?;
    if item_count == 0 || viewport_dp <= 0.0 || !viewport_dp.is_finite() {
        return Some(0.0);
    }
    if !scroll_offset_dp.is_finite() {
        return None;
    }
    let gap = gap_dp.max(0.0);
    let unit = flex_extent_unit(sizing, viewport_dp, gap);
    if unit <= 0.0 {
        return Some(0.0);
    }
    let first_child = weights[0] as f32 * unit;
    let step = first_child + gap;
    let min_child = weights.iter().take(len).min().copied().unwrap_or(0) as f32 * unit;
    let effective_shrink = if shrink_extent_dp.is_finite() {
        shrink_extent_dp.clamp(0.0, min_child)
    } else {
        0.0
    };
    let scroll = scroll_offset_dp.max(0.0);
    let raw = flex_raw_index_for_scroll(scroll, step) as i64;
    let offscreen = (raw as f32).mul_add(-step, scroll).max(0.0);
    let progress = if first_child > 0.0 {
        (offscreen / first_child).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let distance = first_child * (1.0 - progress);
    let first_max = first_max_weight_index(
        match sizing {
            Md3CarouselSizing::FlexWeights { weights, .. } => weights,
            Md3CarouselSizing::Preset | Md3CarouselSizing::ItemExtent(_) => {
                &[0; MAX_CAROUSEL_FLEX_WEIGHTS]
            }
        },
        len,
    ) as i64;
    let first_visible = if consume_max_weight {
        raw - first_max
    } else {
        raw
    };
    let count_i64 = item_count as i64;
    let virtual_index = if infinite {
        let slot = (index as i64 - first_visible).rem_euclid(count_i64.max(1));
        first_visible + slot
    } else {
        index as i64
    };
    let slot = virtual_index - first_visible;
    if slot == 0 {
        return Some(distance.max(effective_shrink));
    }
    if slot < 0 {
        return Some(min_child.max(effective_shrink));
    }
    let slot_extent = |slot: i64| -> f32 {
        let s = slot as usize;
        let current = weights[s] as f32;
        let previous = weights[s - 1] as f32;
        unit * progress.mul_add(previous - current, current)
    };
    if slot < len as i64 {
        return Some(slot_extent(slot));
    }
    // Beyond the weight window: fill the remaining extent
    // (`carousel.dart:1106-1115`), summing the window extents first.
    let total_available = usize_to_f32(len - 1).mul_add(-gap, viewport_dp.max(0.0));
    let mut visible_total = distance;
    let mut k = 1_i64;
    while k < slot {
        let extent = if k < len as i64 {
            slot_extent(k)
        } else {
            (total_available - visible_total).max(effective_shrink)
        };
        visible_total += extent;
        if visible_total >= total_available {
            break;
        }
        k += 1;
    }
    Some((total_available - visible_total).max(effective_shrink))
}

#[allow(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "inline tests assert on the flex morphing results they computed"
)]
#[cfg(test)]
mod tests {
    use super::*;

    fn close(actual: f32, expected: f32) -> bool {
        (actual - expected).abs() <= 1e-3
    }

    fn assert_extents(actual: &[f32], expected: &[f32]) {
        assert_eq!(actual.len(), expected.len(), "extent count");
        for (actual, expected) in actual.iter().zip(expected) {
            assert!(
                close(*actual, *expected),
                "extent {actual} != expected {expected}"
            );
        }
    }

    #[test]
    fn flex_weights_match_flutters_documented_example() {
        // Flutter documents weights [1, 6, 1] over an 800 dp viewport
        // as extents 100 / 600 / 100 (`carousel.dart:171-179`).
        let sizing = Md3CarouselSizing::flex_weights(&[1, 6, 1]);
        let extents = resolve_item_extents(sizing, 800.0, 0.0, 3);
        assert_extents(&extents, &[100.0, 600.0, 100.0]);
    }

    #[test]
    fn flex_cycle_plus_gaps_fills_the_viewport() {
        let sizing = Md3CarouselSizing::flex_weights(&[1, 6, 1]);
        let extents = resolve_item_extents(sizing, 800.0, 8.0, 3);
        // One cycle: 800 - 2 gaps of 8 dp distributed 1:6:1.
        assert_extents(&extents, &[98.0, 588.0, 98.0]);
        let total: f32 = extents.iter().sum::<f32>() + 16.0;
        assert!(close(total, 800.0), "cycle + gaps fills viewport: {total}");
    }

    #[test]
    fn flex_weights_cycle_beyond_one_cycle() {
        let sizing = Md3CarouselSizing::flex_weights(&[1, 3]);
        let extents = resolve_item_extents(sizing, 400.0, 0.0, 3);
        assert_extents(&extents, &[100.0, 300.0, 100.0]);
    }

    #[test]
    fn single_flex_weight_takes_the_full_cycle() {
        let sizing = Md3CarouselSizing::flex_weights(&[5]);
        let extents = resolve_item_extents(sizing, 360.0, 8.0, 1);
        assert_extents(&extents, &[360.0]);
    }

    #[test]
    fn invalid_flex_weights_fall_back_to_equal_shares() {
        // Flutter asserts weights > 0 (`carousel.dart:456`); the crate
        // equal-splits instead of panicking.
        let sizing = Md3CarouselSizing::flex_weights(&[1, 0, 2]);
        let extents = resolve_item_extents(sizing, 300.0, 0.0, 3);
        assert_extents(&extents, &[100.0, 100.0, 100.0]);

        let negative = Md3CarouselSizing::flex_weights(&[-2, 2]);
        let extents = resolve_item_extents(negative, 200.0, 0.0, 2);
        assert_extents(&extents, &[100.0, 100.0]);
    }

    #[test]
    fn empty_flex_weights_equal_split_the_item_count() {
        let sizing = Md3CarouselSizing::flex_weights(&[]);
        assert_eq!(sizing.flex_len(), 0);
        let extents = resolve_item_extents(sizing, 100.0, 10.0, 2);
        assert_extents(&extents, &[45.0, 45.0]);
    }

    #[test]
    fn flex_weights_truncate_to_the_capacity() {
        let sizing = Md3CarouselSizing::flex_weights(&[1; 20]);
        assert_eq!(sizing.flex_len(), MAX_CAROUSEL_FLEX_WEIGHTS);
        assert_eq!(sizing.flex_slice().len(), MAX_CAROUSEL_FLEX_WEIGHTS);
    }

    #[test]
    fn item_extent_wins_regardless_of_viewport() {
        let sizing = Md3CarouselSizing::item_extent(120.0);
        assert_eq!(sizing.fixed_dp(), 120.0);
        assert_extents(
            &resolve_item_extents(sizing, 800.0, 8.0, 3),
            &[120.0, 120.0, 120.0],
        );
        assert_extents(&resolve_item_extents(sizing, 0.0, 0.0, 2), &[120.0, 120.0]);
    }

    #[test]
    fn preset_and_unset_extent_resolve_to_no_override() {
        assert_eq!(
            resolve_item_extents(Md3CarouselSizing::Preset, 800.0, 8.0, 3),
            [] as [f32; 0]
        );
        // item_extent(0.0) historically means "unset" (preset widths).
        let unset = Md3CarouselSizing::item_extent(0.0);
        assert_eq!(unset.fixed_dp(), 0.0);
        assert_eq!(resolve_item_extents(unset, 800.0, 8.0, 3), [] as [f32; 0]);
        assert_eq!(
            resolve_item_extents(Md3CarouselSizing::item_extent(f32::NAN), 800.0, 8.0, 3),
            [] as [f32; 0]
        );
    }

    #[test]
    fn zero_items_resolve_to_no_extents() {
        let sizing = Md3CarouselSizing::flex_weights(&[1, 6, 1]);
        assert_eq!(resolve_item_extents(sizing, 800.0, 8.0, 0), [] as [f32; 0]);
    }

    #[test]
    fn morphing_matches_flutters_documented_scroll_example() {
        // Flutter documents weights [1, 6, 1] over an 800 dp viewport
        // with the first item 30 % off-screen (30 dp of its 100 dp
        // extent): item 1 shrinks to 600 - 0.3 * (600 - 100) = 450 and
        // item 2 grows to 100 + 0.3 * (600 - 100) = 250
        // (`carousel.dart:180-184`). With consumeMaxWeight off the
        // first item is the window's leading item (70 dp remaining)
        // and item 3 enters with the remaining 30 dp.
        let sizing = Md3CarouselSizing::flex_weights(&[1, 6, 1]);
        let at = |index: usize| {
            morphing_extent_at(&sizing, false, 0.0, 30.0, index, 800.0, 0.0, 4, false)
                .expect("flex morphing")
        };
        assert!(close(at(0), 70.0), "leading remainder, got {}", at(0));
        assert!(close(at(1), 450.0), "shrinking hero, got {}", at(1));
        assert!(close(at(2), 250.0), "growing tail, got {}", at(2));
        assert!(
            close(at(3), 30.0),
            "entering item fills the rest, got {}",
            at(3)
        );
    }

    #[test]
    fn morphing_consume_max_weight_places_first_item_in_max_slot() {
        // With consumeMaxWeight (the Flutter weighted default,
        // `carousel.dart:212`) the window starts one max-weight index
        // earlier: at scroll 0 item 0 already occupies the maximum
        // slot (600 of 800 dp for [1, 6, 1]) leaving the virtual
        // leading extent empty, and item 2 has not entered yet
        // (`carousel.dart:191-198`, hero layout). Scrolling 30 dp
        // (30 % of the 100 dp first-child step) morphs item 0 down
        // and item 1 up by the same Flutter lerp.
        let sizing = Md3CarouselSizing::flex_weights(&[1, 6, 1]);
        let extent_at_zero = |index: usize| {
            morphing_extent_at(&sizing, true, 0.0, 0.0, index, 800.0, 0.0, 3, false)
                .expect("flex morphing")
        };
        assert!(
            close(extent_at_zero(0), 600.0),
            "item 0 expanded, got {}",
            extent_at_zero(0)
        );
        assert!(
            close(extent_at_zero(1), 100.0),
            "item 1 small, got {}",
            extent_at_zero(1)
        );
        assert!(
            close(extent_at_zero(2), 0.0),
            "item 2 not entered, got {}",
            extent_at_zero(2)
        );

        let extent_at_thirty = |index: usize| {
            morphing_extent_at(&sizing, true, 0.0, 30.0, index, 800.0, 0.0, 4, false)
                .expect("flex morphing")
        };
        assert!(
            close(extent_at_thirty(0), 450.0),
            "hero shrinks, got {}",
            extent_at_thirty(0)
        );
        assert!(
            close(extent_at_thirty(1), 250.0),
            "next grows, got {}",
            extent_at_thirty(1)
        );
        assert!(
            close(extent_at_thirty(2), 30.0),
            "entering, got {}",
            extent_at_thirty(2)
        );
    }

    #[test]
    fn morphing_floors_at_the_effective_shrink_extent() {
        // effectiveShrinkExtent clamps shrinkExtent to the minimum
        // child extent (`carousel.dart:1133`): weights [1, 6, 1] over
        // 800 dp have a 100 dp minimum, so shrinkExtent 50 floors the
        // leading item at 50 dp once 90 % of it scrolled off, while a
        // shrinkExtent above the minimum clamps down to the minimum.
        let sizing = Md3CarouselSizing::flex_weights(&[1, 6, 1]);
        let leading = morphing_extent_at(&sizing, false, 50.0, 90.0, 0, 800.0, 0.0, 3, false)
            .expect("flex morphing");
        assert!(
            close(leading, 50.0),
            "floored at shrinkExtent, got {leading}"
        );
        let clamped = morphing_extent_at(&sizing, false, 500.0, 90.0, 0, 800.0, 0.0, 3, false)
            .expect("flex morphing");
        assert!(
            close(clamped, 100.0),
            "floored at minChildExtent, got {clamped}"
        );
    }

    #[test]
    fn morphing_wraps_the_window_when_infinite() {
        // Infinite carousels wrap the built item modulo the item
        // count (`carousel.dart:602-605`): at scroll 200 (raw index
        // 2, window starts at item 1 with consume) item 2 holds the
        // max slot and item 0 re-enters in the last slot.
        let sizing = Md3CarouselSizing::flex_weights(&[1, 6, 1]);
        let at = |index: usize| {
            morphing_extent_at(&sizing, true, 0.0, 200.0, index, 800.0, 0.0, 3, true)
                .expect("flex morphing")
        };
        assert!(close(at(1), 100.0), "leading slot, got {}", at(1));
        assert!(close(at(2), 600.0), "max slot, got {}", at(2));
        assert!(close(at(0), 100.0), "wrapped tail slot, got {}", at(0));
    }

    #[test]
    fn morphing_only_applies_to_valid_flex_weights() {
        assert_eq!(
            morphing_extent_at(
                &Md3CarouselSizing::Preset,
                true,
                0.0,
                0.0,
                0,
                800.0,
                0.0,
                3,
                false
            ),
            None
        );
        let invalid = Md3CarouselSizing::flex_weights(&[1, 0, 2]);
        assert_eq!(
            morphing_extent_at(&invalid, true, 0.0, 0.0, 0, 800.0, 0.0, 3, false),
            None,
            "non-positive weights keep the static equal-split fallback"
        );
    }

    #[test]
    fn initial_and_controller_leading_deduct_the_first_max_weight() {
        // Flutter: initialItem 5 with weights [1, 8, 1] leads at
        // item 4 (5 - firstMaxIndex 1) so item 5 lands in the max
        // slot (`carousel.dart:588-599`); animateToItem with
        // consumeMaxWeight targets the item itself as leading and
        // without it deducts the max slot (`carousel.dart:2000`).
        let sizing = Md3CarouselSizing::flex_weights(&[1, 8, 1]);
        assert_eq!(flex_initial_leading_index(&sizing, 5, 10), Some(4));
        assert_eq!(flex_initial_leading_index(&sizing, 0, 10), Some(0));
        assert_eq!(flex_controller_leading_index(&sizing, true, 2, 10), Some(2));
        assert_eq!(
            flex_controller_leading_index(&sizing, false, 2, 10),
            Some(1)
        );
        assert_eq!(
            flex_controller_leading_index(&sizing, false, 0, 10),
            Some(0)
        );
        assert_eq!(
            flex_initial_leading_index(&Md3CarouselSizing::Preset, 5, 10),
            None
        );
    }

    #[test]
    fn raw_index_snaps_exact_multiples_and_truncates_fractions() {
        // Flutter getItemFromPixels truncates the fractional item
        // (`carousel.dart:1757-1774`): 1.99 steps still lead at 1,
        // exact multiples land on their item.
        assert_eq!(flex_raw_index_for_scroll(199.0, 100.0), 1);
        assert_eq!(flex_raw_index_for_scroll(200.0, 100.0), 2);
        assert_eq!(flex_raw_index_for_scroll(0.0, 100.0), 0);
        assert_eq!(flex_raw_index_for_scroll(-50.0, 100.0), 0);
        assert_eq!(flex_raw_index_for_scroll(50.0, 0.0), 0);
    }
}
