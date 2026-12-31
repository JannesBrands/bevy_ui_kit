//! `TabBarView` pager: a horizontal foundation scroll view whose pages stay
//! in sync with a linked [`Md3TabsState`] (md-nav WP-14, NAV-F1).
//!
//! Flutter's `TabBarView` (`material/tabs.dart:2214`) is a `PageView` driven
//! by the shared `TabController`: the controller's fractional animation
//! value warps the pager to the selected tab (`_warpToCurrentIndex`,
//! `tabs.dart:2393`), and scrolling the pager feeds the fractional page
//! back into the controller (`_syncControllerOffset`, `tabs.dart:2457`,
//! `_handleScrollNotification`, `tabs.dart:2462`).
//!
//! The two directions are guarded by Flutter's `_warpUnderwayCount` /
//! `_scrollUnderwayCount` counters so a warp never reads its own animation
//! as a user swipe.
//!
//! This module mirrors that contract on the crate's existing pieces —
//! no parallel pager, no new gesture code:
//!
//! * The root is the same bundle a foundation `ScrollView` spawns (a
//!   `scroll_x` `Node` plus [`ScrollViewState`], [`ScrollPosition`],
//!   [`ScrollConfig`], [`PageSnap`], and the foundation drag trackers
//!   registered by `register_scroll_drag_observers`), assembled by hand
//!   because MD3 builders spawn through `ChildSpawnerCommands`. Page
//!   slots sit under an inner content row (the builder's
//!   `ScrollContentWrapper` role, marked via
//!   `ScrollViewState::set_flex_content`) so the root stays the
//!   physical scroll window and the row reverses in RTL, like the
//!   scrollable tab strip (#372): child order stays logical, the
//!   foundation state keeps Flutter *pixels* offsets (`0` at the
//!   start edge — the right edge in RTL, where the axis direction is
//!   [`AxisDirection::Left`] per `textDirectionToAxisDirection`
//!   (`painting/basic_types.dart:295-300`) applied by `PageView`
//!   (`widgets/page_view.dart:995-1001`)), and only the painted
//!   `ScrollPosition` mirrors (`max - pixels`) at the boundary.
//!   Percent slot widths resolve against the content row, whose own
//!   percent width (the page count times the viewport fraction)
//!   resolves against the viewport root, so one slot still measures
//!   exactly one page extent. A runtime direction change flips the
//!   row, the axis direction, and the paint mirror in the sync
//!   system; every logical offset (drag, snap, warp) is unchanged,
//!   so the current page — including mid-swipe — stays put (#374).
//! * Swipe end is the foundation [`PageSnap`] ballistic (Flutter's
//!   `PageScrollPhysics`, `tabs.dart:2530-2531`): the release velocity
//!   biases the target page exactly like `PageController`.
//! * Tabs → view: a selection or fractional change on the linked
//!   [`Md3TabsState`] animates [`ScrollViewState`] to the matching page
//!   offset over `kTabScrollDuration = 300 ms` with `Curves.ease`
//!   (`material/tab_controller.dart:262`, `material/constants.dart:51`) —
//!   the same duration and curve the tab indicator slide uses. Reduced
//!   Motion jumps straight to the page.
//! * View → tabs: while the user scrolls, the continuous page lands in
//!   [`Md3TabsState::fractional_value`] so the indicator tracks the
//!   swipe (the WP-7 host-pager hook); once the pager settles on a page,
//!   the selection follows via [`Md3TabsState::select`], which also
//!   clears the fractional value.
//! * The tracker on [`Md3TabBarViewState`] is the `_warpUnderwayCount`
//!   guard: while a programmatic warp runs, offset movement never writes
//!   the fractional value back, and fractional writes made by the sync
//!   itself never retrigger a warp.
//!
//! Initial positioning is deferred like the app-bar auto-leading sync
//! (md-nav WP-7): the builder cannot read the linked tabs state at spawn
//! time, so the first sync pass with a measured page extent jumps to the
//! linked selection — Flutter's `PageController(initialPage: index)`
//! (`tabs.dart:2333`).
//!
//! Hosts without a layout pass (headless tests) pin
//! extents on the root's [`ScrollViewState`] (`set_extents` plus
//! `auto_measure = false`) and the sync derives the page extent from
//! them.

use super::animation::TAB_INDICATOR_DURATION;
use super::tabs::Md3TabsState;
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::foundations::theme::Md3Theme;
use crate::{f32_to_usize, usize_to_f32};
use bevy::ecs::change_detection::Mut;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands};
use bevy::ecs::query::With;
use bevy::ecs::system::{Query, Res};
use bevy::math::Vec2;
use bevy::ui::{
    AlignItems, ComputedNode, FlexDirection, Node, Overflow, RelativeCursorPosition,
    ScrollPosition, Val,
};
use bevy_ui_foundation::numeric::positive_or;
use bevy_ui_foundation::{
    AxisDirection, EasingCurve, PageSnap, ScrollAxis, ScrollConfig, ScrollContentWrapper,
    ScrollDragTracker, ScrollPhysics, ScrollViewState, UiMotionConfig,
    register_scroll_drag_observers,
};

/// Offset movement at or below this many pixels reads as "unchanged"
/// for the sync tracker (the foundation `PageSnap` epsilon is the same
/// 0.01 px).
const OFFSET_EPSILON_PX: f32 = 0.01;

/// A fractional page this close to an integer reads as settled on that
/// page once nothing is animating, coasting, snapping, or dragging.
const PAGE_EPSILON: f32 = 0.001;

/// Pager state of a [`Md3TabBarView`] root: the linked tabs entity plus
/// the trackers the bidirectional sync compares against.
///
/// The tracker fields are the guard against feedback loops (Flutter's
/// `_warpUnderwayCount` / `_scrollUnderwayCount`, `tabs.dart:2266`).
/// `last_tabs_*` records the tabs values the sync last wrote or acted on, so
/// its own fractional writes never retrigger a warp, and
/// `warp_target_offset` marks a programmatic move whose offset travel must
/// not be read back as a user swipe.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3TabBarViewState {
    /// Linked tab strip whose [`Md3TabsState`] drives (and is driven by)
    /// this pager; `None` leaves the pager standalone.
    pub tabs: Option<Entity>,
    /// Number of pages, from the builder's page list.
    pub page_count: usize,
    /// Fraction of the viewport each page occupies when no explicit
    /// page width is set (Flutter `TabBarView.viewportFraction`,
    /// `tabs.dart:2224`).
    pub viewport_fraction: f32,
    /// Explicit page extent in dp, when the builder pinned one.
    pub page_width_dp: Option<f32>,
    /// `selected_index` the sync last acted on or wrote.
    last_tabs_selected: usize,
    /// `fractional_value` the sync last acted on or wrote.
    last_tabs_fractional: Option<f32>,
    /// Scroll offset seen on the previous sync pass.
    last_offset_x: f32,
    /// Target offset of the running programmatic warp, if any.
    warp_target_offset: Option<f32>,
    /// Whether the deferred initial positioning already ran.
    synced: bool,
    /// Direction the pager was last laid out for; the sync flips the
    /// content row, axis direction, and paint mirror when the theme
    /// direction moves away from it (#374).
    rtl: bool,
}

/// Inner content row of a [`Md3TabBarView`]: carries the page slots
/// in logical child order under a direction-aware flex row, while
/// the pager root stays the physical scroll window (#374, the
/// scrollable tab strip's `Md3TabContent` shape).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Md3TabBarViewContent;

/// Marker on one page slot of a [`Md3TabBarView`].
///
/// The slot wraps the host's page entity (reparented under it at spawn)
/// at the page width and full pager height, and carries Flutter's
/// `Semantics(role: tabPanel)` wrapper (`tabs.dart` ›
/// `_TabBarViewState._updateChildren`) as a `TabPanel` a11y meta.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3TabBarViewPage {
    /// Zero-based page index.
    pub index: usize,
}

/// Fluent builder for a Material Design 3 `TabBarView` pager.
///
/// Mirrors Flutter's `TabBarView` (`material/tabs.dart:2214`): one page
/// per tab, a `TabController`-equivalent shared with the matching
/// [`Md3Tabs`](super::tabs::Md3Tabs) strip via [`Self::link_tabs`], `PageScrollPhysics`
/// equipped page snapping, and a `viewportFraction` of `1.0` by
/// default.
///
/// The pages are pre-spawned entities; spawning reparents
/// each under a full-width slot so the pager owns their layout slot
/// without touching the page subtrees themselves.
pub struct Md3TabBarView {
    pages: Vec<Entity>,
    tabs: Option<Entity>,
    viewport_fraction: f32,
    page_width_dp: Option<f32>,
    physics: ScrollPhysics,
}

impl Md3TabBarView {
    /// Creates a pager over `pages`, one page per tab.
    ///
    /// The page count must match the linked [`Md3TabsState`] count
    /// (Flutter asserts the same length match at `tabs.dart:2508`);
    /// the sync enforces it with a debug assertion once the linked
    /// state is visible.
    #[must_use]
    pub const fn new(pages: Vec<Entity>) -> Self {
        Self {
            pages,
            tabs: None,
            viewport_fraction: 1.0,
            page_width_dp: None,
            physics: ScrollPhysics::Clamping,
        }
    }

    /// Links the pager to the tab strip owning `tabs`
    /// (Flutter's `TabBarView.controller`).
    ///
    /// Selection and fractional changes on that strip warp the pager;
    /// swipe position feeds back into its fractional value and, at
    /// settle, its selection.
    #[must_use]
    pub const fn link_tabs(mut self, tabs: Entity) -> Self {
        self.tabs = Some(tabs);
        self
    }

    /// Sets the fraction of the viewport each page occupies
    /// (`TabBarView.viewportFraction`, default `1.0`,
    /// `tabs.dart:2224`). Non-finite or non-positive values are ignored.
    #[must_use]
    pub fn viewport_fraction(mut self, fraction: f32) -> Self {
        if fraction.is_finite() && fraction > 0.0 {
            self.viewport_fraction = fraction;
        }
        self
    }

    /// Pins an explicit page extent in dp instead of deriving it from
    /// the viewport fraction (the foundation `PageSnap` explicit extent).
    ///
    /// The page slots take this exact width; the viewport itself still
    /// measures from layout. Non-finite or non-positive values are
    /// ignored.
    #[must_use]
    pub fn page_width_dp(mut self, width_dp: f32) -> Self {
        if width_dp.is_finite() && width_dp > 0.0 {
            self.page_width_dp = Some(width_dp);
        }
        self
    }

    /// Sets the scroll physics under the page snapping
    /// (`TabBarView.physics`, wrapped in `PageScrollPhysics` by
    /// Flutter at `tabs.dart:2530-2531`; default clamping, matching
    /// Flutter's non-iOS default).
    #[must_use]
    pub const fn physics(mut self, physics: ScrollPhysics) -> Self {
        self.physics = physics;
        self
    }

    /// Spawns the pager as a child of `parent`.
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the pager root bundle and its page slots"
    )]
    pub fn spawn(self, parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
        let Self {
            pages,
            tabs,
            viewport_fraction,
            page_width_dp,
            physics,
        } = self;
        let page_count = pages.len();
        // Flutter's `PageView` takes its axis direction from the
        // ambient directionality (`widgets/page_view.dart:995-1001`):
        // RTL horizontal pages grow leftwards from the right edge.
        let rtl = theme.direction.is_rtl();
        let axis_direction = if rtl {
            AxisDirection::Left
        } else {
            AxisDirection::Right
        };
        // Percent slots resolve against the content row below, whose
        // width is the whole scrollable content (the page count
        // times one page extent as a percent of the viewport root),
        // so each slot measures `viewport_fraction` of the viewport
        // exactly like a direct child of the root would. Explicit
        // page widths keep their px size and the row shrink-wraps.
        let (slot_width, content_width) = match page_width_dp {
            Some(width) => (Val::Px(width), Val::Auto),
            None if page_count > 0 => {
                let count = usize_to_f32(page_count);
                (
                    Val::Percent(viewport_fraction * 100.0 / count),
                    Val::Percent(viewport_fraction * 100.0 * count),
                )
            }
            None => (Val::Percent(viewport_fraction * 100.0), Val::Percent(100.0)),
        };

        let mut scroll_view = ScrollViewState::default();
        scroll_view.axis = ScrollAxis::Horizontal;
        scroll_view.axis_direction = axis_direction;
        scroll_view.physics = physics;
        scroll_view.auto_measure = true;
        scroll_view.always_scrollable = true;
        // Flex-laid content under the inner row: the foundation sync
        // flips the wrapper flex and mirrors the painted
        // `ScrollPosition` for the reversed axis, like a
        // builder-spawned reversed view (SCROLL-04/WP-3).
        scroll_view.set_flex_content(FlexDirection::Row);

        let page_snap = page_width_dp.map_or_else(
            || PageSnap::from_viewport().with_viewport_fraction(viewport_fraction),
            PageSnap::new,
        );

        let mut root = parent.spawn((
            Md3TabBarViewState {
                tabs,
                page_count,
                viewport_fraction,
                page_width_dp,
                last_tabs_selected: 0,
                last_tabs_fractional: None,
                last_offset_x: 0.0,
                warp_target_offset: None,
                synced: false,
                rtl,
            },
            scroll_view,
            page_snap,
            ScrollConfig {
                physics,
                axis_direction: Some(axis_direction),
                ..Default::default()
            },
            ScrollPosition(Vec2::ZERO),
            RelativeCursorPosition::default(),
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                min_height: Val::Px(0.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Stretch,
                overflow: Overflow::scroll_x(),
                ..Default::default()
            },
        ));
        let owner = root.id();
        // The foundation drag observers (`applyUserOffset` physics,
        // kind-aware slop, fling-gated release) are the swipe gesture —
        // the same registration the `ScrollView` builder performs, so
        // the pager needs no gesture code of its own.
        register_scroll_drag_observers(&mut root.commands(), owner);
        // Page slots under the inner content row in logical child
        // order (Tab/a11y gather follows the tree, so order and
        // `TabIndex` stay put); the row reverses in RTL while the
        // root stays the physical scroll window (#372/#374). The
        // row also carries `ScrollContentWrapper` so the foundation
        // sync flips its flex and paints bouncing overscroll
        // through it on reversed views.
        root.with_children(|root| {
            root.spawn((
                Md3TabBarViewContent,
                ScrollContentWrapper,
                Node {
                    width: content_width,
                    height: Val::Percent(100.0),
                    flex_shrink: 0.0,
                    flex_direction: if rtl {
                        FlexDirection::RowReverse
                    } else {
                        FlexDirection::Row
                    },
                    align_items: AlignItems::Stretch,
                    ..Default::default()
                },
            ))
            .with_children(|content| {
                for (index, page) in pages.into_iter().enumerate() {
                    let mut slot = content.spawn((
                        Md3TabBarViewPage { index },
                        Md3A11yMeta::new(Md3A11yRole::TabPanel),
                        Node {
                            width: slot_width,
                            height: Val::Percent(100.0),
                            flex_shrink: 0.0,
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Stretch,
                            overflow: Overflow::clip(),
                            ..Default::default()
                        },
                    ));
                    slot.add_child(page);
                }
            });
        });
        owner
    }
}

/// Spawns an unlinked `TabBarView` pager over `pages` (see
/// [`Md3TabBarView::new`]).
pub fn md_tab_bar_view(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    pages: Vec<Entity>,
) -> Entity {
    Md3TabBarView::new(pages).spawn(parent, theme)
}

/// Measured main-axis viewport width for `state`: the pinned or
/// auto-measured extent wins, falling back to the previous layout
/// pass's [`ComputedNode`] size (the one-frame lag every `ComputedNode`
/// reader in this crate documents).
fn viewport_main_for(state: &ScrollViewState, computed: Option<&ComputedNode>) -> f32 {
    if state.viewport_extent.x.is_finite() && state.viewport_extent.x > 0.0 {
        return state.viewport_extent.x;
    }
    computed.map_or(0.0, |node| {
        let width = node.size().x * node.inverse_scale_factor;
        positive_or(width, 0.0)
    })
}

/// Resolved page extent: the [`PageSnap`] resolution first (explicit
/// extent, else viewport × fraction — Flutter's
/// `getPixelsFromPage` divisor), then the builder's explicit width,
/// then viewport × fraction for hosts that removed the snap.
fn page_extent_for(
    snap: Option<&PageSnap>,
    explicit: Option<f32>,
    viewport_fraction: f32,
    viewport_main: f32,
) -> f32 {
    if let Some(snap) = snap {
        let extent = snap.resolved_page_extent(viewport_main);
        if extent > 0.0 {
            return extent;
        }
    }
    if let Some(width) = explicit.filter(|width| width.is_finite() && *width > 0.0) {
        return width;
    }
    let derived = viewport_main * viewport_fraction;
    positive_or(derived, 0.0)
}

/// Leading offset of page 0 when a page is wider than the viewport
/// (Flutter `_initialPageOffset`, `widgets/page_view.dart:399-402`),
/// used by the snap-less fallback conversions.
fn initial_page_offset(extent: f32, viewport_main: f32) -> f32 {
    if extent > viewport_main && viewport_main > 0.0 {
        (extent - viewport_main) * 0.5
    } else {
        0.0
    }
}

/// Offset of `page` through the [`PageSnap`] geometry when present
/// (clamped to the measured range), else the same formula by hand. An
/// unmeasured range (`max_scroll <= 0`) stays unclamped so the initial
/// offset survives until the first layout pass.
fn offset_for_page(
    snap: Option<&PageSnap>,
    page: f32,
    viewport_main: f32,
    extent: f32,
    max_scroll: f32,
) -> f32 {
    let max = positive_or(max_scroll, f32::INFINITY);
    if let Some(snap) = snap {
        return snap.offset_for_page(page, viewport_main, max);
    }
    page.mul_add(extent, initial_page_offset(extent, viewport_main))
        .clamp(0.0, max)
}

/// Fractional page for `offset` through the [`PageSnap`] geometry when
/// present, else `(offset − initial offset) / extent` clamped at zero.
fn page_for_offset(snap: Option<&PageSnap>, offset: f32, viewport_main: f32, extent: f32) -> f32 {
    if let Some(snap) = snap {
        return snap.page_for_offset(offset, viewport_main);
    }
    if extent <= 0.0 || !offset.is_finite() {
        return 0.0;
    }
    (offset - initial_page_offset(extent, viewport_main)).max(0.0) / extent
}

/// Painted `ScrollPosition.x` for a logical (pixels-space) offset:
/// the mirror `max - offset` on a reversed (RTL) axis, the offset
/// itself otherwise. This is the one boundary where the pager's
/// logical offsets convert to the physical scroll window; the
/// foundation sync paints the same mirror for flex-content views,
/// and the sync's own jump writes stay consistent with it.
fn painted_offset_x(logical_x: f32, max_scroll: f32, rtl: bool) -> f32 {
    if rtl {
        let max = positive_or(max_scroll, 0.0);
        (max - logical_x).clamp(0.0, max)
    } else {
        logical_x
    }
}

/// Records the latest logical offset on the sync tracker, writing
/// only on a real move so settled pagers stay change-free.
fn note_offset_x(view: &mut Mut<Md3TabBarViewState>, offset_x: f32) {
    if (view.last_offset_x - offset_x).abs() > OFFSET_EPSILON_PX {
        view.last_offset_x = offset_x;
    }
}

/// Writes the painted [`ScrollPosition`] for `logical_x` into
/// `position`, only when it moves.
fn paint_position(position: &mut ScrollPosition, logical_x: f32, max_scroll: f32, rtl: bool) {
    let painted = painted_offset_x(logical_x, max_scroll, rtl);
    if (position.0.x - painted).abs() > OFFSET_EPSILON_PX {
        position.0.x = painted;
    }
}

/// Bidirectional `TabBarView` ↔ [`Md3TabsState`] sync (md-nav WP-14).
///
/// Runs after the foundation scroll sync has advanced drags, momentum,
/// page snapping, and programmatic animations for the frame, and
/// before the tab indicator paints, so a fractional write lands in the
/// same frame's indicator geometry. See the module docs for the
/// Flutter contract; the tracker on [`Md3TabBarViewState`] mirrors
/// Flutter's warp/scroll underway guards (`tabs.dart:2393`, `:2462`).
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive bidirectional pass: initial positioning, warp guard, and settle selection share the tracker state"
)]
pub(crate) fn sync_tab_bar_view_system(
    theme: Option<Res<Md3Theme>>,
    motion: Option<Res<UiMotionConfig>>,
    mut views: Query<(
        Entity,
        &mut Md3TabBarViewState,
        &mut ScrollViewState,
        Option<&PageSnap>,
        Option<&ComputedNode>,
        Option<&ScrollDragTracker>,
        Option<&mut ScrollPosition>,
        Option<&mut ScrollConfig>,
    )>,
    mut contents: Query<(&ChildOf, &mut Node), With<Md3TabBarViewContent>>,
    mut tabs_states: Query<&mut Md3TabsState>,
) {
    let reduced_motion = theme.as_ref().is_some_and(|theme| theme.reduced_motion)
        || motion.as_ref().is_some_and(|motion| motion.reduced_motion);
    let theme_rtl = theme.as_ref().map(|theme| theme.direction.is_rtl());
    let mut flips: Vec<Entity> = Vec::new();

    for (
        entity,
        mut view,
        mut scroll,
        snap,
        computed,
        drag_tracker,
        mut scroll_position,
        mut scroll_config,
    ) in &mut views
    {
        let tabs_entity = view.tabs;
        // Flutter asserts the children/controller length match
        // (`tabs.dart:2508`); the count marker on the linked state is
        // the earliest point this sync can see both lengths.
        if let Some(tabs_entity) = tabs_entity
            && let Ok(state) = tabs_states.get(tabs_entity)
            && let Some(count) = state.count
        {
            debug_assert_eq!(
                view.page_count, count,
                "Md3TabBarView page count {} does not match the linked Md3TabsState count {count}",
                view.page_count,
            );
        }
        if view.page_count == 0 {
            continue;
        }
        // Runtime direction change (#374): flip the axis direction
        // (state + config, so the foundation sync mirrors the paint
        // and chases the wrapper flex) and repaint the window for
        // the new direction. The logical offset, drag tracker,
        // snap, and warp targets are pixels-space values and do not
        // move, so the current page — including mid-swipe — stays
        // exactly where it was; only the content row's flex flips
        // (second phase below). Settled pagers only read-compare
        // here, so resting frames stay write-free.
        if let Some(want_rtl) = theme_rtl
            && want_rtl != view.rtl
        {
            let axis_direction = if want_rtl {
                AxisDirection::Left
            } else {
                AxisDirection::Right
            };
            scroll.axis_direction = axis_direction;
            if let Some(config) = scroll_config.as_deref_mut()
                && config.axis_direction != Some(axis_direction)
            {
                config.axis_direction = Some(axis_direction);
            }
            view.rtl = want_rtl;
            flips.push(entity);
            if let Some(position) = scroll_position.as_deref_mut() {
                paint_position(position, scroll.offset.x, scroll.max_offset().x, want_rtl);
            }
        }
        let viewport_main = viewport_main_for(&scroll, computed);
        let extent = page_extent_for(
            snap,
            view.page_width_dp,
            view.viewport_fraction,
            viewport_main,
        );
        if extent <= 0.0 {
            // Unmeasured pager: keep the tracker honest so the offset
            // travel during the unmeasured window never reads as a
            // swipe once layout lands.
            note_offset_x(&mut view, scroll.offset.x);
            continue;
        }
        let max_page = usize_to_f32(view.page_count - 1);
        let max_scroll = scroll.max_offset().x;

        // Deferred initial positioning: jump (never animate) to the
        // linked selection, like `PageController(initialPage:)` —
        // Flutter `tabs.dart:2333`.
        if !view.synced {
            let target_page = match tabs_entity.and_then(|entity| tabs_states.get(entity).ok()) {
                Some(state) => state
                    .fractional_value
                    .unwrap_or_else(|| usize_to_f32(state.selected_index))
                    .clamp(0.0, max_page),
                None => page_for_offset(snap, scroll.offset.x, viewport_main, extent)
                    .clamp(0.0, max_page),
            };
            let target = offset_for_page(snap, target_page, viewport_main, extent, max_scroll);
            let offset_y = scroll.offset.y;
            let _ = scroll.jump_to(Vec2::new(target, offset_y));
            if let Some(position) = scroll_position.as_deref_mut() {
                paint_position(position, target, max_scroll, view.rtl);
            }
            view.synced = true;
            view.warp_target_offset = None;
            if let Some(tabs_entity) = tabs_entity
                && let Ok(state) = tabs_states.get(tabs_entity)
            {
                view.last_tabs_selected = state.selected_index;
                view.last_tabs_fractional = state.fractional_value;
            }
            note_offset_x(&mut view, scroll.offset.x);
            continue;
        }

        // Tabs → view: an external selection or fractional change
        // (tab activation, host pager) starts a warp. Retargeting on a
        // mid-warp change mirrors Flutter, whose scroll activity is
        // replaced by the new `animateToPage` (`tabs.dart:2314`).
        if let Some(tabs_entity) = tabs_entity
            && let Ok(state) = tabs_states.get(tabs_entity)
            && (state.selected_index != view.last_tabs_selected
                || state.fractional_value != view.last_tabs_fractional)
        {
            let target_page = state
                .fractional_value
                .unwrap_or_else(|| usize_to_f32(state.selected_index))
                .clamp(0.0, max_page);
            let target = offset_for_page(snap, target_page, viewport_main, extent, max_scroll);
            let offset_y = scroll.offset.y;
            if reduced_motion {
                let _ = scroll.jump_to(Vec2::new(target, offset_y));
                if let Some(position) = scroll_position.as_deref_mut() {
                    paint_position(position, target, max_scroll, view.rtl);
                }
            } else {
                scroll.animate_to(
                    Vec2::new(target, offset_y),
                    TAB_INDICATOR_DURATION.as_secs_f32(),
                    EasingCurve::Ease,
                );
            }
            view.warp_target_offset = Some(target);
            view.last_tabs_selected = state.selected_index;
            view.last_tabs_fractional = state.fractional_value;
            note_offset_x(&mut view, scroll.offset.x);
            continue;
        }

        // Warp guard (Flutter `_warpUnderwayCount > 0`): the pager's
        // own programmatic travel is not a user scroll.
        if let Some(target) = view.warp_target_offset {
            let reached = (scroll.offset.x - target).abs() <= OFFSET_EPSILON_PX;
            if scroll.is_animating() && !reached {
                note_offset_x(&mut view, scroll.offset.x);
                continue;
            }
            view.warp_target_offset = None;
            if reached {
                if let Some(tabs_entity) = tabs_entity
                    && let Ok(state) = tabs_states.get(tabs_entity)
                {
                    view.last_tabs_selected = state.selected_index;
                    view.last_tabs_fractional = state.fractional_value;
                }
                note_offset_x(&mut view, scroll.offset.x);
                continue;
            }
            // Interrupted by the user (or clamped by a resize) before
            // reaching the target: fall through and let the view drive
            // the tabs state again this frame.
        }

        // View → tabs: the pager offset drives the fractional value,
        // and a settled page selects through `Md3TabsState::select`
        // (which clears the fractional value), mirroring Flutter's
        // scroll-end index sync (`tabs.dart:2488`).
        let offset_x = scroll.offset.x;
        if let Some(tabs_entity) = tabs_entity {
            let offset_changed = (offset_x - view.last_offset_x).abs() > OFFSET_EPSILON_PX;
            let drag_active = drag_tracker.is_some_and(ScrollDragTracker::is_active);
            // A snap spring already resting on its target is not
            // motion: at the leading edge (page 0) the foundation
            // sync defers the snap step itself, so the target can
            // stay recorded after the spring lands exactly on it.
            let snapping = snap.is_some_and(|snap| {
                snap.snapping_target()
                    .is_some_and(|target| (target - offset_x).abs() > OFFSET_EPSILON_PX)
            });
            let page = page_for_offset(snap, offset_x, viewport_main, extent).clamp(0.0, max_page);
            let rounded = page.round();
            let settled = (page - rounded).abs() <= PAGE_EPSILON
                && !scroll.is_animating()
                && scroll.scroll_velocity == Vec2::ZERO
                && !drag_active
                && !snapping;
            if settled {
                let index = f32_to_usize(rounded).min(view.page_count - 1);
                if let Ok(mut state) = tabs_states.get_mut(tabs_entity)
                    && (state.fractional_value.is_some() || state.selected_index != index)
                {
                    state.select(index);
                    view.last_tabs_selected = state.selected_index;
                    view.last_tabs_fractional = state.fractional_value;
                }
            } else if offset_changed && let Ok(mut state) = tabs_states.get_mut(tabs_entity) {
                state.fractional_value = Some(page);
                view.last_tabs_fractional = Some(page);
                view.last_tabs_selected = state.selected_index;
            }
        }
        note_offset_x(&mut view, offset_x);
    }

    // Second phase of a runtime direction flip (#374): toggle each
    // flipped pager's inner content row now that the root writes
    // above are dropped (the foundation sync reaches the same flex
    // through the config change; setting it here keeps the painted
    // row and the axis in step within the frame).
    if !flips.is_empty() {
        let want_flex = if theme_rtl == Some(true) {
            FlexDirection::RowReverse
        } else {
            FlexDirection::Row
        };
        for (child_of, mut node) in &mut contents {
            if flips.contains(&child_of.parent()) && node.flex_direction != want_flex {
                node.flex_direction = want_flex;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{offset_for_page, page_extent_for, page_for_offset, painted_offset_x};
    use bevy::math::Vec2;
    use bevy_ui_foundation::{PageSnap, ScrollViewState};

    #[test]
    fn fallback_conversions_round_trip_full_pages() {
        // Without a PageSnap the hand conversions mirror
        // `getPixelsFromPage`/`getPageFromPixels` at fraction 1.0
        // (`widgets/page_view.dart:404-421`): page 2 of 300 px pages
        // sits at 600 px and back.
        let target = offset_for_page(None, 2.0, 300.0, 300.0, 600.0);
        assert!((target - 600.0).abs() < 1e-3);
        assert!((page_for_offset(None, target, 300.0, 300.0) - 2.0).abs() < 1e-3);
        assert!((page_for_offset(None, 450.0, 300.0, 300.0) - 1.5).abs() < 1e-3);
    }

    #[test]
    fn snap_conversions_match_page_snap_geometry() {
        // With a PageSnap the sync defers to its geometry: explicit
        // extent 400 in a 300 viewport centres page 0 at 50 px
        // (`_initialPageOffset`), and page 2 lands at 850 px.
        let snap = PageSnap::new(400.0);
        let target = offset_for_page(Some(&snap), 2.0, 300.0, 400.0, 2_000.0);
        assert!((target - 850.0).abs() < 1e-3, "got {target}");
        assert!((page_for_offset(Some(&snap), target, 300.0, 400.0) - 2.0).abs() < 1e-3);
        // The unmeasured-range guard keeps the raw target.
        let raw = offset_for_page(Some(&snap), 2.0, 300.0, 400.0, 0.0);
        assert!((raw - 850.0).abs() < 1e-3, "got {raw}");
    }

    #[test]
    fn page_extent_resolution_prefers_explicit_then_viewport_fraction() {
        // Explicit PageSnap extent wins over the viewport fraction;
        // the snap-less fallback derives viewport × fraction.
        let snap = PageSnap::new(240.0);
        assert!((page_extent_for(Some(&snap), Some(240.0), 1.0, 300.0) - 240.0).abs() < 1e-3);
        let half = PageSnap::from_viewport().with_viewport_fraction(0.5);
        assert!((page_extent_for(Some(&half), None, 0.5, 300.0) - 150.0).abs() < 1e-3);
        assert!((page_extent_for(None, Some(240.0), 1.0, 300.0) - 240.0).abs() < 1e-3);
        assert!((page_extent_for(None, None, 0.5, 300.0) - 150.0).abs() < 1e-3);
        assert!((page_extent_for(None, None, 1.0, 0.0)).abs() < 1e-3);
    }

    #[test]
    fn painted_offset_mirrors_at_the_boundary_only_in_rtl() {
        // Logical page offsets (0/300/600 over a 600 max) paint
        // mirrored in RTL and identical in LTR (#374); an
        // unmeasured range paints at 0 rather than going negative.
        assert!((painted_offset_x(600.0, 600.0, false) - 600.0).abs() < 1e-3);
        assert!((painted_offset_x(600.0, 600.0, true)).abs() < 1e-3);
        assert!((painted_offset_x(0.0, 600.0, true) - 600.0).abs() < 1e-3);
        assert!((painted_offset_x(300.0, 600.0, true) - 300.0).abs() < 1e-3);
        assert!(painted_offset_x(300.0, 0.0, true).abs() < 1e-3);
    }

    #[test]
    fn viewport_extent_reads_pinned_state() {
        let mut state = ScrollViewState::default();
        state.set_extents(Vec2::new(300.0, 200.0), Vec2::new(900.0, 200.0));
        assert!((state.viewport_extent.x - 300.0).abs() < 1e-3);
        assert!((state.max_offset().x - 600.0).abs() < 1e-3);
    }
}
