//! True two-dimensional viewport engine (SCROLL-01; Flutter
//! `TwoDimensionalViewport` / `RenderTwoDimensionalViewport`,
//! `widgets/two_dimensional_viewport.dart:532-1875`).
//!
//! Unlike the nested single-axis composition in
//! [`super::two_dimensional::TwoDimensionalScrollView`] (the
//! FEHL-02 compat surface), this is a single viewport that:
//!
//! * owns independent diagonal cache geometry (`cache_extent_px`
//!   per axis, default `0.8 × viewport` or the `250 px` fallback);
//! * materializes each visible/cached child lazily by
//!   [`TwoDimensionalVicinity`] (`ChildVicinity`, `:1878-1930`) and
//!   despawns vicinities outside the cache rectangle;
//! * positions children from their content-space
//!   [`TwoDimensionalChildGeometry`] (layout offset + size), applying
//!   both scroll offsets and the configured horizontal/vertical
//!   axis directions like `computeAbsolutePaintOffsetFor`
//!   (`:1633-1650`);
//! * exposes real 2D scroll state/metrics through the shared
//!   [`ScrollViewState`] (`axis: ScrollAxis::Both`) and
//!   [`ScrollMetricsSnapshot`], with independent horizontal and
//!   vertical offsets, physics, wheel and diagonal drag input.
//!
//! Layout comes from a [`TwoDimensionalViewportDelegate`]: the
//! portable counterpart of Flutter's `layoutChildSequence`
//! (`:1326-1333`). It receives a [`TwoDimensionalLayoutQuery`]
//! (viewport extent, scroll offset, resolved cache extent) and
//! returns the full content extent plus the children intersecting the
//! cache window. [`super::two_dimensional_grid::TwoDimensionalGridDelegate`]
//! implements the common fixed-cell lattice delegate; custom delegates
//! can implement arbitrary spanning/variable layouts.
//!
//! ECS composition: the root carries [`TwoDimensionalViewportState`],
//! [`TwoDimensionalViewportBinding`] (delegate + child factory),
//! [`ScrollViewState`] (both axes), `ScrollPosition`,
//! `RelativeCursorPosition`, the scroll accessibility node and the
//! shared drag observers. [`sync_two_dimensional_viewport_systems`]
//! runs after [`super::sync::sync_scroll_views_system`] and
//! [`position_two_dimensional_children_system`] writes each child's
//! absolute paint rect; the root clips both axes (`Overflow::clip()`).
//! Because the viewport writes child positions directly, it does not
//! need a flex content wrapper or spacer.

use super::config::AxisDirection;
use super::config::ScrollConfig;
use super::constants::SCROLL_OFFSET_EPSILON;
use super::ensure_visible::scroll_accessibility_node;
use super::notifications::ScrollMetricsSnapshot;
use super::observers::register_scroll_drag_observers;
use super::physics::ScrollAxis;
use super::physics::ScrollPhysics;
use super::state::ScrollViewState;
use super::view::insert_root_pickable;
use super::virtual_common::resolved_cache_extent_px;
use crate::core::IntoUiElement;
use crate::core::Styled;
use crate::core::UiStyle;
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::ecs::system::Local;
use bevy::ecs::system::Query;
use bevy::math::Vec2;
use bevy::ui::ComputedNode;
use bevy::ui::Node;
use bevy::ui::Overflow;
use bevy::ui::PositionType;
use bevy::ui::RelativeCursorPosition;
use bevy::ui::ScrollPosition;
use bevy::ui::Val;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

/// Logical coordinate of one child in a two-dimensional viewport
/// (Flutter `ChildVicinity`,
/// `widgets/two_dimensional_viewport.dart:1878-1930`).
///
/// `x_index` and `y_index` are traversal indices, not necessarily
/// pixel coordinates: a custom delegate may map a vicinity to any
/// [`TwoDimensionalChildGeometry`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct TwoDimensionalVicinity {
    /// Horizontal traversal index.
    pub x_index: usize,
    /// Vertical traversal index.
    pub y_index: usize,
}

impl TwoDimensionalVicinity {
    /// Creates a vicinity reference at `(x_index, y_index)`.
    #[must_use]
    pub const fn new(x_index: usize, y_index: usize) -> Self {
        Self { x_index, y_index }
    }
}

/// One planned child of a [`TwoDimensionalViewportDelegate`].
///
/// Carries the child's vicinity, content-space leading offset and
/// size (the two-dimensional analogue of Flutter's
/// `TwoDimensionalViewportParentData.layoutOffset` + child size).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TwoDimensionalChildGeometry {
    /// Child slot identifier (`ChildVicinity`).
    pub vicinity: TwoDimensionalVicinity,
    /// Leading edge in content coordinates along each axis (before
    /// subtractin the scroll offset and before axis-direction
    /// mirroring).
    pub layout_offset_px: Vec2,
    /// Child extent along each axis.
    pub size_px: Vec2,
}

/// Input handed to a [`TwoDimensionalViewportDelegate`] each layout
/// pass.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TwoDimensionalLayoutQuery {
    /// Visible viewport extent in logical pixels.
    pub viewport_extent_px: Vec2,
    /// Current scroll offset in Flutter pixels per axis (offset
    /// increases along each axis' configured leading direction).
    pub scroll_offset_px: Vec2,
    /// Resolved pixel cache extent beyond each viewport edge per axis
    /// (independent horizontal/vertical diagonal cache geometry).
    pub cache_extent_px: Vec2,
}

/// Output of [`TwoDimensionalViewportDelegate::layout`]: full content
/// extent plus all children the viewport should keep materialized for
/// this query's viewport + cache rectangle.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TwoDimensionalViewportLayout {
    /// Full scrollable content extent in logical pixels.
    pub content_extent_px: Vec2,
    /// Children intersecting the viewport + cache rectangle. Planned
    /// geometry is content-space; the viewport applies scroll offsets
    /// and axis-direction mirroring.
    pub children: Vec<TwoDimensionalChildGeometry>,
}

/// Portable `layoutChildSequence` delegate
/// (`widgets/two_dimensional_viewport.dart:1332`).
///
/// Implementations return only children intersecting the query's
/// viewport + cache rectangle; the viewport lazily spawns and despawns
/// entities by [`TwoDimensionalVicinity`]. Blanket implementation for
/// closures makes small ad-hoc delegates ergonomic.
pub trait TwoDimensionalViewportDelegate: Send + Sync {
    /// Plans the content extent and cached children for `query`.
    fn layout(&self, query: &TwoDimensionalLayoutQuery) -> TwoDimensionalViewportLayout;
}

impl<F> TwoDimensionalViewportDelegate for F
where
    F: Fn(&TwoDimensionalLayoutQuery) -> TwoDimensionalViewportLayout + Send + Sync,
{
    fn layout(&self, query: &TwoDimensionalLayoutQuery) -> TwoDimensionalViewportLayout {
        self(query)
    }
}

/// Which axis orders children for paint/traversal precedence.
///
/// Mirrors Flutter `TwoDimensionalViewport.mainAxis`: vertical is
/// row-major, horizontal is column-major
/// (`widgets/two_dimensional_viewport.dart:210-215,1508-1530`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TwoDimensionalMainAxis {
    /// Row-major: sort by `y_index`, then `x_index`.
    #[default]
    Vertical,
    /// Column-major: sort by `x_index`, then `y_index`.
    Horizontal,
}

/// Resolved paint placement of one materialized child, written onto
/// each spawned child entity and consumed by
/// [`position_two_dimensional_children_system`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub struct TwoDimensionalChildPlacement {
    /// Child slot identifier.
    pub vicinity: TwoDimensionalVicinity,
    /// Content-space leading offset from the delegate geometry.
    pub layout_offset_px: Vec2,
    /// Assigned child size.
    pub size_px: Vec2,
    /// Child top-left relative to the viewport root in logical pixels
    /// (scroll-subtracted and axis-direction-mirrored).
    pub paint_offset_px: Vec2,
    /// Visible intersection with the viewport rectangle
    /// (`computeChildPaintExtent`, `:1540-1628`); zero on an axis
    /// means outside the viewport.
    pub paint_extent_px: Vec2,
    /// Whether the child intersects the viewport (a child can be
    /// materialized in cache but not visible).
    pub visible: bool,
}

/// Component storing the delegate and child factory of one
/// two-dimensional viewport root.
#[derive(Component)]
pub struct TwoDimensionalViewportBinding {
    /// Layout delegate queried during viewport sync.
    pub delegate: Arc<dyn TwoDimensionalViewportDelegate>,
    /// Factory spawning a child for a vicinity parented under the root.
    pub build_child: Arc<TwoDimensionalVicinityBuildFn>,
}

impl fmt::Debug for TwoDimensionalViewportBinding {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TwoDimensionalViewportBinding")
            .finish_non_exhaustive()
    }
}

/// Factory spawning one child of a two-dimensional viewport under the
/// viewport root.
///
/// The returned entity must carry a `Node` (the viewport writes its
/// absolute position and size) and should be parented under `root`.
pub type TwoDimensionalVicinityBuildFn =
    dyn Fn(TwoDimensionalVicinity, &mut Commands, Entity) -> Entity + Send + Sync;

/// Live state of a two-dimensional viewport root (`SCROLL-01`).
#[derive(Component, Debug, Clone, PartialEq)]
pub struct TwoDimensionalViewportState {
    /// Horizontal leading-axis direction (`Right` forward, `Left`
    /// reversed; other variants are debug-asserted against).
    pub horizontal_axis_direction: AxisDirection,
    /// Vertical leading-axis direction (`Down` forward, `Up`
    /// reversed; other variants are debug-asserted against).
    pub vertical_axis_direction: AxisDirection,
    /// Paint/traversal order of materialized children.
    pub main_axis: TwoDimensionalMainAxis,
    /// Current viewport extent in logical pixels (measured from the
    /// root's `ComputedNode` while [`Self::auto_measure`] is true, or
    /// pinned at spawn).
    pub viewport_extent_px: Vec2,
    /// Content extent reported by the latest delegate layout.
    pub content_extent_px: Vec2,
    /// Explicit cache extent per axis (`None` resolves each axis as
    /// `0.8 × viewport` with the `250 px` fallback, matching the
    /// virtual list/grid default).
    pub cache_extent_px: Option<Vec2>,
    /// Whether the viewport extent follows the laid-out root
    /// `ComputedNode` each sync pass (`false` when pinned explicitly).
    pub auto_measure: bool,
    /// Whether the next sync pass must re-query the delegate even when
    /// the query is unchanged (host data changed).
    pub layout_dirty: bool,
    /// Currently materialized children keyed by vicinity.
    pub materialized: HashMap<TwoDimensionalVicinity, Entity>,
    /// Last placement written per materialized vicinity (equality-gated
    /// write-back skip).
    pub last_placements: HashMap<TwoDimensionalVicinity, TwoDimensionalChildPlacement>,
    /// Last layout query answered by the delegate.
    pub last_query: Option<TwoDimensionalLayoutQuery>,
}

impl Default for TwoDimensionalViewportState {
    fn default() -> Self {
        Self {
            horizontal_axis_direction: AxisDirection::Right,
            vertical_axis_direction: AxisDirection::Down,
            main_axis: TwoDimensionalMainAxis::Vertical,
            viewport_extent_px: Vec2::ZERO,
            content_extent_px: Vec2::ZERO,
            cache_extent_px: None,
            auto_measure: true,
            layout_dirty: true,
            materialized: HashMap::new(),
            last_placements: HashMap::new(),
            last_query: None,
        }
    }
}

impl TwoDimensionalViewportState {
    /// Requests a delegate re-query on the next sync pass (host data
    /// changed outside the viewport state).
    pub const fn request_relayout(&mut self) {
        self.layout_dirty = true;
    }

    /// Resolved cache extent per axis for the current viewport.
    #[must_use]
    pub fn resolved_cache_extent_px(&self) -> Vec2 {
        resolve_diagonal_cache(self.cache_extent_px, self.viewport_extent_px)
    }

    /// Real two-dimensional scroll metrics for the owning root's
    /// [`ScrollViewState`] (pixels, viewport/content extents, min/max
    /// extents and extent-before/after, all `Vec2`; matches
    /// [`ScrollMetricsSnapshot`]).
    #[must_use]
    pub fn metrics(&self, scroll: &ScrollViewState, scale_factor: f32) -> ScrollMetricsSnapshot {
        ScrollMetricsSnapshot::from_state(scroll, scale_factor)
    }
}

/// Resolves independent per-axis cache extents (diagonal cache
/// geometry): each component follows the configured finite
/// non-negative value, else `0.8 × viewport`, else the `250 px`
/// fallback.
#[must_use]
fn resolve_diagonal_cache(cache_extent_px: Option<Vec2>, viewport_extent_px: Vec2) -> Vec2 {
    let x = resolved_cache_extent_px(cache_extent_px.map(|cache| cache.x), viewport_extent_px.x);
    let y = resolved_cache_extent_px(cache_extent_px.map(|cache| cache.y), viewport_extent_px.y);
    Vec2::new(x, y)
}

/// Sanitizes a vector component: finite non-negative stands, else
/// `0.0`.
fn sane_extent_vec(value: Vec2) -> Vec2 {
    let axis = |component: f32| {
        if component.is_finite() && component > 0.0 {
            component
        } else {
            0.0
        }
    };
    Vec2::new(axis(value.x), axis(value.y))
}

/// Sanitizes a configured direction pair the way paint does:
/// anything but `Left` paints (and signs) as `Right`, anything but
/// `Up` as `Down`, so release-mode misuse of the other variants
/// cannot desync input signs from painted mirroring.
const fn sanitized_axis_pair(
    horizontal: AxisDirection,
    vertical: AxisDirection,
) -> (AxisDirection, AxisDirection) {
    (
        if matches!(horizontal, AxisDirection::Left) {
            AxisDirection::Left
        } else {
            AxisDirection::Right
        },
        if matches!(vertical, AxisDirection::Up) {
            AxisDirection::Up
        } else {
            AxisDirection::Down
        },
    )
}

/// Sanitizes an offset vector: non-finite components become `0.0`.
const fn sane_offset_vec(value: Vec2) -> Vec2 {
    Vec2::new(
        if value.x.is_finite() { value.x } else { 0.0 },
        if value.y.is_finite() { value.y } else { 0.0 },
    )
}

/// Fluent builder for a true two-dimensional viewport (SCROLL-01).
///
/// The default root style fills its parent (`width`/`height: 100%`),
/// clips both axes (`Overflow::clip()`), and carries the shared
/// foundation scroll components (state, position, cursor, a11y node,
/// drag observers) so physics, wheel, drag, programmatic `ScrollTo`,
/// notifications and metrics work on both axes independently or
/// diagonally. See the module docs for the engine contract.
pub struct TwoDimensionalViewportView {
    /// Root style (`Styled` delegates here).
    style: UiStyle,
    /// Layout delegate shared with the sync system.
    delegate: Arc<dyn TwoDimensionalViewportDelegate>,
    /// Child factory shared with the sync system.
    build_child: Arc<TwoDimensionalVicinityBuildFn>,
    /// Horizontal leading direction.
    horizontal_axis_direction: AxisDirection,
    /// Vertical leading direction.
    vertical_axis_direction: AxisDirection,
    /// Child traversal/paint order.
    main_axis: TwoDimensionalMainAxis,
    /// Pinned viewport extent (`None` measures the laid-out root).
    viewport_extent: Option<Vec2>,
    /// Explicit per-axis cache extent.
    cache_extent_px: Option<Vec2>,
    /// Initial scroll offset per axis.
    offset: Vec2,
    /// Explicit physics override.
    physics: Option<ScrollPhysics>,
    /// Optional per-view scroll config.
    config: Option<ScrollConfig>,
}

impl TwoDimensionalViewportView {
    /// Creates a two-dimensional viewport driven by `delegate` and
    /// spawning children through `build_child`.
    #[must_use]
    pub fn new(
        delegate: impl TwoDimensionalViewportDelegate + 'static,
        build_child: impl Fn(TwoDimensionalVicinity, &mut Commands, Entity) -> Entity
        + Send
        + Sync
        + 'static,
    ) -> Self {
        Self {
            style: UiStyle {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                overflow: Overflow::clip(),
                ..UiStyle::default()
            },
            delegate: Arc::new(delegate),
            build_child: Arc::new(build_child),
            horizontal_axis_direction: AxisDirection::Right,
            vertical_axis_direction: AxisDirection::Down,
            main_axis: TwoDimensionalMainAxis::Vertical,
            viewport_extent: None,
            cache_extent_px: None,
            offset: Vec2::ZERO,
            physics: None,
            config: None,
        }
    }

    /// Pins the viewport extent in logical pixels (headless/deterministic
    /// sizing; disables measured auto-sizing).
    #[must_use]
    pub const fn viewport_extent(mut self, extent: Vec2) -> Self {
        self.viewport_extent = Some(extent);
        self
    }

    /// Sets the independent horizontal and vertical pixel cache
    /// extents beyond each viewport edge (diagonal cache geometry).
    #[must_use]
    pub const fn cache_extent_px(mut self, extent: Vec2) -> Self {
        self.cache_extent_px = Some(extent);
        self
    }

    /// Sets the initial scroll offset (`x` horizontal, `y` vertical).
    #[must_use]
    pub const fn offset(mut self, offset: Vec2) -> Self {
        self.offset = offset;
        self
    }

    /// Sets both axes' leading directions.
    ///
    /// # Panics (debug builds)
    ///
    /// Asserts `horizontal` is `Right`/`Left` and `vertical` is
    /// `Down`/`Up`, mirroring Flutter's `TwoDimensionalViewport`
    /// constructor assertions (`widgets/two_dimensional_viewport.dart:
    /// 166-176`).
    #[must_use]
    pub const fn axis_directions(
        mut self,
        horizontal: AxisDirection,
        vertical: AxisDirection,
    ) -> Self {
        debug_assert!(
            matches!(horizontal, AxisDirection::Right | AxisDirection::Left),
            "TwoDimensionalViewport horizontal axis direction must be Right or Left"
        );
        debug_assert!(
            matches!(vertical, AxisDirection::Down | AxisDirection::Up),
            "TwoDimensionalViewport vertical axis direction must be Down or Up"
        );
        self.horizontal_axis_direction = horizontal;
        self.vertical_axis_direction = vertical;
        self
    }

    /// Sets the horizontal leading direction (`Right`/`Left`).
    #[must_use]
    pub const fn horizontal_axis_direction(mut self, direction: AxisDirection) -> Self {
        debug_assert!(
            matches!(direction, AxisDirection::Right | AxisDirection::Left),
            "TwoDimensionalViewport horizontal axis direction must be Right or Left"
        );
        self.horizontal_axis_direction = direction;
        self
    }

    /// Sets the vertical leading direction (`Down`/`Up`).
    #[must_use]
    pub const fn vertical_axis_direction(mut self, direction: AxisDirection) -> Self {
        debug_assert!(
            matches!(direction, AxisDirection::Down | AxisDirection::Up),
            "TwoDimensionalViewport vertical axis direction must be Down or Up"
        );
        self.vertical_axis_direction = direction;
        self
    }

    /// Sets the main axis ordering used for child traversal/paint
    /// precedence.
    #[must_use]
    pub const fn main_axis(mut self, main_axis: TwoDimensionalMainAxis) -> Self {
        self.main_axis = main_axis;
        self
    }

    /// Sets the physics base (wins over the config's).
    #[must_use]
    pub const fn physics(mut self, physics: ScrollPhysics) -> Self {
        self.physics = Some(physics);
        self
    }

    /// Sets the per-view [`ScrollConfig`].
    #[must_use]
    pub fn scroll_config(mut self, config: ScrollConfig) -> Self {
        self.config = Some(config);
        self
    }
}

impl Styled for TwoDimensionalViewportView {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl IntoUiElement for TwoDimensionalViewportView {
    #[allow(
        clippy::too_many_lines,
        reason = "spawn resolves config, builds the initial diagonal window and inserts the shared scroll components in one ordered pass"
    )]
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        debug_assert!(
            matches!(
                self.horizontal_axis_direction,
                AxisDirection::Right | AxisDirection::Left
            ),
            "TwoDimensionalViewport horizontal axis direction must be Right or Left"
        );
        debug_assert!(
            matches!(
                self.vertical_axis_direction,
                AxisDirection::Down | AxisDirection::Up
            ),
            "TwoDimensionalViewport vertical axis direction must be Down or Up"
        );
        let Self {
            style,
            delegate,
            build_child,
            horizontal_axis_direction,
            vertical_axis_direction,
            main_axis,
            viewport_extent,
            cache_extent_px,
            offset,
            physics,
            config,
        } = self;
        let mut config = config.unwrap_or_default();
        if let Some(physics) = physics {
            config.physics = physics;
        }
        if vertical_axis_direction == AxisDirection::Up && config.axis_direction.is_none() {
            config.axis_direction = Some(AxisDirection::Up);
        }
        let root = style.spawn_node_entity(commands, parent);
        let viewport_extent_px = viewport_extent.map_or(Vec2::ZERO, sane_extent_vec);
        let requested_offset = sane_offset_vec(offset);
        let binding = TwoDimensionalViewportBinding {
            delegate,
            build_child,
        };
        let mut viewport = TwoDimensionalViewportState {
            horizontal_axis_direction,
            vertical_axis_direction,
            main_axis,
            viewport_extent_px,
            content_extent_px: Vec2::ZERO,
            cache_extent_px,
            auto_measure: viewport_extent.is_none(),
            layout_dirty: true,
            materialized: HashMap::new(),
            last_placements: HashMap::new(),
            last_query: None,
        };
        let cache_extent_px = resolve_diagonal_cache(cache_extent_px, viewport_extent_px);
        let query = TwoDimensionalLayoutQuery {
            viewport_extent_px,
            scroll_offset_px: requested_offset,
            cache_extent_px,
        };
        let initial_plan = binding.delegate.layout(&query);
        let content_extent_px = sane_extent_vec(initial_plan.content_extent_px);
        viewport.content_extent_px = content_extent_px;
        viewport.last_query = Some(query);

        let mut scroll_state = ScrollViewState {
            axis: ScrollAxis::Both,
            offset: requested_offset,
            show_scrollbar: false,
            auto_measure: false,
            physics: config.physics,
            deceleration_rate: config.deceleration_rate,
            always_scrollable: config.always_scrollable,
            ..ScrollViewState::default()
        };
        scroll_state.axis_direction = config.axis_direction_for(ScrollAxis::Both);
        // Per-axis input signs follow the paint directions above
        // (issue #46): the single `axis_direction` public field
        // keeps the vertical-primary derivation for compatibility,
        // but drag/wheel/fling sign each component by its own axis.
        scroll_state.both_directions = Some(sanitized_axis_pair(
            horizontal_axis_direction,
            vertical_axis_direction,
        ));
        scroll_state.apply_effective_physics(&config.effective_physics());
        scroll_state.set_extents(viewport_extent_px, content_extent_px);
        let _ = scroll_state.jump_to(requested_offset);
        scroll_state.clamp_offset();
        let initial_offset = scroll_state.offset;
        scroll_state.last_notified_offset = initial_offset;

        let planned_offset = viewport
            .last_query
            .map_or(initial_offset, |query| query.scroll_offset_px);
        let initial_plan =
            if (planned_offset - initial_offset).abs().max_element() > SCROLL_OFFSET_EPSILON {
                let clamped_query = TwoDimensionalLayoutQuery {
                    viewport_extent_px,
                    scroll_offset_px: initial_offset,
                    cache_extent_px,
                };
                let plan = binding.delegate.layout(&clamped_query);
                viewport.content_extent_px = sane_extent_vec(plan.content_extent_px);
                viewport.last_query = Some(clamped_query);
                scroll_state.set_extents(viewport_extent_px, viewport.content_extent_px);
                plan
            } else {
                initial_plan
            };
        if viewport_extent_px.x > 0.0 && viewport_extent_px.y > 0.0 {
            reconcile_two_dimensional_children(
                commands,
                root,
                &mut viewport,
                &binding,
                initial_plan.children,
                initial_offset,
                viewport_extent_px,
                &mut HashSet::new(),
                &mut Vec::new(),
            );
        }
        viewport.layout_dirty = false;

        commands.entity(root).insert((
            viewport,
            binding,
            scroll_state,
            ScrollPosition(initial_offset),
            RelativeCursorPosition::default(),
            config,
            scroll_accessibility_node(),
        ));
        insert_root_pickable(commands, root, style.pickable_ignore);
        register_scroll_drag_observers(commands, root);
        root
    }
}

/// Reconciles materialized children against one planned layout.
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive reconciliation pass: placement computation, lazy spawn/despawn and equality-gated component writes"
)]
fn reconcile_two_dimensional_children(
    commands: &mut Commands,
    root: Entity,
    viewport: &mut TwoDimensionalViewportState,
    binding: &TwoDimensionalViewportBinding,
    mut ordered: Vec<TwoDimensionalChildGeometry>,
    scroll_offset_px: Vec2,
    viewport_extent_px: Vec2,
    planned_scratch: &mut HashSet<TwoDimensionalVicinity>,
    stale_scratch: &mut Vec<TwoDimensionalVicinity>,
) {
    let raw = viewport;
    // Deduplicate vicinities, keeping the first planned geometry.
    ordered.sort_by_key(|child| (child.vicinity.x_index, child.vicinity.y_index));
    ordered.dedup_by_key(|child| child.vicinity);
    // Flutter `_reifyChildren` paint order: row-major for a vertical
    // main axis (y then x), column-major for horizontal (x then y).
    match raw.main_axis {
        TwoDimensionalMainAxis::Vertical => {
            ordered.sort_by_key(|child| (child.vicinity.y_index, child.vicinity.x_index));
        }
        TwoDimensionalMainAxis::Horizontal => {
            ordered.sort_by_key(|child| (child.vicinity.x_index, child.vicinity.y_index));
        }
    }
    // Reused scratch set (PERF-FND-01): the stale check below is
    // O(materialized + planned) hash lookups instead of a linear
    // `Vec::contains` scan per materialized key (O(N×M)).
    planned_scratch.clear();
    for geometry in ordered {
        let vicinity = geometry.vicinity;
        planned_scratch.insert(vicinity);
        let placement = child_placement(
            geometry,
            scroll_offset_px,
            viewport_extent_px,
            raw.horizontal_axis_direction,
            raw.vertical_axis_direction,
        );
        let entity = match raw.materialized.entry(vicinity) {
            std::collections::hash_map::Entry::Vacant(entry) => {
                let entity = (binding.build_child)(vicinity, commands, root);
                entry.insert(entity);
                entity
            }
            std::collections::hash_map::Entry::Occupied(entry) => *entry.get(),
        };
        let changed = raw
            .last_placements
            .insert(vicinity, placement)
            .is_none_or(|previous| previous != placement);
        if changed {
            commands.entity(entity).insert(placement);
        }
    }
    // Despawn children whose vicinity left the cache rectangle.
    // Collected into the reused scratch buffer (cleared here, never
    // reallocated per pass) so the map is not mutated while iterated.
    stale_scratch.clear();
    stale_scratch.extend(
        raw.materialized
            .keys()
            .copied()
            .filter(|vicinity| !planned_scratch.contains(vicinity)),
    );
    for vicinity in stale_scratch.iter() {
        raw.last_placements.remove(vicinity);
        if let Some(entity) = raw.materialized.remove(vicinity) {
            commands.entity(entity).despawn();
        }
    }
}

/// Computes the paint placement of one planned child, mirroring Flutter
/// `computeAbsolutePaintOffsetFor` (`widgets/two_dimensional_viewport.
/// dart:1633-1650`) and `computeChildPaintExtent` (`:1540-1628`).
#[must_use]
fn child_placement(
    geometry: TwoDimensionalChildGeometry,
    scroll_offset_px: Vec2,
    viewport_extent_px: Vec2,
    horizontal_axis_direction: AxisDirection,
    vertical_axis_direction: AxisDirection,
) -> TwoDimensionalChildPlacement {
    let size_px = sane_extent_vec(geometry.size_px);
    let layout_offset_px = sane_offset_vec(geometry.layout_offset_px);
    let adjusted = layout_offset_px - sane_offset_vec(scroll_offset_px);
    let paint_x = match horizontal_axis_direction {
        AxisDirection::Left => viewport_extent_px.x - (adjusted.x + size_px.x),
        _ => adjusted.x,
    };
    let paint_y = match vertical_axis_direction {
        AxisDirection::Up => viewport_extent_px.y - (adjusted.y + size_px.y),
        _ => adjusted.y,
    };
    let paint_offset_px = Vec2::new(paint_x, paint_y);
    let paint_extent_px = Vec2::new(
        visible_extent(paint_x, size_px.x, viewport_extent_px.x),
        visible_extent(paint_y, size_px.y, viewport_extent_px.y),
    );
    TwoDimensionalChildPlacement {
        vicinity: geometry.vicinity,
        layout_offset_px,
        size_px,
        paint_offset_px,
        paint_extent_px,
        visible: paint_extent_px.x > 0.0 && paint_extent_px.y > 0.0,
    }
}

/// Intersection length of `start..start+size` with `0..viewport`.
#[must_use]
fn visible_extent(start: f32, size: f32, viewport: f32) -> f32 {
    let leading = start.max(0.0);
    let trailing = (start + size).min(viewport);
    (trailing - leading).max(0.0)
}

/// Measures a root `ComputedNode` in logical pixels (zero when missing
/// or degenerate).
#[must_use]
fn measured_viewport_extent(computed: Option<&ComputedNode>) -> Vec2 {
    let Some(computed) = computed else {
        return Vec2::ZERO;
    };
    let inverse = computed.inverse_scale_factor;
    if inverse.is_finite() && inverse > 0.0 {
        sane_extent_vec(computed.size() * inverse)
    } else {
        Vec2::ZERO
    }
}

/// Runs the two-dimensional viewport pass.
///
/// Adopts the measured/pinned viewport extent, updates the shared 2D
/// scroll extents, queries the delegate when the diagonal cache query
/// changed, and reconciles materialized children lazily by
/// [`TwoDimensionalVicinity`].
///
/// Registered by `UiFoundationPlugin` after
/// [`super::sync::sync_scroll_views_system`]; the paired
/// [`position_two_dimensional_children_system`] writes child nodes.
#[allow(
    clippy::implicit_hasher,
    reason = "the Local HashSet/Vec are system-private scratch state, not a caller-facing hasher-generic API"
)]
pub fn sync_two_dimensional_viewport_system(
    mut commands: Commands,
    mut viewports: Query<(
        Entity,
        &mut TwoDimensionalViewportState,
        &TwoDimensionalViewportBinding,
        &mut ScrollViewState,
        Option<&ComputedNode>,
    )>,
    mut planned_scratch: Local<HashSet<TwoDimensionalVicinity>>,
    mut stale_scratch: Local<Vec<TwoDimensionalVicinity>>,
) {
    for (root, mut viewport, binding, mut scroll, computed) in &mut viewports {
        let state_changed = viewport.is_changed();
        // Keep the shared state's per-axis input signs matched to
        // the paint directions (issue #46), including host writes
        // to the viewport directions after spawn.
        let pair = sanitized_axis_pair(
            viewport.horizontal_axis_direction,
            viewport.vertical_axis_direction,
        );
        if scroll.both_directions != Some(pair) {
            scroll.both_directions = Some(pair);
        }
        let measured = measured_viewport_extent(computed);
        let viewport_extent = if viewport.auto_measure && measured.x > 0.0 && measured.y > 0.0 {
            measured
        } else {
            viewport.viewport_extent_px
        };
        let viewport_extent = sane_extent_vec(viewport_extent);
        let cache_extent = resolve_diagonal_cache(viewport.cache_extent_px, viewport_extent);
        let offset = sane_offset_vec(scroll.offset);
        let query = TwoDimensionalLayoutQuery {
            viewport_extent_px: viewport_extent,
            scroll_offset_px: offset,
            cache_extent_px: cache_extent,
        };
        let viewport_changed = viewport.viewport_extent_px != viewport_extent;
        let needs_layout = state_changed
            || viewport_changed
            || viewport.layout_dirty
            || viewport.last_query != Some(query);
        if !needs_layout {
            continue;
        }
        let plan = binding.delegate.layout(&query);
        let content_extent = sane_extent_vec(plan.content_extent_px);
        if scroll.viewport_extent != viewport_extent || scroll.content_extent != content_extent {
            // Not bypassed: extents (and a clamped offset) are real
            // `ScrollViewState` changes observers must see.
            scroll.set_extents(viewport_extent, content_extent);
        }
        let clamped_offset = sane_offset_vec(scroll.offset);
        let (plan, content_extent, actual_query) = if (clamped_offset - query.scroll_offset_px)
            .abs()
            .max_element()
            > SCROLL_OFFSET_EPSILON
        {
            // `set_extents` clamped the offset: re-query at the
            // clamped offset (like `spawn_into`) and record that
            // query, not the stale pre-clamp one.
            let clamped_query = TwoDimensionalLayoutQuery {
                viewport_extent_px: viewport_extent,
                scroll_offset_px: clamped_offset,
                cache_extent_px: cache_extent,
            };
            let replanned = binding.delegate.layout(&clamped_query);
            let replanned_content_extent = sane_extent_vec(replanned.content_extent_px);
            if scroll.viewport_extent != viewport_extent
                || scroll.content_extent != replanned_content_extent
            {
                scroll.set_extents(viewport_extent, replanned_content_extent);
            }
            (replanned, replanned_content_extent, clamped_query)
        } else {
            (plan, content_extent, query)
        };
        let final_offset = sane_offset_vec(scroll.offset);
        // Equality-gated normal writes (ARCH-FND-01): extents/query are
        // semantic state downstream `Changed` observers must see, and
        // idle passes (gated to exact-value equality) stay silent.
        // Own writes do not re-trigger this system next frame (Bevy
        // per-system last-run tick), so `state_changed` above keeps
        // describing external writers (host relayout requests).
        if viewport.viewport_extent_px != viewport_extent {
            viewport.viewport_extent_px = viewport_extent;
        }
        if viewport.content_extent_px != content_extent {
            viewport.content_extent_px = content_extent;
        }
        if viewport.last_query != Some(actual_query) {
            viewport.last_query = Some(actual_query);
        }
        if viewport.layout_dirty {
            viewport.layout_dirty = false;
        }
        if viewport_extent.x > 0.0 && viewport_extent.y > 0.0 {
            reconcile_two_dimensional_children(
                &mut commands,
                root,
                &mut viewport,
                binding,
                plan.children,
                final_offset,
                viewport_extent,
                &mut planned_scratch,
                &mut stale_scratch,
            );
        } else {
            reconcile_two_dimensional_children(
                &mut commands,
                root,
                &mut viewport,
                binding,
                Vec::new(),
                final_offset,
                viewport_extent,
                &mut planned_scratch,
                &mut stale_scratch,
            );
        }
    }
}

/// Writes each child's absolute paint offset and assigned size onto
/// its `Node`.
///
/// Uses `PositionType::Absolute`, `left`/`top` from
/// [`TwoDimensionalChildPlacement::paint_offset_px`] and
/// `width`/`height` from `size_px`, equality-gated per field.
/// Registered after [`sync_two_dimensional_viewport_system`].
pub fn position_two_dimensional_children_system(
    mut children: Query<(&TwoDimensionalChildPlacement, &mut Node)>,
) {
    for (placement, mut node) in &mut children {
        if node.position_type != PositionType::Absolute {
            node.position_type = PositionType::Absolute;
        }
        if node.right != Val::Auto {
            node.right = Val::Auto;
        }
        if node.bottom != Val::Auto {
            node.bottom = Val::Auto;
        }
        let left = Val::Px(placement.paint_offset_px.x);
        let top = Val::Px(placement.paint_offset_px.y);
        let width = Val::Px(placement.size_px.x);
        let height = Val::Px(placement.size_px.y);
        if node.left != left {
            node.left = left;
        }
        if node.top != top {
            node.top = top;
        }
        if node.width != width {
            node.width = width;
        }
        if node.height != height {
            node.height = height;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        TwoDimensionalViewportBinding, TwoDimensionalViewportState,
        sync_two_dimensional_viewport_system,
    };
    use crate::scroll::ScrollViewState;
    use crate::scroll::TwoDimensionalGridDelegate;
    use bevy::app::{App, Update};
    use bevy::ecs::query::Changed;
    use bevy::ecs::resource::Resource;
    use bevy::ecs::schedule::IntoScheduleConfigs;
    use bevy::ecs::system::{Query, ResMut};
    use bevy::math::Vec2;
    use bevy::prelude::MinimalPlugins;
    use bevy::ui::Node;
    use std::sync::Arc;

    /// Counts frames in which a `Changed<ScrollViewState>` probe
    /// system (chained after the sync system) observed a change.
    #[derive(Resource, Default)]
    struct ScrollChangeProbe {
        changed_frames: u32,
    }

    fn probe_scroll_changes(
        mut probe: ResMut<ScrollChangeProbe>,
        changed: Query<&ScrollViewState, Changed<ScrollViewState>>,
    ) {
        for _ in &changed {
            probe.changed_frames += 1;
        }
    }

    #[test]
    fn two_dimensional_viewport_sync_records_clamped_query_and_marks_scroll_changed() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.init_resource::<ScrollChangeProbe>();
        app.add_systems(
            Update,
            (sync_two_dimensional_viewport_system, probe_scroll_changes).chain(),
        );

        let delegate = TwoDimensionalGridDelegate::new(20, 20, Vec2::new(50.0, 50.0));
        let root = app
            .world_mut()
            .spawn((
                TwoDimensionalViewportState {
                    viewport_extent_px: Vec2::new(200.0, 200.0),
                    auto_measure: false,
                    layout_dirty: true,
                    ..TwoDimensionalViewportState::default()
                },
                TwoDimensionalViewportBinding {
                    delegate: Arc::new(delegate),
                    build_child: Arc::new(|_, commands, _| commands.spawn(Node::default()).id()),
                },
                ScrollViewState {
                    axis: crate::scroll::ScrollAxis::Both,
                    offset: Vec2::new(5000.0, 5000.0),
                    ..ScrollViewState::default()
                },
            ))
            .id();

        app.update();

        let state = app.world().get::<TwoDimensionalViewportState>(root);
        let scroll = app.world().get::<ScrollViewState>(root);
        assert!(state.is_some() && scroll.is_some());
        if let (Some(state), Some(scroll)) = (state, scroll) {
            // Content is 20 * 50 = 1000 px per axis, so the legal
            // offset clamps to 1000 - 200 = 800 px.
            assert_eq!(scroll.offset, Vec2::new(800.0, 800.0));
            assert_eq!(
                state.last_query.map(|query| query.scroll_offset_px),
                Some(scroll.offset)
            );
        }
        let settled_changes = app.world().resource::<ScrollChangeProbe>().changed_frames;
        assert!(settled_changes > 0, "the first sync must mark a change");

        // A frame with no changes anywhere must not re-mark scroll.
        app.update();
        assert_eq!(
            app.world().resource::<ScrollChangeProbe>().changed_frames,
            settled_changes
        );

        // Changing only the viewport extent (never touching the
        // scroll state) makes the sync call `set_extents`, which
        // must be visible to `Changed<ScrollViewState>` observers.
        {
            let viewport = app.world_mut().get_mut::<TwoDimensionalViewportState>(root);
            assert!(viewport.is_some());
            if let Some(mut viewport) = viewport {
                viewport.viewport_extent_px = Vec2::new(300.0, 300.0);
            }
        }
        app.update();
        assert_eq!(
            app.world().resource::<ScrollChangeProbe>().changed_frames,
            settled_changes + 1
        );

        let state = app.world().get::<TwoDimensionalViewportState>(root);
        let scroll = app.world().get::<ScrollViewState>(root);
        assert!(state.is_some() && scroll.is_some());
        if let (Some(state), Some(scroll)) = (state, scroll) {
            // The wider viewport clamps the offset to 1000 - 300.
            assert_eq!(scroll.offset, Vec2::new(700.0, 700.0));
            assert_eq!(
                state.last_query.map(|query| query.scroll_offset_px),
                Some(scroll.offset)
            );
        }
    }

    /// Counts frames in which a `Changed<TwoDimensionalViewportState>`
    /// probe (chained after the sync system) observed a change
    /// (ARCH-FND-01).
    #[derive(Resource, Default)]
    struct ViewportChangeProbe {
        changed_frames: u32,
    }

    fn probe_viewport_changes(
        mut probe: ResMut<ViewportChangeProbe>,
        changed: Query<&TwoDimensionalViewportState, Changed<TwoDimensionalViewportState>>,
    ) {
        for _ in &changed {
            probe.changed_frames += 1;
        }
    }

    #[test]
    fn two_dimensional_viewport_state_writes_are_equality_gated() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.init_resource::<ViewportChangeProbe>();
        app.add_systems(
            Update,
            (sync_two_dimensional_viewport_system, probe_viewport_changes).chain(),
        );

        let delegate = TwoDimensionalGridDelegate::new(20, 20, Vec2::new(50.0, 50.0));
        let root = app
            .world_mut()
            .spawn((
                TwoDimensionalViewportState {
                    viewport_extent_px: Vec2::new(200.0, 200.0),
                    auto_measure: false,
                    layout_dirty: true,
                    ..TwoDimensionalViewportState::default()
                },
                TwoDimensionalViewportBinding {
                    delegate: Arc::new(delegate),
                    build_child: Arc::new(|_, commands, _| commands.spawn(Node::default()).id()),
                },
                ScrollViewState {
                    axis: crate::scroll::ScrollAxis::Both,
                    ..ScrollViewState::default()
                },
            ))
            .id();

        app.update();
        let settled = app.world().resource::<ViewportChangeProbe>().changed_frames;
        assert!(settled > 0, "the first sync must mark a viewport change");

        // Idle frame: equality-gated writes stay silent, and the sync's
        // own previous writes must not re-read as changes.
        app.update();
        assert_eq!(
            app.world().resource::<ViewportChangeProbe>().changed_frames,
            settled
        );

        // An external scroll-offset change (never touching the viewport
        // state) re-queries the delegate; the recorded query/extents
        // are real viewport-state changes observers must see.
        {
            let scroll = app.world_mut().get_mut::<ScrollViewState>(root);
            assert!(scroll.is_some());
            if let Some(mut scroll) = scroll {
                scroll.offset = Vec2::new(100.0, 100.0);
            }
        }
        app.update();
        assert_eq!(
            app.world().resource::<ViewportChangeProbe>().changed_frames,
            settled + 1
        );

        app.update();
        assert_eq!(
            app.world().resource::<ViewportChangeProbe>().changed_frames,
            settled + 1
        );
    }
}
