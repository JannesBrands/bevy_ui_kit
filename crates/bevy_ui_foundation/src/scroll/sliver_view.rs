//! `CustomScrollView`: the sliver-viewport view on the foundation scroll basis
//! (Flutter `CustomScrollView`, `widgets/scroll_view.dart:515-545`;
//! found-scroll-sliver WP-24-12/SCROLL-01).
//!
//! There is deliberately no second scroll engine and no parallel render object.
//! The root is a regular foundation scroll viewport ([`ScrollViewState`] +
//! [`ScrollPosition`], with wheel/drag/keyboard/scrollbar/notifications all
//! inherited).
//!
//! A spacer node carries the total scroll extent of the laid-out sequence, each
//! section is an absolutely positioned container inside the spacer, and
//! list/grid items are absolutely positioned inside their section: the
//! `VirtualListView` spacer pattern generalized from one list to a sequence.
//!
//! [`super::sliver_sync::sync_sliver_viewport_system`] runs the pure protocol
//! ([`super::sliver::layout_sliver_sequence`]) per frame, writes spacer/section
//! geometry, and reconciles the materialized item window (viewport + cache
//! extent, so entity counts stay bounded for arbitrarily large lists).
//!
//! The position systems in `super::sliver_sync` apply the placements to
//! `Node`s, the same split as the virtual list/grid.
//!
//! Persistent headers (WP-25-2/SCROLL-01a) compose on the same basis.
//! [`SliverSection::PersistentHeader`] runs the pure protocol in
//! `super::sliver_persistent_header` (scrolling / pinned / floating /
//! floating-pinned geometry).
//!
//! The sync tracks each floating header's effective scroll offset from the
//! shared state, and the section container is placed from the layout's paint
//! position plus the global offset.
//!
//! Pinned headers thus stick to the leading edge while following sections
//! scroll underneath: their `overlap` paints beneath the header, and the
//! default `firstIsTop` paint order stamps the header's container above theirs.
//!
//! Centered growth (WP-25-10/SCROLL-01b) also composes on the same basis.
//! [`CustomScrollView::center_sliver`] + [`CustomScrollView::anchor`] run
//! [`super::sliver_centered::layout_sliver_sequence_centered`] (reverse growth
//! before the center, forward from it: Flutter `RenderViewport._attemptLayout`).
//!
//! The sync translates between the foundation window-start offset and Flutter
//! pixels ([`super::sliver_centered::centered_pixels_offset`]).
//!
//! Measured list sections ([`SliverSection::measured_list`]) dead-reckon
//! unmeasured items from an estimated extent and correct the offset once when
//! leading measurements move the cache-window anchor (see
//! `super::sliver_measured`).
//!
//! Paint order, reversed paint, shrink-wrapping and the blank band
//! (WP-26-8/SCROLL-31/32):
//!
//! - Section containers carry the [`SliverPaintOrder`] `ZIndex` ramp. The
//!   default is Flutter's `firstIsTop`, so a pinned header paints above the
//!   sections scrolling underneath it.
//! - A reversed [`AxisDirection`] mirrors section and item placements inside
//!   the total spacer extent and mirrors the painted `ScrollPosition` like the
//!   box views.
//! - The [`CustomScrollView::shrink_wrap`] builder sizes the root to the
//!   laid-out `shrink_wrap_extent`.
//! - A centered view whose reverse content is shorter than `anchor * viewport`
//!   paints the blank band before the first reverse section through the shared
//!   state's past-edge wrapper (see `centered_window_range`).
//!
//! Representation (WP-28-1/SCROLL-31): the shared scroll state keeps Flutter
//! **pixels** for centered views as well.
//!
//! Its offset, `min_extent` and `content_extent` (and therefore metrics,
//! notifications, controller jumps, and restoration) come from the layout's
//! `min_scroll_extent_px`/`max_scroll_extent_px` through Flutter's
//! `applyContentDimensions` bounds (`rendering/viewport.dart:1757-1762`).
//!
//! The spacer is addressed by its window start (`pixels + reverse_total -
//! anchor * viewport`), which the shared state maps onto the paint-clamped
//! [`bevy::ui::ScrollPosition`] (plus the wrapper blank-band translation), so
//! both views of the same offset stay exact and invertible.
//!
//! Persistent headers paint from their layout paint position in both growth
//! directions. Reverse-growth headers (before the center) mirror the Flutter
//! absolute paint offset and pin to their flipped effective-axis leading edge
//! (SCROLL-33/WP-28-1).

use super::config::AxisDirection;
use super::config::ScrollConfig;
use super::control::ControllerId;
use super::control::PrimaryScrollView;
use super::control::ScrollControllerMembership;
use super::observers::register_scroll_drag_observers;
use super::overscroll_indicator::OverscrollIndicator;
use super::overscroll_indicator::OverscrollIndicatorMode;
use super::overscroll_indicator::spawn_overscroll_indicator;
use super::physics::ScrollAxis;
use super::physics::ScrollPhysics;
use super::scrollbar_spawn::ScrollbarSpec;
use super::scrollbar_spawn::spawn_scrollbar;
use super::sliver::Sliver;
use super::sliver::SliverConstraints;
use super::sliver::SliverGeometry;
use super::sliver::SliverGrid;
use super::sliver::SliverGridDelegate;
use super::sliver::SliverPadding;
use super::sliver::SliverToBoxAdapter;
use super::sliver::sane_extent;
use super::sliver::sane_offset;
use super::sliver::standard_box_geometry;
use super::sliver_centered::SliverOffsetMapping;
use super::sliver_centered::centered_totals;
use super::sliver_centered::sane_sliver_anchor;
use super::sliver_extents::SliverItemExtents;
use super::sliver_measured::SliverMeasuredList;
use super::sliver_paint::SliverPaintOrder;
use super::sliver_persistent_header::SliverPersistentHeader;
use super::sliver_persistent_header_options::FloatingHeaderSnapConfiguration;
use super::sliver_persistent_header_options::OverScrollHeaderStretchConfiguration;
use super::sliver_persistent_header_options::PersistentHeaderShowOnScreenConfiguration;
use super::sliver_persistent_header_options::SliverHeaderOptions;
use super::sliver_persistent_header_options::SliverHeaderShouldRebuildFn;
use super::sliver_spawn::InitialSliverLayout;
use super::sliver_spawn::initial_layout_and_reconcile;
use super::sliver_spawn::resolve_sliver_spawn_config;
use super::sliver_spawn::sliver_paint_offset;
use super::sliver_spawn::sliver_scroll_state;
use super::sliver_spawn::spawn_section_containers;
use super::sliver_spawn::spawn_sliver_spacer;
use super::sliver_sync::SliverSectionRuntime;
use super::sliver_sync::SliverViewportState;
use super::sliver_sync::cross_of;
use super::state::ScrollViewState;
use super::view::apply_shrink_wrap;
use super::view::insert_root_pickable;
use super::virtual_common::main_of;
use super::virtual_common::main_vec;
use crate::core::IntoUiElement;
use crate::core::Styled;
use crate::core::UiStyle;
use crate::layout::SafeAreaNode;
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::math::Vec2;
use bevy::ui::FlexDirection;
use bevy::ui::RelativeCursorPosition;
use bevy::ui::ScrollPosition;
use bevy::ui::Val;
use std::sync::Arc;

/// Factory that spawns the single box of a
/// [`SliverSection::Box`] section, parented under the section
/// container by the factory itself.
pub type SliverBoxBuildFn = dyn Fn(&mut Commands, Entity) -> Entity + Send + Sync;

/// Factory that spawns one list/grid item for `index`, parented
/// under the section container by the factory itself (the
/// `VirtualListView` build-fn contract).
pub type SliverItemBuildFn = dyn Fn(usize, &mut Commands, Entity) -> Entity + Send + Sync;

/// Factory spawning a persistent header's single child.
///
/// The two inputs are Flutter's delegate `build` arguments at first
/// materialization (`shrinkOffset`, `overlapsContent`,
/// `widgets/sliver_persistent_header.dart:45`).
///
/// Afterwards the child's placement tracks the shrink every frame, so the
/// factory must not rely on its own main-axis size. It parents the child under
/// the section container itself.
pub type SliverHeaderBuildFn = dyn Fn(f32, bool, &mut Commands, Entity) -> Entity + Send + Sync;

/// One section of a [`CustomScrollView`] sequence.
///
/// Each variant implements the pure [`Sliver`] protocol for its
/// geometry and carries the factory the viewport sync uses to
/// materialize items inside the cache window.
#[derive(Clone)]
#[non_exhaustive]
pub enum SliverSection {
    /// One box of known main-axis extent (Flutter
    /// `SliverToBoxAdapter`).
    Box {
        /// Main-axis extent of the box in logical pixels.
        extent_px: f32,
        /// Factory spawning the box under the section container.
        build_box: Arc<SliverBoxBuildFn>,
    },
    /// Uniform-extent items (Flutter `SliverFixedExtentList`).
    FixedExtentList {
        /// Uniform item extent in logical pixels.
        item_extent_px: f32,
        /// Number of items.
        item_count: usize,
        /// Factory spawning item `index`.
        build_item: Arc<SliverItemBuildFn>,
    },
    /// Items with known per-item extents (Flutter `SliverList` —
    /// extents are supplied up front, not dead-reckoned).
    List {
        /// Main-axis extent of each item in logical pixels.
        item_extents_px: Arc<SliverItemExtents>,
        /// Factory spawning item `index`.
        build_item: Arc<SliverItemBuildFn>,
    },
    /// Items whose extents are measured from the laid-out children
    /// (Flutter `RenderSliverList` dead reckoning, WP-25-10).
    ///
    /// Unmeasured items advance at `estimated_item_extent_px`, the sync
    /// pass harvests each materialized item's laid-out main size into a
    /// prefix cache, and the offset is corrected once when leading
    /// measurements move the cache-window anchor.
    ///
    /// The factory determines each item's main-axis size: the position
    /// system only places its leading edge (cross sizes stay tight, like
    /// every other section).
    ///
    /// Measurement composes through [`Self::Padding`] layers
    /// (WP-26-8/SCROLL-33): the sync resolves the innermost measured list
    /// recursively and the leading pad joins the placements and the total
    /// extent.
    MeasuredList {
        /// Number of items.
        item_count: usize,
        /// Main-axis extent assumed before an item is measured.
        estimated_item_extent_px: f32,
        /// Factory spawning item `index`.
        build_item: Arc<SliverItemBuildFn>,
    },
    /// Regular-tile grid items (Flutter `SliverGrid`).
    Grid {
        /// Tile division delegate.
        delegate: SliverGridDelegate,
        /// Number of items.
        item_count: usize,
        /// Factory spawning item `index`.
        build_item: Arc<SliverItemBuildFn>,
    },
    /// Padding around an inner section (Flutter `SliverPadding`):
    /// `leading`/`trailing` are main-axis, `cross_leading`/
    /// `cross_trailing` cross-axis, in growth-forward terms.
    Padding {
        /// Main-axis padding before the inner section.
        leading_px: f32,
        /// Main-axis padding after the inner section.
        trailing_px: f32,
        /// Cross-axis padding on the leading cross side.
        cross_leading_px: f32,
        /// Cross-axis padding on the trailing cross side.
        cross_trailing_px: f32,
        /// The wrapped section.
        inner: Box<Self>,
    },
    /// A persistent header child that shrinks from `max_extent_px` to
    /// `min_extent_px` at the leading edge (Flutter `SliverPersistentHeader`).
    ///
    /// Pinned headers stick there while following sections scroll underneath;
    /// floating headers reveal on reverse user scroll (see
    /// `super::sliver_persistent_header` for the four modes).
    PersistentHeader {
        /// Smallest extent the header shrinks to, in logical pixels.
        min_extent_px: f32,
        /// Extent of the fully expanded header, in logical pixels.
        max_extent_px: f32,
        /// Whether the header sticks to the leading edge once shrunk.
        pinned: bool,
        /// Whether the header reveals on reverse user scroll.
        floating: bool,
        /// Factory spawning the header child under the section
        /// container with the delegate inputs.
        build_header: Arc<SliverHeaderBuildFn>,
        /// Optional leading-overscroll stretch configuration
        /// (`OverScrollHeaderStretchConfiguration`).
        stretch_configuration: Option<OverScrollHeaderStretchConfiguration>,
        /// Optional floating snap configuration
        /// (`FloatingHeaderSnapConfiguration`).
        snap_configuration: Option<FloatingHeaderSnapConfiguration>,
        /// Optional show-on-screen expansion configuration
        /// (`PersistentHeaderShowOnScreenConfiguration`).
        show_on_screen_configuration: Option<PersistentHeaderShowOnScreenConfiguration>,
        /// Optional delegate `shouldRebuild` predicate.
        should_rebuild: Option<Arc<SliverHeaderShouldRebuildFn>>,
    },
}

impl SliverSection {
    /// A single-box section of `extent_px` main-axis pixels.
    #[must_use]
    pub fn to_box(
        extent_px: f32,
        build_box: impl Fn(&mut Commands, Entity) -> Entity + Send + Sync + 'static,
    ) -> Self {
        Self::Box {
            extent_px,
            build_box: Arc::new(build_box),
        }
    }

    /// A uniform-extent list section.
    #[must_use]
    pub fn fixed_extent_list(
        item_extent_px: f32,
        item_count: usize,
        build_item: impl Fn(usize, &mut Commands, Entity) -> Entity + Send + Sync + 'static,
    ) -> Self {
        Self::FixedExtentList {
            item_extent_px,
            item_count,
            build_item: Arc::new(build_item),
        }
    }

    /// A variable-extent list section from known per-item extents.
    #[must_use]
    pub fn list(
        item_extents_px: Vec<f32>,
        build_item: impl Fn(usize, &mut Commands, Entity) -> Entity + Send + Sync + 'static,
    ) -> Self {
        Self::List {
            item_extents_px: Arc::new(SliverItemExtents::new(item_extents_px)),
            build_item: Arc::new(build_item),
        }
    }

    /// A variable-extent list section whose extents come from a
    /// closure over the item index (resolved once at construction
    /// into the known-extents form).
    #[must_use]
    pub fn list_with_extents_fn(
        item_count: usize,
        extent_of: impl Fn(usize) -> f32,
        build_item: impl Fn(usize, &mut Commands, Entity) -> Entity + Send + Sync + 'static,
    ) -> Self {
        Self::List {
            item_extents_px: Arc::new(SliverItemExtents::new(
                (0..item_count).map(extent_of).collect(),
            )),
            build_item: Arc::new(build_item),
        }
    }

    /// A measured-extent list section (Flutter `SliverList` over
    /// `RenderSliverList`).
    ///
    /// `item_count` items are dead-reckoned at `estimated_item_extent_px`
    /// until the sync harvests each laid-out item's real main-axis size (see
    /// [`Self::MeasuredList`]).
    #[must_use]
    pub fn measured_list(
        item_count: usize,
        estimated_item_extent_px: f32,
        build_item: impl Fn(usize, &mut Commands, Entity) -> Entity + Send + Sync + 'static,
    ) -> Self {
        Self::MeasuredList {
            item_count,
            estimated_item_extent_px,
            build_item: Arc::new(build_item),
        }
    }

    /// A grid section under `delegate`.
    #[must_use]
    pub fn grid(
        delegate: SliverGridDelegate,
        item_count: usize,
        build_item: impl Fn(usize, &mut Commands, Entity) -> Entity + Send + Sync + 'static,
    ) -> Self {
        Self::Grid {
            delegate,
            item_count,
            build_item: Arc::new(build_item),
        }
    }

    /// A padded section wrapping `inner`.
    #[must_use]
    pub fn padding(
        leading_px: f32,
        trailing_px: f32,
        cross_leading_px: f32,
        cross_trailing_px: f32,
        inner: Self,
    ) -> Self {
        Self::Padding {
            leading_px,
            trailing_px,
            cross_leading_px,
            cross_trailing_px,
            inner: Box::new(inner),
        }
    }

    /// A persistent header section (Flutter `SliverPersistentHeader` with its
    /// `pinned`/`floating` flags).
    ///
    /// The child shrinks from `max_extent_px` to `min_extent_px` at the leading
    /// edge. `build_header` receives the delegate inputs (`shrink_offset`,
    /// `overlaps_content`) at first materialization.
    #[must_use]
    pub fn persistent_header(
        min_extent_px: f32,
        max_extent_px: f32,
        pinned: bool,
        floating: bool,
        build_header: impl Fn(f32, bool, &mut Commands, Entity) -> Entity + Send + Sync + 'static,
    ) -> Self {
        Self::persistent_header_with_options(
            min_extent_px,
            max_extent_px,
            pinned,
            floating,
            SliverHeaderOptions::default(),
            build_header,
        )
    }

    /// A persistent header section with
    /// [`SliverHeaderOptions`] (stretch, snap, show-on-screen and
    /// the delegate rebuild hook; SCROLL-02).
    #[must_use]
    pub fn persistent_header_with_options(
        min_extent_px: f32,
        max_extent_px: f32,
        pinned: bool,
        floating: bool,
        options: SliverHeaderOptions,
        build_header: impl Fn(f32, bool, &mut Commands, Entity) -> Entity + Send + Sync + 'static,
    ) -> Self {
        Self::PersistentHeader {
            min_extent_px,
            max_extent_px,
            pinned,
            floating,
            build_header: Arc::new(build_header),
            stretch_configuration: options.stretch,
            snap_configuration: options.snap,
            show_on_screen_configuration: options.show_on_screen,
            should_rebuild: options.should_rebuild,
        }
    }

    /// Applies [`SliverHeaderOptions`] to a persistent-header
    /// section (a no-op for other section kinds).
    #[must_use]
    pub fn with_header_options(mut self, options: SliverHeaderOptions) -> Self {
        if let Self::PersistentHeader {
            stretch_configuration,
            snap_configuration,
            show_on_screen_configuration,
            should_rebuild,
            ..
        } = &mut self
        {
            *stretch_configuration = options.stretch;
            *snap_configuration = options.snap;
            *show_on_screen_configuration = options.show_on_screen;
            *should_rebuild = options.should_rebuild;
        }
        self
    }

    /// A pinned persistent header: shrinks to `min_extent_px`,
    /// then sticks to the leading edge.
    #[must_use]
    pub fn pinned_header(
        min_extent_px: f32,
        max_extent_px: f32,
        build_header: impl Fn(f32, bool, &mut Commands, Entity) -> Entity + Send + Sync + 'static,
    ) -> Self {
        Self::persistent_header(min_extent_px, max_extent_px, true, false, build_header)
    }

    /// A floating persistent header: shrinks and scrolls off,
    /// but reveals immediately on reverse user scroll.
    #[must_use]
    pub fn floating_header(
        min_extent_px: f32,
        max_extent_px: f32,
        build_header: impl Fn(f32, bool, &mut Commands, Entity) -> Entity + Send + Sync + 'static,
    ) -> Self {
        Self::persistent_header(min_extent_px, max_extent_px, false, true, build_header)
    }

    /// A floating-pinned persistent header: reveals on reverse
    /// user scroll, but sticks at `min_extent_px`.
    #[must_use]
    pub fn floating_pinned_header(
        min_extent_px: f32,
        max_extent_px: f32,
        build_header: impl Fn(f32, bool, &mut Commands, Entity) -> Entity + Send + Sync + 'static,
    ) -> Self {
        Self::persistent_header(min_extent_px, max_extent_px, true, true, build_header)
    }

    /// Protocol parameters of a persistent-header section
    /// (`None` for every other section).
    #[must_use]
    pub const fn persistent_header_params(&self) -> Option<SliverPersistentHeader> {
        match self {
            Self::PersistentHeader {
                min_extent_px,
                max_extent_px,
                pinned,
                floating,
                stretch_configuration,
                ..
            } => Some(
                SliverPersistentHeader::with_mode(
                    *min_extent_px,
                    *max_extent_px,
                    *pinned,
                    *floating,
                )
                .with_stretch(stretch_configuration.is_some()),
            ),
            Self::Box { .. }
            | Self::FixedExtentList { .. }
            | Self::List { .. }
            | Self::MeasuredList { .. }
            | Self::Grid { .. }
            | Self::Padding { .. } => None,
        }
    }

    /// Cross-axis padding total for a padding section (`0.0`
    /// otherwise), sanitised.
    #[must_use]
    pub const fn cross_padding_px(&self) -> f32 {
        match self {
            Self::Padding {
                cross_leading_px,
                cross_trailing_px,
                ..
            } => sane_extent(*cross_leading_px) + sane_extent(*cross_trailing_px),
            Self::Box { .. }
            | Self::FixedExtentList { .. }
            | Self::List { .. }
            | Self::MeasuredList { .. }
            | Self::Grid { .. }
            | Self::PersistentHeader { .. } => 0.0,
        }
    }

    /// Cross-axis leading offset for a padding section (`0.0`
    /// otherwise), sanitised.
    #[must_use]
    pub const fn cross_leading_px(&self) -> f32 {
        match self {
            Self::Padding {
                cross_leading_px, ..
            } => sane_extent(*cross_leading_px),
            Self::Box { .. }
            | Self::FixedExtentList { .. }
            | Self::List { .. }
            | Self::MeasuredList { .. }
            | Self::Grid { .. }
            | Self::PersistentHeader { .. } => 0.0,
        }
    }
}

impl Sliver for SliverSection {
    fn scroll_extent(&self, cross_axis_extent: f32) -> f32 {
        match self {
            Self::Box { extent_px, .. } => SliverToBoxAdapter::new(*extent_px).scroll_extent(0.0),
            Self::FixedExtentList {
                item_extent_px,
                item_count,
                ..
            } => sane_extent(*item_extent_px) * crate::numeric::usize_to_f32(*item_count),
            Self::List {
                item_extents_px, ..
            } => item_extents_px.total_px(),
            Self::MeasuredList {
                item_count,
                estimated_item_extent_px,
                ..
            } => {
                // The stateless estimate; the sync pass swaps in
                // the measured prefix per frame (see `sliver_sync`).
                SliverMeasuredList::new(*item_count, *estimated_item_extent_px)
                    .scroll_extent(cross_axis_extent)
            }
            Self::Grid {
                delegate,
                item_count,
                ..
            } => SliverGrid::new(*delegate, *item_count).scroll_extent(cross_axis_extent),
            Self::Padding {
                leading_px,
                trailing_px,
                inner,
                ..
            } => {
                let inner_cross =
                    (sane_extent(cross_axis_extent) - self.cross_padding_px()).max(0.0);
                sane_extent(*leading_px)
                    + sane_extent(*trailing_px)
                    + inner.scroll_extent(inner_cross)
            }
            Self::PersistentHeader { .. } => self
                .persistent_header_params()
                .map_or(0.0, |header| header.scroll_extent(cross_axis_extent)),
        }
    }

    fn layout(&self, constraints: &SliverConstraints) -> SliverGeometry {
        match self {
            Self::Box { extent_px, .. } => SliverToBoxAdapter::new(*extent_px).layout(constraints),
            Self::FixedExtentList {
                item_extent_px,
                item_count,
                ..
            } => super::sliver::SliverFixedExtentList::new(*item_extent_px, *item_count)
                .layout(constraints),
            Self::List { .. } => standard_box_geometry(
                constraints,
                self.scroll_extent(constraints.cross_axis_extent),
            ),
            Self::MeasuredList {
                item_count,
                estimated_item_extent_px,
                ..
            } => {
                SliverMeasuredList::new(*item_count, *estimated_item_extent_px).layout(constraints)
            }
            Self::Grid {
                delegate,
                item_count,
                ..
            } => SliverGrid::new(*delegate, *item_count).layout(constraints),
            Self::Padding {
                leading_px,
                trailing_px,
                cross_leading_px,
                cross_trailing_px,
                inner,
            } => SliverPadding {
                leading_px: *leading_px,
                trailing_px: *trailing_px,
                cross_leading_px: *cross_leading_px,
                cross_trailing_px: *cross_trailing_px,
                inner: Arc::new(inner.as_ref().clone()),
            }
            .layout(constraints),
            Self::PersistentHeader { .. } => self
                .persistent_header_params()
                .map_or(SliverGeometry::ZERO, |header| header.layout(constraints)),
        }
    }

    fn semantic_child_count(&self) -> Option<usize> {
        match self {
            Self::Box { .. } | Self::PersistentHeader { .. } => Some(1),
            Self::FixedExtentList { item_count, .. } | Self::Grid { item_count, .. } => {
                Some(*item_count)
            }
            Self::List {
                item_extents_px, ..
            } => Some(item_extents_px.len()),
            Self::MeasuredList { item_count, .. } => Some(*item_count),
            Self::Padding { inner, .. } => inner.semantic_child_count(),
        }
    }
}

/// The section sequence of a spawned [`CustomScrollView`] (the
/// `VirtualListBuilder` analogue: the factories live here so the
/// sync system can reconcile without the builder).
#[derive(Component)]
pub struct SliverSections {
    /// Sections in scroll order.
    pub sections: Vec<SliverSection>,
}

impl SliverSections {
    /// Creates the sections component from a sequence.
    #[must_use]
    pub const fn new(sections: Vec<SliverSection>) -> Self {
        Self { sections }
    }
}

/// Fluent builder for a `CustomScrollView` sliver viewport (see the
/// module docs for the composition and its boundaries).
#[allow(
    clippy::struct_excessive_bools,
    reason = "builder flags mirror Flutter's CustomScrollView fields one-to-one (primary/shrinkWrap/keepScrollOffset/scrollbar)"
)]
pub struct CustomScrollView {
    /// Layout and visual style of the viewport root.
    style: UiStyle,
    /// Direction scroll offsets increase along.
    axis_direction: AxisDirection,
    /// Sections in scroll order.
    sections: Vec<SliverSection>,
    /// Pinned viewport extent (`None` adopts the measured extent).
    viewport_extent: Option<Vec2>,
    /// Pixel cache extent per side.
    cache_extent_px: Option<f32>,
    /// Scroll physics policy (`None` takes it from the config).
    physics: Option<ScrollPhysics>,
    /// Per-view configuration (spawned on the root).
    config: Option<ScrollConfig>,
    /// Built-in scrollbar overlay options.
    scrollbar: ScrollbarSpec,
    /// Whether a scrollbar builder call was used (inheritance).
    scrollbar_set: bool,
    /// Initial scroll offset in logical pixels along the main axis.
    offset_px: f32,
    /// Multi-view controller this view attaches to at spawn
    /// (Flutter `ScrollController.maybeOf`; SCROLL-30/WP-25-2).
    controller: Option<ControllerId>,
    /// Whether the spawned view carries
    /// [`super::control::PrimaryScrollView`] (Flutter `primary: true`
    /// under a `PrimaryScrollController`; SCROLL-30/WP-25-2).
    primary: bool,
    /// Restoration key of the spawned view (SCROLL-30/WP-25-2).
    restoration_id: Option<String>,
    /// Restoration bucket scoping `restoration_id` (SCROLL-30/WP-25-2).
    restoration_bucket: Option<String>,
    /// Whether the spawned view keeps its offset in the restoration
    /// store (Flutter `keepScrollOffset`; SCROLL-30/WP-25-2).
    keep_scroll_offset: bool,
    /// Overscroll indicator spec from the builder
    /// (SCROLL-30/WP-25-2); `None` paints nothing unless the
    /// inherited `overscroll` switch spawns the default glow.
    overscroll: Option<OverscrollIndicator>,
    /// Index of the center section (Flutter `CustomScrollView.center`;
    /// WP-25-10/SCROLL-01b). `None` lays the sequence out forward
    /// from the first section, as before.
    center_index: Option<usize>,
    /// Viewport anchor fraction for the center section (Flutter
    /// `CustomScrollView.anchor`): where the center sits along the
    /// viewport main extent at Flutter pixels offset zero.
    anchor: f32,
    /// Section paint order (WP-26-8/SCROLL-32).
    paint_order: SliverPaintOrder,
    /// Whether the viewport shrink-wraps (WP-26-8/SCROLL-31);
    /// `false` by default, and an explicit `true` also wins over a
    /// shrink-wrapping config (the builder flag ORs with it).
    shrink_wrap: bool,
}

impl CustomScrollView {
    /// Creates an empty viewport scrolling down.
    #[must_use]
    pub fn new() -> Self {
        Self {
            style: UiStyle {
                flex_direction: FlexDirection::Column,
                overflow: ScrollAxis::Vertical.overflow(),
                min_width: Val::Px(0.0),
                ..UiStyle::default()
            },
            axis_direction: AxisDirection::Down,
            sections: Vec::new(),
            viewport_extent: None,
            cache_extent_px: None,
            physics: None,
            config: None,
            scrollbar: ScrollbarSpec::new(),
            scrollbar_set: false,
            offset_px: 0.0,
            controller: None,
            primary: false,
            restoration_id: None,
            restoration_bucket: None,
            keep_scroll_offset: true,
            overscroll: None,
            center_index: None,
            anchor: 0.0,
            paint_order: SliverPaintOrder::default(),
            shrink_wrap: false,
        }
    }

    /// Sets the direction scroll offsets increase along (Flutter
    /// `CustomScrollView.axisDirection` as resolved by
    /// `getDirection`).
    #[must_use]
    pub const fn axis_direction(mut self, axis_direction: AxisDirection) -> Self {
        self.axis_direction = axis_direction;
        self
    }

    /// Sets the reversed-axis flag on the current axis (Flutter
    /// `ScrollView.reverse`): `reverse(true)` on a vertical
    /// view reads `Up`.
    #[must_use]
    pub const fn reverse(mut self, reverse: bool) -> Self {
        self.axis_direction =
            AxisDirection::from_axis_and_reverse(self.axis_direction.axis(), reverse);
        self
    }

    /// Names the section at `index` as the viewport's center.
    ///
    /// This is Flutter `CustomScrollView.center` (WP-25-10/SCROLL-01b):
    /// sections before it grow in reverse from the center outward, and it
    /// plus the following sections grow forward.
    ///
    /// An out-of-range index clamps to the last section. So `center_sliver`
    /// on the final section with an anchor of `1.0` (see [`Self::anchor`])
    /// composes the whole sequence in reverse growth from the end edge.
    #[must_use]
    pub const fn center_sliver(mut self, index: usize) -> Self {
        self.center_index = Some(index);
        self
    }

    /// Sets the viewport anchor fraction for the center section.
    ///
    /// This is Flutter `CustomScrollView.anchor`: the fraction of the
    /// viewport main extent at which the center sits at Flutter pixels
    /// offset zero (`0.5` centers it).
    ///
    /// Sanitised like Flutter's assert range: finite values clamp to
    /// `0.0..=1.0`, and non-finite reads as `0.0`. Ignored without
    /// [`Self::center_sliver`].
    #[must_use]
    pub const fn anchor(mut self, anchor: f32) -> Self {
        self.anchor = sane_sliver_anchor(anchor);
        self
    }

    /// Sets the section paint order.
    ///
    /// This is Flutter `CustomScrollView.paintOrder` / `SliverPaintOrder`
    /// (`widgets/scroll_view.dart:125,398-399`; WP-26-8/SCROLL-32) and
    /// applies to the spawned section containers.
    ///
    /// The default [`SliverPaintOrder::FirstIsTop`] paints the first
    /// section above later ones, so a pinned header stays visible over the
    /// sections scrolling underneath it. [`SliverPaintOrder::LastIsTop`]
    /// reverses the stack.
    ///
    /// The order stamps local `ZIndex` values on the section containers at
    /// spawn and is restamped by the sync pass.
    #[must_use]
    pub const fn paint_order(mut self, paint_order: SliverPaintOrder) -> Self {
        self.paint_order = paint_order;
        self
    }

    /// Sets whether the viewport shrink-wraps its main-axis extent to the
    /// laid-out content.
    ///
    /// This is Flutter `CustomScrollView.shrinkWrap`
    /// (`widgets/scroll_view.dart:115,294,490-495`; WP-26-8/SCROLL-31): the
    /// root's main size becomes `Auto` and the sync pass feeds the laid-out
    /// `shrink_wrap_extent` onto the root node every frame instead of
    /// filling the offered extent.
    ///
    /// A shrink-wrapping [`ScrollConfig`] (`config.shrink_wrap`) has the same
    /// effect. The builder flag defaults to `false` and never unsets a
    /// wrapping config.
    ///
    /// Combining shrink-wrapping with [`Self::center_sliver`] is rejected
    /// like Flutter's `assert(!shrinkWrap || center == null)`
    /// (`widgets/scroll_view.dart:137`; debug assertion).
    #[must_use]
    pub const fn shrink_wrap(mut self, shrink_wrap: bool) -> Self {
        self.shrink_wrap = shrink_wrap;
        self
    }

    /// Appends one section to the sequence.
    #[must_use]
    pub fn sliver(mut self, section: SliverSection) -> Self {
        self.sections.push(section);
        self
    }

    /// Replaces the section sequence.
    #[must_use]
    pub fn slivers(mut self, sections: Vec<SliverSection>) -> Self {
        self.sections = sections;
        self
    }

    /// Pins the viewport extent in logical pixels.
    ///
    /// Applies to both axes. The main component sizes the scroll range
    /// deterministically in headless use; the cross component sizes grid
    /// delegates until layout measures a real extent.
    #[must_use]
    pub const fn viewport_extent(mut self, extent: Vec2) -> Self {
        self.viewport_extent = Some(extent);
        self
    }

    /// Sets the pixel cache extent beyond each viewport edge
    /// (Flutter `cacheExtent`; overrides the `0.8 × viewport`
    /// default and the `250 px` fallback).
    #[must_use]
    pub const fn cache_extent_px(mut self, extent_px: f32) -> Self {
        self.cache_extent_px = Some(extent_px);
        self
    }

    /// Sets the scroll physics policy (Flutter
    /// `CustomScrollView.physics`). Wins over the config's physics.
    #[must_use]
    pub const fn physics(mut self, physics: ScrollPhysics) -> Self {
        self.physics = Some(physics);
        self
    }

    /// Sets the per-view [`ScrollConfig`] (spawned on the root).
    #[must_use]
    pub fn scroll_config(mut self, config: ScrollConfig) -> Self {
        self.config = Some(config);
        self
    }

    /// Enables or disables the built-in scrollbar overlay (thumb
    /// starts hidden, fading in on scroll/hover like `ScrollView`).
    #[must_use]
    pub const fn show_scrollbar(mut self, show: bool) -> Self {
        self.scrollbar = self.scrollbar.show_scrollbar(show);
        self.scrollbar_set = true;
        self
    }

    /// Sets the initial scroll offset in logical pixels along the
    /// main axis (Flutter pixels, including for centered views;
    /// SCROLL-31/WP-28-1).
    #[must_use]
    pub const fn offset_px(mut self, offset_px: f32) -> Self {
        self.offset_px = offset_px;
        self
    }

    /// Attaches the spawned view to the multi-view scroll controller `id`.
    ///
    /// This is Flutter `ScrollController.attach`, reached through
    /// `CustomScrollView.controller` (SCROLL-30/WP-25-2).
    ///
    /// Identical to [`super::view::ScrollView::controller`]: the root is
    /// marked with [`super::control::ScrollControllerMembership`] and
    /// reconciled into the registry by the sync pass.
    /// [`super::control::ScrollToController`] then drives this view together
    /// with every other view carrying the same id.
    #[must_use]
    pub fn controller(mut self, id: impl Into<ControllerId>) -> Self {
        self.controller = Some(id.into());
        self
    }

    /// Marks the spawned view as the primary scroll view.
    ///
    /// This is Flutter `CustomScrollView.primary` under a
    /// `PrimaryScrollController` (SCROLL-30/WP-25-2): a
    /// [`super::control::ScrollToTop`] request animates it to offset zero.
    /// Identical to [`super::view::ScrollView::primary`].
    #[must_use]
    pub const fn primary(mut self, primary: bool) -> Self {
        self.primary = primary;
        self
    }

    /// Keys this view's offset into the
    /// [`super::control::ScrollRestorationStore`].
    ///
    /// This is Flutter `CustomScrollView.restorationId` (SCROLL-30/WP-25-2):
    /// the offset is saved whenever scrolling ends and restored on the first
    /// sync pass of a later view spawned with the same id.
    ///
    /// Identical to [`super::view::ScrollView::restoration_id`]. A saved
    /// offset wins over [`Self::offset_px`] when present.
    #[must_use]
    pub fn restoration_id(mut self, id: &str) -> Self {
        self.restoration_id = Some(id.to_owned());
        self
    }

    /// Scopes [`Self::restoration_id`] into a named restoration bucket.
    ///
    /// This is Flutter's restoration bucket path (SCROLL-30/WP-25-2).
    /// Identical to [`super::view::ScrollView::restoration_bucket`].
    #[must_use]
    pub fn restoration_bucket(mut self, bucket: &str) -> Self {
        self.restoration_bucket = Some(bucket.to_owned());
        self
    }

    /// Sets whether this view's offset participates in restoration
    /// (Flutter `keepScrollOffset`; SCROLL-30/WP-25-2).
    ///
    /// Defaults to `true`. With `false` the offset is neither saved
    /// when scrolling ends nor restored on spawn — the view always
    /// starts at [`Self::offset_px`]. Identical to
    /// [`super::view::ScrollView::keep_scroll_offset`].
    #[must_use]
    pub const fn keep_scroll_offset(mut self, keep: bool) -> Self {
        self.keep_scroll_offset = keep;
        self
    }

    /// Sets the overscroll indicator paint.
    ///
    /// This is Flutter `ScrollBehavior.buildOverscrollIndicator` on a
    /// `CustomScrollView` (SCROLL-30/WP-25-2).
    ///
    /// Identical to [`super::view::ScrollView::overscroll_indicator`]:
    /// [`OverscrollIndicatorMode::Glow`] spawns the edge-glow nodes (see
    /// [`Self::overscroll_glow_color`]), `Stretch` paints through the
    /// content wrapper, and `None` paints nothing.
    ///
    /// An explicit builder call wins over the inherited
    /// [`super::behavior::ScrollBehaviorResource::overscroll`] switch.
    #[must_use]
    pub const fn overscroll_indicator(mut self, mode: OverscrollIndicatorMode) -> Self {
        self.overscroll = Some(OverscrollIndicator::new(mode));
        self
    }

    /// Sets the overscroll glow color (Flutter
    /// `GlowingOverscrollIndicator.color`; SCROLL-30/WP-25-2).
    ///
    /// Identical to [`super::view::ScrollView::overscroll_glow_color`]:
    /// updates the builder spec's color, creating a glow spec when
    /// none was set, and counts as an explicit builder decision
    /// against the inherited switch.
    #[must_use]
    pub const fn overscroll_glow_color(mut self, color: Color) -> Self {
        match &mut self.overscroll {
            Some(spec) => spec.color = color,
            None => self.overscroll = Some(OverscrollIndicator::glow(color)),
        }
        self
    }
}

impl Default for CustomScrollView {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for CustomScrollView {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl IntoUiElement for CustomScrollView {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            mut style,
            axis_direction,
            sections,
            viewport_extent,
            cache_extent_px,
            physics,
            config,
            scrollbar,
            scrollbar_set,
            offset_px,
            controller,
            primary,
            restoration_id,
            restoration_bucket,
            keep_scroll_offset,
            overscroll,
            center_index,
            anchor,
            paint_order,
            shrink_wrap,
        } = self;
        let (mut config, mut behavior_spawn) = resolve_sliver_spawn_config(
            config,
            physics,
            axis_direction,
            scrollbar.always_scrollable,
            scrollbar_set,
            overscroll.is_some(),
        );
        let safe_area = config.safe_area;
        let axis = axis_direction.axis();
        let horizontal = axis == ScrollAxis::Horizontal;
        behavior_spawn.flutter_scroll_view_default(
            &mut config,
            !horizontal,
            primary || controller.is_none(),
        );
        prepare_root_style(&mut style, axis, horizontal);
        // Shrink-wrapping (WP-26-8/SCROLL-31): the builder flag or
        // a shrink-wrapping config sizes the root main axis `Auto`;
        // Flutter asserts `!(shrinkWrap && center != null)`
        // (`widgets/scroll_view.dart:137`) — the same invariant is
        // asserted here in debug builds (SCROLL-31/WP-28-1).
        let shrink_wrap = shrink_wrap || config.shrink_wrap;
        debug_assert!(
            !(shrink_wrap && center_index.is_some()),
            "CustomScrollView cannot combine shrink_wrap with center_sliver"
        );
        apply_shrink_wrap(&mut style, axis, shrink_wrap);
        let root = style.spawn_node_entity(commands, parent);

        let pinned = viewport_extent.unwrap_or(Vec2::ZERO);
        let SpawnedSliverContent {
            state: viewport_state,
            initial_offset,
            mapping,
        } = spawn_sliver_content(SpawnSliverContent {
            commands,
            root,
            sections: &sections,
            axis,
            axis_direction,
            horizontal,
            pinned,
            cache_extent_px,
            offset_px,
            center_index,
            anchor,
            paint_order,
            shrink_wrap,
        });

        let mut scroll_state = sliver_scroll_state(
            axis,
            axis_direction,
            initial_offset,
            pinned,
            scrollbar.show,
            &config,
            behavior_spawn,
            mapping,
        );
        // Restoration wiring (SCROLL-30/WP-25-2): the shared sync
        // pass reads/saves through these state fields exactly like
        // a `ScrollView` root's.
        scroll_state.restoration_id = restoration_id;
        scroll_state.restoration_bucket = restoration_bucket;
        scroll_state.keep_scroll_offset = keep_scroll_offset;
        let paint_offset_px = sliver_paint_offset(&scroll_state, axis, initial_offset);
        insert_sliver_root(SliverRootSpawn {
            commands,
            root,
            state: viewport_state,
            sections,
            scroll_state,
            config,
            axis,
            paint_offset_px,
            safe_area,
            pickable_ignore: style.pickable_ignore,
            scrollbar: &scrollbar,
            controller,
            primary,
            overscroll,
        });
        root
    }
}

/// Spawn-time bundle for [`spawn_sliver_content`].
struct SpawnSliverContent<'w, 'l, 'a, 's> {
    commands: &'a mut Commands<'w, 'l>,
    root: Entity,
    sections: &'s [SliverSection],
    axis: ScrollAxis,
    axis_direction: AxisDirection,
    horizontal: bool,
    pinned: Vec2,
    cache_extent_px: Option<f32>,
    offset_px: f32,
    center_index: Option<usize>,
    anchor: f32,
    paint_order: SliverPaintOrder,
    shrink_wrap: bool,
}

/// Outcome of [`spawn_sliver_content`].
struct SpawnedSliverContent {
    state: SliverViewportState,
    initial_offset: f32,
    mapping: SliverOffsetMapping,
}

/// Spawns the spacer and section containers under the root.
///
/// Builds the viewport state and runs the initial reconcile so the
/// pre-layout window already paints (the `VirtualListView` spawn pattern).
fn spawn_sliver_content(args: SpawnSliverContent<'_, '_, '_, '_>) -> SpawnedSliverContent {
    let SpawnSliverContent {
        commands,
        root,
        sections,
        axis,
        axis_direction,
        horizontal,
        pinned,
        cache_extent_px,
        offset_px,
        center_index,
        anchor,
        paint_order,
        shrink_wrap,
    } = args;
    let pinned_main = sane_extent(main_of(axis, pinned));
    let pinned_cross = sane_extent(cross_of(axis, pinned));
    let total_extent: f32 = sections.iter().map(|s| s.scroll_extent(pinned_cross)).sum();
    let spacer = spawn_sliver_spacer(commands, root, horizontal, total_extent);
    let containers = spawn_section_containers(
        commands,
        sections,
        spacer,
        axis,
        pinned_cross,
        paint_order,
        axis_direction.is_reversed(),
    );
    let mut state = SliverViewportState {
        axis_direction,
        cache_extent_px,
        center_index,
        anchor: sane_sliver_anchor(anchor),
        paint_order,
        shrink_wrap,
        viewport_extent: pinned,
        content_entity: Some(spacer),
        sections: containers
            .iter()
            .enumerate()
            .map(|(index, container)| SliverSectionRuntime {
                container: Some(*container),
                z_index: Some(paint_order.z_index_for(index, containers.len())),
                ..SliverSectionRuntime::default()
            })
            .collect(),
        ..SliverViewportState::default()
    };
    // Legal Flutter pixels range at spawn (SCROLL-31/WP-28-1):
    // `min(0, -reverse_total + anchor * viewport) ..= max(0,
    // forward_total - (1 - anchor) * viewport)` — the same bounds
    // the sync pass publishes from the laid-out extents.
    let drefs: Vec<&dyn Sliver> = sections.iter().map(|s| s as &dyn Sliver).collect();
    let anchor_sane = sane_sliver_anchor(anchor);
    let anchor_effective = if center_index.is_some() {
        anchor_sane
    } else {
        0.0
    };
    let reverse_total = center_index.map_or(0.0, |center| {
        centered_totals(&drefs, center, pinned_cross).1
    });
    let forward_total = (total_extent - reverse_total).max(0.0);
    let shift = anchor_effective.mul_add(-pinned_main, reverse_total);
    let pixels_min = (-shift).min(0.0);
    let pixels_max = (1.0 - anchor_effective)
        .mul_add(-pinned_main, forward_total)
        .max(0.0);
    let initial_offset = sane_offset(offset_px).clamp(pixels_min, pixels_max.max(pixels_min));
    state.scroll_offset_px = initial_offset;
    initial_layout_and_reconcile(InitialSliverLayout {
        commands,
        sections,
        containers: &containers,
        axis,
        axis_direction,
        pinned_main,
        pinned_cross,
        cache_extent_px,
        initial_offset,
        center_index,
        anchor: anchor_sane,
        state: &mut state,
    });
    let mapping = SliverOffsetMapping::from_layout(
        &state.last_layout,
        center_index,
        anchor_sane,
        pinned_main,
    );
    SpawnedSliverContent {
        state,
        initial_offset,
        mapping,
    }
}

/// Normalizes the viewport root style for `axis` (flex direction,
/// clipping overflow, and the non-scrolling-axis minimum the
/// `ScrollView` spawn stamps).
fn prepare_root_style(style: &mut UiStyle, axis: ScrollAxis, horizontal: bool) {
    if horizontal {
        style.flex_direction = FlexDirection::Row;
    }
    style.overflow = axis.overflow();
    if style.min_width == Val::Auto {
        style.min_width = Val::Px(0.0);
    }
    if style.min_height == Val::Auto {
        style.min_height = Val::Px(0.0);
    }
}

/// Spawn-time bundle for [`insert_sliver_root`].
struct SliverRootSpawn<'w, 'l, 'a> {
    commands: &'a mut Commands<'w, 'l>,
    root: Entity,
    state: SliverViewportState,
    sections: Vec<SliverSection>,
    scroll_state: ScrollViewState,
    config: ScrollConfig,
    axis: ScrollAxis,
    paint_offset_px: f32,
    safe_area: bool,
    pickable_ignore: bool,
    scrollbar: &'a ScrollbarSpec,
    controller: Option<ControllerId>,
    primary: bool,
    overscroll: Option<OverscrollIndicator>,
}

/// Inserts the root components of a spawned sliver viewport.
///
/// Adds states, sections, scroll position/config, the a11y node, plus
/// pickable/safe-area/drag-observer/scrollbar registration.
/// Deliberately **no** stock `ScrollArea` (see `VirtualListView`).
fn insert_sliver_root(spawn: SliverRootSpawn<'_, '_, '_>) {
    let SliverRootSpawn {
        commands,
        root,
        state,
        sections,
        scroll_state,
        config,
        axis,
        paint_offset_px,
        safe_area,
        pickable_ignore,
        scrollbar,
        controller,
        primary,
        overscroll,
    } = spawn;
    commands.entity(root).insert((
        state,
        SliverSections { sections },
        scroll_state,
        ScrollPosition(main_vec(axis, paint_offset_px)),
        RelativeCursorPosition::default(),
        config,
        super::ensure_visible::scroll_accessibility_node(),
    ));
    insert_root_pickable(commands, root, pickable_ignore);
    if safe_area {
        commands.entity(root).insert(SafeAreaNode::new());
    }
    register_scroll_drag_observers(commands, root);
    // Controller membership / primary marker (SCROLL-30/WP-25-2),
    // the same spawn markers `ScrollView` stamps: the membership
    // is reconciled into the registry by the sync pass.
    if primary {
        commands.entity(root).insert(PrimaryScrollView);
    }
    if let Some(id) = controller {
        commands
            .entity(root)
            .insert(ScrollControllerMembership { id });
    }
    if scrollbar.show {
        spawn_scrollbar(
            commands,
            root,
            axis,
            scrollbar.build(axis, main_vec(axis, paint_offset_px)),
        );
    }
    if let Some(spec) = overscroll {
        spawn_overscroll_indicator(commands, root, axis, spec);
    }
}
