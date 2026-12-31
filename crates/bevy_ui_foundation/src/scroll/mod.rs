//! Scrolling containers, scrollbars, and fixed-extent list virtualization.
//!
//! [`ScrollView`] wraps arbitrary child elements in a clipped, scrollable `bevy_ui` node and keeps
//! a [`ScrollViewState`] in sync with `bevy_ui`'s [`bevy::ui::ScrollPosition`].
//!
//! [`VirtualListView`] materializes only the rows that intersect the viewport, so long lists stay
//! inexpensive even when they describe thousands of logical items.
//!
//! Scrollbar overlays follow Flutter's `RawScrollbar` contract: they are hidden at rest and fade
//! in over `300 ms` on scroll or hover, hold for `600 ms` after the last movement, and fade out
//! again.
//!
//! They are painted inside their owning scroll view's subtree (local [`bevy::ui::ZIndex`], never
//! [`GlobalZIndex`](bevy::ui::GlobalZIndex)), so a bar stays above its own scroll content, cannot
//! leapfrog siblings outside the scroll view on its own, and is clipped by ancestor scroll views.
//!
//! Against outside siblings the order is decided at their common ancestor: sticky chrome such as
//! an app bar or header carries a higher local `ZIndex` than the scroll view root there (the
//! gallery header does exactly this), which puts the chrome's whole subtree above the bar's.
//!
//! Mouse-wheel input uses Flutter's desktop step size (`53 px` per line notch, the Linux
//! embedder's `kScrollOffsetMultiplier`) applied directly (`pointerScroll`, no ballistic
//! seeding); phase-less pixel deltas are physical pixels converted to logical pixels
//! (`1 / scale_factor`).
//!
//! Trackpad two-finger pans are the exception: pixel wheel events carrying pan-gesture phases
//! (`Started`/`Moved`/`Ended`, as winit reports them for Wayland/libinput smooth axis scroll)
//! feed a velocity tracker while the fingers move.
//!
//! The `Ended` phase seeds a ballistic fling through the same drag-recognizer gates as a pointer
//! release, so the view coasts and decelerates after the fingers lift.
//!
//! Winit already multiplied raw Wayland `wl_pointer.axis` values by the window scale factor,
//! whereas Flutter's Linux GTK embedder computes `(wl / 10.0) * 53.0 * scale / dpr` logical
//! pixels, so phased trackpad deltas are rescaled by `(53.0 / 10.0) / scale_factor` (`5.3x` at
//! unit scale).
//!
//! Contact speed, travelled distance, estimated velocity, and the seeded coast all match Flutter
//! on Linux instead of running `5.3x` slow and failing the `50/100 px/s` + `18 px` fling gates.
//!
//! Phase-less pixel wheel input (high-resolution mouse wheels, X11) stays instant with no
//! coast, exactly like Flutter's `pointerScroll`.
//!
//! Scroll roots deliberately do **not** carry Bevy's stock `bevy_ui_widgets::ScrollArea`: that
//! observer ignores pan phases and writes `ScrollPosition` directly, which the sync pass would
//! adopt as native input and kill a seeded pan coast.
//!
//! This module's wheel system is the sole wheel consumer on its roots (scrollbar thumb drags
//! write `ScrollPosition` directly and need no `ScrollArea`).
//!
//! Pointer drags scroll through [`ScrollViewState::apply_user_offset`] (rubber-banded past the
//! edges under [`ScrollPhysics::Bouncing`], hard-clamped under [`ScrollPhysics::Clamping`])
//! behind an `18 px` slop.
//!
//! A release fling seeds [`ScrollViewState::scroll_velocity`] through Flutter's drag-recognizer
//! gates (minimum fling velocity/distance, maximum fling velocity, bouncing carried momentum).
//!
//! Drag flings then continue through Flutter's ballistic simulations:
//! [`ClampingScrollSimulation`] (Android spline, friction `0.015`),
//! [`BouncingScrollSimulation`] (`FrictionSimulation(0.135)` in range, spring past the edge,
//! exponential rubber-band spring for a stationary overscroll release) and
//! [`ScrollSpringSimulation`] (mass `0.5`, stiffness `100`, damping ratio `1.1`).
//!
//! [`PageSnap`] adds `PageView`/`PageScrollPhysics` page snapping: a velocity-biased spring
//! starts the moment the scroll activity ends, with no idle delay.
//!
//! [`FixedExtentSnap`] is the fixed-extent sibling for
//! `ListWheelScrollView`/`FixedExtentScrollPhysics`: the release landing is projected through the
//! iOS friction simulation and rounded to the nearest item, settling by spring or exact-landing
//! friction.
//!
//! Finite-count looping representatives are supported too, as is an unbounded
//! (`total_count: None`) mode that never materializes items.
//!
//! Nested views: discrete wheel notches chain the unconsumed
//! remainder to ancestors innermost-first in the same event.
//!
//! Continuous gestures (pointer drags and trackpad pans) stay owned by
//! the view they started on, so a child reaching its edge never hands
//! the rest of the gesture to a parent scrollbar.
//!
//! Inserting a [`NestedScrollCoordinator`] on the outer root opts the
//! set into Flutter's coordinator distribution (WP-10/SCROLL-07; see
//! the `nested` module docs and [`distribute`]): towards the end the
//! outer header collapses (capped at `header_extent_px` when set)
//! before the inners scroll, towards the start the inners scroll back
//! before the header expands.
//!
//! Residual fling velocity crosses the inner/outer boundary through
//! [`sync_nested_ballistic_system`].
//!
//! Views may declare a legal range below zero and an anchor placement
//! (WP-9/SCROLL-05): [`ScrollViewState::min_extent`] (default `0`)
//! extends the clamps/`extent_*`/`at_edge`/`shouldAcceptUserOffset` to
//! `min..=max` and lets the state hold legal negative offsets (painted
//! through the wrapper, since `ScrollPosition` clamps at `0`).
//!
//! [`ScrollViewState::anchor`] places the initial offset at a fraction
//! of that range once extents are first measured.
//!
//! [`TwoDimensionalScrollView`] composes an outer vertical view with an
//! inner horizontal one (WP-9/FEHL-02) — no separate 2D viewport engine;
//! the [`TwoDimensionalHandles`] component on the outer root names both
//! roots.
//!
//! [`CustomScrollView`] (WP-24-12/SCROLL-01) composes a sequence of
//! sliver sections ([`SliverSection`]) on the same foundation viewport:
//! [`SliverConstraints`]/[`SliverGeometry`] are the pure protocol data,
//! and [`layout_sliver_sequence`] is the forward viewport layout.
//!
//! The sync pass materializes only the cache-window items of each
//! section inside a spacer.
//!
//! Its persistent-header sections (WP-25-2/SCROLL-01a,
//! [`SliverPersistentHeader`]) run the scrolling/pinned/
//! floating/floating-pinned geometry of Flutter's `SliverPersistentHeader`
//! on that protocol.
//!
//! The builder carries the same controller/primary/restoration/overscroll
//! fields as [`ScrollView`] (WP-25-2/SCROLL-30).
//!
//! A center sliver with an anchor fraction composes reverse growth before
//! it (WP-25-10/SCROLL-01b, [`layout_sliver_sequence_centered`]).
//!
//! Measured-list sections dead-reckon unmeasured items from an estimated
//! extent, correcting the offset once when leading measurements move the
//! cache-window anchor ([`SliverMeasuredList`]).
//!
//! Reversed single-axis views (Flutter `ScrollView.reverse`,
//! SCROLL-04/WP-3) flip the content wrapper to
//! `ColumnReverse`/`RowReverse` and mirror the painted
//! [`bevy::ui::ScrollPosition`] (`max - offset`) in the sync pass.
//!
//! So the first child anchors at the bottom/right edge exactly like
//! Flutter's `AxisDirection.up`/`.left` viewport while every offset
//! stays in Flutter pixels space.
//!
//! Wheel/drag/keyboard signs all derive from the resolved
//! [`AxisDirection`]; `Both` views flip signs only, and virtual lists
//! (absolutely positioned rows) keep the historical sign-flip-only
//! behaviour.
//!
//! [`CustomScrollView`] mirrors its section/item placements and painted
//! `ScrollPosition` instead (WP-26-8/SCROLL-31), and stamps the
//! [`SliverPaintOrder`] `ZIndex` ramp on its section containers
//! (SCROLL-32).
//!
//! Rendered bouncing overscroll travels through a content wrapper
//! (found-scroll-sliver WP-3/S-01): [`ScrollView`] parents its children
//! under a [`ScrollContentWrapper`] node instead of the root directly.
//!
//! The sync pass writes the past-edge portion of a bouncing offset as the
//! wrapper's relative position offset while
//! [`bevy::ui::ScrollPosition`] stays clamped to the legal range.
//!
//! So rubber-band pixels really paint (and hit-test) past the edge and
//! spring back to a zero offset on settle.
//!
//! Host queries looking for content children directly under the root
//! must walk through the wrapper (or query by the marker).
//!
//! # Extent vocabulary
//!
//! The virtualization states name their lengths by role, not by axis
//! (the names predate the horizontal/grid variants and are kept for
//! source compatibility):
//!
//! | Term | Meaning |
//! |---|---|
//! | `item_extent_px`, `row_extent_px`, `column_extent_px` | Uniform cell size in logical pixels. |
//! | `viewport_extent_px` | Visible main-axis window in logical pixels. |
//! | `scroll_offset_px` | Main-axis scroll offset in logical pixels. |
//! | `content_extent` / spacer size | Total scrollable extent (`count * extent`). |
//! | `cache_extent_px` | Pixel cache past each edge (`None` = `0.8 × viewport`). |
//! | `overscan` / `overscan_rows` | Extra items/rows kept past each edge. |

// The module is named after its subject; `ScrollView` and friends are the canonical type names,
// so repeating the module name in those items is intentional.

mod behavior;
mod collapse_link;
mod config;
mod constants;
mod control;
mod drag;
mod easing;
mod ensure_visible;
mod fixed_extent;
mod keyboard;
mod lazy_grid;
mod multitouch;
mod nested;
mod nested_ballistic;
mod notifications;
mod observers;
mod overscroll_indicator;
mod page_snap;
mod physics;
mod physics_primitives;
mod policy;
mod scrollbar;
mod scrollbar_spawn;
mod simulations;
mod sliver;
mod sliver_centered;
mod sliver_extents;
mod sliver_measured;
mod sliver_paint;
mod sliver_persistent_header;
mod sliver_persistent_header_options;
mod sliver_position;
mod sliver_spawn;
mod sliver_sync;
mod sliver_view;
mod state;
mod state_extents;
mod state_motion;
mod sync;
mod sync_paint;
#[cfg(test)]
mod test_strategies;
mod two_dimensional;
mod two_dimensional_grid;
mod two_dimensional_viewport;
mod view;
mod virtual_common;
mod virtual_grid;
mod virtual_grid_layout;
mod virtual_list;
mod wheel;

pub use behavior::{
    MAX_SCROLL_BEHAVIOR_DEPTH, ScrollBehaviorComponent, ScrollBehaviorResource,
    apply_inherited_scroll_behavior_system, nearest_scroll_behavior,
};
pub use collapse_link::{
    COLLAPSE_SNAP_DURATION_SECS, CollapseFraction, CollapseLink, DEFAULT_COLLAPSE_STRETCH_RANGE_DP,
    sync_collapse_links_system,
};
pub use config::{
    AxisDirection, MultitouchDragStrategy, ScrollConfig, ScrollDragDevice, ScrollDragDevices,
    ScrollPlatform, ScrollViewKeyboardDismissBehavior,
};
pub use constants::{
    MATERIAL_SCROLLBAR_MIN_THUMB_DP, RAW_SCROLLBAR_MIN_THUMB_DP, RAW_SCROLLBAR_THICKNESS_DP,
};
pub use control::{
    ControllerId, MAX_PRIMARY_SCROLL_CONTROLLER_DEPTH, PrimaryScrollController,
    PrimaryScrollControllerComponent, PrimaryScrollTarget, PrimaryScrollView,
    STATUS_BAR_TAP_DURATION_SECS, ScrollControllerHandle, ScrollControllerMembership,
    ScrollControllerRegistry, ScrollHandle, ScrollPageRequest, ScrollPageTarget,
    ScrollRestorationStore, ScrollTo, ScrollToController, ScrollToPage, ScrollToTop,
    animate_scroll_to, animate_scroll_to_controller, animate_scroll_to_page, jump_scroll_to,
    jump_scroll_to_controller, jump_scroll_to_page, nearest_primary_scroll_controller,
    next_scroll_page, previous_scroll_page, scroll_to_controller_system, scroll_to_page_system,
    scroll_to_top_system, sync_scroll_controller_registry_system,
};
pub use drag::{
    ScrollDragTracker, ScrollPanTracker, VelocityEstimate, estimate_pointer_velocity,
    estimate_velocity, estimate_velocity_with_kind,
};
pub use easing::fast_out_slow_in;
pub use ensure_visible::{
    EnsureVisible, EnsureVisibleAlignmentPolicy, EnsureVisibleTargetRect, ensure_visible_system,
    semantics_scroll_into_view_observer, sync_scroll_accessibility_system,
};
pub use fixed_extent::FixedExtentSnap;
pub use keyboard::{
    KeyboardIncrementCalculator, KeyboardIncrementCalculatorFn, KeyboardScrollExempt,
    ScrollIncrementDetails, ScrollIncrementType, keyboard_scroll_system,
};
pub use lazy_grid::LazyGrid;
pub use nested::{NestedScrollCoordinator, NestedScrollSnapshot, distribute};
pub use nested_ballistic::sync_nested_ballistic_system;
pub use notifications::{ScrollDirection, ScrollMetricsSnapshot, ScrollNotification};
pub use observers::{DragCompetition, register_scroll_drag_observers};
pub use overscroll_indicator::{
    DEFAULT_OVERSCROLL_GLOW_COLOR, GlowPaint, OVERSCROLL_GLOW_MAX_OPACITY,
    OVERSCROLL_GLOW_MAX_VELOCITY_PX_PER_SEC, OVERSCROLL_GLOW_MIN_VELOCITY_PX_PER_SEC,
    OVERSCROLL_GLOW_PULL_FACTOR, OVERSCROLL_GLOW_VELOCITY_FACTOR,
    OVERSCROLL_GLOW_WIDTH_TO_HEIGHT_FACTOR, OVERSCROLL_STRETCH_EXPONENTIAL_SCALAR,
    OVERSCROLL_STRETCH_INTENSITY, OverscrollIndicator, OverscrollIndicatorMode,
    ScrollOverscrollGlowEdge, glow_height_px, glow_opacity_for_pull, glow_opacity_for_velocity,
    glow_pull_distance_increment, glow_size_for_pull, glow_size_for_velocity,
    glow_velocity_clamped, spawn_overscroll_glow_edges, spawn_overscroll_indicator,
    stretch_absorb_velocity, stretch_for_pull, stretch_scale_for,
    sync_overscroll_indicators_system,
};
pub use page_snap::PageSnap;
pub use physics::{ScrollAxis, ScrollClipBehavior, ScrollDecelerationRate, ScrollPhysics};
pub use physics_primitives::{
    AnimationSimulation, BoundedFrictionSimulation, ClampedSimulation, FrictionSimulation,
    GravitySimulation, Simulation, Tolerance,
};
pub use policy::{
    BallisticSimulationRequest, EffectiveScrollPhysics, ScrollBallisticOverride,
    ScrollBallisticSpringFactory, ScrollPhysicsPolicy,
};
#[allow(
    deprecated,
    reason = "the deprecated `ScrollbarThumb`/`ScrollbarTrack` aliases stay re-exported for one minor version of source compatibility"
)]
pub use scrollbar::{
    ScrollViewScrollbarThumb, ScrollViewScrollbarTrack, ScrollbarAdvance, ScrollbarSide,
    ScrollbarThumb, ScrollbarTrack, ScrollbarVisibility, ScrollbarVisibilityMode,
};
pub use scrollbar_spawn::{ScrollbarThumbDrag, register_scrollbar_thumb_drag_observers};
pub use simulations::{
    BouncingScrollSimulation, ClampingScrollSimulation, ScrollSpringDescription,
    ScrollSpringSimulation, SpringType,
};
pub use sliver::{
    GrowthDirection, Sliver, SliverConstraints, SliverFixedExtentList, SliverGeometry, SliverGrid,
    SliverGridChildGeometry, SliverGridDelegate, SliverGridLayout, SliverList, SliverPadding,
    SliverSectionLayout, SliverToBoxAdapter, SliverViewportLayout,
    apply_growth_direction_to_scroll_direction, cross_axis_direction_for, layout_sliver_sequence,
    standard_box_geometry,
};
pub use sliver_centered::{
    centered_pixels_offset, centered_totals, centered_window_range, clamp_center_index,
    layout_sliver_sequence_centered, sane_sliver_anchor, window_start_for_centered_pixels,
};
pub use sliver_extents::SliverItemExtents;
pub use sliver_measured::SliverMeasuredList;
pub use sliver_paint::SliverPaintOrder;
pub use sliver_persistent_header::{
    FloatingHeaderState, PersistentHeaderLayout, PersistentHeaderMode, SliverPersistentHeader,
};
pub use sliver_persistent_header_options::{
    DEFAULT_SNAP_DURATION_SECS, DEFAULT_STRETCH_TRIGGER_OFFSET_PX, FloatingHeaderSnapConfiguration,
    OverScrollHeaderStretchConfiguration, PersistentHeaderShowOnScreenConfiguration,
    SliverHeaderBuildInputs, SliverHeaderOptions, SliverHeaderShouldRebuildFn,
    advance_stretch_trigger,
};
pub use sliver_position::{position_sliver_items_system, position_sliver_sections_system};
pub use sliver_sync::{
    SliverItemPosition, SliverSectionPosition, SliverSectionRuntime, SliverViewportState,
    sync_sliver_viewport_system,
};
pub use sliver_view::{
    CustomScrollView, SliverBoxBuildFn, SliverHeaderBuildFn, SliverItemBuildFn, SliverSection,
    SliverSections,
};
pub use state::{
    ScrollAnimationCompleted, ScrollDelta, ScrollExtentsMeasured, ScrollHold, ScrollViewState,
};
pub use sync::sync_scroll_views_system;
pub use two_dimensional::{
    TwoDimensionalHandles, TwoDimensionalRoot, TwoDimensionalScrollView,
    animate_two_dimensional_scroll_to, jump_two_dimensional_scroll_to,
    sync_two_dimensional_handles_system,
};
pub use two_dimensional_grid::{TwoDimensionalGridDelegate, TwoDimensionalGridView};
pub use two_dimensional_viewport::{
    TwoDimensionalChildGeometry, TwoDimensionalChildPlacement, TwoDimensionalLayoutQuery,
    TwoDimensionalMainAxis, TwoDimensionalVicinity, TwoDimensionalVicinityBuildFn,
    TwoDimensionalViewportBinding, TwoDimensionalViewportDelegate, TwoDimensionalViewportLayout,
    TwoDimensionalViewportState, TwoDimensionalViewportView,
    position_two_dimensional_children_system, sync_two_dimensional_viewport_system,
};
pub use view::{ScrollContentWrapper, ScrollView};
pub use virtual_grid::{
    VirtualGridBuilder, VirtualGridItemPosition, VirtualGridState, VirtualGridView,
    position_virtual_grid_items_system, sync_virtual_grid_system,
};
pub use virtual_grid_layout::{VirtualGridItemSpec, VirtualGridLayout, VirtualGridLayoutItem};
pub use virtual_list::{
    VirtualItemBuildFn, VirtualListBuilder, VirtualListItemPosition, VirtualListState,
    VirtualListView, position_virtual_list_items_system, sync_virtual_lists_system,
};
pub use wheel::handle_mouse_wheel_scroll_system;

// Consumed by the a11y action dispatch in `crate::a11y` (scroll actions
// share the keyboard scroll's line/page steps and duration). Aliases,
// not re-exports: the constants themselves stay `pub(super)`-private
// to this module.
pub(crate) const KEYBOARD_SCROLL_LINE_PX: f32 = constants::KEYBOARD_SCROLL_LINE_PX;
pub(crate) const SCROLL_PAGE_FRACTION: f32 = constants::SCROLL_PAGE_FRACTION;
pub(crate) const SCROLL_PROGRAMMATIC_PAGE_DURATION_SECS: f32 =
    constants::SCROLL_PROGRAMMATIC_PAGE_DURATION_SECS;

pub(crate) use crate::numeric::cubic_bezier_ease;
