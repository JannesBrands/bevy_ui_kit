//! Fixed-extent virtual grid: virtualization state, view, and sync
//! systems (found-scroll-sliver WP-8/F-09, fixed-extent only).
//!
//! A `VirtualGridView` materializes only the cells whose row intersects the
//! viewport (plus a pixel-cache row overscan, like
//! [`super::virtual_list::VirtualListState`]), absolutely positioned at
//! `(column * column_extent, row * row_extent)` inside a spacer of exactly
//! `column_count * column_extent × row_count * row_extent` logical pixels.
//!
//! Scrolling is vertical (rows); a static grid that fits its viewport needs
//! no virtualization at all -- spawn a plain [`super::view::ScrollView`] with
//! a Taffy grid child instead.
//!
//! Uniform cells keep the O(1) row/column arithmetic fast path; variable
//! column spans and per-item main extents use a precomputed
//! [`VirtualGridLayout`] plan (SCROLL-03).

use super::behavior::ScrollBehaviorSpawnFlags;
use super::config::ScrollConfig;
use super::constants::DEFAULT_VIRTUAL_ITEM_EXTENT_PX;
use super::constants::VIRTUAL_EXTENT_CHANGE_EPSILON_PX;
use super::observers::register_scroll_drag_observers;
use super::physics::ScrollAxis;
use super::physics::ScrollClipBehavior;
use super::physics::ScrollDecelerationRate;
use super::physics::ScrollPhysics;
use super::scrollbar_spawn::ScrollbarSpec;
use super::scrollbar_spawn::spawn_scrollbar;
use super::state::ScrollExtentsMeasured;
use super::state::ScrollViewState;
use super::view::ScrollContentWrapper;
use super::view::insert_root_pickable;
use super::view::resolve_spawn_config;
use super::virtual_common::cache_overscan_items;
use super::virtual_common::clamped_scroll_offset;
use super::virtual_common::measured_viewport_extent_px;
use super::virtual_common::resolve_requested_offset;
use super::virtual_common::resolved_cache_extent_px as resolve_cache_extent_px;
use super::virtual_common::sanitized_item_extent_px;
use super::virtual_common::system_written_size_target;
use super::virtual_common::visible_range_with_overscan;
use super::virtual_grid_layout::VirtualGridItemSpec;
use super::virtual_grid_layout::VirtualGridLayout;
use crate::core::AnyUiElement;
use crate::core::IntoUiElement;
use crate::core::ParentElement;
use crate::core::Styled;
use crate::core::UiStyle;
use crate::layout::SafeAreaNode;
use crate::numeric::{finite_or, non_negative_or, usize_to_f32};
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::ecs::system::Query;
use bevy::math::Vec2;
use bevy::ui::ComputedNode;
use bevy::ui::FlexDirection;
use bevy::ui::Node;
use bevy::ui::PositionType;
use bevy::ui::RelativeCursorPosition;
use bevy::ui::ScrollPosition;
use bevy::ui::Val;
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::ops::Range;
use std::sync::Arc;

/// Virtualization state for a fixed-extent grid.
///
/// `materialized` maps logical item indices to the entities that
/// currently represent them; maintained by [`Self::reconcile`] and
/// [`sync_virtual_grid_system`].
#[derive(Component, Debug, Clone, PartialEq)]
pub struct VirtualGridState {
    /// Total number of logical items.
    pub total_count: usize,
    /// Number of columns (fixed; `0` materializes nothing).
    pub column_count: usize,
    /// Uniform row extent in logical pixels.
    pub row_extent_px: f32,
    /// Uniform column extent in logical pixels.
    pub column_extent_px: f32,
    /// Current viewport height in logical pixels.
    pub viewport_extent_px: f32,
    /// Current scroll offset in logical pixels.
    pub scroll_offset_px: f32,
    /// Pixel cache extent beyond each viewport edge (`None` resolves
    /// like [`super::virtual_list::VirtualListState::resolved_cache_extent_px`]).
    pub cache_extent_px: Option<f32>,
    /// Explicit row overscan override (`None` derives it from the
    /// pixel cache extent; see [`Self::effective_overscan_rows`]).
    pub overscan_rows: Option<usize>,
    /// Currently spawned items keyed by logical index.
    pub materialized: HashMap<usize, Entity>,
    /// Last placement written per materialized index (crate-internal
    /// bookkeeping): reconcile compares against it to skip redundant
    /// placement inserts, and seeds the system-written cell sizes
    /// from its extents so extent changes rewrite system sizes only.
    pub(crate) last_placements: HashMap<usize, VirtualGridItemPosition>,
    /// Scrollable content node sized to the full grid
    /// (`columns × rows` extents); doubles as the content wrapper.
    pub content_entity: Option<Entity>,
    /// Precomputed variable-span/variable-extent plan (`None` uses
    /// the uniform O(1) arithmetic fast path; SCROLL-03).
    pub variable_layout: Option<Arc<VirtualGridLayout>>,
    /// Whether [`Self::scroll_offset_px`] may sit outside the legal
    /// range (bouncing physics; see the list state).
    pub allow_overscroll: bool,
}

impl Default for VirtualGridState {
    fn default() -> Self {
        Self {
            total_count: 0,
            column_count: 0,
            row_extent_px: DEFAULT_VIRTUAL_ITEM_EXTENT_PX,
            column_extent_px: DEFAULT_VIRTUAL_ITEM_EXTENT_PX,
            viewport_extent_px: 0.0,
            scroll_offset_px: 0.0,
            cache_extent_px: None,
            overscan_rows: None,
            materialized: HashMap::new(),
            last_placements: HashMap::new(),
            content_entity: None,
            variable_layout: None,
            allow_overscroll: false,
        }
    }
}

impl VirtualGridState {
    /// Creates grid state for `total_count` items in `column_count`
    /// columns of `row_extent_px × column_extent_px` cells.
    #[must_use]
    pub fn new(
        total_count: usize,
        column_count: usize,
        row_extent_px: f32,
        column_extent_px: f32,
        viewport_extent_px: f32,
    ) -> Self {
        Self {
            total_count,
            column_count,
            row_extent_px: sanitized_item_extent_px(row_extent_px),
            column_extent_px: sanitized_item_extent_px(column_extent_px),
            viewport_extent_px: non_negative_or(viewport_extent_px, 0.0),
            ..Self::default()
        }
    }

    /// Number of rows (`ceil(total / columns)` for the uniform path;
    /// the plan's row count for a variable layout; `0` when there are
    /// no columns or no items).
    #[must_use]
    pub fn row_count(&self) -> usize {
        if let Some(layout) = &self.variable_layout {
            return layout.row_count();
        }
        if self.column_count == 0 || self.total_count == 0 {
            return 0;
        }
        self.total_count.div_ceil(self.column_count)
    }

    /// Full content height (`row_count * row_extent` on the uniform
    /// path; the plan's cumulative row height for a variable layout).
    #[must_use]
    pub fn content_height_px(&self) -> f32 {
        if let Some(layout) = &self.variable_layout {
            return layout.content_height_px();
        }
        usize_to_f32(self.row_count()) * self.row_extent_px
    }

    /// Full content width (`column_count * column_extent` on the
    /// uniform path; the plan's width for a variable layout).
    #[must_use]
    pub fn content_width_px(&self) -> f32 {
        if let Some(layout) = &self.variable_layout {
            return layout.content_width_px();
        }
        usize_to_f32(self.column_count) * self.column_extent_px
    }

    /// Largest legal scroll offset in logical pixels.
    #[must_use]
    pub fn max_scroll(&self) -> f32 {
        let max = self.content_height_px() - self.viewport_extent_px;
        if max > 0.0 { max } else { 0.0 }
    }

    /// Cache extent in logical pixels after resolution (same rules as
    /// the list: configured value, else `0.8 × viewport`, else the
    /// `250 px` fallback at viewport `0`).
    #[must_use]
    pub fn resolved_cache_extent_px(&self) -> f32 {
        resolve_cache_extent_px(self.cache_extent_px, self.viewport_extent_px)
    }

    /// Row overscan per viewport edge: the explicit
    /// [`Self::overscan_rows`] when set, else
    /// `ceil(resolved_cache / row_extent)`.
    #[must_use]
    pub fn effective_overscan_rows(&self) -> usize {
        if let Some(overscan) = self.overscan_rows {
            return overscan;
        }
        cache_overscan_items(self.resolved_cache_extent_px(), self.row_extent_px)
    }

    /// Range of rows intersecting the viewport, including overscan.
    /// Empty when there are no items/columns or no viewport extent.
    #[must_use]
    pub fn visible_row_range(&self) -> Range<usize> {
        if let Some(layout) = &self.variable_layout {
            let range = self.visible_range();
            if range.start >= range.end {
                return 0..0;
            }
            let start_row = layout.placement(range.start).map_or(0, |item| item.row);
            let end_row = layout
                .placement(range.end - 1)
                .map_or(start_row, |item| item.row);
            return start_row..end_row + 1;
        }
        visible_range_with_overscan(
            self.row_count(),
            self.row_extent_px,
            self.viewport_extent_px,
            self.scroll_offset_px,
            self.effective_overscan_rows(),
        )
    }

    /// Range of logical item indices to materialize: the visible rows
    /// times all columns, clamped to [`Self::total_count`].
    #[must_use]
    pub fn visible_range(&self) -> Range<usize> {
        if let Some(layout) = &self.variable_layout {
            let resolved_cache = self.resolved_cache_extent_px();
            let overscan_px = self.overscan_rows.map_or(resolved_cache, |rows| {
                resolved_cache.max(usize_to_f32(rows) * self.row_extent_px)
            });
            return layout.visible_item_range(
                self.viewport_extent_px,
                self.scroll_offset_px,
                overscan_px,
            );
        }
        if self.column_count == 0 {
            return 0..0;
        }
        let rows = self.visible_row_range();
        let start = rows.start.saturating_mul(self.column_count);
        let end = rows
            .end
            .saturating_mul(self.column_count)
            .min(self.total_count);
        start..end.max(start)
    }

    /// `(row, column)` of a logical item index.
    #[must_use]
    pub fn row_column(&self, index: usize) -> (usize, usize) {
        if let Some(layout) = &self.variable_layout {
            return layout
                .placement(index)
                .map_or((0, 0), |item| (item.row, item.column));
        }
        if self.column_count == 0 {
            return (0, 0);
        }
        (index / self.column_count, index % self.column_count)
    }

    /// Materializes visible cells and despawns cells outside the
    /// visible range. Occupied entries get their
    /// [`VirtualGridItemPosition`] rewritten on an actual change
    /// (extent changes apply in the same reconcile, like the list);
    /// unchanged placements are not re-inserted per scroll frame.
    pub fn reconcile(
        &mut self,
        commands: &mut Commands,
        container: Entity,
        build_item: &dyn Fn(usize, &mut Commands, Entity) -> Entity,
    ) {
        self.clamp_scroll();
        let range = self.visible_range();
        let variable_layout = self.variable_layout.clone();

        for (_, entity) in self
            .materialized
            .extract_if(|index, _| !range.contains(index))
        {
            commands.entity(entity).despawn();
        }

        // Bookkeeping follows the materialized set (the grid's
        // allocation-free `extract_if` sweep above, unlike the
        // list's collecting sweep — a deliberate divergence).
        self.last_placements
            .retain(|index, _| range.contains(index));

        for index in range {
            let previous = self.last_placements.get(&index).copied();
            let position = if let Some(layout) = variable_layout.as_deref() {
                let Some(item) = layout.placement(index) else {
                    continue;
                };
                VirtualGridItemPosition {
                    index,
                    row: item.row,
                    column: item.column,
                    row_extent_px: item.height_px,
                    column_extent_px: item.width_px,
                    top_offset_px: item.top_px,
                    left_offset_px: item.left_px,
                    // Seed the system-written cell sizes from the
                    // extents this cell had last reconcile (see the
                    // list): extent/plan changes rewrite system sizes,
                    // host sizes stay put.
                    system_written_width_px: previous
                        .map(|previous| previous.column_extent_px.max(0.0)),
                    system_written_height_px: previous
                        .map(|previous| previous.row_extent_px.max(0.0)),
                }
            } else {
                let (row, column) = self.row_column(index);
                VirtualGridItemPosition {
                    index,
                    row,
                    column,
                    row_extent_px: self.row_extent_px,
                    column_extent_px: self.column_extent_px,
                    top_offset_px: usize_to_f32(row) * self.row_extent_px,
                    left_offset_px: usize_to_f32(column) * self.column_extent_px,
                    // Seed the system-written cell sizes from the extents
                    // this cell had last reconcile (see the list): extent
                    // changes rewrite system sizes, host sizes stay put.
                    system_written_width_px: previous
                        .map(|previous| previous.column_extent_px.max(0.0)),
                    system_written_height_px: previous
                        .map(|previous| previous.row_extent_px.max(0.0)),
                }
            };
            let entity = match self.materialized.entry(index) {
                Entry::Vacant(entry) => {
                    let entity = build_item(index, commands, container);
                    entry.insert(entity);
                    entity
                }
                Entry::Occupied(entry) => *entry.get(),
            };
            let unchanged = previous.is_some_and(|previous| previous.same_placement(&position));
            self.last_placements.insert(index, position);
            if !unchanged {
                commands.entity(entity).insert(position);
            }
        }
    }

    /// Clamps [`Self::scroll_offset_px`] into the legal range unless
    /// [`Self::allow_overscroll`] permits out-of-range values.
    fn clamp_scroll(&mut self) {
        self.scroll_offset_px = clamped_scroll_offset(
            self.scroll_offset_px,
            self.max_scroll(),
            self.allow_overscroll,
        );
    }
}

/// Component paired with [`VirtualGridState`] that stores the item factory.
#[derive(Component)]
pub struct VirtualGridBuilder {
    /// Factory invoked with the logical index, [`Commands`], and the grid container.
    pub build_item: Arc<super::virtual_list::VirtualItemBuildFn>,
}

impl VirtualGridBuilder {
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

/// Deterministic 2D placement for a materialized grid cell.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct VirtualGridItemPosition {
    /// Logical item index inside the grid.
    pub index: usize,
    /// Row of the cell.
    pub row: usize,
    /// Column of the cell.
    pub column: usize,
    /// Uniform row extent in logical pixels (for variable layouts,
    /// the cell's own height).
    pub row_extent_px: f32,
    /// Uniform column extent in logical pixels (for variable layouts,
    /// the cell's own width).
    pub column_extent_px: f32,
    /// Absolute top offset inside the spacer in logical pixels
    /// (`row * row_extent` on the uniform path; the plan's cumulative
    /// row top for a variable layout).
    pub top_offset_px: f32,
    /// Absolute left offset inside the spacer in logical pixels
    /// (`column * column_extent` on the uniform path; the plan's
    /// column origin for a variable layout).
    pub left_offset_px: f32,
    /// Width the position system last wrote (or the previous column
    /// extent reconcile seeded): lets a `column_extent_px` change
    /// rewrite a system-written cell width while explicit host
    /// widths stay untouched. Maintained by the systems; hosts
    /// should not set it.
    pub system_written_width_px: Option<f32>,
    /// Height counterpart of [`Self::system_written_width_px`].
    pub system_written_height_px: Option<f32>,
}

impl VirtualGridItemPosition {
    /// Absolute top offset in logical pixels.
    #[must_use]
    pub const fn top_px(&self) -> f32 {
        self.top_offset_px
    }

    /// Absolute left offset in logical pixels.
    #[must_use]
    pub const fn left_px(&self) -> f32 {
        self.left_offset_px
    }

    /// Whether `other` lays this cell out identically, ignoring the
    /// system-written-size bookkeeping (reconcile's skip test).
    #[allow(
        clippy::float_cmp,
        reason = "placement identity is exact field equality for the reconcile skip test"
    )]
    pub(crate) fn same_placement(&self, other: &Self) -> bool {
        self.index == other.index
            && self.row == other.row
            && self.column == other.column
            && self.row_extent_px == other.row_extent_px
            && self.column_extent_px == other.column_extent_px
            && self.top_offset_px == other.top_offset_px
            && self.left_offset_px == other.left_offset_px
    }
}

/// Fluent builder for a virtualized, fixed-extent grid (vertical
/// scrolling; see the module docs).
pub struct VirtualGridView {
    /// Layout and visual style of the container node.
    style: UiStyle,
    /// Static children spawned before the materialized items.
    children: Vec<AnyUiElement>,
    /// Total number of logical items.
    total_count: usize,
    /// Number of columns.
    column_count: usize,
    /// Uniform row extent in logical pixels.
    row_extent_px: f32,
    /// Uniform column extent in logical pixels.
    column_extent_px: f32,
    /// Viewport height in logical pixels.
    viewport_extent_px: f32,
    /// Pixel cache extent override (`None` keeps the Flutter default).
    cache_extent_px: Option<f32>,
    /// Explicit row overscan override.
    overscan_rows: Option<usize>,
    /// Initial scroll offset in logical pixels.
    scroll_offset_px: f32,
    /// Built-in scrollbar overlay options.
    scrollbar: ScrollbarSpec,
    /// Per-view configuration (spawned on the root).
    config: Option<ScrollConfig>,
    /// Scroll physics policy (`None` takes it from the config).
    physics: Option<ScrollPhysics>,
    /// Bouncing deceleration rate (`None` takes it from the config).
    deceleration_rate: Option<ScrollDecelerationRate>,
    /// Viewport clipping behaviour of the spawned view.
    clip_behavior: ScrollClipBehavior,
    /// Item factory shared with [`VirtualGridBuilder`].
    build_item: Arc<super::virtual_list::VirtualItemBuildFn>,
    /// Optional per-item span/extent lookup (SCROLL-03); `None` uses
    /// the uniform fast path.
    variable_spec: Option<Arc<dyn Fn(usize) -> VirtualGridItemSpec + Send + Sync>>,
    /// Whether a scrollbar builder call was used (WP-2 inheritance).
    scrollbar_set: bool,
}

impl VirtualGridView {
    /// Creates a vertical-scrolling virtual grid view.
    ///
    /// The root is a real scroll viewport like
    /// [`super::virtual_list::VirtualListView`]'s.
    ///
    /// It carries [`ScrollViewState`], [`ScrollPosition`], and
    /// [`RelativeCursorPosition`] (no stock `ScrollArea`), and cells are
    /// absolutely positioned inside a spacer of
    /// `column_count * column_extent_px × row_count * row_extent_px`.
    #[must_use]
    pub fn new(
        total_count: usize,
        column_count: usize,
        row_extent_px: f32,
        column_extent_px: f32,
        viewport_extent_px: f32,
        build_item: impl Fn(usize, &mut Commands, Entity) -> Entity + Send + Sync + 'static,
    ) -> Self {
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
            column_count,
            row_extent_px: sanitized_item_extent_px(row_extent_px),
            column_extent_px: sanitized_item_extent_px(column_extent_px),
            viewport_extent_px,
            cache_extent_px: None,
            overscan_rows: None,
            scroll_offset_px: 0.0,
            scrollbar: ScrollbarSpec::new(),
            config: None,
            physics: None,
            deceleration_rate: None,
            clip_behavior: ScrollClipBehavior::HardEdge,
            build_item: Arc::new(build_item),
            variable_spec: None,
            scrollbar_set: false,
        }
    }

    /// Creates a vertical virtual grid with per-item column spans and
    /// main-axis extents (SCROLL-03): `spec` is queried once per item
    /// at spawn to build the [`VirtualGridLayout`] plan.
    #[must_use]
    pub fn new_variable(
        total_count: usize,
        column_count: usize,
        row_extent_px: f32,
        column_extent_px: f32,
        viewport_extent_px: f32,
        spec: impl Fn(usize) -> VirtualGridItemSpec + Send + Sync + 'static,
        build_item: impl Fn(usize, &mut Commands, Entity) -> Entity + Send + Sync + 'static,
    ) -> Self {
        Self::new(
            total_count,
            column_count,
            row_extent_px,
            column_extent_px,
            viewport_extent_px,
            build_item,
        )
        .variable_spec(spec)
    }

    /// Attaches a per-item span/extent lookup to a uniform grid
    /// builder (SCROLL-03), switching it to the precomputed
    /// [`VirtualGridLayout`] path.
    #[must_use]
    pub fn variable_spec(
        mut self,
        spec: impl Fn(usize) -> VirtualGridItemSpec + Send + Sync + 'static,
    ) -> Self {
        self.variable_spec = Some(Arc::new(spec));
        self
    }

    /// Sets the per-view [`ScrollConfig`] (spawned on the root; its
    /// physics/deceleration drive the state unless overridden).
    #[must_use]
    pub fn scroll_config(mut self, config: ScrollConfig) -> Self {
        self.config = Some(config);
        self
    }

    /// Sets the scroll physics policy (wins over the config's).
    #[must_use]
    pub const fn physics(mut self, physics: ScrollPhysics) -> Self {
        self.physics = Some(physics);
        self
    }

    /// Sets the bouncing deceleration rate (wins over the config's).
    #[must_use]
    pub const fn deceleration_rate(mut self, rate: ScrollDecelerationRate) -> Self {
        self.deceleration_rate = Some(rate);
        self
    }

    /// Sets the pixel cache extent beyond each viewport edge.
    #[must_use]
    pub const fn cache_extent_px(mut self, extent_px: f32) -> Self {
        self.cache_extent_px = Some(extent_px);
        self
    }

    /// Sets an explicit row overscan override over the pixel cache.
    #[must_use]
    pub const fn overscan_rows(mut self, rows: usize) -> Self {
        self.overscan_rows = Some(rows);
        self
    }

    /// Sets the initial scroll offset in logical pixels.
    #[must_use]
    pub const fn scroll_offset(mut self, offset_px: f32) -> Self {
        self.scroll_offset_px = offset_px;
        self
    }

    /// Enables or disables the built-in scrollbar overlay.
    #[must_use]
    pub const fn show_scrollbar(mut self, show: bool) -> Self {
        self.scrollbar = self.scrollbar.show_scrollbar(show);
        self.scrollbar_set = true;
        self
    }

    /// Pins the scrollbar thumb visible; also enables the overlay.
    #[must_use]
    pub const fn thumb_visibility(mut self, visible: bool) -> Self {
        self.scrollbar = self.scrollbar.thumb_visibility(visible);
        self.scrollbar_set = true;
        self
    }

    /// Paints the scrollbar track whenever the thumb is visible.
    #[must_use]
    pub const fn track_visibility(mut self, visible: bool) -> Self {
        self.scrollbar = self.scrollbar.track_visibility(visible);
        self.scrollbar_set = true;
        self
    }

    /// Sets the viewport clipping behaviour (Flutter
    /// `ScrollView.clipBehavior`; `None` leaves the cross axis visible).
    #[must_use]
    pub const fn clip_behavior(mut self, clip_behavior: ScrollClipBehavior) -> Self {
        self.clip_behavior = clip_behavior;
        self
    }
}

impl Styled for VirtualGridView {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for VirtualGridView {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for VirtualGridView {
    #[allow(
        clippy::too_many_lines,
        reason = "spawn-time configuration resolution and initial window reconciliation stay one ordered pass"
    )]
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            mut style,
            children,
            total_count,
            column_count,
            row_extent_px,
            column_extent_px,
            viewport_extent_px,
            cache_extent_px,
            overscan_rows,
            scroll_offset_px,
            scrollbar,
            config,
            physics,
            deceleration_rate,
            clip_behavior,
            build_item,
            variable_spec,
            scrollbar_set,
        } = self;
        // WP-2 inheritance markers (see `ScrollBehaviorSpawnFlags::for_builder`):
        // this view has no always-scrollable/policy builder, so those
        // never block inheritance.
        let mut behavior_spawn = ScrollBehaviorSpawnFlags::for_builder(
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
        let mut config = resolve_spawn_config(
            config,
            physics.unwrap_or(ScrollPhysics::Clamping),
            physics.is_some(),
            deceleration_rate.unwrap_or(ScrollDecelerationRate::Normal),
            deceleration_rate.is_some(),
            scrollbar.always_scrollable,
            false,
        );
        behavior_spawn.flutter_scroll_view_default(&mut config, true, true);
        let safe_area = config.safe_area;

        match clip_behavior {
            ScrollClipBehavior::HardEdge => style.overflow = ScrollAxis::Vertical.overflow(),
            ScrollClipBehavior::None => {
                style.overflow.x = bevy::ui::OverflowAxis::Visible;
            }
        }
        if style.min_width == Val::Auto {
            style.min_width = Val::Px(0.0);
        }
        let root = style.spawn_node_entity(commands, parent);

        for child in children {
            child.spawn_into(commands, Some(root));
        }

        let mut state = VirtualGridState::new(
            total_count,
            column_count,
            row_extent_px,
            column_extent_px,
            viewport_extent_px,
        );
        state.cache_extent_px = cache_extent_px;
        state.overscan_rows = overscan_rows;
        state.scroll_offset_px = scroll_offset_px;
        if let Some(spec) = variable_spec {
            let layout = VirtualGridLayout::compute(
                state.total_count,
                state.column_count,
                state.row_extent_px,
                state.column_extent_px,
                spec.as_ref(),
            );
            state.variable_layout = Some(Arc::new(layout));
        }
        state.clamp_scroll();

        let initial_offset = spawn_virtual_grid_content(commands, root, &mut state, &build_item);

        let viewport = viewport_extent_px.max(0.0);
        let total_height = state.content_height_px();
        let total_width = state.content_width_px();
        let scroll_state = grid_scroll_state(
            initial_offset,
            total_width,
            total_height,
            viewport,
            scrollbar.show,
            &config,
            behavior_spawn,
        );
        insert_virtual_grid_root(
            commands,
            root,
            state,
            build_item,
            scroll_state,
            config,
            initial_offset,
            safe_area,
            style.pickable_ignore,
        );

        if scrollbar.show {
            spawn_scrollbar(
                commands,
                root,
                ScrollAxis::Vertical,
                scrollbar.build(ScrollAxis::Vertical, Vec2::new(0.0, initial_offset)),
            );
        }

        root
    }
}

/// Spawns the spacer carrying the full virtual grid extent and
/// reconciles the initial window, returning the initial offset.
/// Cells are absolutely positioned children, so scroll order never
/// depends on flex flow; the spacer doubles as the content wrapper
/// (WP-3).
fn spawn_virtual_grid_content(
    commands: &mut Commands,
    root: Entity,
    state: &mut VirtualGridState,
    build_item: &Arc<super::virtual_list::VirtualItemBuildFn>,
) -> f32 {
    let content_style = UiStyle {
        width: Val::Px(state.content_width_px()),
        height: Val::Px(state.content_height_px()),
        flex_direction: FlexDirection::Column,
        position_type: PositionType::Relative,
        flex_shrink: 0.0,
        ..UiStyle::default()
    };
    let content = content_style.spawn_node_entity(commands, Some(root));
    commands.entity(content).insert(ScrollContentWrapper);
    state.content_entity = Some(content);
    let initial_offset = state.scroll_offset_px;
    state.reconcile(commands, content, build_item.as_ref());
    initial_offset
}

/// Inserts the root components of a spawned grid: state, builder,
/// scroll state/position, config, and the WP-7 a11y node, plus
/// pickable/safe-area/drag-observer registration (the grid analogue
/// of `insert_virtual_list_root`).
#[allow(
    clippy::too_many_arguments,
    reason = "spawn-time root components threaded into one insertion helper"
)]
fn insert_virtual_grid_root(
    commands: &mut Commands,
    root: Entity,
    state: VirtualGridState,
    build_item: Arc<super::virtual_list::VirtualItemBuildFn>,
    scroll_state: ScrollViewState,
    config: ScrollConfig,
    initial_offset: f32,
    safe_area: bool,
    pickable_ignore: bool,
) {
    commands.entity(root).insert((
        state,
        VirtualGridBuilder { build_item },
        scroll_state,
        ScrollPosition(Vec2::new(0.0, initial_offset)),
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

/// Builds the root [`ScrollViewState`] for a spawned grid.
fn grid_scroll_state(
    initial_offset: f32,
    total_width: f32,
    total_height: f32,
    viewport: f32,
    show_scrollbar: bool,
    config: &ScrollConfig,
    behavior_spawn: ScrollBehaviorSpawnFlags,
) -> ScrollViewState {
    let mut state = ScrollViewState {
        axis: ScrollAxis::Vertical,
        axis_direction: config.axis_direction_for(ScrollAxis::Vertical),
        offset: Vec2::new(0.0, initial_offset),
        content_extent: Vec2::new(total_width, total_height),
        viewport_extent: Vec2::new(0.0, viewport),
        show_scrollbar,
        auto_measure: false,
        physics: config.physics,
        deceleration_rate: config.deceleration_rate,
        always_scrollable: config.always_scrollable,
        measured_extents: ScrollExtentsMeasured {
            viewport_x: false,
            viewport_y: viewport > 0.0,
            content_x: total_width > 0.0,
            content_y: total_height > 0.0,
        },
        last_notified_offset: Vec2::new(0.0, initial_offset),
        behavior_spawn,
        behavior_spawn_config: Some(config.clone()),
        ..ScrollViewState::default()
    };
    // Materialize the flattened policy (SCROLL-01/WP-1), like `ScrollView`.
    state.apply_effective_physics(&config.effective_physics());
    state
}

/// Reconciles every [`VirtualGridState`] and keeps its scroll extents
/// in sync (the vertical analogue of
/// [`super::virtual_list::sync_virtual_lists_system`]).
///
/// State writes are equality-gated normal writes (ARCH-FND-01),
/// like the list twin.
pub fn sync_virtual_grid_system(
    mut commands: Commands,
    mut grids: Query<(
        Entity,
        &mut VirtualGridState,
        &VirtualGridBuilder,
        Option<&mut ScrollViewState>,
        Option<&mut ScrollPosition>,
        Option<&ComputedNode>,
    )>,
    mut nodes: Query<&mut Node>,
) {
    for (entity, mut state, builder, scroll_state, scroll_position, computed) in &mut grids {
        let state_changed = state.is_changed();
        let scroll_changed = scroll_position
            .as_ref()
            .is_some_and(DetectChanges::is_changed)
            || scroll_state.as_ref().is_some_and(DetectChanges::is_changed);

        let measured_viewport = computed
            .map_or_default(|computed| measured_viewport_extent_px(computed, ScrollAxis::Vertical));
        let viewport = if measured_viewport > 0.0 {
            measured_viewport
        } else {
            state.viewport_extent_px
        };

        let bouncing = scroll_state
            .as_ref()
            .is_some_and(|scroll| scroll.physics == ScrollPhysics::Bouncing);
        let requested_offset = resolve_requested_offset(
            state_changed,
            bouncing,
            scroll_changed,
            state.scroll_offset_px,
            scroll_position.as_ref().map(|position| position.0.y),
            scroll_state.as_ref().map(|scroll| scroll.offset.y),
        );
        let requested_offset = finite_or(requested_offset, 0.0);

        let total_height = state.content_height_px();
        let total_width = state.content_width_px();
        let max_scroll = (total_height - viewport).max(0.0);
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
            let height = Val::Px(total_height);
            if node.height != height {
                node.height = height;
            }
            let width = Val::Px(total_width);
            if node.width != width {
                node.width = width;
            }
        }

        if let Some(mut scroll) = scroll_state {
            let next_viewport = Vec2::new(0.0, viewport);
            let next_content = Vec2::new(total_width, total_height.max(viewport));
            if scroll.viewport_extent != next_viewport || scroll.content_extent != next_content {
                scroll.set_extents(next_viewport, next_content);
            }
            let next_offset = Vec2::new(0.0, offset);
            if scroll.offset != next_offset {
                scroll.offset = next_offset;
            }
        }

        if let Some(mut position) = scroll_position {
            let legal_offset = offset.clamp(0.0, max_scroll);
            let next_offset = Vec2::new(0.0, legal_offset);
            if position.0 != next_offset {
                position.0 = next_offset;
            }
        }

        if state_changed || offset_changed || viewport_changed {
            state.reconcile(&mut commands, container, builder.build_item.as_ref());
        }
    }
}

/// Positions materialized [`VirtualGridView`] cells deterministically at
/// `(column * column_extent, row * row_extent)`.
///
/// Cell sizes follow extent changes for sizes this system wrote (recorded in
/// [`VirtualGridItemPosition::system_written_width_px`] /
/// [`VirtualGridItemPosition::system_written_height_px`]); explicit host pixel
/// sizes are never rewritten.
///
/// Deliberately unfiltered (no `Changed` gate), like the list's position
/// system: writes are equality-gated, and host `Node`-only changes must be
/// picked up.
pub fn position_virtual_grid_items_system(
    mut items: Query<(&mut VirtualGridItemPosition, &mut Node)>,
) {
    for (mut item, mut node) in &mut items {
        if node.position_type != PositionType::Absolute {
            node.position_type = PositionType::Absolute;
        }
        let top = Val::Px(item.top_px().max(0.0));
        if node.top != top {
            node.top = top;
        }
        let left = Val::Px(item.left_px().max(0.0));
        if node.left != left {
            node.left = left;
        }
        let column_extent_px = item.column_extent_px.max(0.0);
        let row_extent_px = item.row_extent_px.max(0.0);
        if let Some(px) =
            system_written_size_target(node.width, item.system_written_width_px, column_extent_px)
        {
            node.width = Val::Px(px);
            item.system_written_width_px = Some(px);
        }
        if let Some(px) =
            system_written_size_target(node.height, item.system_written_height_px, row_extent_px)
        {
            node.height = Val::Px(px);
            item.system_written_height_px = Some(px);
        }
    }
}

#[cfg(test)]
mod property_tests {
    use super::VirtualGridState;
    use proptest::prelude::*;

    fn any_f32() -> impl Strategy<Value = f32> {
        prop_oneof![
            Just(f32::NAN),
            Just(f32::INFINITY),
            Just(f32::NEG_INFINITY),
            Just(0.0_f32),
            Just(-0.0_f32),
            Just(f32::MIN_POSITIVE),
            Just(f32::from_bits(1)),
            Just(f32::from_bits(0x007f_ffff)),
            Just(-f32::from_bits(1)),
            Just(f32::MIN),
            Just(f32::MAX),
            -1.0e12_f32..1.0e12_f32,
            -1.0_f32..1.0_f32,
        ]
    }

    proptest! {
        #[test]
        fn virtual_grid_clamp_scroll_is_finite_bounded_and_idempotent(
            total_count in prop_oneof![
                Just(0usize),
                Just(1usize),
                Just(usize::MAX),
                0usize..=10_000usize,
            ],
            column_count in prop_oneof![
                Just(0usize),
                Just(1usize),
                Just(usize::MAX),
                0usize..=10_000usize,
            ],
            row_extent_px in any_f32(),
            column_extent_px in any_f32(),
            viewport_extent_px in any_f32(),
            scroll_offset_px in any_f32(),
            allow_overscroll in any::<bool>(),
        ) {
            let mut state = VirtualGridState::new(total_count, column_count, 1.0, 1.0, 0.0);
            state.row_extent_px = row_extent_px;
            state.column_extent_px = column_extent_px;
            state.viewport_extent_px = viewport_extent_px;
            state.scroll_offset_px = scroll_offset_px;
            state.allow_overscroll = allow_overscroll;

            let max_scroll = state.max_scroll();
            prop_assert!(!max_scroll.is_nan());
            prop_assert!(max_scroll >= 0.0);

            state.clamp_scroll();
            let after = state.scroll_offset_px;
            prop_assert!(after.is_finite(), "after={after}");
            if allow_overscroll {
                if scroll_offset_px.is_finite() {
                    prop_assert_eq!(after.to_bits(), scroll_offset_px.to_bits());
                } else {
                    prop_assert_eq!(after.to_bits(), 0.0_f32.to_bits());
                }
            } else {
                prop_assert!(after >= 0.0 && after <= max_scroll);
            }

            state.clamp_scroll();
            prop_assert_eq!(state.scroll_offset_px.to_bits(), after.to_bits());
        }

        #[test]
        fn virtual_grid_inverted_extents_clamp_to_zero(
            total_count in 0usize..=1_000usize,
            column_count in 1usize..=100usize,
            row_extent_px in 1.0_f32..=1_000.0_f32,
            column_extent_px in 1.0_f32..=1_000.0_f32,
            viewport_extra_px in 0.0_f32..=1_000.0_f32,
            scroll_offset_px in any_f32(),
        ) {
            let mut state = VirtualGridState::new(
                total_count,
                column_count,
                row_extent_px,
                column_extent_px,
                0.0,
            );
            let content = state.content_height_px();
            state.viewport_extent_px = content + viewport_extra_px;
            state.scroll_offset_px = scroll_offset_px;
            state.clamp_scroll();
            let magnitude = state.scroll_offset_px.to_bits() & 0x7fff_ffff;
            prop_assert_eq!(magnitude, 0);
        }
    }
}
