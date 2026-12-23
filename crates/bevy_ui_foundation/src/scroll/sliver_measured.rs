//! Measured-extent list sliver: dead reckoning over an estimated
//! fallback (Flutter `RenderSliverList`,
//! `rendering/sliver_list.dart:21-27,51,299-310`;
//! found-scroll-sliver WP-25-10/SCROLL-01b).
//!
//! Flutter cannot know the extents of children outside the cache
//! window, so it *dead-reckons* their positions from the laid-out
//! children and an `estimateMaxScrollOffset` for the rest; when
//! newly laid-out leading children show the dead reckoning was
//! wrong, it reports a `SliverGeometry.scrollOffsetCorrection`
//! (`:148,158,191`) and the viewport re-lays out at the corrected
//! offset.
//!
//! The foundation viewport positions items absolutely inside a
//! spacer, so the same contract composes as a prefix cache: this
//! pure sliver layers measured extents (harvested from laid-out
//! children by the sync pass) over a per-item estimated fallback,
//! and [`SliverMeasuredList::dead_reckoning_correction`] computes
//! the one-shot offset correction that keeps the cache-window
//! anchor item stationary when leading measurements move its
//! prefix — the absolute-positioning equivalent of Flutter's
//! leading-child correction. The sync pass applies that correction
//! once per measurement change (see `super::sliver_sync`); the pure
//! [`Sliver::layout`] itself never reports a correction, mirroring
//! the other standard slivers here.

use super::physics::ScrollAxis;
use super::sliver::Sliver;
use super::sliver::SliverConstraints;
use super::sliver::SliverGeometry;
use super::sliver::SliverPadding;
use super::sliver::SliverViewportLayout;
use super::sliver::sane_extent;
use super::sliver::standard_box_geometry;
use super::sliver_sync::SliverSectionRuntime;
use super::sliver_sync::SliverViewportState;
use super::sliver_view::SliverSection;
use super::virtual_common::main_of;
use bevy::ecs::system::Query;
use bevy::ui::ComputedNode;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

/// A list whose per-item extents fall back to an estimate until
/// the item has been laid out and measured (Flutter
/// `RenderSliverList` with `estimateMaxScrollOffset`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SliverMeasuredList {
    /// Number of items.
    pub item_count: usize,
    /// Main-axis extent assumed for an item with no measurement
    /// (non-finite/negative reads as `0.0`).
    pub estimated_item_extent_px: f32,
    /// Measured main-axis extent per item index, as harvested from
    /// laid-out children (indices outside `item_count` are ignored;
    /// a stored `0.0` collapses the item).
    pub measured_extents_px: HashMap<usize, f32>,
}

impl SliverMeasuredList {
    /// Creates a measured list with no measurements yet (every
    /// item dead-reckoned at the estimated extent).
    #[must_use]
    pub fn new(item_count: usize, estimated_item_extent_px: f32) -> Self {
        Self {
            item_count,
            estimated_item_extent_px,
            measured_extents_px: HashMap::new(),
        }
    }

    /// Records the measured extent of `index` (fluent), sanitised.
    #[must_use]
    pub fn with_measured_extent(mut self, index: usize, extent_px: f32) -> Self {
        self.measured_extents_px
            .insert(index, sane_extent(extent_px));
        self
    }

    /// Effective extent of `index`: its measurement when present,
    /// otherwise the estimated fallback (`0.0` out of range).
    #[must_use]
    pub fn effective_extent(&self, index: usize) -> f32 {
        measured_extent_of(
            &self.measured_extents_px,
            self.estimated_item_extent_px,
            self.item_count,
            index,
        )
    }

    /// Effective extent of every item, in index order.
    #[must_use]
    pub fn effective_extents(&self) -> Vec<f32> {
        measured_effective_extents(
            &self.measured_extents_px,
            self.estimated_item_extent_px,
            self.item_count,
        )
    }

    /// Prefix sums of the effective extents: `starts[i]` is item
    /// `i`'s local offset and the trailing entry is the total
    /// (dead-reckoned) scroll extent.
    #[must_use]
    pub fn prefix_extents(&self) -> Vec<f32> {
        let mut prefix = Vec::with_capacity(self.item_count + 1);
        let mut total = 0.0_f32;
        prefix.push(0.0);
        for index in 0..self.item_count {
            total += self.effective_extent(index);
            prefix.push(total);
        }
        prefix
    }

    /// Total dead-reckoned scroll extent (measured where known,
    /// estimated elsewhere — Flutter's `estimatedMaxScrollOffset`,
    /// `sliver_list.dart:299-310`).
    #[must_use]
    pub fn estimated_scroll_extent(&self) -> f32 {
        self.effective_extents().iter().sum()
    }

    /// Item range intersecting the local window
    /// `window_start..window_end` under the effective extents.
    #[must_use]
    pub fn window_range(&self, window_start: f32, window_end: f32) -> Range<usize> {
        let start_value = sane_extent(window_start);
        let end_value = sane_extent(window_end);
        if self.item_count == 0 || end_value <= start_value {
            return 0..0;
        }
        let prefix = self.prefix_extents();
        let start = prefix
            .partition_point(|&edge| edge <= start_value)
            .saturating_sub(1)
            .min(self.item_count);
        let end = prefix
            .partition_point(|&edge| edge < end_value)
            .min(self.item_count)
            .max(start);
        start..end
    }

    /// The cache-window anchor: the first item whose trailing edge
    /// lies past `window_start_px` (the local
    /// `scrollOffset + cacheOrigin` of `RenderSliverList`,
    /// `sliver_list.dart:51`). A window starting past the end
    /// anchors on the last item; an empty list anchors on `None`.
    #[must_use]
    pub fn cache_anchor_index(&self, window_start_px: f32) -> Option<usize> {
        if self.item_count == 0 {
            return None;
        }
        let start = sane_extent(window_start_px);
        let prefix = self.prefix_extents();
        let anchor = prefix
            .partition_point(|&edge| edge <= start)
            .saturating_sub(1);
        Some(anchor.min(self.item_count - 1))
    }

    /// The one-shot dead-reckoning correction for an anchor whose
    /// prefix was previously dead-reckoned at
    /// `previous_anchor_prefix_px`: how far the anchor's effective
    /// prefix moved once leading items were measured. Adding it to
    /// the scroll offset keeps the anchor item at the same viewport
    /// position — the absolute-positioning form of Flutter's
    /// leading-child `scrollOffsetCorrection`
    /// (`sliver_list.dart:158`), applied by the sync pass when the
    /// anchor is re-baselined after the correction.
    #[must_use]
    pub fn dead_reckoning_correction(
        &self,
        anchor_index: usize,
        previous_anchor_prefix_px: f32,
    ) -> f32 {
        let prefix = self.prefix_extents();
        let current = prefix
            .get(anchor_index)
            .copied()
            .unwrap_or_else(|| prefix.last().copied().unwrap_or(0.0));
        let previous = if previous_anchor_prefix_px.is_finite() {
            previous_anchor_prefix_px
        } else {
            0.0
        };
        current - previous
    }
}

impl Sliver for SliverMeasuredList {
    fn scroll_extent(&self, _cross_axis_extent: f32) -> f32 {
        self.estimated_scroll_extent()
    }

    fn layout(&self, constraints: &SliverConstraints) -> SliverGeometry {
        standard_box_geometry(
            constraints,
            self.scroll_extent(constraints.cross_axis_extent),
        )
    }

    fn semantic_child_count(&self) -> Option<usize> {
        Some(self.item_count)
    }
}

/// Innermost measured-list parameters of `section`, descending
/// through padding layers (`None` when the subtree holds no
/// measured list; WP-26-8/SCROLL-33).
#[must_use]
pub(super) fn measured_params(section: &SliverSection) -> Option<(usize, f32)> {
    match section {
        SliverSection::Padding { inner, .. } => measured_params(inner),
        SliverSection::MeasuredList {
            item_count,
            estimated_item_extent_px,
            ..
        } => Some((*item_count, *estimated_item_extent_px)),
        SliverSection::Box { .. }
        | SliverSection::FixedExtentList { .. }
        | SliverSection::List { .. }
        | SliverSection::Grid { .. }
        | SliverSection::PersistentHeader { .. } => None,
    }
}

/// Whether `section` holds a measured list anywhere inside its
/// padding layers (WP-26-8/SCROLL-33).
#[must_use]
pub(super) fn contains_measured(section: &SliverSection) -> bool {
    measured_params(section).is_some()
}

/// Effective extent of `index` under a borrowed measured map:
/// the pure struct's per-item rule without owning a clone of the
/// cache (issue #60: the sync refresh runs per frame, so it must
/// borrow the harvested map, never copy it).
#[must_use]
fn measured_extent_of(
    measured: &HashMap<usize, f32>,
    estimated_item_extent_px: f32,
    item_count: usize,
    index: usize,
) -> f32 {
    if index >= item_count {
        return 0.0;
    }
    measured.get(&index).map_or_else(
        || sane_extent(estimated_item_extent_px),
        |measured| sane_extent(*measured),
    )
}

/// Effective extents of every item under a borrowed measured map,
/// in index order (estimate-filled, in-range measurements
/// overlaid; identical values to per-index
/// [`measured_extent_of`]).
#[must_use]
fn measured_effective_extents(
    measured: &HashMap<usize, f32>,
    estimated_item_extent_px: f32,
    item_count: usize,
) -> Vec<f32> {
    let mut extents = vec![sane_extent(estimated_item_extent_px); item_count];
    for (&index, &extent) in measured {
        if let Some(slot) = extents.get_mut(index) {
            *slot = sane_extent(extent);
        }
    }
    extents
}

/// Prefix extent before `anchor_index` under a borrowed measured
/// map, clamped to the total past the last item (the anchor half
/// of [`SliverMeasuredList::dead_reckoning_correction`]).
#[must_use]
fn measured_prefix_at(
    measured: &HashMap<usize, f32>,
    estimated_item_extent_px: f32,
    item_count: usize,
    anchor_index: usize,
) -> f32 {
    (0..anchor_index.min(item_count))
        .map(|index| measured_extent_of(measured, estimated_item_extent_px, item_count, index))
        .sum()
}

/// Frame-local measured-list sliver carrying only the laid-out
/// total extent: [`SliverMeasuredList`]'s `layout` is
/// `standard_box_geometry` over that total, so the sync's
/// per-frame tree needs no clone of the measured map.
#[derive(Debug, Clone, Copy)]
struct MeasuredEffectiveSliver {
    total_extent_px: f32,
    item_count: usize,
}

impl Sliver for MeasuredEffectiveSliver {
    fn scroll_extent(&self, _cross_axis_extent: f32) -> f32 {
        self.total_extent_px
    }

    fn layout(&self, constraints: &SliverConstraints) -> SliverGeometry {
        standard_box_geometry(
            constraints,
            self.scroll_extent(constraints.cross_axis_extent),
        )
    }

    fn semantic_child_count(&self) -> Option<usize> {
        Some(self.item_count)
    }
}

/// Builds the effective sliver tree for a section whose measured
/// list (possibly wrapped in padding layers,
/// WP-26-8/SCROLL-33) lays out against this frame's harvested
/// extents: the measured leaf becomes a
/// [`MeasuredEffectiveSliver`] over `total_extent_px` (the
/// innermost list's measured-or-estimated total), and each
/// padding layer re-wraps it in a pure [`SliverPadding`]. `None`
/// when the subtree holds no measured list.
#[must_use]
pub(super) fn effective_measured_tree(
    section: &SliverSection,
    total_extent_px: f32,
) -> Option<Box<dyn Sliver>> {
    match section {
        SliverSection::MeasuredList { item_count, .. } => Some(Box::new(MeasuredEffectiveSliver {
            total_extent_px,
            item_count: *item_count,
        }) as Box<dyn Sliver>),
        SliverSection::Padding {
            leading_px,
            trailing_px,
            cross_leading_px,
            cross_trailing_px,
            inner,
        } => effective_measured_tree(inner, total_extent_px).map(|boxed| {
            Box::new(SliverPadding {
                leading_px: *leading_px,
                trailing_px: *trailing_px,
                cross_leading_px: *cross_leading_px,
                cross_trailing_px: *cross_trailing_px,
                inner: Arc::from(boxed),
            }) as Box<dyn Sliver>
        }),
        SliverSection::Box { .. }
        | SliverSection::FixedExtentList { .. }
        | SliverSection::List { .. }
        | SliverSection::Grid { .. }
        | SliverSection::PersistentHeader { .. } => None,
    }
}

/// Laid-out main-axis size of one materialized item, in logical
/// pixels (the harvest input; `None` until layout measures it).
fn harvested_main_extent(axis: ScrollAxis, computed: &ComputedNode) -> Option<f32> {
    let inverse = computed.inverse_scale_factor;
    if !inverse.is_finite() || inverse <= 0.0 {
        return None;
    }
    let logical = computed.size() * inverse;
    let extent = sane_extent(main_of(axis, logical));
    (extent > 0.0).then_some(extent)
}

/// Harvests laid-out item sizes into the measured sections'
/// prefix caches, builds this frame's effective measured slivers,
/// and returns them with the dead-reckoning correction (the first
/// measured section whose cache-window anchor moved; `0.0` when
/// no anchor moved). Stashes each measured section's effective
/// extents on its runtime for placement (`refresh_measure_anchors`
/// re-baselines after reconcile).
pub(super) fn refresh_measured_sections(
    state: &mut SliverViewportState,
    sections: &[SliverSection],
    axis: ScrollAxis,
    viewport_cross: f32,
    item_nodes: &Query<&ComputedNode>,
) -> (Vec<Option<Box<dyn Sliver>>>, f32) {
    let mut harvested: Vec<(usize, usize, f32)> = Vec::new();
    for (section_index, runtime) in state.sections.iter().enumerate() {
        if !sections.get(section_index).is_some_and(contains_measured) {
            continue;
        }
        for (&item_index, &entity) in &runtime.materialized {
            if let Ok(node) = item_nodes.get(entity)
                && let Some(extent) = harvested_main_extent(axis, node)
            {
                harvested.push((section_index, item_index, extent));
            }
        }
    }
    for (section_index, item_index, extent) in harvested {
        if let Some(runtime) = state.sections.get_mut(section_index) {
            runtime.measured_item_extents_px.insert(item_index, extent);
        }
    }

    // Drop measurements at or beyond the live item count:
    // dead-reckoning only reads indices below it, so retaining
    // them would grow the cache (and every later scan of it)
    // without bound as lists shrink. Survivors keep their
    // measurements (their prefixes are untouched, so the anchor
    // does not move); regrown items measure anew when next
    // materialized.
    for (section_index, section) in sections.iter().enumerate() {
        if let Some((item_count, _estimated_item_extent_px)) = measured_params(section)
            && let Some(runtime) = state.sections.get_mut(section_index)
        {
            runtime
                .measured_item_extents_px
                .retain(|&index, _| index < item_count);
        }
    }

    let mut pures: Vec<Option<Box<dyn Sliver>>> = (0..sections.len()).map(|_| None).collect();
    let mut correction_px = 0.0_f32;
    let mut cumulative_spacer = 0.0_f32;
    for (section_index, section) in sections.iter().enumerate() {
        // Measured lists compose through padding layers
        // (WP-26-8/SCROLL-33): anchor prefixes stay in innermost
        // measured-list-local terms and the tree is the measured
        // leaf re-wrapped in pure padding layers. The cache is
        // borrowed, never cloned (issue #60).
        let Some((item_count, estimated_item_extent_px)) = measured_params(section) else {
            if let Some(runtime) = state.sections.get_mut(section_index) {
                runtime.effective_item_extents_px = None;
            }
            cumulative_spacer += section.scroll_extent(viewport_cross);
            continue;
        };
        let empty = HashMap::new();
        let measured = state
            .sections
            .get(section_index)
            .map_or(&empty, |runtime| &runtime.measured_item_extents_px);
        let effective = measured_effective_extents(measured, estimated_item_extent_px, item_count);
        let total_extent_px: f32 = effective.iter().sum();
        // First moved anchor wins this frame (Flutter returns the
        // first correction and re-lays out; here the next frame's
        // re-check applies any remaining delta with its baseline
        // untouched).
        if correction_px == 0.0 {
            let moved = state.sections.get(section_index).and_then(|runtime| {
                runtime.measure_anchor_index.map(|anchor| {
                    let previous = if runtime.measure_anchor_prefix_px.is_finite() {
                        runtime.measure_anchor_prefix_px
                    } else {
                        0.0
                    };
                    let delta_local = effective.iter().take(anchor).sum::<f32>() - previous;
                    (
                        delta_local + (cumulative_spacer - runtime.last_spacer_offset_px),
                        delta_local,
                    )
                })
            });
            if let Some((delta, delta_local)) = moved
                && delta.abs() > 1e-6
            {
                correction_px = delta;
                // One-shot: re-baseline the anchor prefix to the
                // effective prefix the correction was computed
                // from (the spacer half re-baselines with
                // `last_spacer_offset_px` after layout).
                if let Some(runtime) = state.sections.get_mut(section_index) {
                    runtime.measure_anchor_prefix_px += delta_local;
                }
            }
        }
        let tree = effective_measured_tree(section, total_extent_px);
        if let Some(runtime) = state.sections.get_mut(section_index) {
            runtime.effective_item_extents_px = Some(Arc::new(effective));
        }
        // The top-level (possibly padded) extent advances the
        // spacer cursor by the effective tree's scroll extent.
        cumulative_spacer += tree
            .as_ref()
            .map_or(total_extent_px, |tree| tree.scroll_extent(viewport_cross));
        if let Some(slot) = pures.get_mut(section_index) {
            *slot = tree;
        }
    }
    (pures, correction_px)
}

/// Re-baselines measured-section anchors after reconcile: a
/// section keeps its anchor while the anchor item stays
/// materialized (its stored prefix is the correction baseline);
/// otherwise the anchor becomes the smallest materialized item
/// under this frame's effective extents. Also records every
/// section's spacer offset for the next frame's delta.
pub(super) fn refresh_measure_anchors(
    sections: &[SliverSection],
    layout: &SliverViewportLayout,
    runtimes: &mut [SliverSectionRuntime],
) {
    for (index, section_layout) in layout.sections.iter().enumerate() {
        let Some(runtime) = runtimes.get_mut(index) else {
            continue;
        };
        runtime.last_spacer_offset_px = section_layout.spacer_offset_px;
        // Measured lists under padding anchor in list-local terms
        // (WP-26-8/SCROLL-33); the leading pad cancels against the
        // spacer half of the correction delta.
        let Some((item_count, estimated_item_extent_px)) =
            sections.get(index).and_then(measured_params)
        else {
            continue;
        };
        if runtime
            .measure_anchor_index
            .is_some_and(|anchor| runtime.materialized.contains_key(&anchor))
        {
            continue;
        }
        if let Some(anchor) = runtime.materialized.keys().min().copied() {
            let prefix_px = measured_prefix_at(
                &runtime.measured_item_extents_px,
                estimated_item_extent_px,
                item_count,
                anchor,
            );
            runtime.measure_anchor_index = Some(anchor);
            runtime.measure_anchor_prefix_px = prefix_px;
        } else {
            runtime.measure_anchor_index = None;
            runtime.measure_anchor_prefix_px = 0.0;
        }
    }
}
