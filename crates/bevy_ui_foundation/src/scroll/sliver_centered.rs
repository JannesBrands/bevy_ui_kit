//! Centered sliver viewport layout: a center sliver with a
//! reverse-growth sequence before it and a forward-growth sequence
//! from it (Flutter `RenderViewport._attemptLayout`,
//! `rendering/viewport.dart:1783-1880`; found-scroll-sliver
//! WP-25-10/SCROLL-01b).
//!
//! Flutter's `CustomScrollView` exposes this as its `center` /
//! `anchor` pair (`widgets/scroll_view.dart:311-369`): the center
//! sliver sits at the anchor fraction of the viewport main extent
//! when the scroll offset (Flutter *pixels*) is zero, slivers
//! before it grow in [`GrowthDirection::Reverse`] from the center
//! outward, and slivers after it grow forward. A viewport whose
//! center is its last sliver with `anchor = 1.0` is the degenerate
//! "sequence from the end edge" case: everything paints in reverse
//! growth up from the trailing edge.
//!
//! The shared scroll state keeps Flutter pixels for centered views
//! (the legal range from `min_scroll_extent_px`/`max_scroll_extent_px`
//! plus the anchor band); the absolute-positioned spacer is still
//! addressed by its window start.
//!
//! This module provides the exact, invertible translation between
//! the two (see [`centered_pixels_offset`] and [`SliverOffsetMapping`])
//! and houses the sync pass's per-frame offset resolution against the
//! legal pixels range (WP-28-1/SCROLL-31; split out of
//! `super::sliver_sync` for the code-size limit).

use super::config::AxisDirection;
use super::notifications::ScrollDirection;
use super::physics::ScrollAxis;
use super::physics::ScrollPhysics;
use super::sliver::GrowthDirection;
use super::sliver::SequencePassOutcome;
use super::sliver::SequencePassParams;
use super::sliver::Sliver;
use super::sliver::SliverViewportLayout;
use super::sliver::cross_axis_direction_for;
use super::sliver::layout_sequence_pass;
use super::sliver::layout_sliver_sequence;
use super::sliver::sane_extent;
use super::sliver::sane_offset;
use super::sliver_measured::refresh_measured_sections;
use super::sliver_sync::SliverViewportState;
use super::sliver_view::SliverSection;
use super::state::ScrollViewState;
use super::virtual_common::main_of;
use super::virtual_common::main_vec;
use super::virtual_common::resolved_cache_extent_px as resolve_cache_extent_px;
use crate::numeric::fraction_or;
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::change_detection::Mut;
use bevy::ecs::system::Query;
use bevy::math::Vec2;
use bevy::ui::ComputedNode;
use bevy::ui::ScrollPosition;

/// Sanitises a viewport anchor fraction into the unit interval.
///
/// Flutter asserts `0.0 <= anchor <= 1.0`
/// (`rendering/viewport.dart:1601`): finite values clamp into the
/// unit interval, non-finite reads as `0.0` (the leading edge).
#[must_use]
pub const fn sane_sliver_anchor(anchor: f32) -> f32 {
    fraction_or(anchor, 0.0)
}

/// Clamps a center index into a sequence of `len` slivers
/// (`len - 1` at most; `0` for an empty sequence).
#[must_use]
pub fn clamp_center_index(center_index: usize, len: usize) -> usize {
    if len == 0 {
        0
    } else {
        center_index.min(len - 1)
    }
}

/// Scroll extents on both sides of `center_index`.
///
/// Returns `(forward_total, reverse_total)` with both magnitudes
/// non-negative (Flutter's `_minScrollExtent` /
/// `_maxScrollExtent` accumulation,
/// `rendering/viewport.dart:1883-1892`: the reverse total is the
/// magnitude Flutter reports negated as the minimum).
#[must_use]
pub fn centered_totals(
    slivers: &[&dyn Sliver],
    center_index: usize,
    cross_axis_extent: f32,
) -> (f32, f32) {
    if slivers.is_empty() {
        return (0.0, 0.0);
    }
    let center = clamp_center_index(center_index, slivers.len());
    let cross = sane_extent(cross_axis_extent);
    let mut reverse_total = 0.0_f32;
    let mut forward_total = 0.0_f32;
    for (index, sliver) in slivers.iter().enumerate() {
        let extent = sane_extent(sliver.scroll_extent(cross));
        if index < center {
            reverse_total += extent;
        } else {
            forward_total += extent;
        }
    }
    (forward_total, reverse_total)
}

/// Legal foundation window-start range for a centered sequence
/// (WP-26-8/SCROLL-31).
///
/// Translated from Flutter's legal pixels range
/// `min(0, min_scroll_extent + anchor * viewport) ..=
/// max(0, max_scroll_extent - (1 - anchor) * viewport)`
/// (`rendering/viewport.dart:1766-1769`) through
/// [`window_start_for_centered_pixels`].
///
/// The minimum is `min(0, reverse_total - anchor * viewport)`:
/// negative exactly when the reverse content is shorter than the
/// anchor band, which is the blank band Flutter paints before
/// the first reverse section at pixels zero (`centerOffset`
/// past the reverse total).
///
/// The maximum is the total extent minus the viewport whenever the
/// forward content can fill the viewport, and
/// `reverse_total - anchor * viewport` otherwise (the single legal
/// window at pixels zero for short sequences).
///
/// Callers painting through `ScrollPosition` clamp the maximum to
/// the paintable `total - viewport` range; the negative minimum
/// paints through the content wrapper instead (the WP-9 past-edge
/// share), which is what makes the blank band paintable without
/// changing the window-start state representation.
#[must_use]
pub fn centered_window_range(
    reverse_total_px: f32,
    forward_total_px: f32,
    anchor: f32,
    viewport_main_axis_extent_px: f32,
) -> (f32, f32) {
    let anchor = sane_sliver_anchor(anchor);
    let viewport = sane_extent(viewport_main_axis_extent_px);
    let reverse_total = sane_extent(reverse_total_px);
    let forward_total = sane_extent(forward_total_px);
    let min_pixels = (anchor.mul_add(viewport, -reverse_total)).min(0.0);
    let max_pixels = (1.0 - anchor).mul_add(-viewport, forward_total).max(0.0);
    let min_window = window_start_for_centered_pixels(min_pixels, reverse_total, anchor, viewport);
    let max_window = window_start_for_centered_pixels(max_pixels, reverse_total, anchor, viewport);
    (min_window, max_window.max(min_window))
}

/// The Flutter pixels offset for a foundation window start
/// (WP-25-10/SCROLL-01b).
///
/// In Flutter, `centerOffset = viewport * anchor - pixels` is the
/// distance from the viewport's leading edge to the zero line
/// between the reverse and forward sequences
/// (`rendering/viewport.dart:1803-1808`).
///
/// The foundation viewport instead addresses content by the window
/// start inside its total spacer,
/// `window_start = reverse_total + pixels - viewport * anchor`, so
/// the translation is exact and invertible (see
/// [`window_start_for_centered_pixels`]). With no reverse content
/// (`reverse_total = 0`) and `anchor = 0` the two offsets are
/// identical, which is the pre-existing forward-only layout.
#[must_use]
pub const fn centered_pixels_offset(
    window_start_px: f32,
    reverse_total_px: f32,
    anchor: f32,
    viewport_main_axis_extent_px: f32,
) -> f32 {
    let anchor = sane_sliver_anchor(anchor);
    anchor.mul_add(viewport_main_axis_extent_px, window_start_px) - reverse_total_px
}

/// Inverse of [`centered_pixels_offset`]: the spacer window start
/// for a Flutter pixels offset.
#[must_use]
pub const fn window_start_for_centered_pixels(
    pixels_offset_px: f32,
    reverse_total_px: f32,
    anchor: f32,
    viewport_main_axis_extent_px: f32,
) -> f32 {
    let anchor = sane_sliver_anchor(anchor);
    anchor.mul_add(
        -viewport_main_axis_extent_px,
        pixels_offset_px + reverse_total_px,
    )
}

/// Lays out a centered sliver sequence.
///
/// Flutter `RenderViewport._attemptLayout`
/// (`rendering/viewport.dart:1783-1880`) with the correction loop
/// of `performLayout` (`:1743-1773`, bounded restarts like
/// [`super::sliver::layout_sliver_sequence`]):
///
/// * `center_index` names the center sliver (clamped into range);
///   slivers before it lay out in [`GrowthDirection::Reverse`]
///   from the center outward, the center and the slivers after it
///   in [`GrowthDirection::Forward`].
/// * `anchor` is the fraction of the viewport main extent at
///   which the center sits when `scroll_offset_px` (Flutter
///   pixels, signed) is zero.
/// * A correction from the reverse pass negates before applying to
///   pixels (`return -result`, `:1852-1854`); a forward correction
///   applies as-is.
///
/// Sections come back in sequence (original) order with both
/// growth directions recorded in their constraints and
/// `spacer_offset_px` addressing each section inside the total
/// spacer; `min_scroll_extent_px` / `max_scroll_extent_px` carry
/// Flutter's out-of-band extents, so the legal pixels range is
/// `min(0, min + anchor * viewport) ..= max(0, max -
/// (1 - anchor) * viewport)` (`:1766-1769`).
#[must_use]
pub fn layout_sliver_sequence_centered(
    slivers: &[&dyn Sliver],
    center_index: usize,
    anchor: f32,
    axis_direction: AxisDirection,
    user_scroll_direction: ScrollDirection,
    scroll_offset_px: f32,
    viewport_main_axis_extent: f32,
    cross_axis_extent: f32,
    cache_extent_px: f32,
) -> SliverViewportLayout {
    let anchor = sane_sliver_anchor(anchor);
    let viewport_main = sane_extent(viewport_main_axis_extent);
    let cache = sane_extent(cache_extent_px);
    let mut corrected = sane_offset(scroll_offset_px);
    let cross_direction = cross_axis_direction_for(axis_direction);
    for _restart in 0..16 {
        match attempt_centered_layout(
            slivers,
            center_index,
            anchor,
            axis_direction,
            cross_direction,
            user_scroll_direction,
            corrected,
            viewport_main,
            cross_axis_extent,
            cache,
        ) {
            CenteredAttempt::Done(layout) => return layout,
            CenteredAttempt::Correction(correction) => {
                let next = sane_offset(corrected + correction);
                if (next - corrected).abs() <= CENTERED_TOLERANCE {
                    break;
                }
                corrected = next;
            }
        }
    }
    // Pathological correction loop (Flutter asserts in this case,
    // `viewport.dart:1775-1798`): report the corrected offset with
    // an empty layout, like the forward sequence's fallback.
    SliverViewportLayout {
        corrected_scroll_offset: corrected,
        ..SliverViewportLayout::default()
    }
}

/// One `_attemptLayout` pass, or the pixels correction it hit.
enum CenteredAttempt {
    /// The pass completed with this layout.
    Done(SliverViewportLayout),
    /// The pass hit this pixels correction and must restart.
    Correction(f32),
}

/// Runs one growth pass over `indices` (in pass order) and merges
/// it into the original-order slots; `Err(correction)` carries the
/// pass's raw correction for the caller to sign.
#[allow(
    clippy::too_many_arguments,
    reason = "pass parameters threaded through one helper"
)]
#[allow(
    clippy::type_complexity,
    reason = "slots state threaded through one helper"
)]
fn run_pass(
    slivers: &[&dyn Sliver],
    indices: &[usize],
    axis_direction: AxisDirection,
    cross_axis_direction: AxisDirection,
    user_scroll_direction: ScrollDirection,
    viewport_main: f32,
    cross: f32,
    params: SequencePassParams,
    sections: &mut [Option<super::sliver::SliverSectionLayout>],
    total_scroll: &mut f32,
    shrink_wrap: &mut f32,
    has_visual_overflow: &mut bool,
) -> Result<(), f32> {
    let pass_slivers: Vec<&dyn Sliver> = indices.iter().map(|&index| slivers[index]).collect();
    match layout_sequence_pass(
        &pass_slivers,
        axis_direction,
        cross_axis_direction,
        user_scroll_direction,
        viewport_main,
        cross,
        params,
    ) {
        SequencePassOutcome::Correction(correction) => Err(correction),
        SequencePassOutcome::Done {
            sections: pass_sections,
            total_scroll_extent_px,
            shrink_wrap_extent_px,
            has_visual_overflow: pass_overflow,
        } => {
            merge_pass(
                pass_sections,
                total_scroll_extent_px,
                shrink_wrap_extent_px,
                pass_overflow,
                indices,
                sections,
                total_scroll,
                shrink_wrap,
                has_visual_overflow,
            );
            Ok(())
        }
    }
}

/// One centered attempt at `corrected` pixels (see
/// [`layout_sliver_sequence_centered`]).
#[allow(
    clippy::too_many_arguments,
    reason = "viewport sequence parameters threaded through one attempt"
)]
fn attempt_centered_layout(
    slivers: &[&dyn Sliver],
    center_index: usize,
    anchor: f32,
    axis_direction: AxisDirection,
    cross_axis_direction: AxisDirection,
    user_scroll_direction: ScrollDirection,
    corrected: f32,
    viewport_main: f32,
    cross_axis_extent: f32,
    cache: f32,
) -> CenteredAttempt {
    let cross = sane_extent(cross_axis_extent);
    if slivers.is_empty() {
        return CenteredAttempt::Done(SliverViewportLayout {
            corrected_scroll_offset: corrected,
            ..SliverViewportLayout::default()
        });
    }
    let center = clamp_center_index(center_index, slivers.len());
    // `centerOffset` is the distance from the leading edge to the
    // zero line (`viewport.dart:1803-1808`).
    let center_offset = anchor.mul_add(viewport_main, -corrected);
    let reverse_remaining_paint = center_offset.clamp(0.0, viewport_main);
    let forward_remaining_paint = (viewport_main - center_offset).clamp(0.0, viewport_main);
    let full_cache = f32::mul_add(2.0, cache, viewport_main);
    let center_cache_offset = center_offset + cache;
    let reverse_remaining_cache = center_cache_offset.clamp(0.0, full_cache);
    let forward_remaining_cache = (full_cache - center_cache_offset).clamp(0.0, full_cache);

    let mut sections: Vec<Option<super::sliver::SliverSectionLayout>> = vec![None; slivers.len()];
    let mut total_scroll = 0.0_f32;
    let mut shrink_wrap = 0.0_f32;
    let mut has_visual_overflow = false;

    // Negative scroll offsets: the slivers before the center, in
    // reverse order (`viewport.dart:1834-1856`).
    if center > 0 {
        let reverse_indices: Vec<usize> = (0..center).rev().collect();
        let params = SequencePassParams {
            growth_direction: GrowthDirection::Reverse,
            scroll_offset_px: (viewport_main.max(center_offset) - viewport_main).max(0.0),
            overlap_px: 0.0,
            layout_offset_px: forward_remaining_paint,
            remaining_paint_extent_px: reverse_remaining_paint,
            remaining_cache_extent_px: reverse_remaining_cache,
            cache_origin_px: (viewport_main - center_offset).clamp(-cache, 0.0),
        };
        if let Err(correction) = run_pass(
            slivers,
            &reverse_indices,
            axis_direction,
            cross_axis_direction,
            user_scroll_direction,
            viewport_main,
            cross,
            params,
            &mut sections,
            &mut total_scroll,
            &mut shrink_wrap,
            &mut has_visual_overflow,
        ) {
            return CenteredAttempt::Correction(-correction);
        }
    }

    // Positive scroll offsets: the center onward, in order
    // (`viewport.dart:1859-1879`).
    let forward_indices: Vec<usize> = (center..slivers.len()).collect();
    let params = SequencePassParams {
        growth_direction: GrowthDirection::Forward,
        scroll_offset_px: (-center_offset).max(0.0),
        overlap_px: if center == 0 {
            (-center_offset).min(0.0)
        } else {
            0.0
        },
        layout_offset_px: if center_offset >= viewport_main {
            center_offset
        } else {
            reverse_remaining_paint
        },
        remaining_paint_extent_px: forward_remaining_paint,
        remaining_cache_extent_px: forward_remaining_cache,
        cache_origin_px: center_offset.clamp(-cache, 0.0),
    };
    if let Err(correction) = run_pass(
        slivers,
        &forward_indices,
        axis_direction,
        cross_axis_direction,
        user_scroll_direction,
        viewport_main,
        cross,
        params,
        &mut sections,
        &mut total_scroll,
        &mut shrink_wrap,
        &mut has_visual_overflow,
    ) {
        return CenteredAttempt::Correction(correction);
    }

    let (ordered, forward_total, reverse_total) = assemble_pass_sections(sections, center);
    CenteredAttempt::Done(SliverViewportLayout {
        sections: ordered,
        total_scroll_extent: total_scroll,
        shrink_wrap_extent: shrink_wrap,
        has_visual_overflow,
        corrected_scroll_offset: corrected,
        min_scroll_extent_px: -reverse_total,
        max_scroll_extent_px: forward_total,
    })
}

/// Assembles the pass slots into original order, stamping spacer
/// offsets and splitting the totals at the center.
fn assemble_pass_sections(
    sections: Vec<Option<super::sliver::SliverSectionLayout>>,
    center: usize,
) -> (Vec<super::sliver::SliverSectionLayout>, f32, f32) {
    let mut spacer_offset = 0.0_f32;
    let mut ordered = Vec::with_capacity(sections.len());
    let mut forward_total = 0.0_f32;
    let mut reverse_total = 0.0_f32;
    for (index, section) in sections.into_iter().enumerate() {
        // Every slot is filled by construction (the two passes
        // partition the sequence); a missing slot would only come
        // from a pass that stopped early, which returns a
        // correction instead.
        let Some(mut section) = section else {
            continue;
        };
        section.spacer_offset_px = spacer_offset;
        spacer_offset += section.geometry.scroll_extent;
        if index < center {
            reverse_total += section.geometry.scroll_extent;
        } else {
            forward_total += section.geometry.scroll_extent;
        }
        ordered.push(section);
    }
    (ordered, forward_total, reverse_total)
}

/// Merges one finished pass into the original-order slots.
#[allow(
    clippy::too_many_arguments,
    reason = "pass merger state threaded through one helper"
)]
fn merge_pass(
    pass_sections: Vec<super::sliver::SliverSectionLayout>,
    total_scroll_extent_px: f32,
    shrink_wrap_extent_px: f32,
    pass_overflow: bool,
    pass_indices: &[usize],
    sections: &mut [Option<super::sliver::SliverSectionLayout>],
    total_scroll: &mut f32,
    shrink_wrap: &mut f32,
    has_visual_overflow: &mut bool,
) {
    *total_scroll += total_scroll_extent_px;
    *shrink_wrap += shrink_wrap_extent_px;
    *has_visual_overflow = *has_visual_overflow || pass_overflow;
    for (section, &index) in pass_sections.into_iter().zip(pass_indices.iter()) {
        if let Some(slot) = sections.get_mut(index) {
            *slot = Some(section);
        }
    }
}

/// Tolerance for the correction-restart convergence check (the
/// f32 adaptation of Flutter's `precisionErrorTolerance`, matching
/// the forward sequence in `super::sliver`).
const CENTERED_TOLERANCE: f32 = 1e-6;

/// Pixel/window mapping of one laid-out sliver sequence
/// (SCROLL-31/WP-28-1).
///
/// The shared scroll state keeps Flutter pixels (the legal range
/// Flutter reports through `applyContentDimensions`), while the
/// absolute-positioned spacer is addressed by its window start:
/// `window = pixels + shift` with
/// `shift = reverse_total - anchor * viewport` for centered views
/// (`shift = 0` for forward-only sequences).
///
/// The painted `ScrollPosition` is the clamped window start,
/// mirrored inside `paint_max` on a reversed axis.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct SliverOffsetMapping {
    /// Window-start shift (`reverse_total - anchor * viewport`; zero
    /// for forward-only sequences).
    pub shift: f32,
    /// Smallest legal Flutter pixels offset
    /// (`min(0, -reverse_total + anchor * viewport)`).
    pub pixels_min: f32,
    /// Largest legal Flutter pixels offset
    /// (`max(0, forward_total - (1 - anchor) * viewport)`).
    pub pixels_max: f32,
    /// Largest paintable spacer window start
    /// (`max(total_scroll_extent - viewport, 0)`).
    pub paint_max: f32,
}

impl SliverOffsetMapping {
    /// Derives the mapping from a laid-out sequence
    /// (`layout.min_scroll_extent_px` / `max_scroll_extent_px` are
    /// Flutter's out-of-band extents, `rendering/viewport.dart:1883-1892`).
    #[must_use]
    pub(super) fn from_layout(
        layout: &SliverViewportLayout,
        center_index: Option<usize>,
        anchor: f32,
        viewport_main: f32,
    ) -> Self {
        let viewport = sane_extent(viewport_main);
        let total = sane_extent(layout.total_scroll_extent);
        let paint_max = sane_extent(total - viewport);
        let reverse_total = sane_extent(-layout.min_scroll_extent_px);
        let forward_total = sane_extent(layout.max_scroll_extent_px);
        let anchor = if center_index.is_some() {
            sane_sliver_anchor(anchor)
        } else {
            0.0
        };
        let shift = if center_index.is_some() {
            anchor.mul_add(-viewport, reverse_total)
        } else {
            0.0
        };
        let pixels_min = (-shift).min(0.0);
        let pixels_max = (1.0 - anchor).mul_add(-viewport, forward_total).max(0.0);
        Self {
            shift,
            pixels_min,
            pixels_max,
            paint_max,
        }
    }

    /// Spacer window start for a pixels-space offset.
    #[must_use]
    pub(super) fn window_for_pixels(self, pixels: f32) -> f32 {
        pixels + self.shift
    }

    /// Pixels-space offset for a spacer window start.
    #[must_use]
    pub(super) fn pixels_for_window(self, window: f32) -> f32 {
        window - self.shift
    }

    /// Paint-clamped spacer window start for a pixels-space offset.
    #[must_use]
    pub(super) fn paint_clamped_window(self, pixels: f32) -> f32 {
        (pixels + self.shift).clamp(0.0, self.paint_max.max(0.0))
    }
}

/// Lays a sequence out in the view's growth mode (WP-25-10):
/// forward-only without a center, centered otherwise, at a
/// pixels-space offset (Flutter pixels; SCROLL-31/WP-28-1).
#[allow(
    clippy::too_many_arguments,
    reason = "sequence layout parameters threaded into one helper"
)]
pub(super) fn layout_sequence_for_view(
    slivers: &[&dyn Sliver],
    center_index: Option<usize>,
    anchor: f32,
    axis_direction: AxisDirection,
    user_direction: ScrollDirection,
    pixels_offset_px: f32,
    viewport_main: f32,
    viewport_cross: f32,
    cache: f32,
) -> SliverViewportLayout {
    center_index.map_or_else(
        || {
            layout_sliver_sequence(
                slivers,
                axis_direction,
                user_direction,
                pixels_offset_px.max(0.0),
                viewport_main,
                viewport_cross,
                cache,
            )
        },
        |center| {
            layout_sliver_sequence_centered(
                slivers,
                center,
                anchor,
                axis_direction,
                user_direction,
                pixels_offset_px,
                viewport_main,
                viewport_cross,
                cache,
            )
        },
    )
}

/// Resolves this frame's requested main-axis offset (pixels space).
///
/// A `ScrollPosition`-only host write wins first; otherwise the
/// shared state's offset wins whenever it moved — by change
/// detection *or* by diverging from the offset the sync system
/// last wrote back.
///
/// The divergence check catches writers that bypass change
/// detection (the main sync's restoration read, host `jump_to` on a
/// reset state), which the virtual views' resolver cannot see.
#[allow(
    clippy::too_many_arguments,
    clippy::fn_params_excessive_bools,
    reason = "sync inputs threaded into one resolution helper"
)]
pub(super) fn resolve_sliver_requested_offset(
    axis: ScrollAxis,
    last_offset_px: f32,
    state_offset: Option<Vec2>,
    position_offset: Option<f32>,
    position_changed: bool,
    state_changed: bool,
    bouncing: bool,
    state_past_paint_edge: bool,
) -> f32 {
    let state_diverged =
        state_offset.is_some_and(|offset| offset != main_vec(axis, last_offset_px));
    let requested = if position_changed && !state_diverged && !state_past_paint_edge {
        position_offset.unwrap_or(last_offset_px)
    } else if state_diverged || state_changed || bouncing {
        state_offset.map_or(last_offset_px, |offset| main_of(axis, offset))
    } else {
        last_offset_px
    };
    sane_offset(requested)
}

/// Outcome of [`resolve_frame_offset`]: the resolved pixels offset
/// plus the effective measured trees and sync inputs the layout pass
/// needs.
pub(super) struct ResolvedFrameOffset {
    /// Resolved Flutter pixels offset along the main axis.
    pub pixels_offset_px: f32,
    /// Effective measured-list trees for this frame.
    pub measured_trees: Vec<Option<Box<dyn Sliver>>>,
    /// Resolved per-side cache extent.
    pub cache_extent_px: f32,
    /// User scroll direction.
    pub user_direction: ScrollDirection,
    /// Whether the shared scroll state reports an active scroll
    /// activity this frame (drives floating snap start/stop).
    pub scroll_active: bool,
}

/// Resolves one frame's clamped pixels offset.
///
/// The requested offset from the shared state/position is corrected
/// by measured dead reckoning (WP-25-10), probed against the
/// effective sequence for the legal pixels range, and clamped
/// (bouncing physics keeps its overscroll).
#[allow(
    clippy::too_many_arguments,
    reason = "sync pass fields threaded into one resolution helper"
)]
pub(super) fn resolve_frame_offset(
    state: &mut Mut<SliverViewportState>,
    scroll_state: Option<&Mut<ScrollViewState>>,
    scroll_position: Option<&Mut<ScrollPosition>>,
    sections: &[SliverSection],
    axis: ScrollAxis,
    viewport_main: f32,
    viewport_cross: f32,
    item_nodes: &Query<&ComputedNode>,
) -> ResolvedFrameOffset {
    let bouncing = scroll_state.is_some_and(|scroll| scroll.physics == ScrollPhysics::Bouncing);
    let position_changed = scroll_position.is_some_and(DetectChanges::is_changed);
    let state_changed = scroll_state.is_some_and(DetectChanges::is_changed);

    let cache = resolve_cache_extent_px(state.cache_extent_px, viewport_main);
    let user_direction =
        scroll_state.map_or(ScrollDirection::Idle, |scroll| scroll.last_scroll_direction);

    // Measured sections: harvest laid-out sizes, refresh the
    // effective extents for this frame, and fold the
    // dead-reckoning anchor correction into the request
    // (WP-25-10; `0.0` without measured sections). The refresh
    // mutates only sync-owned runtime caches (measured/anchor
    // prefixes, freshly-built effective-extent arcs) on every frame,
    // so it deliberately bypasses change detection (ARCH-FND-01
    // ownership convention): flagging `SliverViewportState` per
    // frame would advertise cache churn as a semantic change, and
    // the semantic outputs (correction, extents write-back) travel
    // through the returned values and `ScrollViewState` instead.
    let (measured_trees, correction_px) = {
        let raw = state.bypass_change_detection();
        refresh_measured_sections(raw, sections, axis, viewport_cross, item_nodes)
    };
    let base_drefs: Vec<&dyn Sliver> = sections
        .iter()
        .zip(measured_trees.iter())
        .map(|(section, measured)| -> &dyn Sliver {
            match measured {
                Some(pure) => pure.as_ref(),
                None => section,
            }
        })
        .collect();

    // Probe first (scroll extents do not depend on the offset for
    // the standard sections): the mapping un-shifts/un-mirrors a
    // reversed-axis `ScrollPosition` write before resolution
    // (WP-26-8/SCROLL-31), so the sync's own mirrored write reads
    // back as the offset it was written from.
    let probe = layout_sequence_for_view(
        &base_drefs,
        state.center_index,
        state.anchor,
        state.axis_direction,
        user_direction,
        state.scroll_offset_px,
        viewport_main,
        viewport_cross,
        cache,
    );
    let mapping =
        SliverOffsetMapping::from_layout(&probe, state.center_index, state.anchor, viewport_main);
    // Measured dead reckoning corrects the spacer window by
    // `correction_px`; a centered view whose reverse total changed
    // shifts its pixels-to-window mapping by the same delta, so only
    // the remainder moves the Flutter pixels state (keeps the cache
    // anchor stationary on screen, WP-25-10 + SCROLL-31).
    let old_shift = if state.center_index.is_some() {
        let old_reverse_total = sane_extent(-state.last_layout.min_scroll_extent_px);
        sane_sliver_anchor(state.anchor).mul_add(-sane_extent(viewport_main), old_reverse_total)
    } else {
        0.0
    };
    let correction_pixels_px = if state.center_index.is_some() {
        correction_px - (mapping.shift - old_shift)
    } else {
        correction_px
    };
    let reversed = state.axis_direction.is_reversed();
    let position_offset = scroll_position.map(|position| {
        let painted = main_of(axis, position.0);
        let painted_window = if reversed {
            mapping.paint_max - painted
        } else {
            painted
        };
        mapping.pixels_for_window(painted_window)
    });
    // A state offset whose window start lies outside the paintable
    // range (the centered blank band, a short centered forward
    // sequence, or bouncing overscroll) is painted as the clamped
    // `ScrollPosition` plus a wrapper share; a changed position
    // there is the sync's own write, never native input.
    let state_past_paint_edge = scroll_state
        .map(|scroll| scroll.offset)
        .is_some_and(|offset| {
            let window = main_of(axis, offset) + mapping.shift;
            window < 0.0 || window > mapping.paint_max
        });
    let requested = resolve_sliver_requested_offset(
        axis,
        state.scroll_offset_px,
        scroll_state.map(|scroll| scroll.offset),
        position_offset,
        position_changed,
        state_changed,
        bouncing,
        state_past_paint_edge,
    );
    let requested = sane_offset(requested + correction_pixels_px);
    let pixels_min = mapping.pixels_min;
    let pixels_max = mapping.pixels_max.max(pixels_min);
    let pixels_offset_px = if bouncing {
        requested
    } else {
        requested.clamp(pixels_min, pixels_max)
    };
    ResolvedFrameOffset {
        pixels_offset_px,
        measured_trees,
        cache_extent_px: cache,
        user_direction,
        scroll_active: scroll_state.is_some_and(|scroll| scroll.notification_active),
    }
}
