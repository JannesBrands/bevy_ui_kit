//! Shared helpers for the fixed-extent virtual list/grid states.
//!
//! The list ([`super::virtual_list`]) and the grid
//! ([`super::virtual_grid`]) differ in geometry (one main axis vs.
//! rows × columns), keep-alive (list only), and their out-of-range
//! sweep (the list collects keys into a `Vec`, the grid extracts
//! without allocating) — those divergences stay explicit at the call
//! sites. Everything both states compute identically lives here:
//! cache-extent resolution, cache-derived overscan, the visible item
//! range, scroll clamping, main-axis accessors, the sync passes'
//! measured/requested offset resolution, extent sanitising, and the
//! system-written row-size ownership the position systems rely on.

use super::constants::CACHE_EXTENT_FALLBACK_PX;
use super::constants::CACHE_EXTENT_VIEWPORT_FRACTION;
use super::constants::DEFAULT_VIRTUAL_ITEM_EXTENT_PX;
use super::drag::index_from_fractional;
use super::physics::ScrollAxis;
use bevy::math::Vec2;
use bevy::ui::ComputedNode;
use bevy::ui::Val;
use std::ops::Range;

/// Main-axis component of `value` for a single-axis list.
pub(super) const fn main_of(axis: ScrollAxis, value: Vec2) -> f32 {
    match axis {
        ScrollAxis::Horizontal => value.x,
        _ => value.y,
    }
}

/// Vec2 carrying only the main-axis component `value` for a list axis.
pub(super) const fn main_vec(axis: ScrollAxis, value: f32) -> Vec2 {
    match axis {
        ScrollAxis::Horizontal => Vec2::new(value, 0.0),
        _ => Vec2::new(0.0, value),
    }
}

/// Sanitises a uniform item extent: non-finite or non-positive values
/// fall back to [`DEFAULT_VIRTUAL_ITEM_EXTENT_PX`].
pub(super) fn sanitized_item_extent_px(item_extent_px: f32) -> f32 {
    if item_extent_px.is_finite() && item_extent_px > 0.0 {
        item_extent_px
    } else {
        DEFAULT_VIRTUAL_ITEM_EXTENT_PX
    }
}

/// Cache extent in logical pixels after resolution: the configured
/// value when finite and non-negative, otherwise `0.8 × viewport`
/// ([`CACHE_EXTENT_VIEWPORT_FRACTION`]), with the `250 px` fallback
/// ([`CACHE_EXTENT_FALLBACK_PX`]) when the viewport extent is `0`.
pub(super) fn resolved_cache_extent_px(
    cache_extent_px: Option<f32>,
    viewport_extent_px: f32,
) -> f32 {
    if let Some(cache) = cache_extent_px
        && cache.is_finite()
        && cache >= 0.0
    {
        return cache;
    }
    if viewport_extent_px.is_finite() && viewport_extent_px > 0.0 {
        CACHE_EXTENT_VIEWPORT_FRACTION * viewport_extent_px
    } else {
        CACHE_EXTENT_FALLBACK_PX
    }
}

/// Items of `item_extent_px` covered by `cache_extent_px`:
/// `ceil(cache / extent)`, `0` for a degenerate extent or cache.
pub(super) fn cache_overscan_items(cache_extent_px: f32, item_extent_px: f32) -> usize {
    if !item_extent_px.is_finite() || item_extent_px <= 0.0 {
        return 0;
    }
    let items = (cache_extent_px / item_extent_px).ceil();
    if items.is_finite() && items > 0.0 {
        index_from_fractional(items)
    } else {
        0
    }
}

/// Range of item indices intersecting the viewport on one extent
/// axis, including `overscan` items per edge. Empty when there are
/// no items, no viewport extent, or a degenerate item extent; the
/// length is bounded by viewport + overscan, never by `total_count`
/// alone.
pub(super) fn visible_range_with_overscan(
    total_count: usize,
    item_extent_px: f32,
    viewport_extent_px: f32,
    scroll_offset_px: f32,
    overscan: usize,
) -> Range<usize> {
    if total_count == 0
        || viewport_extent_px <= 0.0
        || !item_extent_px.is_finite()
        || item_extent_px <= 0.0
    {
        return 0..0;
    }

    let offset = if scroll_offset_px.is_finite() {
        scroll_offset_px.max(0.0)
    } else {
        0.0
    };

    let first = (offset / item_extent_px).floor();
    let first = if first.is_finite() && first > 0.0 {
        index_from_fractional(first)
    } else {
        0
    };
    let start = first.saturating_sub(overscan).min(total_count);

    let last = ((offset + viewport_extent_px) / item_extent_px).ceil();
    let last = if last.is_finite() && last > 0.0 {
        index_from_fractional(last)
    } else {
        0
    };
    let end = last.saturating_add(overscan).min(total_count);

    start..end.max(start)
}

/// Clamps a scroll offset into `0.0..=max_scroll`, unless
/// `allow_overscroll` (bouncing physics) permits an out-of-range
/// offset, in which case only non-finite values sanitise to `0`.
pub(super) const fn clamped_scroll_offset(
    scroll_offset_px: f32,
    max_scroll: f32,
    allow_overscroll: bool,
) -> f32 {
    let offset = if scroll_offset_px.is_finite() {
        scroll_offset_px
    } else {
        0.0
    };
    if allow_overscroll {
        offset
    } else {
        offset.clamp(0.0, max_scroll)
    }
}

/// Measured main-axis viewport extent in logical pixels (`0.0` when
/// the layout scale factor is degenerate).
pub(super) fn measured_viewport_extent_px(computed: &ComputedNode, axis: ScrollAxis) -> f32 {
    let inverse_scale = computed.inverse_scale_factor;
    if inverse_scale.is_finite() && inverse_scale > 0.0 {
        main_of(axis, computed.size()) * inverse_scale
    } else {
        0.0
    }
}

/// Resolves the offset a virtual sync pass should adopt this frame
/// from its candidate sources, in priority order: an explicit state
/// write wins; a bouncing view reads its (possibly past-edge) state
/// offset; a changed scroll position/state mirrors native input;
/// otherwise the state's current offset stands. The caller sanitises
/// non-finite results and clamps per its physics.
pub(super) fn resolve_requested_offset(
    state_changed: bool,
    bouncing: bool,
    scroll_changed: bool,
    state_offset_px: f32,
    scroll_position_offset: Option<f32>,
    scroll_state_offset: Option<f32>,
) -> f32 {
    if state_changed {
        state_offset_px
    } else if bouncing && scroll_state_offset.is_some() {
        scroll_state_offset.unwrap_or(state_offset_px)
    } else if scroll_changed {
        scroll_position_offset
            .or(scroll_state_offset)
            .unwrap_or(state_offset_px)
    } else {
        state_offset_px
    }
}

/// Decides whether a system-owned main/cell size slot must be
/// rewritten to `target_px`, so a later extent change can tell the
/// system's own pixel size from an explicit host size. The caller
/// writes a returned target to the slot and to `written`; `None`
/// means that nothing has to be written:
///
/// - an `Auto` slot always takes the target (and becomes owned);
/// - a pixel slot equal to the recorded `written` value is the
///   system's previous write and is rewritten to the new target;
/// - any other pixel slot is a host choice and stays untouched.
#[allow(
    clippy::float_cmp,
    reason = "slot equality against the recorded system-written pixel is exact by construction"
)]
pub(super) fn system_written_size_target(
    slot: Val,
    written: Option<f32>,
    target_px: f32,
) -> Option<f32> {
    let target = Val::Px(target_px);
    if slot == Val::Auto {
        return Some(target_px);
    }
    if let (Val::Px(current), Some(written_px)) = (slot, written)
        && current == written_px
        && slot != target
    {
        return Some(target_px);
    }
    None
}

#[cfg(test)]
mod property_tests {
    use super::{
        cache_overscan_items, clamped_scroll_offset, resolved_cache_extent_px,
        sanitized_item_extent_px, visible_range_with_overscan,
    };
    use proptest::prelude::*;

    fn any_f32() -> impl Strategy<Value = f32> {
        prop_oneof![
            Just(f32::NAN),
            Just(f32::INFINITY),
            Just(f32::NEG_INFINITY),
            Just(0.0_f32),
            Just(-0.0_f32),
            Just(f32::MIN),
            Just(f32::MAX),
            -1.0e12_f32..1.0e12_f32,
            -1.0_f32..1.0_f32,
        ]
    }

    fn finite_non_negative_f32() -> impl Strategy<Value = f32> {
        prop_oneof![Just(0.0_f32), 0.0_f32..1.0e12_f32,]
    }

    proptest! {
        #[test]
        fn visible_range_with_overscan_is_ordered_and_bounded(
            total_count in any::<usize>(),
            item_extent_px in any_f32(),
            viewport_extent_px in any_f32(),
            scroll_offset_px in any_f32(),
            overscan in any::<usize>(),
        ) {
            let range = visible_range_with_overscan(
                total_count,
                item_extent_px,
                viewport_extent_px,
                scroll_offset_px,
                overscan,
            );
            prop_assert!(range.start <= range.end);
            prop_assert!(range.end <= total_count);
        }

        #[test]
        fn cache_and_extent_sanitizers_are_total(
            cache_extent_px in any_f32(),
            viewport_extent_px in any_f32(),
            item_extent_px in any_f32(),
        ) {
            let sanitized = sanitized_item_extent_px(item_extent_px);
            prop_assert!(sanitized.is_finite());
            prop_assert!(sanitized > 0.0);

            let resolved = resolved_cache_extent_px(Some(cache_extent_px), viewport_extent_px);
            prop_assert!(resolved.is_finite());
            prop_assert!(resolved >= 0.0);

            if !item_extent_px.is_finite() || item_extent_px <= 0.0 {
                prop_assert_eq!(cache_overscan_items(cache_extent_px, item_extent_px), 0);
            }
        }

        #[test]
        fn clamped_scroll_offset_respects_ordered_bounds(
            scroll_offset_px in any_f32(),
            max_scroll in finite_non_negative_f32(),
        ) {
            let clamped = clamped_scroll_offset(scroll_offset_px, max_scroll, false);
            prop_assert!(clamped.is_finite());
            prop_assert!(clamped >= 0.0);
            prop_assert!(clamped <= max_scroll);
        }

        #[test]
        fn bounce_mode_preserves_finite_offsets(
            scroll_offset_px in any_f32(),
            max_scroll in finite_non_negative_f32(),
        ) {
            let result = clamped_scroll_offset(scroll_offset_px, max_scroll, true);
            if scroll_offset_px.is_finite() {
                prop_assert_eq!(result.to_bits(), scroll_offset_px.to_bits());
            } else {
                prop_assert_eq!(result.to_bits(), 0.0_f32.to_bits());
            }
        }
    }
}
