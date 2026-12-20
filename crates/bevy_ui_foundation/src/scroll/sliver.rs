//! Sliver protocol: constraints, geometry, and the forward viewport
//! sequence (Flutter `rendering/sliver.dart`, `rendering/viewport.dart`,
//! `rendering/sliver_padding.dart`, `rendering/sliver_grid.dart`;
//! found-scroll-sliver WP-24-12/SCROLL-01).
//!
//! This module is the pure-data half of the sliver contract: a
//! [`Sliver`] receives [`SliverConstraints`] and answers with
//! [`SliverGeometry`], exactly like Flutter's `RenderSliver`. The
//! viewport half is [`layout_sliver_sequence`], a direct port of
//! `RenderViewportBase.layoutChildSequence`; the centered variant
//! ([`super::sliver_centered::layout_sliver_sequence_centered`],
//! WP-25-10/SCROLL-01b) composes a reverse-growth sequence before a
//! center sliver plus the forward sequence from it, exactly like
//! `RenderViewport._attemptLayout`. Item extents that are only known
//! by measurement compose through
//! [`super::sliver_measured::SliverMeasuredList`] (dead reckoning
//! with an estimated fallback, see that module); the foundation
//! `CustomScrollView` drives all three from its sync pass (see
//! `super::sliver_view` for the remaining conscious boundaries).
//!
//! Values are sanitised where Flutter asserts: a non-finite or
//! negative extent reads as `0.0` instead of tripping a debug assert,
//! matching the foundation's other extent handling
//! (`super::virtual_common`).

use super::config::AxisDirection;
use super::notifications::ScrollDirection;
use super::physics::ScrollAxis;
use crate::layout::grid_columns_for_extent;
use crate::numeric::usize_to_f32;
use std::ops::Range;
use std::sync::Arc;

/// Which way a sliver grows from the viewport's zero point (Flutter
/// `GrowthDirection`, `rendering/sliver.dart:154-170`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum GrowthDirection {
    /// Away from the zero point in the axis direction (the ordinary
    /// sequence below the anchor).
    #[default]
    Forward,
    /// Opposite the axis direction (slivers before the center in a
    /// centered viewport, laid out from the center outward; see
    /// [`super::sliver_centered::layout_sliver_sequence_centered`]).
    Reverse,
}

impl GrowthDirection {
    /// Flips `direction` when growing in reverse (Flutter
    /// `applyGrowthDirectionToAxisDirection`,
    /// `painting/basic_types.dart:310-320`).
    #[must_use]
    pub const fn apply_to(self, direction: AxisDirection) -> AxisDirection {
        match self {
            Self::Forward => direction,
            Self::Reverse => match direction {
                AxisDirection::Down => AxisDirection::Up,
                AxisDirection::Up => AxisDirection::Down,
                AxisDirection::Right => AxisDirection::Left,
                AxisDirection::Left => AxisDirection::Right,
            },
        }
    }
}

/// Flips a scroll direction when growth is reversed (Flutter
/// `applyGrowthDirectionToScrollDirection`).
#[must_use]
pub const fn apply_growth_direction_to_scroll_direction(
    direction: ScrollDirection,
    growth: GrowthDirection,
) -> ScrollDirection {
    match (direction, growth) {
        (ScrollDirection::Forward, GrowthDirection::Reverse) => ScrollDirection::Reverse,
        (ScrollDirection::Reverse, GrowthDirection::Reverse) => ScrollDirection::Forward,
        (other, _) => other,
    }
}

/// The cross-axis direction the viewport hands a sequence.
///
/// Flutter's `RenderViewport.crossAxisDirection`: down the right
/// side for vertical viewports, down for horizontal — no RTL
/// reversal in this crate, which has no `Directionality` concept.
#[must_use]
pub const fn cross_axis_direction_for(axis_direction: AxisDirection) -> AxisDirection {
    match axis_direction.axis() {
        ScrollAxis::Vertical | ScrollAxis::Both => AxisDirection::Right,
        ScrollAxis::Horizontal => AxisDirection::Down,
    }
}

/// Sanitises an extent: finite and positive values stand, everything
/// else reads as `0.0`.
pub(super) const fn sane_extent(value: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        0.0
    }
}

/// Sanitises a signed offset: finite values stand (negative allowed),
/// non-finite reads as `0.0`.
pub(super) const fn sane_offset(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

/// The constraints a viewport hands one sliver during layout
/// (Flutter `SliverConstraints`, `rendering/sliver.dart:197-460`).
///
/// All fields are public, mirroring Flutter's final fields; the
/// [`SliverConstraints::new`] constructor sanitises extents.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SliverConstraints {
    /// Direction scroll offsets increase along (Flutter
    /// `axisDirection`).
    pub axis_direction: AxisDirection,
    /// Which way this sliver grows from the zero point.
    pub growth_direction: GrowthDirection,
    /// The direction the user is scrolling, relative to this
    /// sliver's growth direction.
    pub user_scroll_direction: ScrollDirection,
    /// How much of this sliver has scrolled past the viewport's
    /// leading edge, in this sliver's coordinates.
    pub scroll_offset: f32,
    /// Total scroll extent of the slivers before this one.
    pub preceding_scroll_extent: f32,
    /// How far previous slivers paint past this sliver's layout
    /// position (`0.0` for every standard sliver).
    pub overlap: f32,
    /// Paint extent left in the viewport for this sliver.
    pub remaining_paint_extent: f32,
    /// Cross-axis extent available to this sliver.
    pub cross_axis_extent: f32,
    /// Direction of travel in the cross axis.
    pub cross_axis_direction: AxisDirection,
    /// The viewport's main-axis extent.
    pub viewport_main_axis_extent: f32,
    /// Cache extent left for this sliver (its local window is
    /// `scroll_offset + cache_origin .. scroll_offset +
    /// remaining_cache_extent`).
    pub remaining_cache_extent: f32,
    /// Where the cache window starts relative to `scroll_offset`
    /// (`<= 0.0`; `-cache_extent` for the first sliver).
    pub cache_origin: f32,
}

impl SliverConstraints {
    /// Creates constraints with the given values, sanitising extents
    /// (non-finite/negative reads as `0.0`).
    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors Flutter's SliverConstraints constructor field-for-field"
    )]
    #[must_use]
    pub const fn new(
        axis_direction: AxisDirection,
        growth_direction: GrowthDirection,
        user_scroll_direction: ScrollDirection,
        scroll_offset: f32,
        preceding_scroll_extent: f32,
        overlap: f32,
        remaining_paint_extent: f32,
        cross_axis_extent: f32,
        cross_axis_direction: AxisDirection,
        viewport_main_axis_extent: f32,
        remaining_cache_extent: f32,
        cache_origin: f32,
    ) -> Self {
        Self {
            axis_direction,
            growth_direction,
            user_scroll_direction,
            scroll_offset: sane_extent(scroll_offset),
            preceding_scroll_extent: sane_extent(preceding_scroll_extent),
            overlap: sane_offset(overlap),
            remaining_paint_extent: sane_extent(remaining_paint_extent),
            cross_axis_extent: sane_extent(cross_axis_extent),
            cross_axis_direction,
            viewport_main_axis_extent: sane_extent(viewport_main_axis_extent),
            remaining_cache_extent: sane_extent(remaining_cache_extent),
            cache_origin: sane_offset(cache_origin),
        }
    }

    /// The scroll axis (Flutter `axisDirectionToAxis(this.axisDirection)`).
    #[must_use]
    pub const fn axis(self) -> ScrollAxis {
        self.axis_direction.axis()
    }

    /// The direction this sliver physically grows toward
    /// (axis direction with the growth direction applied).
    #[must_use]
    pub const fn effective_axis_direction(self) -> AxisDirection {
        self.growth_direction.apply_to(self.axis_direction)
    }

    /// End of this sliver's cache window in its local scroll
    /// coordinates (`scroll_offset + remaining_cache_extent`).
    #[must_use]
    pub const fn cache_window_end(self) -> f32 {
        self.scroll_offset + self.remaining_cache_extent
    }

    /// Start of this sliver's cache window in its local scroll
    /// coordinates (`scroll_offset + cache_origin`).
    #[must_use]
    pub const fn cache_window_start(self) -> f32 {
        self.scroll_offset + self.cache_origin
    }

    /// Portion of `from..to` inside the paint window
    /// (`RenderSliver.calculatePaintOffset`, `rendering/sliver.dart:1574-1588`).
    #[must_use]
    pub fn calculate_paint_offset(self, from: f32, to: f32) -> f32 {
        let window_start = self.scroll_offset;
        let window_end = self.scroll_offset + self.remaining_paint_extent;
        offset_in_window(
            from,
            to,
            window_start,
            window_end,
            self.remaining_paint_extent,
        )
    }

    /// Portion of `from..to` inside the cache window
    /// (`RenderSliver.calculateCacheOffset`, `rendering/sliver.dart:1598-1612`).
    #[must_use]
    pub fn calculate_cache_offset(self, from: f32, to: f32) -> f32 {
        let window_start = self.scroll_offset + self.cache_origin;
        let window_end = self.scroll_offset + self.remaining_cache_extent;
        offset_in_window(
            from,
            to,
            window_start,
            window_end,
            self.remaining_cache_extent,
        )
    }
}

/// Shared `clamp(to) - clamp(from)` window intersection (the body of
/// Flutter's calculate-paint/cache-offset helpers).
fn offset_in_window(from: f32, to: f32, window_start: f32, window_end: f32, limit: f32) -> f32 {
    let from = sane_extent(from);
    let to = sane_extent(to);
    // Defective constraints (FND-05): a non-finite window would make
    // the clamp bounds below `NaN` and panic; finite windows (the
    // only ones real layouts produce) pass through untouched.
    let window_start = sane_offset(window_start);
    let window_end = sane_offset(window_end);
    let clamped_from = from.clamp(window_start, window_end.max(window_start));
    let clamped_to = to.clamp(window_start, window_end.max(window_start));
    (clamped_to - clamped_from).clamp(0.0, sane_extent(limit))
}

/// The space a sliver occupies (Flutter `SliverGeometry`,
/// `rendering/sliver.dart:641-920`).
///
/// Field defaults follow Flutter's constructor: `layout_extent` and
/// `hit_test_extent` default to `paint_extent`, `cache_extent`
/// defaults to `layout_extent`, and `visible` defaults to a positive
/// paint extent — use [`SliverGeometry::from_paint`] for the common
/// standard-sliver values or set fields directly.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SliverGeometry {
    /// Total scrollable extent this sliver has content for.
    pub scroll_extent: f32,
    /// Currently visible (painted) extent, `0.0` when offscreen.
    pub paint_extent: f32,
    /// Where painting starts relative to the layout position
    /// (`0.0` for standard slivers).
    pub paint_origin: f32,
    /// Extent reserved in layout for following slivers.
    pub layout_extent: f32,
    /// Maximum extent this sliver can ever paint.
    pub max_paint_extent: f32,
    /// Extent that can scroll under following slivers (obstruction).
    pub max_scroll_obstruction_extent: f32,
    /// Cross-axis extent actually taken, when the sliver reports one.
    pub cross_axis_extent: Option<f32>,
    /// Extent that participates in hit testing.
    pub hit_test_extent: f32,
    /// Whether the sliver paints anything this frame.
    pub visible: bool,
    /// Whether the sliver's content overflows the paint window.
    pub has_visual_overflow: bool,
    /// Correction the viewport must apply to the scroll offset
    /// before re-layout (`None` in every standard sliver here).
    pub scroll_offset_correction: Option<f32>,
    /// Portion of the sliver inside the cache window.
    pub cache_extent: f32,
}

/// Tolerance for the paint-vs-max-paint validity check (the f32
/// adaptation of Flutter's `precisionErrorTolerance`).
const GEOMETRY_TOLERANCE: f32 = 1e-6;

impl SliverGeometry {
    /// A sliver occupying no space (Flutter `SliverGeometry.zero`).
    pub const ZERO: Self = Self {
        scroll_extent: 0.0,
        paint_extent: 0.0,
        paint_origin: 0.0,
        layout_extent: 0.0,
        max_paint_extent: 0.0,
        max_scroll_obstruction_extent: 0.0,
        cross_axis_extent: None,
        hit_test_extent: 0.0,
        visible: false,
        has_visual_overflow: false,
        scroll_offset_correction: None,
        cache_extent: 0.0,
    };

    /// Standard-values geometry for `paint_extent` painted of
    /// `scroll_extent` total: layout/hit/cache follow the paint
    /// extent and the maximum paint extent is the scroll extent
    /// (the `RenderSliverToBoxAdapter`/fixed-list shape).
    #[must_use]
    pub fn from_paint(scroll_extent: f32, paint_extent: f32) -> Self {
        let scroll_extent = sane_extent(scroll_extent);
        let paint_extent = sane_extent(paint_extent);
        Self {
            scroll_extent,
            paint_extent,
            paint_origin: 0.0,
            layout_extent: paint_extent,
            max_paint_extent: scroll_extent,
            max_scroll_obstruction_extent: 0.0,
            cross_axis_extent: None,
            hit_test_extent: paint_extent,
            visible: paint_extent > 0.0,
            has_visual_overflow: false,
            scroll_offset_correction: None,
            cache_extent: paint_extent,
        }
    }

    /// Returns a copy with this layout extent (Flutter's
    /// `copyWith(layoutExtent:)`): other fields are unchanged.
    #[must_use]
    pub const fn with_layout_extent(mut self, layout_extent: f32) -> Self {
        self.layout_extent = layout_extent;
        self
    }

    /// Returns a copy with this maximum paint extent.
    #[must_use]
    pub const fn with_max_paint_extent(mut self, max_paint_extent: f32) -> Self {
        self.max_paint_extent = max_paint_extent;
        self
    }

    /// Returns a copy with this cache extent.
    #[must_use]
    pub const fn with_cache_extent(mut self, cache_extent: f32) -> Self {
        self.cache_extent = cache_extent;
        self
    }

    /// Returns a copy with this hit-test extent.
    #[must_use]
    pub const fn with_hit_test_extent(mut self, hit_test_extent: f32) -> Self {
        self.hit_test_extent = hit_test_extent;
        self
    }

    /// Returns a copy with this paint origin.
    #[must_use]
    pub const fn with_paint_origin(mut self, paint_origin: f32) -> Self {
        self.paint_origin = paint_origin;
        self
    }

    /// Returns a copy flagging visual overflow (or clearing it).
    #[must_use]
    pub const fn with_has_visual_overflow(mut self, has_visual_overflow: bool) -> Self {
        self.has_visual_overflow = has_visual_overflow;
        self
    }

    /// Internal consistency check mirroring Flutter's
    /// `debugAssertIsValid` (`rendering/sliver.dart:857-895`):
    /// extents are finite and non-negative, layout does not exceed
    /// paint, paint does not exceed the maximum paint extent, and a
    /// scroll-offset correction is never exactly zero.
    #[must_use]
    pub fn is_valid(self) -> bool {
        let extents = [
            self.scroll_extent,
            self.paint_extent,
            self.layout_extent,
            self.max_paint_extent,
            self.max_scroll_obstruction_extent,
            self.hit_test_extent,
            self.cache_extent,
        ];
        extents
            .iter()
            .all(|value| value.is_finite() && *value >= 0.0)
            && self.layout_extent <= self.paint_extent + GEOMETRY_TOLERANCE
            && self.paint_extent <= self.max_paint_extent + GEOMETRY_TOLERANCE
            && self
                .scroll_offset_correction
                .is_none_or(|correction| correction.abs() > 0.0)
    }
}

/// The standard box-sliver geometry.
///
/// Flutter `RenderSliverToBoxAdapter.performLayout`
/// (`rendering/sliver.dart:2082-2114`): paint/cache are the portions
/// of `0..scroll_extent` inside the paint/cache windows, layout and
/// hit-test follow paint, and visual overflow flags a partially
/// scrolled or over-long sliver.
#[must_use]
pub fn standard_box_geometry(
    constraints: &SliverConstraints,
    scroll_extent: f32,
) -> SliverGeometry {
    let scroll_extent = sane_extent(scroll_extent);
    let paint_extent = constraints.calculate_paint_offset(0.0, scroll_extent);
    let cache_extent = constraints.calculate_cache_offset(0.0, scroll_extent);
    SliverGeometry {
        scroll_extent,
        paint_extent,
        paint_origin: 0.0,
        layout_extent: paint_extent,
        max_paint_extent: scroll_extent,
        max_scroll_obstruction_extent: 0.0,
        cross_axis_extent: None,
        hit_test_extent: paint_extent,
        visible: paint_extent > 0.0,
        has_visual_overflow: scroll_extent > constraints.remaining_paint_extent
            || constraints.scroll_offset > 0.0,
        scroll_offset_correction: None,
        cache_extent,
    }
}

/// A sliver in the viewport protocol (Flutter `RenderSliver`).
///
/// Implementors must report a stable [`Sliver::scroll_extent`] for a
/// given cross-axis extent — the viewport sequence advances by it —
/// and a [`Sliver::layout`] geometry consistent with the constraints
/// ([`SliverGeometry::is_valid`]).
pub trait Sliver: Send + Sync {
    /// Total scrollable extent at `cross_axis_extent` (Flutter's
    /// `computeMaxScrollOffset` for regular slivers).
    fn scroll_extent(&self, cross_axis_extent: f32) -> f32;

    /// Lays this sliver out under `constraints`.
    fn layout(&self, constraints: &SliverConstraints) -> SliverGeometry;

    /// Number of semantic children, when the sliver knows it
    /// (Flutter's `semanticChildCount`).
    fn semantic_child_count(&self) -> Option<usize> {
        None
    }
}

/// Adapts one box of known main-axis extent into the protocol
/// (Flutter `SliverToBoxAdapter`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SliverToBoxAdapter {
    /// Main-axis extent of the box in logical pixels.
    pub extent_px: f32,
}

impl SliverToBoxAdapter {
    /// Creates an adapter for a box of `extent_px` main-axis pixels.
    #[must_use]
    pub const fn new(extent_px: f32) -> Self {
        Self { extent_px }
    }
}

impl Sliver for SliverToBoxAdapter {
    fn scroll_extent(&self, _cross_axis_extent: f32) -> f32 {
        sane_extent(self.extent_px)
    }

    fn layout(&self, constraints: &SliverConstraints) -> SliverGeometry {
        standard_box_geometry(
            constraints,
            self.scroll_extent(constraints.cross_axis_extent),
        )
    }

    fn semantic_child_count(&self) -> Option<usize> {
        Some(1)
    }
}

/// A list of uniformly sized items (Flutter `SliverFixedExtentList`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SliverFixedExtentList {
    /// Uniform item extent in logical pixels.
    pub item_extent_px: f32,
    /// Number of items.
    pub item_count: usize,
}

impl SliverFixedExtentList {
    /// Creates a fixed-extent list.
    #[must_use]
    pub const fn new(item_extent_px: f32, item_count: usize) -> Self {
        Self {
            item_extent_px,
            item_count,
        }
    }

    /// Local scroll offset of item `index` (`index * item_extent`).
    #[must_use]
    pub fn item_offset(&self, index: usize) -> f32 {
        usize_to_f32(index) * sane_extent(self.item_extent_px)
    }

    /// Item range intersecting the local window
    /// `window_start..window_end` (half-open, clamped to the count).
    #[must_use]
    pub fn window_range(&self, window_start: f32, window_end: f32) -> Range<usize> {
        let extent = sane_extent(self.item_extent_px);
        let window_start = sane_offset(window_start).max(0.0);
        let window_end = sane_offset(window_end).max(0.0);
        if extent <= 0.0 || self.item_count == 0 || window_end <= window_start {
            return 0..0;
        }
        let start = (window_start / extent).floor();
        let end = (window_end / extent).ceil();
        let start = index_from(start).min(self.item_count);
        let end = index_from(end).min(self.item_count).max(start);
        start..end
    }
}

impl Sliver for SliverFixedExtentList {
    fn scroll_extent(&self, _cross_axis_extent: f32) -> f32 {
        sane_extent(self.item_extent_px) * usize_to_f32(self.item_count)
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

/// Converts a fractional item position to a clamped index.
fn index_from(value: f32) -> usize {
    if value.is_finite() && value > 0.0 {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "value is checked finite and positive; saturating conversion clamps the rest"
        )]
        let index = value as usize;
        index
    } else {
        0
    }
}

/// A list whose item extents are known up front (Flutter
/// `SliverList` with pre-measured children).
///
/// For children whose extents are only known after layout, use
/// [`super::sliver_measured::SliverMeasuredList`]: it dead-reckons
/// unmeasured items from an estimated extent and layers measured
/// extents over the estimate (Flutter `RenderSliverList`'s
/// cache-window dead reckoning, `rendering/sliver_list.dart:51,299-310`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SliverList {
    /// Main-axis extent of each item in logical pixels
    /// (non-finite/negative entries read as `0.0`).
    pub item_extents_px: Vec<f32>,
}

impl SliverList {
    /// Creates a list from the given per-item extents.
    #[must_use]
    pub const fn new(item_extents_px: Vec<f32>) -> Self {
        Self { item_extents_px }
    }

    /// Prefix sums: `starts[i]` is item `i`'s local offset and the
    /// trailing entry is the total scroll extent.
    #[must_use]
    pub fn prefix_extents(&self) -> Vec<f32> {
        let mut prefix = Vec::with_capacity(self.item_extents_px.len() + 1);
        let mut total = 0.0_f32;
        prefix.push(0.0);
        for extent in &self.item_extents_px {
            total += sane_extent(*extent);
            prefix.push(total);
        }
        prefix
    }

    /// Item range intersecting the local window
    /// `window_start..window_end`.
    #[must_use]
    pub fn window_range(&self, window_start: f32, window_end: f32) -> Range<usize> {
        let start_value = sane_offset(window_start).max(0.0);
        let end_value = sane_offset(window_end).max(0.0);
        if self.item_extents_px.is_empty() || end_value <= start_value {
            return 0..0;
        }
        let prefix = self.prefix_extents();
        let start = prefix
            .partition_point(|&edge| edge <= start_value)
            .saturating_sub(1);
        let start = start.min(self.item_extents_px.len());
        let end = prefix.partition_point(|&edge| edge < end_value);
        let end = end.min(self.item_extents_px.len()).max(start);
        start..end
    }
}

impl Sliver for SliverList {
    fn scroll_extent(&self, _cross_axis_extent: f32) -> f32 {
        self.item_extents_px
            .iter()
            .map(|extent| sane_extent(*extent))
            .sum()
    }

    fn layout(&self, constraints: &SliverConstraints) -> SliverGeometry {
        standard_box_geometry(
            constraints,
            self.scroll_extent(constraints.cross_axis_extent),
        )
    }

    fn semantic_child_count(&self) -> Option<usize> {
        Some(self.item_extents_px.len())
    }
}

/// How a [`SliverGrid`] divides its cross axis (Flutter
/// `SliverGridDelegate` regular-tile layouts,
/// `rendering/sliver_grid.dart:346-530`).
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum SliverGridDelegate {
    /// A fixed number of tiles across (Flutter
    /// `SliverGridDelegateWithFixedCrossAxisCount`).
    FixedCrossAxisCount {
        /// Tiles across the cross axis (`0` reads as `1`).
        cross_axis_count: usize,
        /// Gap between rows in logical pixels.
        main_axis_spacing_px: f32,
        /// Gap between columns in logical pixels.
        cross_axis_spacing_px: f32,
        /// Child cross-axis/main-axis ratio (`<= 0` reads as `1.0`).
        child_aspect_ratio: f32,
        /// Explicit tile main-axis extent, overriding the ratio.
        main_axis_extent_px: Option<f32>,
    },
    /// As many tiles across as fit under a maximum tile cross extent
    /// (Flutter `SliverGridDelegateWithMaxCrossAxisExtent`).
    MaxCrossAxisExtent {
        /// Maximum tile cross-axis extent in logical pixels.
        max_cross_axis_extent_px: f32,
        /// Gap between rows in logical pixels.
        main_axis_spacing_px: f32,
        /// Gap between columns in logical pixels.
        cross_axis_spacing_px: f32,
        /// Child cross-axis/main-axis ratio (`<= 0` reads as `1.0`).
        child_aspect_ratio: f32,
        /// Explicit tile main-axis extent, overriding the ratio.
        main_axis_extent_px: Option<f32>,
    },
}

/// Resolved tile geometry for one cross-axis extent (Flutter
/// `SliverGridLayout` regular tiles).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SliverGridLayout {
    /// Tiles across the cross axis (at least `1`).
    pub cross_axis_count: usize,
    /// Distance between row leading edges.
    pub main_axis_stride_px: f32,
    /// Distance between column leading edges.
    pub cross_axis_stride_px: f32,
    /// Tile extent along the main axis.
    pub child_main_axis_extent_px: f32,
    /// Tile extent along the cross axis.
    pub child_cross_axis_extent_px: f32,
    /// Gap between rows (kept for row/range math).
    pub main_axis_spacing_px: f32,
}

impl SliverGridDelegate {
    /// Resolves the tile layout for `cross_axis_extent`
    /// (Flutter's `getLayout` formulas, `sliver_grid.dart:396-401`
    /// and `:504-518`).
    #[must_use]
    pub fn layout(self, cross_axis_extent: f32) -> SliverGridLayout {
        let cross = sane_extent(cross_axis_extent);
        let (count, spacing_main, spacing_cross, ratio, main_extent) = match self {
            Self::FixedCrossAxisCount {
                cross_axis_count,
                main_axis_spacing_px,
                cross_axis_spacing_px,
                child_aspect_ratio,
                main_axis_extent_px,
            } => (
                cross_axis_count.max(1),
                sane_extent(main_axis_spacing_px),
                sane_extent(cross_axis_spacing_px),
                sane_ratio(child_aspect_ratio),
                main_axis_extent_px.map(sane_extent),
            ),
            Self::MaxCrossAxisExtent {
                max_cross_axis_extent_px,
                main_axis_spacing_px,
                cross_axis_spacing_px,
                child_aspect_ratio,
                main_axis_extent_px,
            } => {
                let count = grid_columns_for_extent(
                    cross,
                    sane_extent(cross_axis_spacing_px),
                    sane_extent(max_cross_axis_extent_px),
                );
                (
                    usize::from(count).max(1),
                    sane_extent(main_axis_spacing_px),
                    sane_extent(cross_axis_spacing_px),
                    sane_ratio(child_aspect_ratio),
                    main_axis_extent_px.map(sane_extent),
                )
            }
        };
        let usable_cross =
            f32::mul_add(spacing_cross, -(usize_to_f32(count) - 1.0), cross).max(0.0);
        let child_cross = usable_cross / usize_to_f32(count);
        let child_main = main_extent.unwrap_or(child_cross / ratio);
        SliverGridLayout {
            cross_axis_count: count,
            main_axis_stride_px: child_main + spacing_main,
            cross_axis_stride_px: child_cross + spacing_cross,
            child_main_axis_extent_px: child_main,
            child_cross_axis_extent_px: child_cross,
            main_axis_spacing_px: spacing_main,
        }
    }
}

/// Sanitises a child aspect ratio (`> 0` stands, else `1.0`).
const fn sane_ratio(value: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        1.0
    }
}

/// Placement of one grid child (Flutter `SliverGridGeometry`,
/// `rendering/sliver_grid.dart:36-90`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SliverGridChildGeometry {
    /// Leading edge along the main axis, relative to the grid.
    pub scroll_offset_px: f32,
    /// Leading edge along the cross axis, relative to the grid.
    pub cross_axis_offset_px: f32,
    /// Child extent along the main axis.
    pub main_axis_extent_px: f32,
    /// Child extent along the cross axis.
    pub cross_axis_extent_px: f32,
}

impl SliverGridChildGeometry {
    /// Trailing main-axis edge (`scroll_offset + main_axis_extent`).
    #[must_use]
    pub const fn trailing_scroll_offset_px(self) -> f32 {
        self.scroll_offset_px + self.main_axis_extent_px
    }
}

/// A regular-tile grid sliver (Flutter `SliverGrid`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SliverGrid {
    /// Tile division delegate.
    pub delegate: SliverGridDelegate,
    /// Number of children.
    pub item_count: usize,
}

impl SliverGrid {
    /// Creates a grid sliver.
    #[must_use]
    pub const fn new(delegate: SliverGridDelegate, item_count: usize) -> Self {
        Self {
            delegate,
            item_count,
        }
    }

    /// Resolved layout at `cross_axis_extent`.
    #[must_use]
    pub fn grid_layout(&self, cross_axis_extent: f32) -> SliverGridLayout {
        self.delegate.layout(cross_axis_extent)
    }

    /// Row count at `cross_axis_extent` (`ceil(count / columns)`).
    #[must_use]
    pub fn row_count(&self, cross_axis_extent: f32) -> usize {
        let columns = self.grid_layout(cross_axis_extent).cross_axis_count.max(1);
        self.item_count.div_ceil(columns)
    }

    /// Geometry of child `index` under `layout`.
    #[must_use]
    pub fn child_geometry(
        &self,
        index: usize,
        layout: SliverGridLayout,
    ) -> SliverGridChildGeometry {
        let columns = layout.cross_axis_count.max(1);
        let row = index / columns;
        let column = index % columns;
        SliverGridChildGeometry {
            scroll_offset_px: usize_to_f32(row) * layout.main_axis_stride_px,
            cross_axis_offset_px: usize_to_f32(column) * layout.cross_axis_stride_px,
            main_axis_extent_px: layout.child_main_axis_extent_px,
            cross_axis_extent_px: layout.child_cross_axis_extent_px,
        }
    }

    /// Item range intersecting the local window
    /// `window_start..window_end` at `cross_axis_extent`
    /// (whole rows, clamped to the count).
    #[must_use]
    pub fn window_range(
        &self,
        cross_axis_extent: f32,
        window_start: f32,
        window_end: f32,
    ) -> Range<usize> {
        let layout = self.grid_layout(cross_axis_extent);
        let window_start = sane_offset(window_start).max(0.0);
        let window_end = sane_offset(window_end).max(0.0);
        if self.item_count == 0 || layout.main_axis_stride_px <= 0.0 || window_end <= window_start {
            return 0..0;
        }
        let first_row = index_from((window_start / layout.main_axis_stride_px).floor());
        let last_row_exclusive = index_from((window_end / layout.main_axis_stride_px).ceil());
        let columns = layout.cross_axis_count.max(1);
        let start = first_row.saturating_mul(columns).min(self.item_count);
        let end = last_row_exclusive
            .saturating_mul(columns)
            .min(self.item_count)
            .max(start);
        start..end
    }
}

impl Sliver for SliverGrid {
    fn scroll_extent(&self, cross_axis_extent: f32) -> f32 {
        let layout = self.grid_layout(cross_axis_extent);
        let rows = self.row_count(cross_axis_extent);
        if rows == 0 {
            return 0.0;
        }
        (usize_to_f32(rows) - 1.0).mul_add(
            layout.main_axis_spacing_px,
            usize_to_f32(rows) * layout.child_main_axis_extent_px,
        )
    }

    fn layout(&self, constraints: &SliverConstraints) -> SliverGeometry {
        let scroll_extent = self.scroll_extent(constraints.cross_axis_extent);
        let paint_extent = constraints.calculate_paint_offset(0.0, scroll_extent);
        let cache_extent = constraints.calculate_cache_offset(0.0, scroll_extent);
        SliverGeometry {
            scroll_extent,
            paint_extent,
            paint_origin: 0.0,
            layout_extent: paint_extent,
            max_paint_extent: scroll_extent,
            max_scroll_obstruction_extent: 0.0,
            cross_axis_extent: None,
            hit_test_extent: paint_extent,
            visible: paint_extent > 0.0,
            // `RenderSliverGrid.performLayout` (`sliver_grid.dart:710-719`).
            has_visual_overflow: scroll_extent > paint_extent
                || constraints.scroll_offset > 0.0
                || constraints.overlap.abs() > 0.0,
            scroll_offset_correction: None,
            cache_extent,
        }
    }

    fn semantic_child_count(&self) -> Option<usize> {
        Some(self.item_count)
    }
}

/// Insets a sliver with leading/trailing main-axis padding and
/// cross-axis padding (Flutter `SliverPadding` /
/// `RenderSliverEdgeInsetsPadding`, `rendering/sliver_padding.dart:108-230`).
///
/// Padding is expressed in *growth-forward* terms (`leading` is the
/// side the sequence grows away from zero, `trailing` the far side),
/// which is the only direction the foundation viewport composes.
/// The inner sliver always exists (Flutter's no-child branch is not
/// modelled — pad an empty `SliverToBoxAdapter` for a pure gap).
#[derive(Clone)]
pub struct SliverPadding {
    /// Main-axis padding before the inner sliver.
    pub leading_px: f32,
    /// Main-axis padding after the inner sliver.
    pub trailing_px: f32,
    /// Cross-axis padding on the leading cross side.
    pub cross_leading_px: f32,
    /// Cross-axis padding on the trailing cross side.
    pub cross_trailing_px: f32,
    /// The wrapped sliver.
    pub inner: Arc<dyn Sliver>,
}

impl SliverPadding {
    /// Main-axis padding total (`leading + trailing`, sanitised).
    #[must_use]
    pub fn main_axis_padding_px(&self) -> f32 {
        sane_extent(self.leading_px) + sane_extent(self.trailing_px)
    }

    /// Cross-axis padding total (sanitised).
    #[must_use]
    pub fn cross_axis_padding_px(&self) -> f32 {
        sane_extent(self.cross_leading_px) + sane_extent(self.cross_trailing_px)
    }
}

impl Sliver for SliverPadding {
    fn scroll_extent(&self, cross_axis_extent: f32) -> f32 {
        let inner_cross = (sane_extent(cross_axis_extent) - self.cross_axis_padding_px()).max(0.0);
        self.main_axis_padding_px() + self.inner.scroll_extent(inner_cross)
    }

    fn layout(&self, constraints: &SliverConstraints) -> SliverGeometry {
        // `RenderSliverEdgeInsetsPadding.performLayout` with
        // `before = leading`, `after = trailing` (forward growth).
        let before = sane_extent(self.leading_px);
        let main_padding = self.main_axis_padding_px();
        let cross_padding = self.cross_axis_padding_px();

        let mut overlap = constraints.overlap;
        if overlap > 0.0 {
            let before_paint = constraints.calculate_paint_offset(0.0, before);
            overlap = (constraints.overlap - before_paint).max(0.0);
        }
        let mut inner_constraints = *constraints;
        inner_constraints.scroll_offset = (constraints.scroll_offset - before).max(0.0);
        inner_constraints.cache_origin = (constraints.cache_origin + before).min(0.0);
        inner_constraints.overlap = overlap;
        inner_constraints.remaining_paint_extent =
            constraints.remaining_paint_extent - constraints.calculate_paint_offset(0.0, before);
        inner_constraints.remaining_cache_extent =
            constraints.remaining_cache_extent - constraints.calculate_cache_offset(0.0, before);
        inner_constraints.cross_axis_extent =
            (constraints.cross_axis_extent - cross_padding).max(0.0);
        inner_constraints.preceding_scroll_extent = before + constraints.preceding_scroll_extent;

        let child = self.inner.layout(&inner_constraints);
        if let Some(correction) = child.scroll_offset_correction {
            return SliverGeometry {
                scroll_offset_correction: Some(correction),
                ..SliverGeometry::ZERO
            };
        }

        let scroll_extent = child.scroll_extent;
        let before_cache = constraints.calculate_cache_offset(0.0, before);
        let after_cache = constraints
            .calculate_cache_offset(before + scroll_extent, main_padding + scroll_extent);
        let after_paint = constraints
            .calculate_paint_offset(before + scroll_extent, main_padding + scroll_extent);
        let before_paint = constraints.calculate_paint_offset(0.0, before);
        let main_cache = before_cache + after_cache;
        let main_paint = before_paint + after_paint;
        let paint_extent = (before_paint
            + child.paint_extent.max(child.layout_extent + after_paint))
        .min(constraints.remaining_paint_extent);
        SliverGeometry {
            paint_origin: child.paint_origin,
            scroll_extent: main_padding + scroll_extent,
            paint_extent,
            layout_extent: (main_paint + child.layout_extent).min(paint_extent),
            cache_extent: (main_cache + child.cache_extent).min(constraints.remaining_cache_extent),
            max_paint_extent: main_padding + child.max_paint_extent,
            max_scroll_obstruction_extent: child.max_scroll_obstruction_extent,
            cross_axis_extent: child.cross_axis_extent,
            hit_test_extent: (main_paint + child.paint_extent)
                .max(before_paint + child.hit_test_extent),
            visible: paint_extent > 0.0,
            has_visual_overflow: child.has_visual_overflow,
            scroll_offset_correction: None,
        }
    }

    fn semantic_child_count(&self) -> Option<usize> {
        self.inner.semantic_child_count()
    }
}

/// One section's outcome in a laid-out sequence.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SliverSectionLayout {
    /// Constraints the section was laid out under.
    pub constraints: SliverConstraints,
    /// Geometry the section reported.
    pub geometry: SliverGeometry,
    /// Layout offset the sequence accumulated for this section
    /// (Flutter `layoutChildSequence`'s `layoutOffset` plus the
    /// section's paint origin; in a reverse pass it accumulates
    /// outward from the forward remaining paint extent). For
    /// spacer positioning use `spacer_offset_px` instead.
    pub layout_offset_px: f32,
    /// Offset of this section's leading edge inside the total
    /// spacer, in sequence (original) order: the cumulative scroll
    /// extents of the sections before it. Unlike
    /// `constraints.preceding_scroll_extent` — which counts outward
    /// from the center in a reverse pass — this is also the
    /// section's position in the foundation viewport's absolutely
    /// positioned content (WP-25-10/SCROLL-01b).
    pub spacer_offset_px: f32,
}

/// The result of laying out a whole sequence.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SliverViewportLayout {
    /// Per-section results, in sequence (original) order.
    pub sections: Vec<SliverSectionLayout>,
    /// Total scroll extent (the sum of section scroll extents).
    pub total_scroll_extent: f32,
    /// Sum of maximum paint extents (the shrink-wrap extent in
    /// Flutter; reported for protocol completeness).
    pub shrink_wrap_extent: f32,
    /// Whether any section reported visual overflow.
    pub has_visual_overflow: bool,
    /// The scroll offset the sequence was finally laid out at, in
    /// Flutter pixels (differs from the input only when a
    /// correction restarted it; negative when reverse content is
    /// scrolled into view in a centered layout).
    pub corrected_scroll_offset: f32,
    /// Smallest scroll extent (Flutter `_minScrollExtent`): the
    /// negated scroll extents of the sections before the center
    /// (`0.0` in a forward-only layout).
    pub min_scroll_extent_px: f32,
    /// Largest scroll extent (Flutter `_maxScrollExtent`): the
    /// scroll extents from the center onward (the total scroll
    /// extent in a forward-only layout).
    pub max_scroll_extent_px: f32,
}

/// Lays out a forward sliver sequence.
///
/// Flutter `RenderViewportBase.layoutChildSequence`
/// (`rendering/viewport.dart:830-910`), with the shrink-wrapping
/// viewport's initial parameters at `correctedOffset >= 0`
/// (`:2190-2199`).
///
/// `cache_extent_px` is the already-resolved per-side cache extent
/// (see `super::virtual_common::resolved_cache_extent_px`). A
/// section reporting a non-zero `scroll_offset_correction`
/// restarts the sequence at the corrected offset (bounded restarts,
/// like Flutter's caller loop).
#[must_use]
pub fn layout_sliver_sequence(
    slivers: &[&dyn Sliver],
    axis_direction: AxisDirection,
    user_scroll_direction: ScrollDirection,
    scroll_offset: f32,
    viewport_main_axis_extent: f32,
    cross_axis_extent: f32,
    cache_extent_px: f32,
) -> SliverViewportLayout {
    let mut corrected = sane_extent(scroll_offset);
    let cross_direction = cross_axis_direction_for(axis_direction);
    let viewport_main = sane_extent(viewport_main_axis_extent);
    let cache = sane_extent(cache_extent_px);
    // Sixteen bounded restarts plus one final pass, mirroring the
    // pre-generalization fallback (a still-correcting final pass
    // reports an empty layout at the corrected offset).
    for restart in 0..17 {
        // Initial parameters (`viewport.dart:2190-2199` at offset >= 0).
        let params = SequencePassParams {
            growth_direction: GrowthDirection::Forward,
            scroll_offset_px: corrected,
            overlap_px: 0.0,
            layout_offset_px: 0.0,
            remaining_paint_extent_px: viewport_main,
            remaining_cache_extent_px: f32::mul_add(2.0, cache, viewport_main),
            cache_origin_px: -cache,
        };
        match layout_sequence_pass(
            slivers,
            axis_direction,
            cross_direction,
            user_scroll_direction,
            viewport_main_axis_extent,
            cross_axis_extent,
            params,
        ) {
            SequencePassOutcome::Done {
                mut sections,
                total_scroll_extent_px,
                shrink_wrap_extent_px,
                has_visual_overflow,
            } => {
                let mut spacer_offset = 0.0_f32;
                for section in &mut sections {
                    section.spacer_offset_px = spacer_offset;
                    spacer_offset += section.geometry.scroll_extent;
                }
                return SliverViewportLayout {
                    sections,
                    total_scroll_extent: total_scroll_extent_px,
                    shrink_wrap_extent: shrink_wrap_extent_px,
                    has_visual_overflow,
                    corrected_scroll_offset: corrected,
                    min_scroll_extent_px: 0.0,
                    max_scroll_extent_px: total_scroll_extent_px,
                };
            }
            SequencePassOutcome::Correction(correction) => {
                let next = sane_extent(corrected + correction);
                if restart == 16 || (next - corrected).abs() <= GEOMETRY_TOLERANCE {
                    break;
                }
                corrected = next;
            }
        }
    }
    SliverViewportLayout {
        corrected_scroll_offset: corrected,
        ..SliverViewportLayout::default()
    }
}

/// Initial parameters of one `layoutChildSequence` pass (Flutter
/// `rendering/viewport.dart:809-828`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct SequencePassParams {
    /// Growth direction of the pass.
    pub growth_direction: GrowthDirection,
    /// Scroll offset remaining for the first sliver of the pass.
    pub scroll_offset_px: f32,
    /// Initial overlap (`maxPaintOffset` seed minus layout offset).
    pub overlap_px: f32,
    /// Layout offset the first sliver starts at.
    pub layout_offset_px: f32,
    /// Paint extent remaining for the whole pass.
    pub remaining_paint_extent_px: f32,
    /// Cache extent remaining for the whole pass.
    pub remaining_cache_extent_px: f32,
    /// Cache origin of the first sliver (`<= 0.0`).
    pub cache_origin_px: f32,
}

/// Outcome of one `layoutChildSequence` pass (sections in pass
/// order, with `spacer_offset_px` still at its `0.0` placeholder —
/// the caller assembles the original-order offsets).
pub(super) enum SequencePassOutcome {
    /// The pass completed without a correction.
    Done {
        /// Per-section results, in pass order.
        sections: Vec<SliverSectionLayout>,
        /// Sum of the pass's scroll extents.
        total_scroll_extent_px: f32,
        /// Sum of the pass's maximum paint extents.
        shrink_wrap_extent_px: f32,
        /// Whether any section reported visual overflow.
        has_visual_overflow: bool,
    },
    /// The first non-zero correction a section reported.
    Correction(f32),
}

/// One pass of `layoutChildSequence` (`rendering/viewport.dart:830-910`),
/// in either growth direction.
#[allow(
    clippy::too_many_arguments,
    reason = "viewport sequence parameters threaded through one pass"
)]
pub(super) fn layout_sequence_pass(
    slivers: &[&dyn Sliver],
    axis_direction: AxisDirection,
    cross_axis_direction: AxisDirection,
    user_scroll_direction: ScrollDirection,
    viewport_main_axis_extent: f32,
    cross_axis_extent: f32,
    params: SequencePassParams,
) -> SequencePassOutcome {
    let viewport_main = sane_extent(viewport_main_axis_extent);
    let cross = sane_extent(cross_axis_extent);
    let initial_layout_offset = sane_offset(params.layout_offset_px);
    let adjusted_user_direction =
        apply_growth_direction_to_scroll_direction(user_scroll_direction, params.growth_direction);
    let mut remaining_cache = sane_extent(params.remaining_cache_extent_px);
    let mut cache_origin = sane_offset(params.cache_origin_px).min(0.0);
    let mut scroll_offset = sane_extent(params.scroll_offset_px);
    let mut preceding_scroll_extent = 0.0_f32;
    let mut layout_offset = initial_layout_offset;
    let mut max_paint_offset = layout_offset + sane_offset(params.overlap_px);
    let mut sections = Vec::with_capacity(slivers.len());
    let mut shrink_wrap_extent = 0.0_f32;
    let mut has_visual_overflow = false;

    for sliver in slivers {
        let sliver_scroll_offset = if scroll_offset <= 0.0 {
            0.0
        } else {
            scroll_offset
        };
        let corrected_cache_origin = cache_origin.max(-sliver_scroll_offset);
        let cache_correction = cache_origin - corrected_cache_origin;
        let constraints = SliverConstraints {
            axis_direction,
            growth_direction: params.growth_direction,
            user_scroll_direction: adjusted_user_direction,
            scroll_offset: sliver_scroll_offset,
            preceding_scroll_extent,
            overlap: max_paint_offset - layout_offset,
            remaining_paint_extent: (params.remaining_paint_extent_px - layout_offset
                + initial_layout_offset)
                .max(0.0),
            cross_axis_extent: cross,
            cross_axis_direction,
            viewport_main_axis_extent: viewport_main,
            remaining_cache_extent: (remaining_cache + cache_correction).max(0.0),
            cache_origin: corrected_cache_origin,
        };
        let geometry = sliver.layout(&constraints);
        if let Some(correction) = geometry.scroll_offset_correction
            && correction.abs() > 0.0
        {
            return SequencePassOutcome::Correction(correction);
        }
        let effective_layout_offset = layout_offset + geometry.paint_origin;
        max_paint_offset = max_paint_offset.max(effective_layout_offset + geometry.paint_extent);
        scroll_offset -= geometry.scroll_extent;
        preceding_scroll_extent += geometry.scroll_extent;
        layout_offset += geometry.layout_extent;
        if geometry.cache_extent.abs() > 0.0 {
            remaining_cache -= geometry.cache_extent - cache_correction;
            cache_origin = (corrected_cache_origin + geometry.cache_extent).min(0.0);
        }
        shrink_wrap_extent += geometry.max_paint_extent;
        has_visual_overflow = has_visual_overflow || geometry.has_visual_overflow;
        sections.push(SliverSectionLayout {
            constraints,
            geometry,
            layout_offset_px: effective_layout_offset,
            spacer_offset_px: 0.0,
        });
    }

    SequencePassOutcome::Done {
        sections,
        total_scroll_extent_px: preceding_scroll_extent,
        shrink_wrap_extent_px: shrink_wrap_extent,
        has_visual_overflow,
    }
}
