//! Backend-neutral layout primitives.
//!
//! These types describe Material Design 3 layout intent without referencing a concrete UI
//! backend. The default `bevy_ui` adapter translates them into [`bevy::ui::Node`] values.

use crate::foundations::theme::LayoutDirection;
use crate::{f32_to_usize, usize_to_f32};
use bevy::ecs::component::Component;
use bevy::math::Vec2;
use std::ops::Range;

/// How a child participates in its parent's main or cross axis.
///
/// `Fit` uses the intrinsic content size, `Grow` fills the available space, `Fixed` requests an
/// absolute size in density-independent pixels, and `Percent` requests a fraction of the parent
/// extent (`50.0` means fifty percent).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[non_exhaustive]
pub enum Md3SizeMode {
    /// Use the intrinsic size of the content.
    #[default]
    Fit,
    /// Grow into the space offered by the parent.
    Grow,
    /// Request a fixed length in density-independent pixels.
    Fixed(f32),
    /// Request a length relative to the parent extent, expressed as a percentage.
    Percent(f32),
}

impl Md3SizeMode {
    /// Returns `true` for [`Md3SizeMode::Grow`].
    #[must_use]
    pub const fn is_grow(self) -> bool {
        matches!(self, Self::Grow)
    }

    /// Returns `true` when the mode has a resolvable non-intrinsic length.
    ///
    /// Both [`Md3SizeMode::Fixed`] and [`Md3SizeMode::Percent`] carry an explicit value, while
    /// [`Md3SizeMode::Fit`] and [`Md3SizeMode::Grow`] are resolved by the layout engine.
    #[must_use]
    pub const fn is_explicit(self) -> bool {
        matches!(self, Self::Fixed(_) | Self::Percent(_))
    }

    /// Returns the mode with its payload sanitised for layout.
    ///
    /// Negative lengths clamp to `0.0` and non-finite payloads collapse to
    /// `0.0` (a zero fixed/percent request), so a corrupt spec can never
    /// hand `NaN` or negative lengths to the layout engine. The builders
    /// and the `bevy_ui` backend apply this; direct struct literals should
    /// call it (or go through the builders) too.
    #[must_use]
    pub const fn sanitized(self) -> Self {
        match self {
            Self::Fixed(dp) => Self::Fixed(sanitize_length(dp)),
            Self::Percent(percent) => Self::Percent(sanitize_length(percent)),
            Self::Fit | Self::Grow => self,
        }
    }
}

/// Sanitises one explicit length: non-finite or negative → `0.0`.
const fn sanitize_length(length_dp: f32) -> f32 {
    if length_dp.is_finite() {
        length_dp.max(0.0)
    } else {
        0.0
    }
}

/// Main axis direction of a layout container.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Md3Direction {
    /// Lay children out from left to right (respecting the active layout direction).
    #[default]
    Row,
    /// Lay children out from top to bottom.
    Column,
    /// Lay children out from right to left.
    ///
    /// This is the reversed-row axis list surfaces use to mirror their slot
    /// order in right-to-left locales (Flutter's `RenderListTile` mirrors
    /// leading/trailing positions from `textDirection`,
    /// `list_tile.dart:1668-1685`): the first child packs against the right
    /// (start) edge instead of the left one.
    RowReverse,
    /// Lay children out from bottom to top.
    ///
    /// The vertical counterpart of [`Self::RowReverse`]: hosts select it
    /// explicitly for reversed vertical stacks (the Md3 backend does not
    /// auto-mirror RTL; foundation widgets own direction mirroring).
    ColumnReverse,
}

impl Md3Direction {
    /// Returns `true` for [`Md3Direction::RowReverse`].
    #[must_use]
    pub const fn is_reversed_row(self) -> bool {
        matches!(self, Self::RowReverse)
    }

    /// Returns `true` for [`Md3Direction::ColumnReverse`].
    #[must_use]
    pub const fn is_reversed_column(self) -> bool {
        matches!(self, Self::ColumnReverse)
    }

    /// Returns `true` for the horizontal axes ([`Md3Direction::Row`] and
    /// [`Md3Direction::RowReverse`]).
    #[must_use]
    pub const fn is_row(self) -> bool {
        matches!(self, Self::Row | Self::RowReverse)
    }

    /// Returns `true` for the vertical axes ([`Md3Direction::Column`] and
    /// [`Md3Direction::ColumnReverse`]).
    #[must_use]
    pub const fn is_column(self) -> bool {
        matches!(self, Self::Column | Self::ColumnReverse)
    }
}

/// Cross-axis alignment and main-axis distribution of children.
///
/// The same enum is used for [`Md3LayoutSpec::justify`] (main axis) and
/// [`Md3LayoutSpec::align`] (cross axis). Backends map unsupported combinations to the closest
/// native value.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Md3Align {
    /// Pack children at the start of the axis.
    #[default]
    Start,
    /// Center children along the axis.
    Center,
    /// Pack children at the end of the axis.
    End,
    /// Stretch children to fill the axis.
    Stretch,
    /// Distribute children with equal space between them.
    SpaceBetween,
}

/// Overflow behaviour of a layout container.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Md3Overflow {
    /// Let content paint outside the container bounds.
    #[default]
    Visible,
    /// Clip content at the container bounds without scrolling.
    Clip,
    /// Clip on the horizontal axis and scroll horizontally.
    ScrollX,
    /// Clip on the vertical axis and scroll vertically.
    ScrollY,
    /// Clip on both axes and scroll in both directions.
    ScrollBoth,
}

impl Md3Overflow {
    /// Returns `true` when the container exposes a scrollable axis.
    #[must_use]
    pub const fn is_scrollable(self) -> bool {
        matches!(self, Self::ScrollX | Self::ScrollY | Self::ScrollBoth)
    }

    /// Returns `true` when overflowing content is clipped (including scroll variants).
    #[must_use]
    pub const fn clips(self) -> bool {
        !matches!(self, Self::Visible)
    }
}

/// Painting layer of a UI subtree.
///
/// Higher layers are drawn above lower ones. The concrete integer mapping is exposed through
/// [`Md3ZLayer::z_index`] so that backends and tests agree on a stable ordering.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Md3ZLayer {
    /// Regular in-flow content.
    #[default]
    Content,
    /// Floating elements such as FABs and tooltips attached to content.
    Floating,
    /// Overlay surfaces such as menus and popovers.
    Overlay,
    /// Full-screen scrim behind modal dialogs and modal sheets.
    ModalScrim,
    /// Tooltip layer, painted above all other layers.
    Tooltip,
}

impl Md3ZLayer {
    /// Returns the backend-neutral stacking order for this layer.
    #[must_use]
    pub const fn z_index(self) -> i32 {
        match self {
            Self::Content => 0,
            Self::Floating => 1,
            Self::Overlay => 2,
            Self::ModalScrim => 3,
            Self::Tooltip => 4,
        }
    }
}

/// Four-sided inset values in density-independent pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Md3EdgeInsets {
    /// Inset from the top edge.
    pub top: f32,
    /// Inset from the right edge.
    pub right: f32,
    /// Inset from the bottom edge.
    pub bottom: f32,
    /// Inset from the left edge.
    pub left: f32,
}

impl Md3EdgeInsets {
    /// Zero insets on every side.
    pub const ZERO: Self = Self::all(0.0);

    /// Creates insets with independent values for each side.
    #[must_use]
    pub const fn new(top: f32, right: f32, bottom: f32, left: f32) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }

    /// Creates the same inset on all four sides.
    #[must_use]
    pub const fn all(value: f32) -> Self {
        Self::new(value, value, value, value)
    }

    /// Creates insets with separate vertical and horizontal values.
    #[must_use]
    pub const fn axes(vertical: f32, horizontal: f32) -> Self {
        Self::new(vertical, horizontal, vertical, horizontal)
    }

    /// Returns the sum of the left and right insets.
    #[must_use]
    pub const fn horizontal(self) -> f32 {
        self.left + self.right
    }

    /// Returns the sum of the top and bottom insets.
    #[must_use]
    pub const fn vertical(self) -> f32 {
        self.top + self.bottom
    }

    /// Resolves these physical insets for a writing direction: RTL
    /// swaps the left/right edges, LTR is the identity. Mirrors
    /// Flutter's `EdgeInsetsDirectional.resolve`
    /// (`painting/edge_insets.dart`).
    ///
    /// This is the directional-resolution entry point for consumer
    /// insets (WP-10): the viewport's physical
    /// `foundations::breakpoints::SafeAreaInsets` deliberately has no
    /// `resolve` — notch/system insets stay physical, and only
    /// logical start/end padding mirrors with the text direction.
    /// Values are passed through unsanitised, like every other
    /// [`Md3EdgeInsets`] constructor; callers needing clamped edges
    /// sanitise first (see `sanitized_margin` in the card surface).
    #[must_use]
    pub const fn resolve(self, direction: LayoutDirection) -> Self {
        match direction {
            LayoutDirection::Ltr => self,
            LayoutDirection::Rtl => Self::new(self.top, self.left, self.bottom, self.right),
        }
    }

    /// Linearly interpolates every edge towards `other` at `t`
    /// (clamped to `0.0..=1.0`; non-finite counts as `0.0`), mirroring
    /// Flutter's `EdgeInsets.lerp` (`painting/edge_insets.dart`). The
    /// endpoints are exact.
    #[must_use]
    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = if t.is_finite() {
            t.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if t <= 0.0 {
            return self;
        }
        if t >= 1.0 {
            return other;
        }
        let blend = |from: f32, to: f32| (to - from).mul_add(t, from);
        Self::new(
            blend(self.top, other.top),
            blend(self.right, other.right),
            blend(self.bottom, other.bottom),
            blend(self.left, other.left),
        )
    }
}

/// Backend-neutral layout description attached to a UI entity.
///
/// A backend adapter reacts to changes of this component and writes the equivalent native layout
/// properties. Consumers can keep this component as the single source of truth and stay
/// independent of the concrete backend.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3LayoutSpec {
    /// Horizontal size request.
    pub width: Md3SizeMode,
    /// Vertical size request.
    pub height: Md3SizeMode,
    /// Optional lower bound for the width in density-independent pixels.
    pub min_width: Option<f32>,
    /// Optional lower bound for the height in density-independent pixels.
    pub min_height: Option<f32>,
    /// Optional upper bound for the width in density-independent pixels.
    pub max_width: Option<f32>,
    /// Optional upper bound for the height in density-independent pixels.
    pub max_height: Option<f32>,
    /// Main axis direction of the container.
    pub direction: Md3Direction,
    /// Gap between children in density-independent pixels.
    pub gap_dp: f32,
    /// Inner padding of the container.
    pub padding: Md3EdgeInsets,
    /// Main-axis distribution of children.
    pub justify: Md3Align,
    /// Cross-axis alignment of children.
    pub align: Md3Align,
    /// Overflow and scrolling behaviour.
    pub overflow: Md3Overflow,
    /// Painting layer of the subtree.
    pub z_layer: Md3ZLayer,
    /// Whether children may flow onto multiple lines.
    pub wrap: bool,
}

impl Default for Md3LayoutSpec {
    fn default() -> Self {
        Self {
            width: Md3SizeMode::Fit,
            height: Md3SizeMode::Fit,
            min_width: None,
            min_height: None,
            max_width: None,
            max_height: None,
            direction: Md3Direction::Row,
            gap_dp: 0.0,
            padding: Md3EdgeInsets::ZERO,
            justify: Md3Align::Start,
            align: Md3Align::Start,
            overflow: Md3Overflow::Visible,
            z_layer: Md3ZLayer::Content,
            wrap: false,
        }
    }
}

impl Md3LayoutSpec {
    /// Returns a copy of the specification with a different width request.
    #[must_use]
    pub const fn with_width(mut self, width: Md3SizeMode) -> Self {
        self.width = width.sanitized();
        self
    }

    /// Returns a copy of the specification with a different height request.
    #[must_use]
    pub const fn with_height(mut self, height: Md3SizeMode) -> Self {
        self.height = height.sanitized();
        self
    }

    /// Returns a copy of the specification with a different main axis.
    #[must_use]
    pub const fn with_direction(mut self, direction: Md3Direction) -> Self {
        self.direction = direction;
        self
    }

    /// Returns a copy of the specification with a different child gap in dp.
    ///
    /// Negative and non-finite gaps sanitise to `0.0`.
    #[must_use]
    pub const fn with_gap(mut self, gap_dp: f32) -> Self {
        self.gap_dp = sanitize_length(gap_dp);
        self
    }

    /// Returns a copy of the specification with different inner padding.
    #[must_use]
    pub const fn with_padding(mut self, padding: Md3EdgeInsets) -> Self {
        self.padding = padding;
        self
    }

    /// Returns a copy of the specification with a different main-axis distribution.
    #[must_use]
    pub const fn with_justify(mut self, justify: Md3Align) -> Self {
        self.justify = justify;
        self
    }

    /// Returns a copy of the specification with a different cross-axis alignment.
    #[must_use]
    pub const fn with_align(mut self, align: Md3Align) -> Self {
        self.align = align;
        self
    }

    /// Returns a copy of the specification with a different overflow behaviour.
    #[must_use]
    pub const fn with_overflow(mut self, overflow: Md3Overflow) -> Self {
        self.overflow = overflow;
        self
    }

    /// Returns a copy of the specification with a different painting layer.
    #[must_use]
    pub const fn with_z_layer(mut self, z_layer: Md3ZLayer) -> Self {
        self.z_layer = z_layer;
        self
    }

    /// Returns a copy of the specification with wrapping enabled or disabled.
    #[must_use]
    pub const fn with_wrap(mut self, wrap: bool) -> Self {
        self.wrap = wrap;
        self
    }
}

/// Size resolved by the active layout backend.
///
/// The component is written after layout computation and read by Core systems that need the
/// actual rendered extent, for example ripple aspect ratio, popover placement, or the virtual
/// list window. Values are logical pixels (density-independent).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq)]
pub struct Md3MeasuredSize(
    /// Resolved width and height in logical pixels.
    pub Vec2,
);

impl Md3MeasuredSize {
    /// Creates a measured size from the resolved width and height.
    #[must_use]
    pub const fn new(size: Vec2) -> Self {
        Self(size)
    }

    /// A measured size of zero.
    #[must_use]
    pub const fn zero() -> Self {
        Self(Vec2::ZERO)
    }

    /// Returns the resolved size.
    #[must_use]
    pub const fn size(self) -> Vec2 {
        self.0
    }
}

/// Scroll viewport declaration shared by every layout backend.
///
/// Since WP-2/A-16, [`Md3ScrollViewport::offset`] is a pure *host input*:
/// the desired scroll offset in logical pixels, written by hosts and by
/// Md3's own drivers (tab-strip centring, carousel drags). The default
/// `bevy_ui` backend projects it into `bevy_ui::ScrollPosition`
/// (`apply_bevy_ui_scroll_offset_system`); it is **not** a mirror of the
/// live position any more — no system writes it back from the backend.
/// The live rendered offset is read from `bevy_ui::ScrollPosition` /
/// `bevy_ui_foundation::ScrollViewState` at the use site (Flutter's
/// `ScrollPosition.pixels` likewise lives on the position, not on a
/// mirrored widget state, `scrollable.dart:560`). Core systems own the
/// content extents; the backend keeps [`Md3ScrollViewport::viewport_size`]
/// measured from layout. That keeps scrolling, clipping, and
/// virtualization consistent across backends with exactly one writer
/// per position.
///
/// WP-13/SCROLL-17 completes the consolidation on the foundation
/// engine: every Md3 scroll root spawns the foundation bundle
/// (`ScrollViewState` + `ScrollPosition` + `ScrollConfig` from
/// `material_scroll_config`, plus the foundation drag observers), so
/// wheel/drag/fling/notifications/keyboard all run through
/// `bevy_ui_foundation::scroll` — never the stock `ScrollArea` wheel
/// path. Hosts that need the live position read
/// `ScrollViewState::offset` (or drive it via `ScrollTo`); writing
/// this struct's `offset` remains the declarative host-input path.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq)]
pub struct Md3ScrollViewport {
    /// Desired scroll offset input in logical pixels, increasing from
    /// the top-left corner. Written by hosts/drivers; projected into
    /// the backend scroll position, never mirrored back.
    pub offset: Vec2,
    /// Total size of the scrollable content in logical pixels.
    pub content_size: Vec2,
    /// Size of the visible viewport in logical pixels. Kept measured
    /// from layout by the backend sync (derived, not host input).
    pub viewport_size: Vec2,
    /// Whether the backend may rubber-band beyond the legal range while dragging.
    ///
    /// Read at spawn only (WP-13): Md3 spawn sites translate it into
    /// the root's `ScrollConfig.physics` (`Bouncing` when set, the
    /// Material clamping preset otherwise). Flipping it on a live
    /// viewport only changes the backend offset projection; mutate
    /// the root's `ScrollConfig` for a live physics change.
    pub bounce: bool,
}

impl Md3ScrollViewport {
    /// Creates a viewport from the content and viewport extents.
    #[must_use]
    pub const fn new(content_size: Vec2, viewport_size: Vec2) -> Self {
        Self {
            offset: Vec2::ZERO,
            content_size,
            viewport_size,
            bounce: false,
        }
    }

    /// Maximum legal scroll offset before clamping.
    #[must_use]
    pub fn max_offset(&self) -> Vec2 {
        (self.content_size - self.viewport_size).max(Vec2::ZERO)
    }

    /// Returns [`Md3ScrollViewport::offset`] clamped to the legal scroll range.
    #[must_use]
    pub fn clamped_offset(&self) -> Vec2 {
        self.offset.clamp(Vec2::ZERO, self.max_offset())
    }

    /// Clamps [`Md3ScrollViewport::offset`] in place to the legal scroll range.
    ///
    /// Backends that support rubber-banding should only call this once a drag gesture ends.
    pub fn clamp_offset(&mut self) {
        self.offset = self.clamped_offset();
    }
}

/// Virtualization window for long lists, menus, and search results.
///
/// Keeping this state per list allows a Core system to spawn only the entities that fall into
/// [`Md3VirtualListState::visible_range`], so a list with ten thousand items still costs
/// `O(visible_window)` ECS entities.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Md3VirtualListState {
    /// Total number of items in the logical list.
    pub total_items: usize,
    /// Uniform item height in density-independent pixels.
    pub item_height_dp: f32,
    /// Extra items kept alive before and after the visible window.
    ///
    /// Only consulted when [`Self::overscan_is_explicit`] is set (the
    /// [`Self::new`] constructor and `Md3List::virtualized` set it, so
    /// their windows are unchanged); otherwise the overscan derives
    /// from the pixel cache extent per [`Self::effective_overscan`]
    /// (WP-13/SCROLL-17, mirroring the foundation's
    /// `VirtualListState::effective_overscan`).
    pub overscan: usize,
    /// Whether [`Self::overscan`] was set explicitly, giving it
    /// priority over [`Self::cache_extent_px`].
    pub overscan_is_explicit: bool,
    /// Pixel cache extent beyond each viewport edge (`cacheExtent`,
    /// `rendering/viewport.dart:294-303`). `None` resolves to
    /// `0.8 × viewport` (Flutter's `ScrollCacheExtent.viewport(0.8)`
    /// default), with the `250 px` fallback when the viewport extent
    /// is `0` — the same resolution the foundation virtual list uses.
    pub cache_extent_px: Option<f32>,
    /// Currently materialized item range.
    pub visible_range: Range<usize>,
}

impl Default for Md3VirtualListState {
    fn default() -> Self {
        Self {
            total_items: 0,
            item_height_dp: 0.0,
            overscan: 0,
            overscan_is_explicit: false,
            cache_extent_px: None,
            visible_range: 0..0,
        }
    }
}

impl Md3VirtualListState {
    /// Creates an inert virtual list state for `total_items` items.
    ///
    /// The `overscan` argument is explicit (it wins over any cache
    /// extent), preserving the historical window arithmetic exactly.
    #[must_use]
    pub const fn new(total_items: usize, item_height_dp: f32, overscan: usize) -> Self {
        Self {
            total_items,
            item_height_dp,
            overscan,
            overscan_is_explicit: true,
            cache_extent_px: None,
            visible_range: 0..0,
        }
    }

    /// Creates a virtual list state whose overscan derives from a
    /// pixel cache extent (WP-13) instead of an explicit item count:
    /// `cache_extent_px` is the `cacheExtent` in logical pixels, or
    /// `None` for Flutter's `0.8 × viewport` / `250 px` resolution.
    #[must_use]
    pub const fn new_with_cache_extent(
        total_items: usize,
        item_height_dp: f32,
        cache_extent_px: Option<f32>,
    ) -> Self {
        Self {
            total_items,
            item_height_dp,
            overscan: 0,
            overscan_is_explicit: false,
            cache_extent_px,
            visible_range: 0..0,
        }
    }

    /// Cache extent in logical pixels after resolution (WP-13):
    /// the configured [`Self::cache_extent_px`] when finite and
    /// non-negative, otherwise `0.8 × viewport_height`
    /// (`ScrollCacheExtent.viewport(0.8)`,
    /// `rendering/viewport.dart:301-303`), with the `250 px`
    /// fallback when the viewport extent is `0`.
    #[must_use]
    pub fn resolved_cache_extent_px(&self, viewport_height_dp: f32) -> f32 {
        match self.cache_extent_px {
            Some(cache) if cache.is_finite() && cache >= 0.0 => cache,
            _ if viewport_height_dp.is_finite() && viewport_height_dp > 0.0 => {
                viewport_height_dp * 0.8
            }
            _ => 250.0,
        }
    }

    /// Overscan items per viewport edge after resolution (WP-13).
    ///
    /// An explicitly set [`Self::overscan`] wins; otherwise the item
    /// count derives from the resolved pixel cache extent:
    /// `ceil(resolved_cache / item_extent)` — the foundation
    /// `VirtualListState::effective_overscan` formula, so small rows
    /// cache a screenful ahead instead of a fixed item count.
    #[must_use]
    pub fn effective_overscan(&self, viewport_height_dp: f32, item_extent_dp: f32) -> usize {
        if self.overscan_is_explicit {
            return self.overscan;
        }
        if !item_extent_dp.is_finite() || item_extent_dp <= 0.0 {
            return self.overscan;
        }
        let cache = self.resolved_cache_extent_px(viewport_height_dp);
        f32_to_usize((cache / item_extent_dp).ceil())
    }

    /// Total scrollable content height in density-independent pixels.
    #[must_use]
    pub const fn content_height_dp(&self) -> f32 {
        usize_to_f32(self.total_items) * self.item_height_dp
    }

    /// Recomputes [`Md3VirtualListState::visible_range`] for the given scroll and viewport.
    ///
    /// `scroll_y` and `viewport_height` are logical pixels. The resulting range already includes
    /// the configured overscan and never exceeds `total_items`. Invalid or degenerate inputs
    /// (zero items, non-positive item height, non-positive viewport) produce an empty range.
    pub fn recompute_visible(&mut self, scroll_y: f32, viewport_height: f32) {
        if self.total_items == 0 || self.item_height_dp <= 0.0 || viewport_height <= 0.0 {
            self.visible_range = 0..0;
            return;
        }

        let scroll_y = scroll_y.max(0.0);
        let first_visible = f32_to_usize((scroll_y / self.item_height_dp).floor());
        let visible_count = f32_to_usize((viewport_height / self.item_height_dp).ceil().max(1.0));
        // WP-13: the overscan derives from the pixel cache extent
        // unless it was set explicitly (see `effective_overscan`).
        let overscan = self.effective_overscan(viewport_height, self.item_height_dp);

        let start = first_visible.saturating_sub(overscan).min(self.total_items);
        let end = first_visible
            .saturating_add(visible_count)
            .saturating_add(overscan)
            .min(self.total_items);

        self.visible_range = start..end;
    }
}

#[cfg(test)]
mod tests {
    use super::{Md3Direction, Md3EdgeInsets, Md3ScrollViewport, Md3VirtualListState};
    use crate::foundations::theme::LayoutDirection;
    use bevy::math::Vec2;

    #[test]
    fn direction_classifies_the_reversed_row_axis() {
        assert!(Md3Direction::RowReverse.is_reversed_row());
        assert!(Md3Direction::RowReverse.is_row());
        assert!(!Md3Direction::Row.is_reversed_row());
        assert!(Md3Direction::Row.is_row());
        assert!(!Md3Direction::Column.is_row());
        assert!(!Md3Direction::Column.is_reversed_row());
    }

    #[test]
    fn edge_insets_resolve_directionally() {
        // Flutter `EdgeInsetsDirectional.resolve`: RTL mirrors the
        // physical left/right edges, LTR is the identity (WP-10 moved
        // this off the physical viewport insets onto the consumer
        // type).
        let insets = Md3EdgeInsets::new(1.0, 2.0, 3.0, 4.0);
        assert_eq!(insets.resolve(LayoutDirection::Ltr), insets);
        assert_eq!(
            insets.resolve(LayoutDirection::Rtl),
            Md3EdgeInsets::new(1.0, 4.0, 3.0, 2.0)
        );
    }

    #[test]
    fn virtual_list_window_includes_overscan() {
        let mut state = Md3VirtualListState {
            total_items: 1_000,
            item_height_dp: 50.0,
            overscan: 2,
            overscan_is_explicit: true,
            cache_extent_px: None,
            visible_range: 0..0,
        };

        state.recompute_visible(500.0, 200.0);

        assert_eq!(state.visible_range, 8..16);
    }

    #[test]
    fn virtual_list_window_derives_overscan_from_cache_extent() {
        // WP-13/SCROLL-17: without an explicit overscan the window
        // derives it from Flutter's `cacheExtent` resolution
        // (`rendering/viewport.dart:301-303`): `0.8 * 200 = 160 px`
        // cache at a 50 px pitch is `ceil(160 / 50) = 4` items. An
        // explicit overscan (the `new` constructor) still wins.
        let mut derived = Md3VirtualListState::new_with_cache_extent(1_000, 50.0, None);
        assert_eq!(derived.effective_overscan(200.0, 50.0), 4);
        derived.recompute_visible(500.0, 200.0);
        // first visible 10, visible count 4, overscan 4 each side.
        assert_eq!(derived.visible_range, 6..18);

        let mut explicit = Md3VirtualListState::new(1_000, 50.0, 2);
        assert_eq!(explicit.effective_overscan(200.0, 50.0), 2);
        explicit.recompute_visible(500.0, 200.0);
        assert_eq!(explicit.visible_range, 8..16);

        // Zero viewport falls back to the 250 px cache extent.
        let fallback = Md3VirtualListState::new_with_cache_extent(1_000, 50.0, None);
        assert_eq!(fallback.resolved_cache_extent_px(0.0), 250.0);
        assert_eq!(fallback.effective_overscan(0.0, 50.0), 5);
    }

    #[test]
    fn virtual_list_window_is_empty_without_items() {
        let mut state = Md3VirtualListState::default();
        state.recompute_visible(120.0, 400.0);

        assert_eq!(state.visible_range, 0..0);
    }

    #[test]
    fn scroll_offset_clamps_to_content_bounds() {
        let mut viewport = Md3ScrollViewport {
            offset: Vec2::new(100.0, 100.0),
            content_size: Vec2::new(50.0, 200.0),
            viewport_size: Vec2::new(100.0, 100.0),
            bounce: false,
        };

        viewport.clamp_offset();

        assert_eq!(viewport.offset, Vec2::new(0.0, 100.0));
    }
}
