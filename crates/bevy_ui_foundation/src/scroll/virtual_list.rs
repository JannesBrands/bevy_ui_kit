//! Fixed-extent list virtualization state, view, and sync systems.

use super::behavior::ScrollBehaviorSpawnFlags;
use super::config::ScrollConfig;
use super::constants::DEFAULT_VIRTUAL_ITEM_EXTENT_PX;
use super::constants::DEFAULT_VIRTUAL_OVERSCAN;
use super::constants::VIRTUAL_EXTENT_CHANGE_EPSILON_PX;
use super::fixed_extent::FixedExtentSnap;
use super::fixed_extent::representative_logical_index;
use super::observers::register_scroll_drag_observers;
use super::physics::ScrollAxis;
use super::physics::ScrollClipBehavior;
use super::physics::ScrollDecelerationRate;
use super::physics::ScrollPhysics;
use super::scrollbar::ScrollbarSide;
use super::scrollbar_spawn::ScrollbarSpec;
use super::scrollbar_spawn::spawn_scrollbar;
use super::state::ScrollExtentsMeasured;
use super::state::ScrollViewState;
use super::view::ScrollContentWrapper;
use super::view::insert_root_pickable;
use super::view::resolve_spawn_config;
use super::virtual_common::cache_overscan_items;
use super::virtual_common::clamped_scroll_offset;
use super::virtual_common::main_of;
use super::virtual_common::main_vec;
use super::virtual_common::measured_viewport_extent_px;
use super::virtual_common::resolve_requested_offset;
use super::virtual_common::resolved_cache_extent_px as resolve_cache_extent_px;
use super::virtual_common::sanitized_item_extent_px;
use super::virtual_common::system_written_size_target;
use super::virtual_common::visible_range_with_overscan;
use crate::core::AnyUiElement;
use crate::core::IntoUiElement;
use crate::core::ParentElement;
use crate::core::Styled;
use crate::core::UiStyle;
use crate::layout::SafeAreaNode;
use crate::numeric::usize_to_f32;
use bevy::camera::visibility::Visibility;
use bevy::color::Color;
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::ecs::system::Query;
use bevy::ui::ComputedNode;
use bevy::ui::FlexDirection;
use bevy::ui::Node;
use bevy::ui::PositionType;
use bevy::ui::RelativeCursorPosition;
use bevy::ui::ScrollPosition;
use bevy::ui::Val;
use std::collections::HashMap;
use std::collections::VecDeque;
use std::collections::hash_map::Entry;
use std::ops::Range;
use std::sync::Arc;

/// Virtualization state for a fixed-extent list.
///
/// `materialized` maps logical item indices to the entities that currently represent them. It is
/// maintained by [`Self::reconcile`] and by [`sync_virtual_lists_system`].
#[derive(Component, Debug, Clone, PartialEq)]
pub struct VirtualListState {
    /// Total number of logical items.
    pub total_count: usize,
    /// Uniform item extent in logical pixels (row height when
    /// vertical, column width when horizontal).
    pub item_extent_px: f32,
    /// Current viewport extent in logical pixels along the main axis.
    pub viewport_extent_px: f32,
    /// Current scroll offset in logical pixels along the main axis.
    pub scroll_offset_px: f32,
    /// Scroll axis of the list (WP-8/S-23): [`ScrollAxis::Vertical`]
    /// (default) or [`ScrollAxis::Horizontal`]. `Both` is not used —
    /// a two-axis surface is a [`super::virtual_grid::VirtualGridView`]
    /// (vertical scrolling) or two composed lists.
    pub axis: ScrollAxis,
    /// Pixel cache extent beyond each viewport edge (WP-8/S-22:
    /// Flutter's `cacheExtent`, `rendering/viewport.dart:294-303`).
    ///
    /// `None` (the default) resolves to `0.8 × viewport` (or the
    /// `250 px` fallback when the viewport extent is `0`) via
    /// [`Self::resolved_cache_extent_px`]; the item overscan derives
    /// from it per [`Self::effective_overscan`] unless [`Self::overscan`]
    /// was set explicitly.
    pub cache_extent_px: Option<f32>,
    /// Number of extra items materialized beyond each viewport edge.
    ///
    /// Acts as an override with priority over the pixel cache extent
    /// when set explicitly (via the builder's `overscan(...)`, which
    /// also flags [`Self::overscan_is_explicit`], or by assigning a
    /// non-default value); see [`Self::effective_overscan`].
    pub overscan: usize,
    /// Whether [`Self::overscan`] was set explicitly (builder
    /// `overscan(...)` or a direct non-default assignment), giving it
    /// priority over [`Self::cache_extent_px`] (WP-8/S-22).
    pub overscan_is_explicit: bool,
    /// Keep-alive retention bound (WP-8/S-24): at most this many
    /// out-of-range items stay materialized (hidden via
    /// [`Visibility::Hidden`]; Bevy 0.20's `Display` is a `Node` field,
    /// not a component Commands can insert, and rows are absolutely
    /// positioned so hidden rows hold no layout space) instead of
    /// being despawned; `0` (the default) despawns immediately, as
    /// before. Re-entry restores [`Visibility::Inherited`].
    pub keep_alive_max: usize,
    /// Indices currently retained out of range by keep-alive, oldest
    /// first (eviction order); every entry is also in
    /// [`Self::materialized`]. A deque so evicting the oldest entry
    /// is `pop_front` instead of a shifting `remove(0)`.
    pub retained: VecDeque<usize>,
    /// Currently spawned items keyed by logical index (in-range items
    /// plus keep-alive-retained ones).
    pub materialized: HashMap<usize, Entity>,
    /// Last placement written per materialized index (crate-internal
    /// bookkeeping): the reconcile compares against it to skip
    /// redundant placement inserts, and seeds the system-written
    /// size from its extent so an extent change can rewrite the
    /// row size the position system wrote (never a host size).
    pub(crate) last_placements: HashMap<usize, VirtualListItemPosition>,
    /// Scrollable content node whose height is `total_count * item_extent_px`.
    ///
    /// Materialized rows are parented under this node and absolutely positioned
    /// at `index * item_extent_px`, so the surrounding scroll container gets a
    /// real content extent instead of stacking rows in `HashMap` iteration order.
    /// The spacer doubles as the scroll content wrapper
    /// ([`ScrollContentWrapper`]): past-edge bouncing overscroll paints
    /// through its `UiTransform` translation (WP-3).
    pub content_entity: Option<Entity>,
    /// Whether [`Self::scroll_offset_px`] may sit outside the legal range
    /// (bouncing physics, driven by the sibling `ScrollViewState` in
    /// [`sync_virtual_lists_system`]); while `false` the offset clamps
    /// into range as before.
    pub allow_overscroll: bool,
    /// Logical index of content position `0` (WP-2): the representative
    /// a materialized row builds for is derived from
    /// `content_index + index_offset` (see [`Self::representative_index`]),
    /// so a window can start at a negative logical index (wheel laps,
    /// epoch-relative day columns) while content positions stay
    /// `usize` along the spacer. Defaults to `0`.
    pub index_offset: i64,
    /// Whether representatives wrap modulo [`Self::total_count`] (WP-2,
    /// looping wheels): content position `p` builds logical index
    /// `(p + index_offset) mod total_count` instead of the raw logical
    /// index. The scroll range stays the finite spacer
    /// (`total_count * item_extent_px`); hosts paint/normalize laps
    /// through [`super::fixed_extent::FixedExtentSnap`]. Defaults to
    /// `false`. The mapping is captured when a row materializes:
    /// changing it on a live list rewrites
    /// [`VirtualListItemPosition`]s but does not rebuild rows that
    /// already exist.
    pub looping: bool,
}

impl Default for VirtualListState {
    fn default() -> Self {
        Self {
            total_count: 0,
            item_extent_px: DEFAULT_VIRTUAL_ITEM_EXTENT_PX,
            viewport_extent_px: 0.0,
            scroll_offset_px: 0.0,
            axis: ScrollAxis::Vertical,
            cache_extent_px: None,
            overscan: DEFAULT_VIRTUAL_OVERSCAN,
            overscan_is_explicit: false,
            keep_alive_max: 0,
            retained: VecDeque::new(),
            materialized: HashMap::new(),
            last_placements: HashMap::new(),
            content_entity: None,
            allow_overscroll: false,
            index_offset: 0,
            looping: false,
        }
    }
}

impl VirtualListState {
    /// Creates scroll state for `total_count` rows of `item_extent_px` in a viewport.
    ///
    /// Non-finite or non-positive item extents fall back to
    /// `DEFAULT_VIRTUAL_ITEM_EXTENT_PX`; negative viewport extents collapse to zero.
    #[must_use]
    pub fn new(total_count: usize, item_extent_px: f32, viewport_extent_px: f32) -> Self {
        Self {
            total_count,
            item_extent_px: sanitized_item_extent_px(item_extent_px),
            viewport_extent_px: if viewport_extent_px.is_finite() {
                viewport_extent_px.max(0.0)
            } else {
                0.0
            },
            ..Self::default()
        }
    }

    /// Logical index of content position `content_index`:
    /// `content_index + index_offset`, signed so windows can start
    /// before logical `0`.
    #[must_use]
    pub fn logical_index(&self, content_index: usize) -> i64 {
        i64::try_from(content_index)
            .unwrap_or(i64::MAX)
            .saturating_add(self.index_offset)
    }

    /// Representative index a row at content position `content_index`
    /// builds for: the logical index modulo [`Self::total_count`] when
    /// [`Self::looping`], the logical index itself (bounded) otherwise,
    /// and `None` when the logical index falls outside the bounded
    /// range or the list is empty. This is the index
    /// [`Self::reconcile`] hands the build factory, so on-demand label
    /// generation (epoch-day → label) never materializes every item.
    #[must_use]
    pub fn representative_index(&self, content_index: usize) -> Option<usize> {
        let logical = self.logical_index(content_index);
        let representative =
            representative_logical_index(logical, Some(self.total_count), self.looping)?;
        usize::try_from(representative).ok()
    }

    /// Largest legal scroll offset in logical pixels.
    #[must_use]
    pub const fn max_scroll(&self) -> f32 {
        // Not `mul_add`: the content extent has to round like it does in
        // `sync_virtual_lists_system`, or a viewport of exactly that extent
        // keeps a tiny scroll range.
        let content_extent_px = usize_to_f32(self.total_count) * self.item_extent_px;
        let max = content_extent_px - self.viewport_extent_px;
        if max > 0.0 { max } else { 0.0 }
    }

    /// Cache extent in logical pixels after resolution (WP-8/S-22):
    /// the configured [`Self::cache_extent_px`] when finite and
    /// non-negative, otherwise `0.8 × viewport`
    /// (`CACHE_EXTENT_VIEWPORT_FRACTION`, Flutter's
    /// `ScrollCacheExtent.viewport(0.8)`), with the `250 px` fallback
    /// (`CACHE_EXTENT_FALLBACK_PX`) when the viewport extent is `0`.
    #[must_use]
    pub fn resolved_cache_extent_px(&self) -> f32 {
        resolve_cache_extent_px(self.cache_extent_px, self.viewport_extent_px)
    }

    /// Overscan items per viewport edge after resolution (WP-8/S-22).
    ///
    /// An explicitly set [`Self::overscan`] wins (builder
    /// `overscan(...)`, the [`Self::overscan_is_explicit`] flag, or a
    /// non-default direct assignment); otherwise the item count is
    /// derived from the pixel cache extent:
    /// `ceil(resolved_cache / item_extent)` — so small rows cache a
    /// full screenful ahead instead of a fixed `±3` items.
    #[must_use]
    pub fn effective_overscan(&self) -> usize {
        if self.overscan_is_explicit || self.overscan != DEFAULT_VIRTUAL_OVERSCAN {
            return self.overscan;
        }
        let extent = self.item_extent_px;
        if !extent.is_finite() || extent <= 0.0 {
            return self.overscan;
        }
        cache_overscan_items(self.resolved_cache_extent_px(), extent)
    }

    /// Range of logical indices that intersect the viewport, including overscan.
    ///
    /// The range is empty when the list has no items or the viewport has no extent. Its length is
    /// bounded by the viewport size and the effective overscan, never by
    /// [`Self::total_count`].
    #[must_use]
    pub fn visible_range(&self) -> Range<usize> {
        visible_range_with_overscan(
            self.total_count,
            self.item_extent_px,
            self.viewport_extent_px,
            self.scroll_offset_px,
            self.effective_overscan(),
        )
    }

    /// Scrolls by `delta_px` and returns the actually consumed distance.
    #[must_use]
    pub const fn scroll_by(&mut self, delta_px: f32) -> f32 {
        if !delta_px.is_finite() {
            return 0.0;
        }

        self.clamp_scroll();
        let before = self.scroll_offset_px;
        self.scroll_offset_px = (before + delta_px).clamp(0.0, self.max_scroll());
        self.scroll_offset_px - before
    }

    /// Replaces the logical item count and clamps the current scroll offset.
    pub const fn set_total_count(&mut self, count: usize) {
        self.total_count = count;
        self.clamp_scroll();
    }

    /// Updates the viewport extent and clamps the current scroll offset.
    pub const fn set_viewport_extent(&mut self, extent_px: f32) {
        self.viewport_extent_px = if extent_px.is_finite() {
            extent_px.max(0.0)
        } else {
            0.0
        };
        self.clamp_scroll();
    }

    /// Materializes visible items and despawns (or retains) items that
    /// left the visible range.
    ///
    /// `build_item` receives the representative index
    /// ([`Self::representative_index`]: `index_offset`-shifted,
    /// modulo-wrapped when [`Self::looping`]), [`Commands`], and the list container so it can
    /// spawn and parent the row itself. Existing entities for still-visible indices are preserved
    /// and their [`VirtualListItemPosition`] is rewritten whenever it
    /// actually changes (WP-8/S-24): an `item_extent_px` change
    /// repositions occupied rows in the same reconcile instead of
    /// leaving stale offsets until recycle, while an unchanged
    /// placement is not re-inserted per scroll frame. Out-of-range items despawn immediately unless
    /// keep-alive retention ([`Self::keep_alive_max`]) holds them
    /// hidden; a retained item re-entering the range keeps its entity
    /// (and host component state) and gets its display restored.
    pub fn reconcile(
        &mut self,
        commands: &mut Commands,
        container: Entity,
        build_item: &dyn Fn(usize, &mut Commands, Entity) -> Entity,
    ) {
        self.clamp_scroll();
        let range = self.visible_range();

        // Out-of-range items: retain (hidden) while the keep-alive
        // budget lasts, despawn the rest; evict the oldest retained
        // items beyond the budget.
        let out_of_range: Vec<usize> = self
            .materialized
            .keys()
            .copied()
            .filter(|index| !range.contains(index))
            .collect();
        for index in out_of_range {
            let Some(entity) = self.materialized.get(&index).copied() else {
                continue;
            };
            if self.retained.iter().any(|retained| *retained == index) {
                continue;
            }
            if self.retained.len() < self.keep_alive_max {
                self.retained.push_back(index);
                commands.entity(entity).insert(Visibility::Hidden);
            } else {
                self.materialized.remove(&index);
                self.last_placements.remove(&index);
                commands.entity(entity).despawn();
            }
        }
        while self.retained.len() > self.keep_alive_max {
            let Some(evicted) = self.retained.pop_front() else {
                break;
            };
            self.last_placements.remove(&evicted);
            if let Some(entity) = self.materialized.remove(&evicted) {
                commands.entity(entity).despawn();
            }
        }

        for index in range {
            // Placement + representative are resolved before the entry
            // match so no `self` borrow is held across it (WP-2: the
            // factory receives the representative index — content
            // positions stay the materialized keys, but
            // labels/content are built for the logical representative,
            // modulo-wrapped when looping, epoch-shifted by
            // `index_offset`).
            let representative = self.representative_index(index).unwrap_or(index);
            let previous = self.last_placements.get(&index).copied();
            let placement = VirtualListItemPosition {
                index,
                logical_index: self.logical_index(index),
                representative_index: representative,
                item_extent_px: self.item_extent_px,
                axis: self.axis,
                // Seed the system-written size from the extent this
                // row had last reconcile: the position system only
                // rewrites a pixel size the system itself wrote, so
                // an extent change follows through while an explicit
                // host size (any other pixel value) stays protected.
                system_written_main_size_px: previous
                    .map(|previous| previous.item_extent_px.max(0.0)),
            };
            let entity = match self.materialized.entry(index) {
                Entry::Vacant(entry) => {
                    let entity = build_item(representative, commands, container);
                    entry.insert(entity);
                    entity
                }
                Entry::Occupied(entry) => *entry.get(),
            };
            // Refresh the placement only on an actual change (S-24):
            // extents may have changed since this row materialized,
            // but a steady-state scroll frame re-inserts nothing.
            let unchanged = previous.is_some_and(|previous| previous.same_placement(&placement));
            self.last_placements.insert(index, placement);
            if !unchanged {
                commands.entity(entity).insert(placement);
            }
            if let Some(position_in_retained) =
                self.retained.iter().position(|retained| *retained == index)
            {
                let _ = self.retained.remove(position_in_retained);
                commands.entity(entity).insert(Visibility::Inherited);
            }
        }
    }

    /// Clamps [`Self::scroll_offset_px`] into the legal scroll range,
    /// unless [`Self::allow_overscroll`] (bouncing) permits an
    /// out-of-range offset, in which case only non-finite values are
    /// sanitized away.
    const fn clamp_scroll(&mut self) {
        self.scroll_offset_px = clamped_scroll_offset(
            self.scroll_offset_px,
            self.max_scroll(),
            self.allow_overscroll,
        );
    }
}

/// Type-erased factory that spawns the entity for one virtual list index.
pub type VirtualItemBuildFn = dyn Fn(usize, &mut Commands, Entity) -> Entity + Send + Sync;

/// Component paired with [`VirtualListState`] that stores the item factory.
#[derive(Component)]
pub struct VirtualListBuilder {
    /// Factory invoked with the logical index, [`Commands`], and the list container.
    pub build_item: Arc<VirtualItemBuildFn>,
}

impl VirtualListBuilder {
    /// Creates an item builder from any `Send + Sync` factory closure.
    #[must_use]
    pub fn new(
        build_item: impl Fn(usize, &mut Commands, Entity) -> Entity + Send + Sync + 'static,
    ) -> Self {
        Self {
            build_item: Arc::new(build_item),
        }
    }

    /// Spawns the entity for `index`, parented under `container` by the factory itself.
    #[must_use]
    pub fn build(&self, index: usize, commands: &mut Commands, container: Entity) -> Entity {
        (self.build_item)(index, commands, container)
    }
}

/// Deterministic row placement for a materialized virtual list item.
///
/// [`position_virtual_list_items_system`] applies this to the row's [`Node`]:
/// rows are absolutely positioned at `index * item_extent_px` along the
/// list's [`Self::axis`] (`top` when vertical, `left` when horizontal),
/// exactly like `ListView.builder`'s fixed-extent layout instead of flex
/// flow order.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct VirtualListItemPosition {
    /// Content position inside the virtual list spacer (the
    /// materialized key; placement multiplies this by the extent).
    pub index: usize,
    /// Signed logical index of this row: `index + index_offset` of the
    /// owning [`VirtualListState`] at materialization time (WP-2).
    pub logical_index: i64,
    /// Representative index the row was built for: the logical index
    /// modulo the item count when looping, else the logical index
    /// bounded into the list (WP-2).
    pub representative_index: usize,
    /// Uniform row extent in logical pixels.
    pub item_extent_px: f32,
    /// Axis the row is positioned along (WP-8/S-23).
    pub axis: ScrollAxis,
    /// Main-axis pixel size the position system last wrote (or the
    /// previous extent reconcile seeded): the ownership record that
    /// lets an `item_extent_px` change rewrite a system-written row
    /// size while explicit host pixel sizes stay untouched.
    /// Maintained by reconcile/positioning; hosts should not set it.
    pub system_written_main_size_px: Option<f32>,
}

impl VirtualListItemPosition {
    /// Absolute main-axis offset in logical pixels (`top` for vertical
    /// lists, `left` for horizontal ones).
    #[must_use]
    pub const fn main_offset_px(&self) -> f32 {
        usize_to_f32(self.index) * self.item_extent_px
    }

    /// Absolute top offset in logical pixels (the vertical case of
    /// [`Self::main_offset_px`], kept for existing callers).
    #[must_use]
    pub const fn top_px(&self) -> f32 {
        self.main_offset_px()
    }

    /// Whether `other` lays this row out identically, ignoring the
    /// system-written-size bookkeeping: reconcile uses it to skip
    /// re-inserting an unchanged placement on steady-state frames.
    #[allow(
        clippy::float_cmp,
        reason = "placement identity is exact field equality for the reconcile skip test"
    )]
    pub(crate) fn same_placement(&self, other: &Self) -> bool {
        self.index == other.index
            && self.logical_index == other.logical_index
            && self.representative_index == other.representative_index
            && self.item_extent_px == other.item_extent_px
            && self.axis == other.axis
    }
}

/// Fluent builder for a virtualized, fixed-extent list.
pub struct VirtualListView {
    /// Layout and visual style of the container node.
    style: UiStyle,
    /// Static children spawned before the materialized items.
    children: Vec<AnyUiElement>,
    /// Total number of logical items.
    total_count: usize,
    /// Uniform item extent in logical pixels.
    item_extent_px: f32,
    /// Current viewport extent in logical pixels.
    viewport_extent_px: f32,
    /// Number of extra items materialized beyond each viewport edge.
    overscan: usize,
    /// Whether [`Self::overscan`] was set through the builder (an
    /// explicit override over the pixel cache extent, WP-8/S-22).
    overscan_set: bool,
    /// Pixel cache extent override (`None` keeps the Flutter default).
    cache_extent_px: Option<f32>,
    /// Keep-alive retention bound for out-of-range rows (WP-8/S-24).
    keep_alive_max: usize,
    /// Initial scroll offset in logical pixels.
    scroll_offset_px: f32,
    /// Logical index of content position `0` (WP-2).
    index_offset: i64,
    /// Whether representatives wrap modulo `total_count` (WP-2).
    looping: bool,
    /// Built-in scrollbar overlay options.
    scrollbar: ScrollbarSpec,
    /// Scroll axis of the list (WP-8/S-23).
    axis: ScrollAxis,
    /// Per-view configuration (spawned on the root).
    config: Option<ScrollConfig>,
    /// Scroll physics policy (`None` takes it from the config).
    physics: Option<ScrollPhysics>,
    /// Bouncing deceleration rate (`None` takes it from the config).
    deceleration_rate: Option<ScrollDecelerationRate>,
    /// Viewport clipping behaviour of the spawned view.
    clip_behavior: ScrollClipBehavior,
    /// Item factory shared with [`VirtualListBuilder`].
    build_item: Arc<VirtualItemBuildFn>,
    /// Whether a scrollbar builder call was used (WP-2 inheritance).
    scrollbar_set: bool,
}

impl VirtualListView {
    /// Creates a vertical virtual list with a fixed row extent.
    ///
    /// The root is a real scroll viewport: it carries [`ScrollViewState`],
    /// [`ScrollPosition`], and [`RelativeCursorPosition`] (deliberately no stock
    /// `bevy_ui_widgets::ScrollArea`, whose wheel observer would kill a seeded
    /// trackpad-pan coast — see the module docs), so mouse-wheel input scrolls the
    /// list out of the box. Rows are positioned at
    /// `index * item_extent_px` inside a content spacer of
    /// `total_count * item_extent_px` logical pixels.
    #[must_use]
    pub fn new(
        total_count: usize,
        item_extent_px: f32,
        viewport_extent_px: f32,
        build_item: impl Fn(usize, &mut Commands, Entity) -> Entity + Send + Sync + 'static,
    ) -> Self {
        let item_extent_px = sanitized_item_extent_px(item_extent_px);
        let style = UiStyle {
            flex_direction: FlexDirection::Column,
            overflow: ScrollAxis::Vertical.overflow(),
            min_width: Val::Px(0.0),
            ..UiStyle::default()
        };

        Self {
            style,
            children: Vec::new(),
            total_count,
            item_extent_px,
            viewport_extent_px,
            overscan: DEFAULT_VIRTUAL_OVERSCAN,
            overscan_set: false,
            cache_extent_px: None,
            keep_alive_max: 0,
            scroll_offset_px: 0.0,
            index_offset: 0,
            looping: false,
            scrollbar: ScrollbarSpec::new(),
            axis: ScrollAxis::Vertical,
            config: None,
            physics: None,
            deceleration_rate: None,
            clip_behavior: ScrollClipBehavior::HardEdge,
            build_item: Arc::new(build_item),
            scrollbar_set: false,
        }
    }

    /// Creates a horizontal virtual list with a fixed column extent
    /// (WP-8/S-23): rows position along `left`, the spacer extends
    /// horizontally, and wheel/drag/barriers follow the horizontal
    /// axis. `viewport_extent_px` is the main-axis (width) extent.
    #[must_use]
    pub fn horizontal(
        total_count: usize,
        item_extent_px: f32,
        viewport_extent_px: f32,
        build_item: impl Fn(usize, &mut Commands, Entity) -> Entity + Send + Sync + 'static,
    ) -> Self {
        let mut view = Self::new(total_count, item_extent_px, viewport_extent_px, build_item);
        view.axis = ScrollAxis::Horizontal;
        view.style.flex_direction = FlexDirection::Row;
        view.style.overflow = ScrollAxis::Horizontal.overflow();
        view.style.min_width = Val::Auto;
        view.style.min_height = Val::Px(0.0);
        view
    }

    /// Sets the scroll physics policy (Flutter `ListView.physics`;
    /// WP-8/S-23). Wins over [`ScrollConfig::physics`] from
    /// [`Self::scroll_config`]; defaults to the config's (clamping).
    #[must_use]
    pub const fn physics(mut self, physics: ScrollPhysics) -> Self {
        self.physics = Some(physics);
        self
    }

    /// Sets the bouncing deceleration rate (WP-8/S-23). Wins over the
    /// config's rate when set.
    #[must_use]
    pub const fn deceleration_rate(mut self, rate: ScrollDecelerationRate) -> Self {
        self.deceleration_rate = Some(rate);
        self
    }

    /// Sets the pixel cache extent beyond each viewport edge
    /// (Flutter `cacheExtent`; WP-8/S-22). `None` (the default)
    /// resolves to `0.8 × viewport` (fallback `250 px`); an explicit
    /// [`Self::overscan`] still wins over it.
    #[must_use]
    pub const fn cache_extent_px(mut self, extent_px: f32) -> Self {
        self.cache_extent_px = Some(extent_px);
        self
    }

    /// Bounds keep-alive retention (WP-8/S-24): up to `max` rows that
    /// leave the visible range stay materialized but hidden instead
    /// of despawning, preserving their entity/component state.
    #[must_use]
    pub const fn keep_alive_max(mut self, max: usize) -> Self {
        self.keep_alive_max = max;
        self
    }

    /// Sets the per-view [`ScrollConfig`] (drag devices, slops, axis
    /// modifiers, reverse; its physics/deceleration drive the spawned
    /// state).
    #[must_use]
    pub fn scroll_config(mut self, config: ScrollConfig) -> Self {
        self.config = Some(config);
        self
    }

    /// Sets the viewport clipping behaviour (Flutter
    /// `ScrollView.clipBehavior`; `None` leaves the cross axis visible).
    #[must_use]
    pub const fn clip_behavior(mut self, clip_behavior: ScrollClipBehavior) -> Self {
        self.clip_behavior = clip_behavior;
        self
    }

    /// Accepts user scrolling even when the content fits the viewport
    /// (Flutter's `AlwaysScrollableScrollPhysics`).
    #[must_use]
    pub const fn always_scrollable(mut self, always_scrollable: bool) -> Self {
        self.scrollbar = self.scrollbar.always_scrollable(always_scrollable);
        self
    }

    /// Sets the number of extra items materialized beyond each viewport edge.
    ///
    /// An explicit overscan overrides the pixel cache extent
    /// ([`Self::cache_extent_px`] / the `0.8 × viewport` default,
    /// WP-8/S-22) with priority.
    #[must_use]
    pub const fn overscan(mut self, overscan: usize) -> Self {
        self.overscan = overscan;
        self.overscan_set = true;
        self
    }

    /// Sets the initial scroll offset in logical pixels.
    #[must_use]
    pub const fn scroll_offset(mut self, offset_px: f32) -> Self {
        self.scroll_offset_px = offset_px;
        self
    }

    /// Enables or disables the built-in scrollbar overlay.
    ///
    /// As with [`super::view::ScrollView::show_scrollbar`], the thumb starts hidden and only
    /// fades in while scrolling or hovering.
    #[must_use]
    pub const fn show_scrollbar(mut self, show: bool) -> Self {
        self.scrollbar = self.scrollbar.show_scrollbar(show);
        self.scrollbar_set = true;
        self
    }

    /// Pins the scrollbar thumb visible (Flutter `thumbVisibility: true`).
    #[must_use]
    pub const fn thumb_visibility(mut self, visible: bool) -> Self {
        self.scrollbar = self.scrollbar.thumb_visibility(visible);
        self.scrollbar_set = true;
        self
    }

    /// Paints the scrollbar track whenever the thumb is visible (Flutter
    /// `trackVisibility: true`); also pins the thumb visible.
    #[must_use]
    pub const fn track_visibility(mut self, visible: bool) -> Self {
        self.scrollbar = self.scrollbar.track_visibility(visible);
        self.scrollbar_set = true;
        self
    }

    /// Overrides the spawned scrollbar's thumb and track colors
    /// (Flutter `RawScrollbar.thumbColor` / `trackColor`).
    #[must_use]
    pub const fn scrollbar_colors(mut self, thumb: Color, track: Color) -> Self {
        self.scrollbar = self.scrollbar.colors(thumb, track);
        self
    }

    /// Overrides the spawned scrollbar's hovered thumb color (the endpoint
    /// of Flutter's `200 ms` hover `Color.lerp`).
    #[must_use]
    pub const fn scrollbar_hover_color(mut self, hover: Color) -> Self {
        self.scrollbar = self.scrollbar.hover_color(hover);
        self
    }

    /// Overrides the spawned scrollbar's dragged thumb color (the Material
    /// `WidgetState.dragged` endpoint, painted immediately while the native
    /// thumb is dragged). Without it the hover color is used while dragging.
    #[must_use]
    pub const fn scrollbar_drag_color(mut self, drag: Color) -> Self {
        self.scrollbar = self.scrollbar.drag_color(drag);
        self
    }

    /// Overrides the spawned scrollbar's thumb corner radius in logical
    /// pixels (WP-9/S-19; the raw default is square, `0`).
    #[must_use]
    pub const fn scrollbar_corner_radius(mut self, radius_px: f32) -> Self {
        self.scrollbar = self.scrollbar.corner_radius(radius_px);
        self
    }

    /// Overrides the spawned scrollbar's track padding at both ends of
    /// the track axis in logical pixels (WP-9/S-20).
    #[must_use]
    pub const fn scrollbar_padding(mut self, start_px: f32, end_px: f32) -> Self {
        self.scrollbar = self.scrollbar.padding(start_px, end_px);
        self
    }

    /// Sets which viewport edge the spawned scrollbar track pins to
    /// (WP-9/S-20; default trailing edge).
    #[must_use]
    pub const fn scrollbar_side(mut self, side: ScrollbarSide) -> Self {
        self.scrollbar = self.scrollbar.side(side);
        self
    }

    /// Enables page snapping with an explicit page extent.
    ///
    /// Useful for paged carousels built from a virtualized row list.
    #[must_use]
    pub const fn page_snap(mut self, page_extent_px: f32) -> Self {
        self.scrollbar = self.scrollbar.page_snap(page_extent_px);
        self
    }

    /// Enables fixed-extent snapping with a fully-built
    /// [`FixedExtentSnap`] configuration (Flutter
    /// `FixedExtentScrollPhysics`): releases settle on the nearest
    /// item. For the snap range and the spacer range to agree, size
    /// the viewport at one item extent (or pad the content) so the
    /// last item's offset is reachable.
    #[must_use]
    pub const fn fixed_extent_snap(mut self, snap: FixedExtentSnap) -> Self {
        self.scrollbar = self.scrollbar.with_fixed_extent_snap(snap);
        self
    }

    /// Sets the logical index of content position `0` (WP-2): rows
    /// build for `content_index + index_offset` (modulo-wrapped when
    /// [`Self::looping`]), so epoch-relative columns (day numbers,
    /// years) generate labels on demand from the representative
    /// instead of materializing a label vector.
    #[must_use]
    pub const fn index_offset(mut self, index_offset: i64) -> Self {
        self.index_offset = index_offset;
        self
    }

    /// Wraps representatives modulo the item count (WP-2, looping
    /// wheels): content position `p` builds index
    /// `(p + index_offset) mod total_count`.
    #[must_use]
    pub const fn looping(mut self, looping: bool) -> Self {
        self.looping = looping;
        self
    }
}

impl Styled for VirtualListView {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for VirtualListView {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for VirtualListView {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            mut style,
            children,
            total_count,
            item_extent_px,
            viewport_extent_px,
            overscan,
            overscan_set,
            cache_extent_px,
            keep_alive_max,
            scroll_offset_px,
            index_offset,
            looping,
            scrollbar,
            axis,
            config,
            physics,
            deceleration_rate,
            clip_behavior,
            build_item,
            scrollbar_set,
        } = self;
        // WP-2 inheritance markers (see `ScrollBehaviorSpawnFlags::for_builder`):
        // `always_scrollable` keeps its config meaning at this spawn
        // (the resolve below passes `false`), so it never blocks
        // inheritance, and there is no policy builder on this view.
        let behavior_spawn = ScrollBehaviorSpawnFlags::for_builder(
            config.is_some(),
            physics.is_some(),
            deceleration_rate.is_some(),
            false,
            false,
            scrollbar_set,
            false,
            false,
            false,
        );
        // Builder physics/deceleration win over the config's (WP-8/S-23);
        // `always_scrollable` keeps its config meaning here.
        let config = resolve_spawn_config(
            config,
            physics.unwrap_or(ScrollPhysics::Clamping),
            physics.is_some(),
            deceleration_rate.unwrap_or(ScrollDecelerationRate::Normal),
            deceleration_rate.is_some(),
            scrollbar.always_scrollable,
            false,
        );
        let safe_area = config.safe_area;
        let horizontal = axis == ScrollAxis::Horizontal;

        match clip_behavior {
            ScrollClipBehavior::HardEdge => style.overflow = axis.overflow(),
            ScrollClipBehavior::None => {
                if horizontal {
                    style.overflow.y = bevy::ui::OverflowAxis::Visible;
                } else {
                    style.overflow.x = bevy::ui::OverflowAxis::Visible;
                }
            }
        }
        if style.min_width == Val::Auto {
            style.min_width = Val::Px(0.0);
        }
        let root = style.spawn_node_entity(commands, parent);

        for child in children {
            child.spawn_into(commands, Some(root));
        }

        let total_extent = usize_to_f32(total_count) * item_extent_px;
        let content = spawn_virtual_content(commands, root, horizontal, total_extent);

        let (state, initial_offset) = build_virtual_list_state(
            commands,
            content,
            total_count,
            item_extent_px,
            viewport_extent_px,
            axis,
            overscan,
            overscan_set,
            cache_extent_px,
            keep_alive_max,
            scroll_offset_px,
            index_offset,
            looping,
            &build_item,
        );

        insert_virtual_list_root(VirtualListRootSpawn {
            commands,
            root,
            state,
            build_item,
            axis,
            initial_offset,
            total_extent,
            viewport_extent_px,
            show_scrollbar: scrollbar.show,
            config,
            safe_area,
            pickable_ignore: style.pickable_ignore,
            behavior_spawn,
        });

        insert_list_snap_and_scrollbar(commands, root, axis, initial_offset, &scrollbar);

        root
    }
}

/// Spawn-time bundle for [`insert_virtual_list_root`] (keeps the
/// call site in `spawn_into` short).
struct VirtualListRootSpawn<'w, 'l, 'a> {
    commands: &'a mut Commands<'w, 'l>,
    root: Entity,
    state: VirtualListState,
    build_item: Arc<VirtualItemBuildFn>,
    axis: ScrollAxis,
    initial_offset: f32,
    total_extent: f32,
    viewport_extent_px: f32,
    show_scrollbar: bool,
    config: ScrollConfig,
    safe_area: bool,
    pickable_ignore: bool,
    behavior_spawn: ScrollBehaviorSpawnFlags,
}

/// Inserts the root components of a spawned virtual list: state,
/// builder, scroll state/position, config, and the WP-7 a11y node,
/// plus pickable/safe-area/drag-observer registration. Deliberately
/// **no** stock `ScrollArea`, for the reason documented in
/// `ScrollView::spawn_into` (a second wheel consumer writing
/// `ScrollPosition` would kill a seeded pan coast in the sync pass).
fn insert_virtual_list_root(spawn: VirtualListRootSpawn<'_, '_, '_>) {
    let VirtualListRootSpawn {
        commands,
        root,
        state,
        build_item,
        axis,
        initial_offset,
        total_extent,
        viewport_extent_px,
        show_scrollbar,
        config,
        safe_area,
        pickable_ignore,
        behavior_spawn,
    } = spawn;
    let scroll_state = virtual_scroll_state(
        axis,
        initial_offset,
        total_extent,
        viewport_extent_px,
        show_scrollbar,
        &config,
        behavior_spawn,
    );
    commands.entity(root).insert((
        state,
        VirtualListBuilder { build_item },
        scroll_state,
        ScrollPosition(main_vec(axis, initial_offset)),
        RelativeCursorPosition::default(),
        config,
        // WP-7/F-06 scroll-view a11y node (see `ScrollView` spawn).
        super::ensure_visible::scroll_accessibility_node(),
    ));
    insert_root_pickable(commands, root, pickable_ignore);
    if safe_area {
        commands.entity(root).insert(SafeAreaNode::new());
    }
    register_scroll_drag_observers(commands, root);
}

/// Inserts the optional snap policies on a spawned list root and
/// spawns its built-in scrollbar overlay when requested.
fn insert_list_snap_and_scrollbar(
    commands: &mut Commands,
    root: Entity,
    axis: ScrollAxis,
    initial_offset: f32,
    scrollbar: &ScrollbarSpec,
) {
    insert_snap_policies(
        commands,
        root,
        initial_offset,
        scrollbar.page_snap,
        scrollbar.fixed_extent_snap,
    );
    if scrollbar.show {
        spawn_scrollbar(
            commands,
            root,
            axis,
            scrollbar.build(axis, main_vec(axis, initial_offset)),
        );
    }
}

/// Inserts the optional snap policies on a spawned list root, each
/// seeded with the initial offset so the first sync pass does not
/// read the spawn position as user movement.
fn insert_snap_policies(
    commands: &mut Commands,
    root: Entity,
    initial_offset: f32,
    page_snap: Option<super::page_snap::PageSnap>,
    fixed_extent_snap: Option<FixedExtentSnap>,
) {
    if let Some(mut page_snap) = page_snap {
        page_snap.last_offset = initial_offset;
        commands.entity(root).insert(page_snap);
    }
    if let Some(mut fixed_extent_snap) = fixed_extent_snap {
        fixed_extent_snap.last_offset = initial_offset;
        commands.entity(root).insert(fixed_extent_snap);
    }
}

/// Spawns the spacer carrying the full virtual content extent along
/// the main axis. Rows are absolutely positioned children of this
/// node, so they do not participate in flex flow and the scroll
/// extent stays exactly `total_count * item_extent`. The spacer
/// doubles as the content wrapper (WP-3): bouncing overscroll paints
/// through its relative offset.
fn spawn_virtual_content(
    commands: &mut Commands,
    root: Entity,
    horizontal: bool,
    total_extent: f32,
) -> Entity {
    let content =
        virtual_content_style(horizontal, total_extent).spawn_node_entity(commands, Some(root));
    commands.entity(content).insert(ScrollContentWrapper);
    content
}

/// Spacer style carrying the full virtual content extent along the
/// main axis (rows are absolutely positioned children, so they do not
/// participate in flex flow).
fn virtual_content_style(horizontal: bool, total_extent: f32) -> UiStyle {
    if horizontal {
        UiStyle {
            width: Val::Px(total_extent),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Row,
            position_type: PositionType::Relative,
            flex_shrink: 0.0,
            ..UiStyle::default()
        }
    } else {
        UiStyle {
            width: Val::Percent(100.0),
            height: Val::Px(total_extent),
            flex_direction: FlexDirection::Column,
            position_type: PositionType::Relative,
            flex_shrink: 0.0,
            ..UiStyle::default()
        }
    }
}

/// Builds the list state for a spawn, reconciles the initial window,
/// and returns it with the clamped initial offset.
#[allow(
    clippy::too_many_arguments,
    reason = "spawn-time builder fields threaded into one state constructor"
)]
fn build_virtual_list_state(
    commands: &mut Commands,
    content: Entity,
    total_count: usize,
    item_extent_px: f32,
    viewport_extent_px: f32,
    axis: ScrollAxis,
    overscan: usize,
    overscan_set: bool,
    cache_extent_px: Option<f32>,
    keep_alive_max: usize,
    scroll_offset_px: f32,
    index_offset: i64,
    looping: bool,
    build_item: &Arc<VirtualItemBuildFn>,
) -> (VirtualListState, f32) {
    let mut state = VirtualListState::new(total_count, item_extent_px, viewport_extent_px);
    state.axis = axis;
    state.overscan = overscan;
    state.overscan_is_explicit = overscan_set;
    state.cache_extent_px = cache_extent_px;
    state.keep_alive_max = keep_alive_max;
    state.scroll_offset_px = scroll_offset_px;
    state.index_offset = index_offset;
    state.looping = looping;
    state.content_entity = Some(content);
    state.clamp_scroll();
    // Materializes the initial window (representatives per WP-2).
    state.reconcile(commands, content, build_item.as_ref());
    let initial_offset = state.scroll_offset_px;
    (state, initial_offset)
}

/// Builds the root [`ScrollViewState`] for a spawned list: extents are
/// driven by [`VirtualListState`] so the scroll range matches the
/// virtual item count even before layout runs.
fn virtual_scroll_state(
    axis: ScrollAxis,
    initial_offset: f32,
    total_extent: f32,
    viewport_extent_px: f32,
    show_scrollbar: bool,
    config: &ScrollConfig,
    behavior_spawn: ScrollBehaviorSpawnFlags,
) -> ScrollViewState {
    let horizontal = axis == ScrollAxis::Horizontal;
    let mut state = ScrollViewState {
        axis,
        // Mirrored for the input-sign readers (wheel/drag/keyboard);
        // virtual rows are absolutely positioned, so the paint
        // mirror stays off (`flex_content` false, SCROLL-04/WP-3).
        axis_direction: config.axis_direction_for(axis),
        offset: main_vec(axis, initial_offset),
        content_extent: main_vec(axis, total_extent),
        viewport_extent: main_vec(axis, viewport_extent_px.max(0.0)),
        show_scrollbar,
        auto_measure: false,
        physics: config.physics,
        deceleration_rate: config.deceleration_rate,
        always_scrollable: config.always_scrollable,
        measured_extents: ScrollExtentsMeasured {
            viewport_x: horizontal && viewport_extent_px > 0.0,
            viewport_y: !horizontal && viewport_extent_px > 0.0,
            content_x: horizontal && total_extent > 0.0,
            content_y: !horizontal && total_extent > 0.0,
        },
        last_notified_offset: main_vec(axis, initial_offset),
        behavior_spawn,
        behavior_spawn_config: Some(config.clone()),
        ..ScrollViewState::default()
    };
    // Materialize the flattened policy (SCROLL-01/WP-1), like `ScrollView`.
    state.apply_effective_physics(&config.effective_physics());
    state
}

/// Reconciles every [`VirtualListState`] and keeps its scroll extents in sync.
///
/// The virtual list root is a regular [`ScrollViewState`] viewport, so mouse-wheel
/// input (`handle_mouse_wheel_scroll_system`), content drags, and the
/// built-in scrollbar's own thumb drag all move it along the list axis.
/// This system:
///
/// 1. adopts the measured [`ComputedNode`] viewport extent when layout produced one,
/// 2. mirrors the scroll offset between [`ScrollViewState`]/[`ScrollPosition`] and
///    [`VirtualListState::scroll_offset_px`], preferring whichever side changed,
/// 3. keeps the content spacer at `total_count * item_extent_px`, and
/// 4. reconciles the materialized row window.
///
/// State writes are equality-gated normal writes (ARCH-FND-01):
/// materializing rows marks the state changed on the frames a
/// reconcile actually runs, downstream `Changed<VirtualListState>`
/// observers see it that same frame, and Bevy's per-system last-run
/// tick keeps the write from retriggering this system next frame.
pub fn sync_virtual_lists_system(
    mut commands: Commands,
    mut lists: Query<(
        Entity,
        &mut VirtualListState,
        &VirtualListBuilder,
        Option<&mut ScrollViewState>,
        Option<&mut ScrollPosition>,
        Option<&ComputedNode>,
    )>,
    mut nodes: Query<&mut Node>,
) {
    for (entity, mut state, builder, scroll_state, scroll_position, computed) in &mut lists {
        let axis = state.axis;
        let horizontal = axis == ScrollAxis::Horizontal;
        let state_changed = state.is_changed();
        let scroll_changed = scroll_position
            .as_ref()
            .is_some_and(DetectChanges::is_changed)
            || scroll_state.as_ref().is_some_and(DetectChanges::is_changed);

        let measured_viewport =
            computed.map_or_default(|computed| measured_viewport_extent_px(computed, axis));
        let viewport = if measured_viewport > 0.0 {
            measured_viewport
        } else {
            state.viewport_extent_px
        };

        // Bouncing overscroll lives only in `ScrollViewState` (the
        // `ScrollPosition` is clamped by construction, WP-3), so a
        // bouncing list reads its requested offset from the state —
        // preferring the clamped position would erase the overscroll
        // every frame.
        let bouncing_early = scroll_state
            .as_ref()
            .is_some_and(|scroll| scroll.physics == ScrollPhysics::Bouncing);
        let requested_offset = resolve_requested_offset(
            state_changed,
            bouncing_early,
            scroll_changed,
            state.scroll_offset_px,
            scroll_position
                .as_ref()
                .map(|position| main_of(axis, position.0)),
            scroll_state
                .as_ref()
                .map(|scroll| main_of(axis, scroll.offset)),
        );
        let requested_offset = if requested_offset.is_finite() {
            requested_offset
        } else {
            0.0
        };

        let total_extent = usize_to_f32(state.total_count) * state.item_extent_px;
        let max_scroll = (total_extent - viewport).max(0.0);
        // Bouncing views keep an out-of-range offset in the state
        // (WP-3): the spacer's relative offset paints it while
        // `ScrollPosition` below stays clamped to the legal range.
        let bouncing = bouncing_early;
        let offset = if bouncing {
            requested_offset
        } else {
            requested_offset.clamp(0.0, max_scroll)
        };

        let offset_changed =
            (offset - state.scroll_offset_px).abs() > VIRTUAL_EXTENT_CHANGE_EPSILON_PX;
        let viewport_changed =
            (viewport - state.viewport_extent_px).abs() > VIRTUAL_EXTENT_CHANGE_EPSILON_PX;

        let container = {
            // Epsilon gates (same thresholds as the reconcile trigger
            // below): sub-epsilon drift is not stored or flagged.
            if viewport_changed {
                state.viewport_extent_px = viewport;
            }
            if offset_changed {
                state.scroll_offset_px = offset;
            }
            if state.allow_overscroll != bouncing {
                state.allow_overscroll = bouncing;
            }
            state.content_entity.unwrap_or(entity)
        };

        if let Some(content) = state.content_entity
            && let Ok(mut node) = nodes.get_mut(content)
        {
            let extent = Val::Px(total_extent);
            if horizontal {
                if node.width != extent {
                    node.width = extent;
                }
            } else if node.height != extent {
                node.height = extent;
            }
        }

        if let Some(mut scroll) = scroll_state {
            let next_viewport = main_vec(axis, viewport);
            let next_content = main_vec(axis, total_extent.max(viewport));
            if scroll.viewport_extent != next_viewport || scroll.content_extent != next_content {
                scroll.set_extents(next_viewport, next_content);
            }
            let next_offset = main_vec(axis, offset);
            if scroll.offset != next_offset {
                scroll.offset = next_offset;
            }
        }

        if let Some(mut position) = scroll_position {
            let legal_offset = offset.clamp(0.0, max_scroll);
            let next_offset = main_vec(axis, legal_offset);
            if position.0 != next_offset {
                position.0 = next_offset;
            }
        }

        if state_changed || offset_changed || viewport_changed {
            state.reconcile(&mut commands, container, builder.build_item.as_ref());
        }
    }
}

/// Positions materialized [`VirtualListView`] rows deterministically.
///
/// Every row produced by [`VirtualListState::reconcile`] carries a
/// [`VirtualListItemPosition`]. This system makes the row absolute and sets
/// the main-axis inset to `index * item_extent_px` (`top` when vertical,
/// `left` when horizontal; filling the cross axis when the row has no
/// explicit cross size), so scroll order always matches logical item order
/// regardless of `HashMap` iteration order. The main-axis size follows
/// `item_extent_px` changes for sizes this system wrote (recorded in
/// [`VirtualListItemPosition::system_written_main_size_px`]); explicit
/// host pixel sizes are never rewritten.
///
/// Deliberately unfiltered (no `Changed` gate): the `Node` writes are
/// equality-gated per field, and a host `Node`-only change (e.g.
/// resetting the main size to `Auto`) must be picked up even when the
/// placement itself did not change.
pub fn position_virtual_list_items_system(
    mut items: Query<(&mut VirtualListItemPosition, &mut Node)>,
) {
    for (mut item, mut node) in &mut items {
        if node.position_type != PositionType::Absolute {
            node.position_type = PositionType::Absolute;
        }
        let main_inset = Val::Px(item.main_offset_px().max(0.0));
        let cross_inset = Val::Px(0.0);
        let main_size_px = item.item_extent_px.max(0.0);
        if item.axis == ScrollAxis::Horizontal {
            if node.left != main_inset {
                node.left = main_inset;
            }
            if node.top != cross_inset {
                node.top = cross_inset;
            }
            if node.height == Val::Auto {
                let bottom = Val::Px(0.0);
                if node.bottom != bottom {
                    node.bottom = bottom;
                }
            }
            if let Some(px) = system_written_size_target(
                node.width,
                item.system_written_main_size_px,
                main_size_px,
            ) {
                node.width = Val::Px(px);
                item.system_written_main_size_px = Some(px);
            }
        } else {
            if node.top != main_inset {
                node.top = main_inset;
            }
            if node.left != cross_inset {
                node.left = cross_inset;
            }
            if node.width == Val::Auto {
                let right = Val::Px(0.0);
                if node.right != right {
                    node.right = right;
                }
            }
            if let Some(px) = system_written_size_target(
                node.height,
                item.system_written_main_size_px,
                main_size_px,
            ) {
                node.height = Val::Px(px);
                item.system_written_main_size_px = Some(px);
            }
        }
    }
}
