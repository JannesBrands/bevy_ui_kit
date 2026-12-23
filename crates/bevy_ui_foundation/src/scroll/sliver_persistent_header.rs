//! Persistent-header sliver protocol (Flutter
//! `RenderSliverPersistentHeader` family,
//! `rendering/sliver_persistent_header.dart`; found-scroll-sliver
//! WP-25-2/SCROLL-01a).
//!
//! A persistent header is a one-child sliver that shrinks its child
//! as the viewport scrolls to its leading edge, then behaves per its
//! mode.
//!
//! The child shrinks from [`SliverPersistentHeader::max_extent`]
//! towards [`SliverPersistentHeader::min_extent`].
//!
//! [`PersistentHeaderMode`] is the `pinned`/`floating` flag pair of
//! Flutter's `SliverPersistentHeader` widget
//! (`widgets/sliver_persistent_header.dart:125-175`):
//!
//! * `Scrolling` — shrinks to the minimum, then scrolls off with
//!   the content (Flutter `RenderSliverScrollingPersistentHeader`).
//! * `Pinned` — shrinks to the minimum, then sticks to the
//!   viewport's leading edge while following slivers paint
//!   underneath it (the `overlap` the viewport hands them).
//! * `Floating` — scrolls off like `Scrolling`, but immediately
//!   reveals again when the user scrolls back towards the start
//!   (its *effective* scroll offset trails the actual one).
//! * `FloatingPinned` — reveals like `Floating`, but sticks at
//!   the minimum extent instead of scrolling off.
//!
//! Persistent headers paint from their layout paint position
//! rather than their spacer slot.
//!
//! The placement helper descends through [`SliverSection::Padding`]
//! layers with the same constraint adjustment
//! `RenderSliverEdgeInsetsPadding` applies (`sliver_padding.dart`
//! inner-constraints math).
//!
//! A padded header (including a floating one) resolves against its
//! inner scroll offset, and its padding is accounted for in the
//! container offset.
//!
//! Reverse-*growth* headers (before a center sliver) use the
//! mirrored Flutter paint formula: the effective growth axis is
//! flipped (`applyGrowthDirectionToAxisDirection`), whose absolute
//! paint offset is `viewport - effectiveLayoutOffset - child`.
//!
//! The pinned header sticks to that leading edge
//! (`rendering/viewport.dart:1268,1845,1896`,
//! `rendering/sliver_persistent_header.dart:421-447`; SCROLL-33/
//! WP-28-1).
//!
//! The geometry functions here are direct ports of the Flutter
//! `performLayout` bodies (`sliver_persistent_header.dart:367-447,
//! 582-599,813-837`).
//!
//! The child extent follows `layoutChild` (`:220-253`):
//! `max(minExtent, maxExtent - shrinkOffset)` with
//! `shrinkOffset = min(scrollOffset, maxExtent)`.
//!
//! The viewport composition in `super::sliver_view` places the one
//! child at [`PersistentHeaderLayout::child_main_axis_position_px`]
//! with [`PersistentHeaderLayout::child_extent_px`].
//!
//! It also passes
//! [`PersistentHeaderLayout::shrink_offset_px`] /
//! [`PersistentHeaderLayout::overlaps_content`] to the section's
//! build factory.
//!
//! Those are the delegate inputs of Flutter's
//! `SliverPersistentHeaderDelegate.build`
//! (`widgets/sliver_persistent_header.dart:25-45`).
//!
//! Floating modes are history-dependent: Flutter keeps an
//! *effective* scroll offset on the render object.
//!
//! Here that state is [`FloatingHeaderState`], updated once per
//! frame by the sliver sync from the actual per-section scroll
//! offset and the user's scroll direction.
//!
//! That update is the `performLayout` port at
//! `sliver_persistent_header.dart:651-691`.
//!
//! The plain [`Sliver`] implementation is the stateless
//! first-layout fallback (`effective = actual`, Flutter's `else`
//! branch).
//!
//! It serves the scrolling/pinned modes and direct protocol use.
//!
//! Options (SCROLL-02): the optional stretch, snap and show-on-screen
//! configurations live in `super::sliver_persistent_header_options`.
//!
//! They mirror Flutter's `OverScrollHeaderStretchConfiguration`,
//! `FloatingHeaderSnapConfiguration` and
//! `PersistentHeaderShowOnScreenConfiguration`.
//!
//! Stretch consumes the
//! viewport's leading overscroll (which the sync passes as a negative
//! overlap when bouncing), firing the configured trigger once when
//! the distance crosses its threshold.
//!
//! Floating headers animate their effective scroll offset to
//! `0.0`/`maxExtent` on scroll stop with the snap curve and duration.
//!
//! The section factory is re-invoked
//! when the build inputs (`shrinkOffset`, `overlapsContent`) change
//! and the optional `shouldRebuild` predicate admits it.
//!
//! Without a predicate it is re-invoked on every change. This
//! matches Flutter's delegate rebuild contract.

use super::notifications::ScrollDirection;
use super::sliver::GrowthDirection;
use super::sliver::Sliver;
use super::sliver::SliverConstraints;
use super::sliver::SliverGeometry;
use super::sliver::SliverPadding;
use super::sliver::apply_growth_direction_to_scroll_direction;
use super::sliver::sane_extent;
use super::sliver::sane_offset;
use super::sliver_paint::nested_header;
use super::sliver_paint::nested_header_snap_configuration;
use super::sliver_paint::nested_header_stretch_configuration;
use super::sliver_persistent_header_options::FloatingHeaderSnapConfiguration;
use super::sliver_persistent_header_options::advance_stretch_trigger;
use super::sliver_sync::SliverSectionRuntime;
use super::sliver_view::SliverSection;
use crate::motion::EasingCurve;
use crate::numeric::{non_negative_or, positive_or};
use std::sync::Arc;

/// Which of the four Flutter persistent-header behaviours a
/// header runs (the `pinned`/`floating` flag pair of
/// `SliverPersistentHeader`, `widgets/sliver_persistent_header.dart:128-175`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum PersistentHeaderMode {
    /// Shrinks to `minExtent`, then scrolls off (`pinned: false,
    /// floating: false`).
    #[default]
    Scrolling,
    /// Shrinks to `minExtent`, then sticks to the leading edge.
    Pinned,
    /// Scrolls off, but reveals immediately on reverse user
    /// scroll.
    Floating,
    /// Reveals on reverse user scroll, but sticks at `minExtent`.
    FloatingPinned,
}

impl PersistentHeaderMode {
    /// The mode for a `pinned`/`floating` flag pair (Flutter's
    /// widget `build` dispatch).
    #[must_use]
    pub const fn from_flags(pinned: bool, floating: bool) -> Self {
        match (pinned, floating) {
            (true, true) => Self::FloatingPinned,
            (true, false) => Self::Pinned,
            (false, true) => Self::Floating,
            (false, false) => Self::Scrolling,
        }
    }

    /// Whether the header sticks to the viewport's leading edge
    /// once shrunk.
    #[must_use]
    pub const fn pinned(self) -> bool {
        matches!(self, Self::Pinned | Self::FloatingPinned)
    }

    /// Whether the header reveals on reverse user scroll.
    #[must_use]
    pub const fn floating(self) -> bool {
        matches!(self, Self::Floating | Self::FloatingPinned)
    }

    /// Whether the header's layout depends on scroll history
    /// (the floating family).
    #[must_use]
    pub const fn is_floating(self) -> bool {
        self.floating()
    }
}

/// A persistent-header sliver's extents and mode (Flutter's
/// `SliverPersistentHeaderDelegate.minExtent`/`maxExtent` plus
/// the widget's `pinned`/`floating` flags).
///
/// Extents are sanitised at construction: non-finite or negative
/// values read as `0.0`, and `minExtent` is clamped down to
/// `maxExtent` (Flutter asserts `minExtent <= maxExtent`,
/// `rendering/sliver_persistent_header.dart:233-242`; the port
/// clamps instead of asserting).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SliverPersistentHeader {
    /// Smallest extent the header shrinks to, in logical pixels.
    pub min_extent_px: f32,
    /// Extent of the fully expanded header, in logical pixels.
    pub max_extent_px: f32,
    /// Whether the header sticks to the leading edge once shrunk.
    pub pinned: bool,
    /// Whether the header reveals on reverse user scroll.
    pub floating: bool,
    /// Whether leading overscroll stretches the header child
    /// (presence of a stretch configuration on the section; see
    /// `super::sliver_persistent_header_options`).
    pub stretch: bool,
}

impl SliverPersistentHeader {
    /// Creates a scrolling (non-pinned, non-floating) header.
    #[must_use]
    pub const fn new(min_extent_px: f32, max_extent_px: f32) -> Self {
        Self::with_mode(min_extent_px, max_extent_px, false, false)
    }

    /// Creates a header from the `pinned`/`floating` flags.
    #[must_use]
    pub const fn with_mode(
        min_extent_px: f32,
        max_extent_px: f32,
        pinned: bool,
        floating: bool,
    ) -> Self {
        let max_extent_px = sane_extent(max_extent_px);
        Self {
            min_extent_px: sane_extent(min_extent_px).min(max_extent_px),
            max_extent_px,
            pinned,
            floating,
            stretch: false,
        }
    }

    /// Enables or disables leading-overscroll stretch for this
    /// header (builder-style).
    #[must_use]
    pub const fn with_stretch(mut self, stretch: bool) -> Self {
        self.stretch = stretch;
        self
    }

    /// Creates a pinned header.
    #[must_use]
    pub const fn pinned(min_extent_px: f32, max_extent_px: f32) -> Self {
        Self::with_mode(min_extent_px, max_extent_px, true, false)
    }

    /// Creates a floating header.
    #[must_use]
    pub const fn floating(min_extent_px: f32, max_extent_px: f32) -> Self {
        Self::with_mode(min_extent_px, max_extent_px, false, true)
    }

    /// Creates a floating-pinned header.
    #[must_use]
    pub const fn floating_pinned(min_extent_px: f32, max_extent_px: f32) -> Self {
        Self::with_mode(min_extent_px, max_extent_px, true, true)
    }

    /// Sanitised minimum extent (`minExtent`).
    #[must_use]
    pub const fn min_extent(self) -> f32 {
        let max = sane_extent(self.max_extent_px);
        sane_extent(self.min_extent_px).min(max)
    }

    /// Sanitised maximum extent (`maxExtent`).
    #[must_use]
    pub const fn max_extent(self) -> f32 {
        sane_extent(self.max_extent_px)
    }

    /// The behaviour mode for this header's flags.
    #[must_use]
    pub const fn mode(self) -> PersistentHeaderMode {
        PersistentHeaderMode::from_flags(self.pinned, self.floating)
    }

    /// Delegate shrink input for a scroll offset (`layoutChild`'s
    /// `min(scrollOffset, maxExtent)`,
    /// `sliver_persistent_header.dart:221`).
    #[must_use]
    pub const fn shrink_offset_for(self, scroll_offset_px: f32) -> f32 {
        sane_extent(scroll_offset_px).min(self.max_extent())
    }

    /// Child main-axis extent at `shrink_offset_px`
    /// (`max(minExtent, maxExtent - shrinkOffset)`, `:250`).
    #[must_use]
    pub const fn child_extent_for_shrink(self, shrink_offset_px: f32) -> f32 {
        let shrink = sane_extent(shrink_offset_px).min(self.max_extent());
        (self.max_extent() - shrink).max(self.min_extent())
    }

    /// Child extent including Flutter's `layoutChild` stretch growth.
    ///
    /// When stretch is enabled and the actual
    /// `constraints.scrollOffset` is zero, the child's maximum extent
    /// gains `constraints.overlap.abs()`
    /// (`sliver_persistent_header.dart:244-253`).
    fn child_extent_for_layout(
        self,
        constraints: &SliverConstraints,
        shrink_offset_px: f32,
    ) -> f32 {
        let base = self.child_extent_for_shrink(shrink_offset_px);
        if self.stretch && constraints.scroll_offset == 0.0 {
            base + sane_extent(constraints.overlap.abs())
        } else {
            base
        }
    }

    /// Geometry stretch added to `maxPaintExtent`
    /// (`updateGeometry`'s `constraints.overlap.abs()` when stretch is
    /// enabled, `sliver_persistent_header.dart:369-372,436-440,584-
    /// 599,826-830`).
    const fn geometry_stretch(self, constraints: &SliverConstraints) -> f32 {
        if self.stretch {
            sane_extent(constraints.overlap.abs())
        } else {
            0.0
        }
    }

    /// Stateless layout (scrolling/pinned geometry; floating
    /// modes use `effective = actual`, the first-layout fallback).
    #[must_use]
    pub fn layout_header(self, constraints: &SliverConstraints) -> PersistentHeaderLayout {
        self.layout_resolved(constraints, constraints.scroll_offset)
    }

    /// Layout with an explicit effective scroll offset (the
    /// floating family's history input; ignored by the
    /// scrolling/pinned modes, which use the actual offset).
    #[must_use]
    pub fn layout_resolved(
        self,
        constraints: &SliverConstraints,
        effective_scroll_offset_px: f32,
    ) -> PersistentHeaderLayout {
        match self.mode() {
            PersistentHeaderMode::Scrolling => self.layout_scrolling(constraints),
            PersistentHeaderMode::Pinned => self.layout_pinned(constraints),
            PersistentHeaderMode::Floating => {
                self.layout_floating(constraints, effective_scroll_offset_px)
            }
            PersistentHeaderMode::FloatingPinned => {
                self.layout_floating_pinned(constraints, effective_scroll_offset_px)
            }
        }
    }

    /// `RenderSliverScrollingPersistentHeader.updateGeometry`
    /// (`sliver_persistent_header.dart:367-385`).
    fn layout_scrolling(self, constraints: &SliverConstraints) -> PersistentHeaderLayout {
        let max_extent = self.max_extent();
        let remaining_paint_extent = sane_extent(constraints.remaining_paint_extent);
        let scroll_offset = sane_offset(constraints.scroll_offset);
        let paint_extent_raw = max_extent - scroll_offset;
        let paint_extent = paint_extent_raw.clamp(0.0, remaining_paint_extent);
        let shrink = self.shrink_offset_for(scroll_offset);
        let child_extent = self.child_extent_for_layout(constraints, shrink);
        let stretch = self.geometry_stretch(constraints);
        PersistentHeaderLayout {
            geometry: SliverGeometry {
                scroll_extent: max_extent,
                paint_extent,
                paint_origin: constraints.overlap.min(0.0),
                layout_extent: paint_extent,
                max_paint_extent: max_extent + stretch,
                max_scroll_obstruction_extent: 0.0,
                cross_axis_extent: None,
                hit_test_extent: paint_extent,
                visible: paint_extent > 0.0,
                has_visual_overflow: true,
                scroll_offset_correction: None,
                cache_extent: constraints.calculate_cache_offset(0.0, max_extent),
            },
            child_extent_px: child_extent,
            child_main_axis_position_px: if stretch > 0.0 {
                0.0
            } else {
                (paint_extent_raw - child_extent).min(0.0)
            },
            shrink_offset_px: shrink,
            overlaps_content: false,
            effective_scroll_offset_px: sane_extent(constraints.scroll_offset),
            stretch_offset_px: stretch,
        }
    }

    /// `RenderSliverPinnedPersistentHeader.performLayout`
    /// (`sliver_persistent_header.dart:421-447`).
    fn layout_pinned(self, constraints: &SliverConstraints) -> PersistentHeaderLayout {
        let max_extent = self.max_extent();
        let remaining_paint_extent = sane_extent(constraints.remaining_paint_extent);
        let effective_remaining =
            (remaining_paint_extent - sane_offset(constraints.overlap)).max(0.0);
        let scroll_offset = sane_offset(constraints.scroll_offset);
        let layout_extent = (max_extent - scroll_offset).clamp(0.0, effective_remaining);
        let shrink = self.shrink_offset_for(scroll_offset);
        let child_extent = self.child_extent_for_layout(constraints, shrink);
        let stretch = self.geometry_stretch(constraints);
        let paint_extent = child_extent.min(effective_remaining);
        PersistentHeaderLayout {
            geometry: SliverGeometry {
                scroll_extent: max_extent,
                paint_extent,
                paint_origin: sane_offset(constraints.overlap),
                layout_extent,
                max_paint_extent: max_extent + stretch,
                max_scroll_obstruction_extent: self.min_extent(),
                cross_axis_extent: None,
                hit_test_extent: paint_extent,
                visible: paint_extent > 0.0,
                has_visual_overflow: true,
                scroll_offset_correction: None,
                cache_extent: if layout_extent > 0.0 {
                    -constraints.cache_origin + layout_extent
                } else {
                    layout_extent
                },
            },
            child_extent_px: child_extent,
            child_main_axis_position_px: 0.0,
            shrink_offset_px: shrink,
            overlaps_content: constraints.overlap > 0.0,
            effective_scroll_offset_px: sane_extent(constraints.scroll_offset),
            stretch_offset_px: stretch,
        }
    }

    /// `RenderSliverFloatingPersistentHeader.updateGeometry`
    /// (`sliver_persistent_header.dart:582-599`) at the effective
    /// offset the history state resolved.
    fn layout_floating(
        self,
        constraints: &SliverConstraints,
        effective_scroll_offset_px: f32,
    ) -> PersistentHeaderLayout {
        let max_extent = self.max_extent();
        let remaining_paint_extent = sane_extent(constraints.remaining_paint_extent);
        let effective = sane_extent(effective_scroll_offset_px);
        let paint_extent_raw = max_extent - effective;
        let paint_extent = paint_extent_raw.clamp(0.0, remaining_paint_extent);
        let layout_extent = (max_extent - sane_offset(constraints.scroll_offset))
            .clamp(0.0, remaining_paint_extent);
        let shrink = self.shrink_offset_for(effective);
        let child_extent = self.child_extent_for_layout(constraints, shrink);
        let stretch = self.geometry_stretch(constraints);
        PersistentHeaderLayout {
            geometry: SliverGeometry {
                scroll_extent: max_extent,
                paint_extent,
                paint_origin: constraints.overlap.min(0.0),
                layout_extent,
                max_paint_extent: max_extent + stretch,
                max_scroll_obstruction_extent: 0.0,
                cross_axis_extent: None,
                hit_test_extent: paint_extent,
                visible: paint_extent > 0.0,
                has_visual_overflow: true,
                scroll_offset_correction: None,
                cache_extent: layout_extent,
            },
            child_extent_px: child_extent,
            child_main_axis_position_px: if stretch > 0.0 {
                0.0
            } else {
                (paint_extent_raw - child_extent).min(0.0)
            },
            shrink_offset_px: shrink,
            overlaps_content: effective < constraints.scroll_offset,
            effective_scroll_offset_px: effective,
            stretch_offset_px: stretch,
        }
    }

    /// `RenderSliverFloatingPinnedPersistentHeader.updateGeometry`
    /// (`sliver_persistent_header.dart:812-837`).
    fn layout_floating_pinned(
        self,
        constraints: &SliverConstraints,
        effective_scroll_offset_px: f32,
    ) -> PersistentHeaderLayout {
        let max_extent = self.max_extent();
        let min_extent = self.min_extent();
        let remaining_paint_extent = sane_extent(constraints.remaining_paint_extent);
        let effective = sane_extent(effective_scroll_offset_px);
        let min_allowed = if remaining_paint_extent > min_extent {
            min_extent
        } else {
            remaining_paint_extent
        };
        let paint_extent = (max_extent - effective).clamp(min_allowed, remaining_paint_extent);
        let layout_extent =
            (max_extent - sane_offset(constraints.scroll_offset)).clamp(0.0, paint_extent);
        let shrink = self.shrink_offset_for(effective);
        let child_extent = self.child_extent_for_layout(constraints, shrink);
        let stretch = self.geometry_stretch(constraints);
        PersistentHeaderLayout {
            geometry: SliverGeometry {
                scroll_extent: max_extent,
                paint_extent,
                paint_origin: constraints.overlap.min(0.0),
                layout_extent,
                max_paint_extent: max_extent + stretch,
                max_scroll_obstruction_extent: min_extent,
                cross_axis_extent: None,
                hit_test_extent: paint_extent,
                visible: paint_extent > 0.0,
                has_visual_overflow: true,
                scroll_offset_correction: None,
                cache_extent: layout_extent,
            },
            child_extent_px: child_extent,
            child_main_axis_position_px: 0.0,
            shrink_offset_px: shrink,
            overlaps_content: effective < constraints.scroll_offset,
            effective_scroll_offset_px: effective,
            stretch_offset_px: stretch,
        }
    }
}

impl Sliver for SliverPersistentHeader {
    fn scroll_extent(&self, _cross_axis_extent: f32) -> f32 {
        self.max_extent()
    }

    fn layout(&self, constraints: &SliverConstraints) -> SliverGeometry {
        self.layout_header(constraints).geometry
    }

    fn semantic_child_count(&self) -> Option<usize> {
        Some(1)
    }
}

/// A persistent header resolved against a floating history.
///
/// The sync pass builds one per floating section per frame so the
/// stateless sequence layout paints the reveal geometry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ResolvedSliverPersistentHeader {
    /// The header's extents and mode.
    pub header: SliverPersistentHeader,
    /// Effective scroll offset from [`FloatingHeaderState`].
    pub effective_scroll_offset_px: f32,
}

/// Builds the effective sliver tree for a section whose header was
/// resolved against a floating history (possibly wrapped in padding
/// layers, WP-26-8/SCROLL-33).
///
/// The header leaf becomes a [`ResolvedSliverPersistentHeader`] and
/// each padding layer
/// re-wraps it in a pure [`SliverPadding`], so the sequence
/// layout's padding adjustment reaches the header with its
/// effective offset.
///
/// Returns `None` when the section holds no resolved header (the
/// caller then lays out the section itself).
#[must_use]
pub(super) fn resolved_header_tree(
    section: &SliverSection,
    resolved: Option<ResolvedSliverPersistentHeader>,
) -> Option<Box<dyn Sliver>> {
    match section {
        SliverSection::PersistentHeader { .. } => {
            resolved.map(|header| Box::new(header) as Box<dyn Sliver>)
        }
        SliverSection::Padding {
            leading_px,
            trailing_px,
            cross_leading_px,
            cross_trailing_px,
            inner,
        } => resolved_header_tree(inner, resolved).map(|boxed| {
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
        | SliverSection::MeasuredList { .. }
        | SliverSection::Grid { .. } => None,
    }
}

impl Sliver for ResolvedSliverPersistentHeader {
    fn scroll_extent(&self, cross_axis_extent: f32) -> f32 {
        self.header.scroll_extent(cross_axis_extent)
    }

    fn layout(&self, constraints: &SliverConstraints) -> SliverGeometry {
        self.header
            .layout_resolved(constraints, self.effective_scroll_offset_px)
            .geometry
    }

    fn semantic_child_count(&self) -> Option<usize> {
        Some(1)
    }
}

/// One header layout: protocol geometry plus child placement.
///
/// The viewport composition needs the delegate inputs too:
/// `layoutChild`'s child size/position and the
/// `build(shrinkOffset, overlapsContent)` arguments.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PersistentHeaderLayout {
    /// Protocol geometry for the sequence pass.
    pub geometry: SliverGeometry,
    /// Child main-axis extent (`childExtent`).
    pub child_extent_px: f32,
    /// Child leading edge relative to the sliver's paint origin,
    /// along the scroll axis (`childMainAxisPosition`; negative
    /// when the child is partially scrolled off).
    pub child_main_axis_position_px: f32,
    /// Delegate `shrinkOffset` input.
    pub shrink_offset_px: f32,
    /// Delegate `overlapsContent` input.
    pub overlaps_content: bool,
    /// Effective scroll offset the geometry was resolved at
    /// (the actual offset except in the floating family).
    pub effective_scroll_offset_px: f32,
    /// Stretch added by leading overscroll (`0.0` without a stretch
    /// configuration or overlap; equals `constraints.overlap.abs()`).
    pub stretch_offset_px: f32,
}

/// History state of one floating header (Flutter's
/// `_effectiveScrollOffset`/`_lastActualScrollOffset`/
/// `_lastStartedScrollDirection`,
/// `sliver_persistent_header.dart:522-533`).
///
/// Updated once per layout from the section's actual scroll
/// offset; see [`FloatingHeaderState::update_effective_scroll_offset`].
/// One instance per floating section lives on its sync runtime;
/// the scrolling/pinned modes never read it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FloatingHeaderState {
    effective_scroll_offset_px: f32,
    last_actual_scroll_offset_px: Option<f32>,
    last_started_scroll_direction: Option<ScrollDirection>,
    /// Whether a snap/show-on-screen animation is advancing the
    /// effective offset (`_controller` running in Flutter).
    snap_active: bool,
    /// Whether a completed snap holds its target effective offset
    /// until the actual scroll offset changes or scrolling resumes.
    snap_hold: bool,
    /// Actual scroll offset the snap hold belongs to.
    snap_hold_actual_px: f32,
    snap_from_px: f32,
    snap_to_px: f32,
    snap_elapsed_secs: f32,
    snap_duration_secs: f32,
    snap_curve: EasingCurve,
    /// Whether the owning scroll view reported active scrolling on
    /// the previous frame (drives the scroll-stop snap start).
    was_scrolling: bool,
    /// Negative leading overlap mirrored from the viewport for
    /// stretch geometry (zero outside leading overscroll).
    viewport_overlap_px: f32,
    /// Previous stretch distance for the trigger crossing rule.
    last_stretch_offset_px: f32,
}

impl FloatingHeaderState {
    /// Creates a fresh history (no layout yet).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            effective_scroll_offset_px: 0.0,
            last_actual_scroll_offset_px: None,
            last_started_scroll_direction: None,
            snap_active: false,
            snap_hold: false,
            snap_hold_actual_px: 0.0,
            snap_from_px: 0.0,
            snap_to_px: 0.0,
            snap_elapsed_secs: 0.0,
            snap_duration_secs: 0.0,
            snap_curve: EasingCurve::Linear,
            was_scrolling: false,
            viewport_overlap_px: 0.0,
            last_stretch_offset_px: 0.0,
        }
    }

    /// Effective scroll offset from the last update (`0.0`
    /// before the first layout).
    #[must_use]
    pub const fn effective_scroll_offset_px(self) -> f32 {
        self.effective_scroll_offset_px
    }

    /// Actual scroll offset seen at the last update (`None`
    /// before the first layout).
    #[must_use]
    pub const fn last_actual_scroll_offset_px(self) -> Option<f32> {
        self.last_actual_scroll_offset_px
    }

    /// Records the direction scrolling started in (Flutter's
    /// `updateScrollStartDirection`, called when the scroll
    /// position starts scrolling). The sync pass also refreshes
    /// it from every non-idle user direction (see
    /// [`Self::update_effective_scroll_offset`]).
    pub const fn update_scroll_start_direction(&mut self, direction: ScrollDirection) {
        self.last_started_scroll_direction = Some(direction);
    }

    /// Whether a snap or show-on-screen animation is currently
    /// advancing the effective scroll offset.
    #[must_use]
    pub const fn snap_active(self) -> bool {
        self.snap_active
    }

    /// Whether a completed animation is holding its target effective
    /// offset until scrolling resumes or the actual offset changes.
    #[must_use]
    pub const fn snap_holding(self) -> bool {
        self.snap_hold
    }

    /// Target effective offset of the running/held snap animation, if
    /// any.
    #[must_use]
    pub const fn snap_target_px(self) -> Option<f32> {
        if self.snap_active || self.snap_hold {
            Some(self.snap_to_px)
        } else {
            None
        }
    }

    /// Mirrored leading viewport overlap in logical pixels (`<= 0.0`;
    /// `0.0` outside overscroll) used as the stretch geometry input.
    #[must_use]
    pub const fn viewport_overlap_px(self) -> f32 {
        self.viewport_overlap_px
    }

    /// Sets the mirrored leading viewport overlap (sync bookkeeping;
    /// hosts should leave this to the sliver sync).
    pub(super) const fn set_viewport_overlap_px(&mut self, overlap_px: f32) {
        self.viewport_overlap_px = overlap_px;
    }

    /// Whether any layout has updated the history yet.
    #[must_use]
    pub const fn has_layout(self) -> bool {
        self.last_actual_scroll_offset_px.is_some()
    }

    /// Effective offset to resolve a layout at `actual` offset:
    /// the tracked effective offset once history exists, else
    /// the actual offset (Flutter's first-layout branch).
    #[must_use]
    pub const fn effective_for_layout(self, actual_scroll_offset_px: f32) -> f32 {
        if self.has_layout() {
            self.effective_scroll_offset_px
        } else {
            sane_extent(actual_scroll_offset_px)
        }
    }

    /// Advances the history for a new actual offset and returns the
    /// new effective offset.
    ///
    /// A direct port of
    /// `RenderSliverFloatingPersistentHeader.performLayout`
    /// (`sliver_persistent_header.dart:651-691`, without the snap
    /// animation; see [`Self::advance_scroll_frame`] for the full
    /// frame step):
    ///
    /// * first layout: effective = actual;
    /// * otherwise the header trails the actual offset by the
    ///   frame delta, clamped to `0.0..=actual`; revealing
    ///   (delta > 0, scrolling back) is only honoured when the
    ///   user direction — or the direction scrolling started
    ///   in — is `Forward` (towards smaller offsets), and a
    ///   revealed-beyond-max header is first pulled back to
    ///   `maxExtent`.
    ///
    /// `max_extent_px` is the header's sanitised maximum extent.
    /// A non-idle `user_direction` refreshes the started
    /// direction first (the port's per-frame stand-in for
    /// Flutter's is-scrolling-start callback).
    pub fn update_effective_scroll_offset(
        &mut self,
        actual_scroll_offset_px: f32,
        user_direction: ScrollDirection,
        max_extent_px: f32,
    ) -> f32 {
        self.snap_active = false;
        self.snap_hold = false;
        let actual = sane_extent(actual_scroll_offset_px);
        let max_extent = sane_extent(max_extent_px);
        if user_direction != ScrollDirection::Idle {
            self.last_started_scroll_direction = Some(user_direction);
        }
        let tracked = match self.last_actual_scroll_offset_px {
            Some(last_actual)
                if actual < last_actual || self.effective_scroll_offset_px < max_extent =>
            {
                let mut delta = last_actual - actual;
                let allow_expansion = user_direction == ScrollDirection::Forward
                    || self.last_started_scroll_direction == Some(ScrollDirection::Forward);
                if allow_expansion {
                    if self.effective_scroll_offset_px > max_extent {
                        self.effective_scroll_offset_px = max_extent;
                    }
                } else if delta > 0.0 {
                    delta = 0.0;
                }
                sane_offset(self.effective_scroll_offset_px - delta).clamp(0.0, actual)
            }
            _ => actual,
        };
        self.effective_scroll_offset_px = tracked;
        self.last_actual_scroll_offset_px = Some(actual);
        tracked
    }

    /// Starts a snap tween toward `0.0` (forward/reveal direction) or
    /// `maxExtent` (reverse/hide direction), mirroring Flutter's
    /// `maybeStartSnapAnimation` (`sliver_persistent_header.dart:626-
    /// 642`). Returns whether a tween was started; idle directions
    /// and already-settled headers are no-ops.
    pub fn maybe_start_snap(
        &mut self,
        snap: FloatingHeaderSnapConfiguration,
        direction: ScrollDirection,
        max_extent_px: f32,
    ) -> bool {
        let max_extent = sane_extent(max_extent_px);
        let current = self.effective_scroll_offset_px;
        match direction {
            ScrollDirection::Idle => return false,
            ScrollDirection::Forward if current <= 0.0 => return false,
            ScrollDirection::Reverse if current >= max_extent => return false,
            _ => {}
        }
        let target = if direction == ScrollDirection::Forward {
            0.0
        } else {
            max_extent
        };
        if (target - current).abs() <= 1e-6 {
            return false;
        }
        self.start_effective_animation(target, snap.sanitized_duration_secs(), snap.curve);
        self.snap_hold_actual_px = self
            .last_actual_scroll_offset_px
            .unwrap_or(self.snap_hold_actual_px);
        true
    }

    /// Stops any running/held snap animation (Flutter's
    /// `maybeStopSnapAnimation`, called when scrolling resumes).
    pub const fn stop_snap(&mut self) {
        self.snap_active = false;
        self.snap_hold = false;
    }

    /// Advances the running snap tween by `dt_secs` seconds. Returns
    /// `true` while the animation is still running; on completion the
    /// effective offset lands exactly on the target and enters the
    /// hold state.
    pub fn advance_snap(&mut self, dt_secs: f32) -> bool {
        if !self.snap_active {
            return false;
        }
        let dt = non_negative_or(dt_secs, 0.0);
        self.snap_elapsed_secs = sane_offset(self.snap_elapsed_secs + dt);
        let duration = self.snap_duration_secs;
        let progress = if duration <= 0.0 {
            1.0
        } else {
            (self.snap_elapsed_secs / duration).clamp(0.0, 1.0)
        };
        let eased = self.snap_curve.ease(progress);
        self.effective_scroll_offset_px =
            (self.snap_to_px - self.snap_from_px).mul_add(eased, self.snap_from_px);
        if progress >= 1.0 {
            self.effective_scroll_offset_px = self.snap_to_px;
            self.snap_active = false;
            self.snap_hold = true;
            false
        } else {
            true
        }
    }

    /// Starts a show-on-screen expansion animation toward a target
    /// effective scroll offset (resolved by the caller).
    ///
    /// Mirrors Flutter's
    /// `_updateAnimation(duration, maxExtent - targetExtent, curve)`
    /// (`sliver_persistent_header.dart:752-761`).
    pub fn start_show_on_screen_expansion(
        &mut self,
        target_scroll_offset_px: f32,
        duration_secs: f32,
        curve: EasingCurve,
    ) {
        self.start_effective_animation(sane_extent(target_scroll_offset_px), duration_secs, curve);
        self.snap_hold_actual_px = self
            .last_actual_scroll_offset_px
            .unwrap_or(self.snap_hold_actual_px);
    }

    /// One full floating-header frame step combining scroll activity,
    /// scroll-stop snapping and the effective-offset history:
    ///
    /// * while `scroll_active`: stops any snap, updates the history
    ///   and records the start direction;
    /// * on the scroll-stop transition: starts the configured snap
    ///   toward the last non-idle direction;
    /// * while a snap/show-on-screen animation runs or holds: advances
    ///   the tween with `dt_secs` and keeps the animated effective
    ///   offset (an actual-offset change cancels the hold);
    /// * otherwise: the plain [`Self::update_effective_scroll_offset`]
    ///   history step.
    ///
    /// Returns the effective offset to lay the header out at.
    #[allow(
        clippy::fn_params_excessive_bools,
        reason = "scroll_active and the optional snap config mirror Flutter's isScrollingNotifier and snapConfiguration inputs"
    )]
    pub fn advance_scroll_frame(
        &mut self,
        actual_scroll_offset_px: f32,
        user_direction: ScrollDirection,
        max_extent_px: f32,
        scroll_active: bool,
        dt_secs: f32,
        snap: Option<FloatingHeaderSnapConfiguration>,
    ) -> f32 {
        let actual = sane_extent(actual_scroll_offset_px);
        let max_extent = sane_extent(max_extent_px);
        if user_direction != ScrollDirection::Idle {
            self.last_started_scroll_direction = Some(user_direction);
        }
        if scroll_active {
            self.stop_snap();
            self.was_scrolling = true;
            return self.update_effective_scroll_offset(actual, user_direction, max_extent);
        }
        if self.was_scrolling {
            self.was_scrolling = false;
            if let Some(snap) = snap {
                let direction = self
                    .last_started_scroll_direction
                    .unwrap_or(ScrollDirection::Idle);
                let _ = self.maybe_start_snap(snap, direction, max_extent);
            }
        }
        let actual_moved = self
            .last_actual_scroll_offset_px
            .is_some_and(|last| (last - actual).abs() > 1e-4);
        if (self.snap_active || self.snap_hold) && actual_moved {
            self.stop_snap();
        }
        if self.snap_active {
            self.advance_snap(dt_secs);
            return self.effective_for_layout(actual);
        }
        if self.snap_hold {
            return self.effective_for_layout(actual);
        }
        self.update_effective_scroll_offset(actual, user_direction, max_extent)
    }

    /// Begins a new effective-offset animation (snap or show-on-screen
    /// expansion); zero/negative/non-finite durations settle
    /// immediately into the hold state.
    fn start_effective_animation(&mut self, to_px: f32, duration_secs: f32, curve: EasingCurve) {
        let to = sane_extent(to_px);
        let from = self.effective_scroll_offset_px;
        if (to - from).abs() <= 1e-6 {
            self.effective_scroll_offset_px = to;
            self.snap_active = false;
            self.snap_hold = false;
            return;
        }
        let duration = positive_or(duration_secs, 0.0);
        self.snap_from_px = from;
        self.snap_to_px = to;
        self.snap_elapsed_secs = 0.0;
        self.snap_duration_secs = duration;
        self.snap_curve = curve;
        if duration <= 0.0 {
            self.effective_scroll_offset_px = to;
            self.snap_active = false;
            self.snap_hold = true;
        } else {
            self.snap_active = true;
            self.snap_hold = false;
        }
    }
}

/// Advances every floating header's history to the clamped global
/// spacer `window_offset_px` and returns the resolved header slivers
/// aligned with `sections` (`None` outside floating headers).
///
/// Forward-growth sections see `max(0, window - preceding)`
/// as their actual scroll offset.
///
/// Reverse-growth sections (before the center) see
/// `max(0, spacer_bottom - (window + viewport))`, the
/// `RenderViewport._attemptLayout` reverse pass scroll offset
/// (`rendering/viewport.dart:1834-1856`), each reduced by the
/// enclosing leading padding (WP-26-8/SCROLL-33).
///
/// Reverse-growth sections also receive their growth-flipped user
/// scroll direction (`applyGrowthDirectionToScrollDirection`,
/// `rendering/sliver.dart:180-188`, applied in
/// `rendering/viewport.dart:825,849`; SCROLL-35/WP-29-1), so a
/// floating header before the center reveals on gestures toward the
/// flipped leading edge.
///
/// Runs exactly once per frame, after clamping; the probe pass never
/// touches the history.
///
/// SCROLL-02 additions: `scroll_active`/`dt_secs` drive the floating
/// snap animation through
/// [`FloatingHeaderState::advance_scroll_frame`].
///
/// `leading_overscroll_px` feeds the leading header's stretch
/// geometry (mirrored as a negative overlap on its runtime state) and
/// the configured stretch trigger hook.
#[allow(
    clippy::too_many_arguments,
    reason = "viewport geometry inputs threaded into the header history pass"
)]
#[must_use]
pub(super) fn resolve_floating_headers(
    sections: &[SliverSection],
    base_slivers: &[&dyn Sliver],
    runtimes: &mut [SliverSectionRuntime],
    window_offset_px: f32,
    viewport_main: f32,
    viewport_cross: f32,
    center_index: Option<usize>,
    user_direction: ScrollDirection,
    scroll_active: bool,
    dt_secs: f32,
    leading_overscroll_px: f32,
) -> Vec<Option<ResolvedSliverPersistentHeader>> {
    let leading_overscroll = sane_extent(leading_overscroll_px);
    let mut preceding = 0.0_f32;
    let mut resolved: Vec<Option<ResolvedSliverPersistentHeader>> = vec![None; sections.len()];
    for (index, section) in sections.iter().enumerate() {
        // Preceding extents come from the effective slivers (a
        // measured section's harvested total, not its estimate).
        let extent = base_slivers
            .get(index)
            .map_or(0.0, |sliver| sliver.scroll_extent(viewport_cross));
        let growth_reverse = center_index.is_some_and(|center| index < center);
        let outer_actual = if growth_reverse {
            sane_extent((preceding + extent) - (window_offset_px + viewport_main))
        } else {
            sane_extent(window_offset_px - preceding)
        };
        let section_user_direction = if growth_reverse {
            apply_growth_direction_to_scroll_direction(user_direction, GrowthDirection::Reverse)
        } else {
            user_direction
        };
        if let Some(nested) = nested_header(section)
            && let Some(runtime) = runtimes.get_mut(index)
        {
            let header = nested.header;
            let actual = sane_extent(outer_actual - nested.leading_px);
            // Leading overscroll stretches the first forward-growth
            // persistent header only (the overlap the viewport hands
            // the leading child in Flutter's negative-offset pass).
            let is_leading = preceding <= 1e-4 && !growth_reverse;
            let stretch_px = if header.stretch && is_leading {
                leading_overscroll
            } else {
                0.0
            };
            runtime.header_state.set_viewport_overlap_px(-stretch_px);
            if let Some(stretch_config) = nested_header_stretch_configuration(section) {
                let previous = runtime.header_state.last_stretch_offset_px;
                runtime.header_state.last_stretch_offset_px =
                    advance_stretch_trigger(stretch_config, previous, stretch_px);
            } else {
                runtime.header_state.last_stretch_offset_px = 0.0;
            }
            if header.mode().is_floating() {
                let snap = nested_header_snap_configuration(section);
                let effective = runtime.header_state.advance_scroll_frame(
                    actual,
                    section_user_direction,
                    header.max_extent(),
                    scroll_active,
                    dt_secs,
                    snap,
                );
                if let Some(slot) = resolved.get_mut(index) {
                    *slot = Some(ResolvedSliverPersistentHeader {
                        header,
                        effective_scroll_offset_px: effective,
                    });
                }
            }
        }
        preceding += extent;
    }
    resolved
}

#[cfg(test)]
mod tests {
    use super::SliverPersistentHeader;
    use crate::scroll::SliverConstraints;

    #[test]
    fn persistent_header_layout_survives_nan_and_negative_remaining_extent() {
        let bad_nan = SliverConstraints {
            remaining_paint_extent: f32::NAN,
            ..SliverConstraints::default()
        };
        let bad_neg = SliverConstraints {
            remaining_paint_extent: -10.0,
            ..SliverConstraints::default()
        };
        // Defective overlap/offset must not poison stretch geometry
        // or the floating-pinned clamp bounds either (FND-05).
        let bad_overlap = SliverConstraints {
            remaining_paint_extent: 80.0,
            overlap: f32::NAN,
            scroll_offset: f32::NAN,
            ..SliverConstraints::default()
        };
        for header in [
            SliverPersistentHeader::new(40.0, 100.0),
            SliverPersistentHeader::pinned(40.0, 100.0),
            SliverPersistentHeader::floating(40.0, 100.0),
            SliverPersistentHeader::floating_pinned(40.0, 100.0),
            SliverPersistentHeader::pinned(40.0, 100.0).with_stretch(true),
            SliverPersistentHeader::floating_pinned(40.0, 100.0).with_stretch(true),
        ] {
            for constraints in [bad_nan, bad_neg, bad_overlap] {
                let layout = header.layout_header(&constraints);
                assert!(layout.geometry.paint_extent.is_finite());
                assert!(layout.geometry.paint_extent >= 0.0);
                assert!(layout.geometry.layout_extent.is_finite());
                assert!(layout.geometry.layout_extent >= 0.0);
                assert!(layout.child_extent_px.is_finite());
                assert!(layout.geometry.max_paint_extent.is_finite());
                assert!(layout.geometry.cache_extent.is_finite());
                assert!(layout.geometry.paint_origin.is_finite());
            }
        }
    }
}
