//! Shared helpers for the post-layout runtime systems (`WP-5`, `WP-2`).
//!
//! Flutter's flex and stack renderers know the incoming `BoxConstraints`
//! while they lay out (`rendering/flex.dart` › `idealMainSize`, bounded only
//! when `maxMainSize.isFinite`; `rendering/stack.dart` › `_computeSize`).
//! Bevy/Taffy exposes no incoming-constraint probe at spawn time, so the
//! runtime systems published here reconstruct that interval by walking the
//! [`ChildOf`](bevy::ecs::hierarchy::ChildOf) chain over the ancestors'
//! [`Node`] styles (`runtime_interval::incoming_interval`, WP-2/C03).
//!
//! The fold covers extents, `min_*`/`max_*` bounds, padding/border, own
//! margins, and `box_sizing` (WP-25-8/F-10), root-to-leaf into a per-axis
//! interval. A fill inside a shrink-wrapping ancestor therefore sees the
//! definite *maximum* above that ancestor instead of the ancestor's content
//! size.
//!
//! Where the pure reconstruction breaks on a flex/grid allocation axis
//! (WP-21-1/C-02), [`parent_probe`] overlays the allocation Taffy actually
//! granted, read back from this frame's `ComputedNode` sizes, never guessed
//! from styles: a tight flex share (`Expanded`/`FlexibleFit::Tight`,
//! `rendering/flex.dart:893-924`) and a grid track
//! (`rendering/sliver_grid.dart:513-514`) as tight intervals, a loose flex
//! share as a maximum.
//!
//! The flex container is qualified through known pass-through proxy nodes
//! above the wrapper ([`PassThroughNode`], WP-24-2/C-L01), like Flutter's
//! parent-data transparency through proxy boxes.
//!
//! Viewport and font units (`Vw`/`Vh`/`VMin`/`VMax`/`Em`/`Rem`) are priced
//! through [`ProbeContext`]: the logical target viewport (falling back to
//! [`MediaQueryData`]'s window size) plus each ancestor's layout
//! `EmSize`/`RemSize` (WP-28-1/C-L13).
//!
//! Where reconstruction and allocation both cannot know better (a
//! percentage chain to the root, percentage padding against an unbounded
//! axis, a viewport/font base with no known size), the effective maximum
//! falls back to the parent [`ComputedNode`] content on a definite chain:
//! the pre-WP-2 behaviour.
//!
//! Registered in `UiSystems::PostLayout` (WP-13), that measurement is this
//! frame's fresh layout (a hand-registered `Update` system reads the
//! previous frame's). The definite-chain predicate itself
//! ([`chain_has_definite_extent`]) is unchanged and remains the fallback's
//! gate.
//!
//! # One-pass timing boundary (LAYOUT-05)
//!
//! The measured fallback (flex/grid allocation read-back, viewport/font
//! extents without a base, percentage chains to the root, percentage
//! padding/margins against an unknown maximum) prices from this frame's
//! `ComputedNode`, and every runtime write lands in the *next* Taffy layout
//! pass.
//!
//! Prices can therefore trail a resize or content change by one frame for
//! the affected widgets (see the `layout` module's "One-pass runtime timing
//! (LAYOUT-05)" section for the complete list). Hosts with
//! first-frame-critical geometry should spawn explicit pixel or definite
//! percentage extents on the runtime-owned axes, or pre-size the containing
//! parent, instead of relying on `auto`/fill measurement in the first pass.

use super::runtime_flex::{FlexChildKind, FlexContainerNode};
use crate::media_query::MediaQueryData;
use crate::numeric::{finite_or, non_negative_or, usize_to_f32};
use bevy::ecs::change_detection::Mut;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::system::{Query, Res, SystemParam};
use bevy::math::Vec2;
use bevy::ui::{
    ComputedNode, ComputedUiRenderTargetInfo, Display, FlexDirection, Node, OverflowAxis,
    PositionType, UiRect, Val,
};

pub(super) use super::runtime_interval::AncestorInfo;
use super::runtime_interval::{AxisInterval, incoming_interval, measured_deflation_px};

/// Window/font pricing context for the runtime interval fold (WP-28-1/C-L13).
///
/// The fold prices `Vw`/`Vh`/`VMin`/`VMax` against the logical viewport
/// size and `Em`/`Rem` against each ancestor's layout font sizes.
///
/// The viewport prefers the target's propagated
/// [`ComputedUiRenderTargetInfo`] (the same logical target size Bevy's own
/// layout resolves viewport units against: camera viewport divided by scale
/// factor). Headless/no-camera hosts whose target reports a zero size fall
/// back to the foundation [`MediaQueryData`] resource, which mirrors the
/// primary window's logical size.
///
/// `Em`/`Rem` bases come from each ancestor's [`ComputedNode`]
/// (`em_size`/`rem_size`, copied from the node's `EmSize` and the global
/// `RemSize` during layout), so no separate font query is needed.
///
/// A zero viewport/font base means "unknown": the fold keeps the
/// measured-parent fallback instead of pricing against absent context.
#[derive(SystemParam)]
pub struct ProbeContext<'w, 's> {
    media: Option<Res<'w, MediaQueryData>>,
    targets: Query<'w, 's, &'static ComputedUiRenderTargetInfo>,
}

impl ProbeContext<'_, '_> {
    /// The logical viewport size used to price `Vw`/`Vh`/`VMin`/`VMax`
    /// for `entity`.
    #[must_use]
    pub(super) fn viewport_for(&self, entity: Entity) -> Vec2 {
        if let Ok(target) = self.targets.get(entity) {
            let logical = target.logical_size();
            if logical.x.is_finite() && logical.y.is_finite() && logical.x > 0.0 && logical.y > 0.0
            {
                return logical;
            }
        }
        self.media.as_deref().map_or(Vec2::ZERO, |media| media.size)
    }
}

/// Minimum absolute difference (logical pixels) before a runtime system
/// rewrites a [`Node`] extent; smaller deltas are treated as settled so
/// steady-state frames stay write-free.
pub(super) const RUNTIME_DELTA: f32 = 0.01;

/// Tolerance for *exact* comparisons against runtime-owned values
/// (a recorded pixel fill, a `100%` spawn extent, a pixel bound the
/// runtime itself wrote): the value is [`f32::EPSILON`] by construction,
/// named here so every runtime pass compares with the same epsilon
/// instead of spelling `f32::EPSILON` (or a bare `0.01`) locally.
pub(super) const EXACT_F32_EPSILON: f32 = f32::EPSILON;

/// Depth cap for the definite-extent ancestor walk. Real UI trees are far
/// shallower; the cap only bounds corrupted hierarchies (the full
/// [`crate::core::MAX_ANCESTOR_WALK`] budget remains available to other walks).
const MAX_DEFINITE_WALK: usize = 64;

/// One axis of a [`Node`]'s sizing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RuntimeAxis {
    /// Horizontal axis.
    Width,
    /// Vertical axis.
    Height,
}

impl RuntimeAxis {
    /// The extent [`Val`] of `node` on this axis.
    #[must_use]
    pub(super) const fn extent(self, node: &Node) -> Val {
        match self {
            Self::Width => node.width,
            Self::Height => node.height,
        }
    }

    /// The maximum [`Val`] of `node` on this axis.
    #[must_use]
    pub(super) const fn max_extent(self, node: &Node) -> Val {
        match self {
            Self::Width => node.max_width,
            Self::Height => node.max_height,
        }
    }
}

/// Marks a pass-through proxy pair transparent to flex parents.
///
/// Spawned on the outer root and the synthetic inner node a `ConstrainedBox`
/// or escape box (`OverflowBox`/`UnconstrainedBox`/`SizedOverflowBox`/
/// `ConstraintsTransformBox`) places between the flex container and its
/// child (WP-24-2/C-L01).
///
/// Flutter's proxy render objects are transparent to flex parent data
/// (`rendering/flex.dart:893-924` › `_constraintsForFlexChild` prices the
/// allocation on the real container's main axis). The Bevy spawn instead
/// inserts real entities whose default `Display::Flex`/`Row` style would
/// otherwise be misread as a flex parent with a width main axis.
///
/// Flex-parent qualification (`sync_flex_children` in `runtime_flex` and
/// the measured-allocation overlay in `flex_allocation`) therefore walks
/// *through* marked nodes to the first unmarked ancestor and qualifies
/// against that one. The measured grid allocation ignores a marked grid
/// wrapper too (table intrinsic probes host their `min_content` track on a
/// pass-through node).
///
/// The marker changes nothing else: the nodes' authored bounds still
/// enforce exactly as before (the sizing/escape passes own them).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Component)]
pub struct PassThroughNode;

/// Both runtime axes in `[width, height]` order (the single home for
/// the iteration order every runtime pass shares).
pub(super) const AXES: [RuntimeAxis; 2] = [RuntimeAxis::Width, RuntimeAxis::Height];

/// Index of `axis` in the per-axis `[width, height]` arrays the
/// runtime passes carry (`ParentProbe` fields, measured extents, …).
#[must_use]
pub(super) const fn axis_index(axis: RuntimeAxis) -> usize {
    match axis {
        RuntimeAxis::Width => 0,
        RuntimeAxis::Height => 1,
    }
}

/// Writes the extent [`Val`] of `node` on `axis`.
pub(super) const fn set_extent(node: &mut Node, axis: RuntimeAxis, value: Val) {
    match axis {
        RuntimeAxis::Width => node.width = value,
        RuntimeAxis::Height => node.height = value,
    }
}

/// Writes the maximum-extent [`Val`] of `node` on `axis`.
pub(super) const fn set_max_extent(node: &mut Node, axis: RuntimeAxis, value: Val) {
    match axis {
        RuntimeAxis::Width => node.max_width = value,
        RuntimeAxis::Height => node.max_height = value,
    }
}

/// Writes the minimum-extent [`Val`] of `node` on `axis`.
pub(super) const fn set_min_extent(node: &mut Node, axis: RuntimeAxis, value: Val) {
    match axis {
        RuntimeAxis::Width => node.min_width = value,
        RuntimeAxis::Height => node.min_height = value,
    }
}

/// Writes tight `min = max = value` on `axis`.
pub(super) const fn set_tight_extents(node: &mut Node, axis: RuntimeAxis, value: Val) {
    match axis {
        RuntimeAxis::Width => {
            node.min_width = value;
            node.max_width = value;
        }
        RuntimeAxis::Height => {
            node.min_height = value;
            node.max_height = value;
        }
    }
}

/// The minimum-extent [`Val`] of `node` on `axis`.
#[must_use]
pub(super) const fn min_extent_of(node: &Node, axis: RuntimeAxis) -> Val {
    match axis {
        RuntimeAxis::Width => node.min_width,
        RuntimeAxis::Height => node.min_height,
    }
}

/// Per-axis pixel extents last written by a runtime system (the
/// generic record behind `FlexFillNode`/`StackFillNode`): a current
/// extent equal to the recorded fill is runtime-owned and may be
/// re-evaluated, while any other pixel extent stays a host choice.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct RuntimeFillRecord {
    /// Runtime-filled width in logical pixels, if written.
    pub(super) width: Option<f32>,
    /// Runtime-filled height in logical pixels, if written.
    pub(super) height: Option<f32>,
}

impl RuntimeFillRecord {
    /// The recorded fill on `axis`, if any.
    #[must_use]
    pub(super) const fn fill_of(self, axis: RuntimeAxis) -> Option<f32> {
        match axis {
            RuntimeAxis::Width => self.width,
            RuntimeAxis::Height => self.height,
        }
    }

    /// Returns this record with the `axis` fill replaced by `value`.
    #[must_use]
    pub(super) const fn with_fill(mut self, axis: RuntimeAxis, value: f32) -> Self {
        match axis {
            RuntimeAxis::Width => self.width = Some(value),
            RuntimeAxis::Height => self.height = Some(value),
        }
        self
    }
}

/// Copies the interval-relevant style fields out of one ancestor's
/// [`Node`]. A present flex-container marker overrides the direction
/// (the marker is the resolved main axis the flex widgets spawned) and
/// marks the ancestor as a marked flex container for the main-axis
/// break; the definite-chain walk passes no marker so its historical
/// predicate is unchanged.
fn snapshot_of(
    node: &Node,
    flex: Option<&FlexContainerNode>,
    flex_child: Option<FlexChildKind>,
    is_pass_through: bool,
    em_size: f32,
    rem_size: f32,
) -> AncestorInfo {
    AncestorInfo {
        width: node.width,
        height: node.height,
        min_width: node.min_width,
        min_height: node.min_height,
        max_width: node.max_width,
        max_height: node.max_height,
        padding: node.padding,
        border: node.border,
        box_sizing: node.box_sizing,
        margin: node.margin,
        em_size,
        rem_size,
        display: node.display,
        position_type: node.position_type,
        flex_direction: flex.map_or(node.flex_direction, |marker| marker.direction),
        overflow: node.overflow,
        is_flex_container: flex.is_some(),
        flex_child_kind: flex_child,
        is_pass_through,
    }
}

/// Returns `true` when `value` resolves without depending on the parent
/// extent (pixels, viewport units, or font-relative units).
#[must_use]
pub(super) const fn val_is_parent_independent(value: Val) -> bool {
    matches!(
        value,
        Val::Px(_)
            | Val::Vw(_)
            | Val::Vh(_)
            | Val::VMin(_)
            | Val::VMax(_)
            | Val::Em(_)
            | Val::Rem(_)
    )
}

/// Decides definiteness from a nearest-first ancestor style chain.
///
/// - A parent-independent extent (`Px`/`Vw`/…) is definite.
/// - A [`Val::Percent`] chain continues upward; a percent chain that reaches
///   the root (the last entry) resolves against the window and is definite.
/// - An [`Val::Auto`] ancestor only propagates definiteness upward when it
///   does *not* aggregate its children along `axis` (a cross-axis flex or
///   block width takes the largest child, a stable fixed point), and never
///   through a scrolling overflow on that axis: inside a scroll container
///   the axis is unbounded (`rendering/flex.dart` › `canFlex` is false for
///   infinite `maxMainSize`).
/// - An exhausted `Auto` chain (no definite ancestor found) is not definite.
#[must_use]
pub(super) fn chain_has_definite_extent(infos: &[AncestorInfo], axis: RuntimeAxis) -> bool {
    let last = infos.len().saturating_sub(1);
    for (index, info) in infos.iter().enumerate() {
        // A scrolling ancestor unbounds the axis for everything below it,
        // whatever its own extent: descendants size against the scrollable
        // content, not the viewport.
        if info.overflow(axis) == OverflowAxis::Scroll {
            return false;
        }
        match info.extent(axis) {
            value if val_is_parent_independent(value) => return true,
            Val::Percent(_) => {
                if index == last {
                    return true;
                }
            }
            Val::Auto => {
                if info.aggregates_along(axis) {
                    return false;
                }
                if info.display == Display::Grid {
                    return false;
                }
            }
            // Parent-independent values returned above; nothing else remains.
            _ => {}
        }
    }
    false
}

/// One ancestor-chain walk collecting both snapshot flavours the
/// probes need: the interval reconstruction's snapshots (flex-marker
/// aware) and the definite-chain predicate's historical snapshots
/// (no marker, so its `flex_direction` is the node's own).
/// `broken` records a [`Node`] lookup failure mid-walk, which the
/// interval probe reads as unknown and the definite probe as
/// indefinite — exactly the two walks' previous failure modes.
struct AncestorChain {
    count: usize,
    broken: bool,
    /// Ancestor entities nearest-first (`entities[0]` is the direct
    /// parent), so the allocation overlay can price siblings and the
    /// grid/flex item on the path (WP-21-1/C-02).
    entities: [Entity; MAX_DEFINITE_WALK],
    nearest_flex: [AncestorInfo; MAX_DEFINITE_WALK],
    nearest_plain: [AncestorInfo; MAX_DEFINITE_WALK],
}

impl AncestorChain {
    /// The flex-aware snapshots reversed into the root-to-leaf order
    /// [`incoming_interval`] consumes.
    fn root_first(&self) -> [AncestorInfo; MAX_DEFINITE_WALK] {
        let mut root_first = [AncestorInfo::default(); MAX_DEFINITE_WALK];
        for (index, info) in self.nearest_flex[..self.count].iter().rev().enumerate() {
            root_first[index] = *info;
        }
        root_first
    }
}

/// Walks ancestors starting at `start` (inclusive) once, collecting
/// both snapshot flavours (see [`AncestorChain`]).
fn collect_ancestors(
    start: Entity,
    nodes: &Query<&mut Node>,
    parents: &Query<&ChildOf>,
    flex_containers: Option<&Query<&FlexContainerNode>>,
    flex_children: Option<&Query<&FlexChildKind>>,
    pass_throughs: Option<&Query<&PassThroughNode>>,
    computed: &Query<&ComputedNode>,
) -> AncestorChain {
    let mut chain = AncestorChain {
        count: 0,
        broken: false,
        entities: [Entity::PLACEHOLDER; MAX_DEFINITE_WALK],
        nearest_flex: [AncestorInfo::default(); MAX_DEFINITE_WALK],
        nearest_plain: [AncestorInfo::default(); MAX_DEFINITE_WALK],
    };
    let mut cursor = start;
    while chain.count < MAX_DEFINITE_WALK {
        let Ok(node) = nodes.get(cursor) else {
            chain.broken = true;
            break;
        };
        let flex = flex_containers.and_then(|markers| markers.get(cursor).ok());
        let flex_child = flex_children.and_then(|markers| markers.get(cursor).ok());
        let is_pass_through = pass_throughs.is_some_and(|markers| markers.get(cursor).is_ok());
        // Layout font bases (logical pixels) for Em/Rem pricing of this
        // ancestor's lengths (WP-28-1/C-L13); absent layout nodes keep
        // Bevy's 20px defaults.
        let (em_size, rem_size) = computed
            .get(cursor)
            .map_or((20.0, 20.0), |node| (node.em_size.0, node.rem_size.0));
        chain.entities[chain.count] = cursor;
        chain.nearest_flex[chain.count] = snapshot_of(
            node,
            flex,
            flex_child.copied(),
            is_pass_through,
            em_size,
            rem_size,
        );
        chain.nearest_plain[chain.count] =
            snapshot_of(node, None, None, is_pass_through, em_size, rem_size);
        chain.count += 1;
        let Ok(parent) = parents.get(cursor) else {
            break;
        };
        cursor = parent.parent();
    }
    chain
}

/// Whether `axis` is *known* to be unbounded for `entity`, as opposed
/// to merely unreconstructed (WP-4/C04, WP-25-8/C-L02). Walking
/// nearest-first:
///
/// - a scrolling ancestor on the axis bounds nothing below it — a
///   scroll viewport hands its content an infinite maximum
///   (`rendering/flex.dart` › `canFlex` is false for infinite
///   `maxMainSize`; `rendering/shifted_box.dart:454-456` shrink-wrap
///   rule, WP-7/C15);
/// - a marked flex ancestor whose main axis is this axis: Flutter
///   lays *non-flex* children out unbounded on the parent's main axis
///   (`_constraintsForNonFlexChild`, `flex.dart:873-891`), so a nested
///   `MainAxisSize.max` container — or an `Align`/`Center` expand axis
///   — there shrink-wraps instead of filling;
/// - a parent-independent extent (pixels/viewport/font units) bounds
///   the axis — stop, not unbounded (a nearer definite box, e.g. a
///   `SizedBox` between the flex container and `entity`, hands its
///   children a definite interval again).
///
/// Two deliberate stops keep the predicate from releasing a `100%`
/// that actually resolves against a definite size:
///
/// - an [`FlexChildKind`] ancestor (an `Expanded`/`Flexible` wrapper
///   between `entity` and the flex container) receives a flex
///   *allocation*, which [`parent_probe`]'s measured overlay prices —
///   the axis is bounded there even though the purely reconstructed
///   interval breaks at the container;
/// - known pass-through nodes ([`PassThroughNode`], WP-24-2/C-L01)
///   are walked *through* like any other unmarked ancestor: their
///   default `Row` direction carries no flex semantics, and a tight
///   authored extent on one still stops the walk via the
///   parent-independent check above.
///
/// Everything else (`auto`/`%` pass-through ancestors, grid
/// ancestors, allocation breaks) is *unknown*, not known-unbounded:
/// the caller keeps the spawn `100%` extent. Callers gate releases of
/// recorded pixel fills separately (they own the value either way);
/// this predicate gates releasing a spawn `100%`.
pub(super) fn axis_is_known_unbounded(
    entity: Entity,
    axis: RuntimeAxis,
    parents: &Query<&ChildOf>,
    nodes: &Query<&mut Node>,
    container_markers: &Query<&FlexContainerNode>,
    flex_children: &Query<&FlexChildKind>,
) -> bool {
    let Ok(mut cursor) = parents.get(entity).map(ChildOf::parent) else {
        return false;
    };
    for _ in 0..MAX_DEFINITE_WALK {
        let Ok(node) = nodes.get(cursor) else {
            return false;
        };
        let overflow = match axis {
            RuntimeAxis::Width => node.overflow.x,
            RuntimeAxis::Height => node.overflow.y,
        };
        if overflow == OverflowAxis::Scroll {
            return true;
        }
        if flex_children.get(cursor).is_ok() {
            return false;
        }
        if let Ok(marker) = container_markers.get(cursor)
            && main_axis_of(marker.direction) == axis
        {
            return true;
        }
        if val_is_parent_independent(axis.extent(node)) {
            return false;
        }
        let Ok(parent) = parents.get(cursor) else {
            return false;
        };
        cursor = parent.parent();
    }
    false
}

/// Reconstructs the incoming interval on `axis` for a child of `start`
/// (inclusive) by walking ancestors to the root and folding their
/// snapshots root-to-leaf; see `runtime_interval::incoming_interval`
/// for the transformation rules and deliberate breaks.
///
/// A broken or unresolvable axis yields an unbounded/unknown interval:
/// callers fall back to the measured parent (see [`ParentProbe`]).
pub(super) fn ancestor_interval(
    start: Entity,
    axis: RuntimeAxis,
    nodes: &Query<&mut Node>,
    parents: &Query<&ChildOf>,
    flex_containers: &Query<&FlexContainerNode>,
    computed: &Query<&ComputedNode>,
    viewport: Vec2,
) -> AxisInterval {
    let chain = collect_ancestors(
        start,
        nodes,
        parents,
        Some(flex_containers),
        None,
        None,
        computed,
    );
    if chain.broken {
        return AxisInterval::UNKNOWN;
    }
    let root_first = chain.root_first();
    incoming_interval(&root_first[..chain.count], axis, viewport)
}

/// Main axis of a flex direction (the axis `FlexContainerNode`
/// markers resolve at spawn).
const fn main_axis_of(direction: FlexDirection) -> RuntimeAxis {
    match direction {
        FlexDirection::Row | FlexDirection::RowReverse => RuntimeAxis::Width,
        FlexDirection::Column | FlexDirection::ColumnReverse => RuntimeAxis::Height,
    }
}

/// Tight interval at a measured allocation extent.
const fn tight_allocation(value: f32) -> AxisInterval {
    let value = if value > 0.0 { value } else { 0.0 };
    AxisInterval {
        min: Some(value),
        max: Some(value),
    }
}

/// Deflates a measured allocation by each intermediate ancestor's
/// margins/padding/border (nearest-first slices of the chain).
fn deflate_allocation(
    mut alloc: f32,
    infos: &[AncestorInfo],
    axis: RuntimeAxis,
    percent_base_width: f32,
) -> f32 {
    for info in infos {
        alloc -= measured_deflation_px(info, axis, percent_base_width);
    }
    alloc.max(0.0)
}

/// One container gap on `axis` resolved to pixels (percentages against
/// the container's own content extent on that axis, like Bevy).
fn container_gap_px(node: &Node, axis: RuntimeAxis, container_content: f32) -> f32 {
    let gap = match axis {
        RuntimeAxis::Width => node.column_gap,
        RuntimeAxis::Height => node.row_gap,
    };
    match gap {
        Val::Px(px) if px.is_finite() && px > 0.0 => px,
        Val::Percent(percent) if percent.is_finite() && percent > 0.0 => {
            percent / 100.0 * container_content.max(0.0)
        }
        _ => 0.0,
    }
}

/// Margin-box main-axis share of `wrapper` inside its flex `container`:
/// the container content extent minus the other direct children's measured
/// margin boxes and the inter-child gaps (WP-21-1/C-02).
///
/// Both fits need this share formula; the wrapper's own measured size
/// cannot supply it. `sync_flex_runtime_system` shrink-wraps a loose
/// wrapper onto its child (pricing a fractional box from the wrapper size
/// would decay its factor every frame), and a tight wrapper's automatic
/// minimum size keeps an overflowing child from shrinking it below its
/// min-content extent, so its measured size can exceed the share Taffy
/// granted it.
///
/// Tight and non-flex siblings measure exactly their consumption; several
/// loose siblings are priced at their post-shrinkwrap child sizes, so their
/// shares are jointly overestimated: the documented boundary of reading the
/// allocation back instead of re-running the flex solver. `None` when any
/// measured size is missing (the caller falls back to the wrapper's own
/// content extent).
fn flex_share(
    container: Entity,
    wrapper: Entity,
    axis: RuntimeAxis,
    children: &Query<&Children>,
    computed: &Query<&ComputedNode>,
    nodes: &Query<&mut Node>,
) -> Option<f32> {
    let container_computed = computed.get(container).ok()?;
    let container_content = content_extent(container_computed, axis);
    let container_width = content_extent(container_computed, RuntimeAxis::Width);
    let kids = children.get(container).ok()?;
    let mut total = container_content;
    if kids.len() > 1 {
        let gap = nodes
            .get(container)
            .map_or(0.0, |node| container_gap_px(node, axis, container_content));
        total = gap.mul_add(-usize_to_f32(kids.len() - 1), total);
    }
    for kid in kids.iter().copied() {
        if kid == wrapper {
            continue;
        }
        let kid_computed = computed.get(kid).ok()?;
        let kid_margin = nodes.get(kid).ok()?.margin;
        total -=
            logical_size(kid_computed, axis) + margin_axis_px(&kid_margin, axis, container_width);
    }
    Some(total.max(0.0))
}

/// Index of the flex-container candidate in the nearest-first chain at or
/// above `start` (WP-24-2/C-L01).
///
/// Known pass-through proxy nodes ([`PassThroughNode`]) are transparent to
/// flex parent data: Flutter's `_constraintsForFlexChild`
/// (`rendering/flex.dart:893`) prices the allocation on the real
/// container's main axis. The walk therefore skips them and stops at the
/// first unmarked ancestor, whose `display`/`flex_direction` snapshot then
/// qualifies (or rejects) the container exactly as the direct-parent check
/// did before.
///
/// The container's direct child on the path (`index - 1`) is the flex item
/// Taffy allocated the share to.
fn flex_container_index(chain: &AncestorChain, start: usize) -> Option<usize> {
    (start..chain.count).find(|&index| !chain.nearest_flex[index].is_pass_through)
}

/// Measured flex allocation for `entity` (WP-21-1/C-02): the interval on
/// the flex container's main axis only, following Flutter's
/// `_constraintsForFlexChild` (`rendering/flex.dart:893-924`). A tight fit
/// (`Expanded`/`FlexibleFit::Tight`) is `min == max ==` the share, a loose
/// fit is `0..=` the share.
///
/// The share is read from the container minus its other children
/// ([`flex_share`]); the wrapper's own measured size is not the share (see
/// there). Intermediate ancestors between the wrapper and `entity` deflate
/// the share.
///
/// The container is qualified through known pass-through proxy nodes above
/// the wrapper (WP-24-2/C-L01, see [`flex_container_index`]): the flex item
/// whose share is priced is then the container's direct child on the path,
/// and the pass-through segment deflates the share down to the wrapper.
///
/// Returns `None` when `entity` sits under no flex-child marker (a non-flex
/// child of a flex container keeps Flutter's unbounded main axis,
/// `rendering/flex.dart:873`), when no flex container bounds the wrapper, or
/// when the measurements are absent (a layoutless app).
#[allow(
    clippy::too_many_arguments,
    reason = "the probe's query set is threaded explicitly, like `parent_probe` itself"
)]
#[allow(
    clippy::too_many_lines,
    reason = "both allocation branches share the one ancestor chain and query set; splitting them would thread the same context through a helper"
)]
fn flex_allocation(
    entity: Entity,
    chain: &AncestorChain,
    children: &Query<&Children>,
    computed: &Query<&ComputedNode>,
    nodes: &Query<&mut Node>,
    flex_children: &Query<&FlexChildKind>,
) -> Option<(RuntimeAxis, AxisInterval)> {
    // `entity` is itself the flex-child wrapper: its container is
    // qualified through any pass-through ancestors (chain index 0 in
    // the direct case) and the allocation is its own margin-box
    // share, deflated from the container's direct-child item share by
    // the pass-through segment between them.
    if let Ok(kind) = flex_children.get(entity).copied() {
        if chain.count == 0 {
            return None;
        }
        let container_index = flex_container_index(chain, 0)?;
        let container_info = chain.nearest_flex[container_index];
        if container_info.display != Display::Flex {
            return None;
        }
        let axis = main_axis_of(container_info.flex_direction);
        let container_entity = chain.entities[container_index];
        let item_entity = if container_index == 0 {
            entity
        } else {
            chain.entities[container_index - 1]
        };
        let container_width = computed.get(container_entity).map_or(0.0, |container| {
            content_extent(container, RuntimeAxis::Width)
        });
        let own_computed = computed.get(entity).ok()?;
        let own_margin = nodes.get(entity).ok()?.margin;
        let margin_box =
            logical_size(own_computed, axis) + margin_axis_px(&own_margin, axis, container_width);
        let share = flex_share(
            container_entity,
            item_entity,
            axis,
            children,
            computed,
            nodes,
        )
        .map_or(margin_box, |share| {
            deflate_allocation(
                share,
                &chain.nearest_flex[..container_index],
                axis,
                container_width,
            )
        });
        return Some((
            axis,
            match kind {
                FlexChildKind::Expanded | FlexChildKind::FlexibleTight => tight_allocation(share),
                FlexChildKind::FlexibleLoose => AxisInterval {
                    min: Some(0.0),
                    max: Some(share),
                },
            },
        ));
    }
    // `entity` sits below an `Expanded`/`Flexible` wrapper: the
    // nearest wrapper ancestor's share bounds its main axis.
    let wrapper_index =
        (0..chain.count).find(|&index| chain.nearest_flex[index].flex_child_kind.is_some())?;
    let kind = chain.nearest_flex[wrapper_index].flex_child_kind?;
    // The container sits above the wrapper, through any pass-through
    // segment (WP-24-2/C-L01); the container's direct child on the
    // path is the flex item whose share `flex_share` prices.
    let container_index = flex_container_index(chain, wrapper_index + 1)?;
    let container_info = chain.nearest_flex[container_index];
    if container_info.display != Display::Flex {
        return None;
    }
    let axis = main_axis_of(container_info.flex_direction);
    let wrapper_entity = chain.entities[wrapper_index];
    let container_entity = chain.entities[container_index];
    let item_entity = chain.entities[container_index - 1];
    let wrapper_info = chain.nearest_flex[wrapper_index];
    let wrapper_computed = computed.get(wrapper_entity).ok()?;
    let percent_base_width = content_extent(wrapper_computed, RuntimeAxis::Width);
    // The wrapper's own percentage margins resolve against the
    // container width; intermediate margins against the width above
    // them (approximated by the wrapper content width).
    let container_percent_base = computed
        .get(container_entity)
        .map_or(percent_base_width, |container| {
            content_extent(container, RuntimeAxis::Width)
        });
    let intermediates = &chain.nearest_flex[..wrapper_index];
    // Pass-through segment between the wrapper and the container
    // (empty in the direct case, where the item is the wrapper
    // itself): its margins/padding/border deflate the item share
    // down to the wrapper, priced against the container width like
    // the wrapper's own margins below.
    let above_wrapper = &chain.nearest_flex[wrapper_index + 1..container_index];
    let alloc = flex_share(
        container_entity,
        item_entity,
        axis,
        children,
        computed,
        nodes,
    )
    .map_or_else(
        || {
            deflate_allocation(
                content_extent(wrapper_computed, axis),
                intermediates,
                axis,
                percent_base_width,
            )
        },
        |share| {
            deflate_allocation(
                deflate_allocation(
                    deflate_allocation(share, above_wrapper, axis, container_percent_base),
                    std::slice::from_ref(&wrapper_info),
                    axis,
                    container_percent_base,
                ),
                intermediates,
                axis,
                percent_base_width,
            )
        },
    );
    let interval = match kind {
        FlexChildKind::Expanded | FlexChildKind::FlexibleTight => tight_allocation(alloc),
        FlexChildKind::FlexibleLoose => AxisInterval {
            min: Some(0.0),
            max: Some(alloc),
        },
    };
    Some((axis, interval))
}

/// Measured grid-track allocation for `entity` on `axis` (WP-21-1/C-02):
/// Flutter hands every grid tile tight constraints at the tile size
/// (`rendering/sliver_grid.dart:509-514`), so the track is a tight interval.
///
/// The track extent is read from the measured grid item on the path: the
/// item's margin box when `entity` is the item itself, its content box
/// deflated by the intermediates when `entity` sits below it. An explicitly
/// sized item measures its explicit size rather than the track (Taffy's
/// model lets it win over the stretch), which is the documented boundary of
/// the measured read-back.
///
/// `None` without a grid ancestor, for an absolutely positioned item, or
/// without measurements.
fn grid_allocation(
    entity: Entity,
    axis: RuntimeAxis,
    chain: &AncestorChain,
    computed: &Query<&ComputedNode>,
    nodes: &Query<&mut Node>,
) -> Option<AxisInterval> {
    let grid_index = (0..chain.count).find(|&index| {
        chain.nearest_flex[index].display == Display::Grid
            && !chain.nearest_flex[index].is_pass_through
    })?;
    if grid_index == 0 {
        // The direct parent is the grid: `entity` is the item.
        let node = nodes.get(entity).ok()?;
        if node.position_type != PositionType::Relative {
            return None;
        }
        let own_computed = computed.get(entity).ok()?;
        let grid_width = computed
            .get(chain.entities[0])
            .map_or(0.0, |grid| content_extent(grid, RuntimeAxis::Width));
        let margin_box =
            logical_size(own_computed, axis) + margin_axis_px(&node.margin, axis, grid_width);
        return Some(tight_allocation(margin_box));
    }
    let item_index = grid_index - 1;
    let item_info = chain.nearest_flex[item_index];
    if item_info.position_type != PositionType::Relative {
        return None;
    }
    let item_computed = computed.get(chain.entities[item_index]).ok()?;
    let percent_base_width = content_extent(item_computed, RuntimeAxis::Width);
    let alloc = deflate_allocation(
        content_extent(item_computed, axis),
        &chain.nearest_flex[..item_index],
        axis,
        percent_base_width,
    );
    Some(tight_allocation(alloc))
}

/// Parent probe for one entity: the reconstructed incoming interval per
/// axis plus the pre-WP-2 measured fallback (parent `ComputedNode`
/// content extent and definite-chain flag per axis).
///
/// [`Self::effective_max`] is the single "incoming maximum" every sizing
/// consumer reads: the reconstructed interval maximum when one was derived
/// (including the measured flex/grid allocation overlay of WP-21-1/C-02,
/// which completes the axes the pure reconstruction breaks on), otherwise
/// the measured parent content on a definite chain, otherwise `None` (the
/// consumer must not fill).
///
/// The measured content is never raised over a reconstructed maximum:
/// through a shrink-wrapping parent the measured content is the
/// *target-inflated* size, which is exactly what the interval exists to
/// correct.
#[derive(Debug, Clone, Copy)]
pub(super) struct ParentProbe {
    /// Reconstructed incoming interval per axis (`[width, height]`).
    pub(super) intervals: [AxisInterval; 2],
    /// Parent `ComputedNode` content extent per axis (this frame's
    /// fresh layout when the consumer runs in `PostLayout`).
    pub(super) fallback_content: [f32; 2],
    /// Whether a parent `ComputedNode` was present for the fallback.
    pub(super) fallback_present: bool,
    /// Whether the ancestor chain is definite per axis (the WP-5 walk).
    pub(super) fallback_definite: [bool; 2],
    /// Parent pixel minimum per axis (`0.0` when not a finite pixel
    /// minimum): the pre-WP-2 low end for enforce clamps.
    pub(super) fallback_min_px: [f32; 2],
}

impl ParentProbe {
    /// The reconstructed interval on `axis`.
    #[must_use]
    pub(super) const fn interval(self, axis: RuntimeAxis) -> AxisInterval {
        self.intervals[axis_index(axis)]
    }

    /// Whether `axis` counts as definite for a fill: a finite
    /// reconstructed maximum, or a definite measured chain.
    #[must_use]
    pub(super) const fn is_definite(self, axis: RuntimeAxis) -> bool {
        self.interval(axis).has_finite_max() || self.fallback_definite[axis_index(axis)]
    }

    /// The effective incoming maximum on `axis` (see the type docs);
    /// `None` when neither reconstruction nor the measured fallback
    /// yields a definite bound.
    #[must_use]
    pub(super) const fn effective_max(self, axis: RuntimeAxis) -> Option<f32> {
        match self.interval(axis).max {
            Some(interval_max) => Some(interval_max),
            None if self.fallback_present && self.fallback_definite[axis_index(axis)] => {
                Some(self.fallback_content[axis_index(axis)])
            }
            _ => None,
        }
    }

    /// Percentage base for margin resolution on the width axis (Bevy
    /// resolves margin percentages against the parent width on both
    /// axes): the effective width maximum, else the measured width.
    #[must_use]
    pub(super) fn percent_base_width(self) -> f32 {
        self.effective_max(RuntimeAxis::Width)
            .unwrap_or(self.fallback_content[0])
    }
}

/// Probes `entity`'s parent: reconstructs both axis intervals,
/// overlays the measured flex/grid allocation on any axis the pure
/// reconstruction broke there (WP-21-1/C-02, see `flex_allocation`
/// and [`grid_allocation`]), and pairs them with the measured
/// fallback. Returns `None` when the entity has no parent.
#[allow(
    clippy::too_many_arguments,
    reason = "the probe's query set is threaded explicitly; grouping them would invent a throwaway config type"
)]
pub(super) fn parent_probe(
    entity: Entity,
    parents: &Query<&ChildOf>,
    children: &Query<&Children>,
    computed: &Query<&ComputedNode>,
    nodes: &Query<&mut Node>,
    flex_containers: &Query<&FlexContainerNode>,
    flex_children: &Query<&FlexChildKind>,
    pass_throughs: &Query<&PassThroughNode>,
    viewport: Vec2,
) -> Option<ParentProbe> {
    let parent_entity = parents.get(entity).ok()?.parent();
    let fallback_computed = computed.get(parent_entity).ok();
    let fallback_present = fallback_computed.is_some();
    let mut fallback_content = [0.0_f32; 2];
    if let Some(parent_computed) = fallback_computed {
        fallback_content[0] = content_extent(parent_computed, RuntimeAxis::Width);
        fallback_content[1] = content_extent(parent_computed, RuntimeAxis::Height);
    }
    // One ancestor walk serves both axes and both predicates: the
    // interval reconstruction and the definite-chain check both read
    // the snapshots collected by `collect_ancestors` (previously four
    // walks — interval + definite per axis). A broken walk leaves
    // both unknown/indefinite, exactly as the separate walks did.
    let mut intervals = [AxisInterval::UNKNOWN; 2];
    let mut fallback_definite = [false; 2];
    let chain = collect_ancestors(
        parent_entity,
        nodes,
        parents,
        Some(flex_containers),
        Some(flex_children),
        Some(pass_throughs),
        computed,
    );
    if !chain.broken {
        let root_first = chain.root_first();
        for axis in AXES {
            let index = axis_index(axis);
            intervals[index] = incoming_interval(&root_first[..chain.count], axis, viewport);
            fallback_definite[index] =
                chain_has_definite_extent(&chain.nearest_plain[..chain.count], axis);
        }
        // Measured-allocation overlay (WP-21-1/C-02): an axis the pure
        // reconstruction broke on a flex/grid allocation (unbounded or
        // unknown maximum) takes the allocation Taffy actually
        // granted, read back from this frame's `ComputedNode` sizes —
        // tight as a tight interval, loose as a maximum (flex), grid
        // tracks tight. A `Display::None` ancestor removes the subtree
        // from layout, so its (stale or absent) measurements price
        // nothing. Axes the reconstruction already priced keep the
        // reconstructed interval.
        let hidden = chain.nearest_flex[..chain.count]
            .iter()
            .any(|info| info.display == Display::None);
        if !hidden {
            let flex = flex_allocation(entity, &chain, children, computed, nodes, flex_children);
            for axis in AXES {
                let index = axis_index(axis);
                if intervals[index].max.is_some() {
                    continue;
                }
                let overlay = match flex {
                    Some((flex_axis, interval)) if flex_axis == axis => Some(interval),
                    _ => grid_allocation(entity, axis, &chain, computed, nodes),
                };
                if let Some(interval) = overlay {
                    intervals[index] = interval;
                    fallback_definite[index] = true;
                }
            }
        }
    }
    let parent_min = nodes
        .get(parent_entity)
        .ok()
        .map_or([Val::Auto, Val::Auto], |node| {
            [node.min_width, node.min_height]
        });
    let mut fallback_min_px = [0.0_f32; 2];
    for (slot, value) in fallback_min_px.iter_mut().zip(parent_min) {
        if let Val::Px(px) = value
            && px.is_finite()
        {
            *slot = px.max(0.0);
        }
    }
    Some(ParentProbe {
        intervals,
        fallback_content,
        fallback_present,
        fallback_definite,
        fallback_min_px,
    })
}

/// Logical-pixel extent of `computed`'s border box on `axis`.
#[must_use]
pub(super) fn logical_size(computed: &ComputedNode, axis: RuntimeAxis) -> f32 {
    let physical = match axis {
        RuntimeAxis::Width => computed.size().x,
        RuntimeAxis::Height => computed.size().y,
    };
    non_negative_or(physical * computed.inverse_scale_factor(), 0.0)
}

/// Logical-pixel extent of `computed`'s content box on `axis` (the space
/// Flutter would call the incoming constraint maximum for a child).
#[must_use]
pub(super) fn content_extent(computed: &ComputedNode, axis: RuntimeAxis) -> f32 {
    let rect = computed.content_box();
    let physical = match axis {
        RuntimeAxis::Width => rect.width(),
        RuntimeAxis::Height => rect.height(),
    };
    non_negative_or(physical * computed.inverse_scale_factor(), 0.0)
}

/// Logical-pixel padding plus border thickness of `computed` on `axis`.
#[must_use]
pub(super) fn padding_border_extent(computed: &ComputedNode, axis: RuntimeAxis) -> f32 {
    let (padding, border) = match axis {
        RuntimeAxis::Width => (
            computed.padding.min_inset.x + computed.padding.max_inset.x,
            computed.border.min_inset.x + computed.border.max_inset.x,
        ),
        RuntimeAxis::Height => (
            computed.padding.min_inset.y + computed.padding.max_inset.y,
            computed.border.min_inset.y + computed.border.max_inset.y,
        ),
    };
    non_negative_or((padding + border) * computed.inverse_scale_factor(), 0.0)
}

/// Resolves one margin [`Val`] to logical pixels. Percentages resolve
/// against `percent_base` (Bevy resolves margin percentages against the
/// parent width on both axes); parent-independent viewport/font units and
/// `Auto` contribute `0.0` in this approximation.
#[must_use]
pub(super) fn margin_value_px(value: Val, percent_base: f32) -> f32 {
    match value {
        Val::Px(px) => finite_or(px, 0.0),
        Val::Percent(percent) => {
            finite_or(percent, 0.0) / 100.0 * non_negative_or(percent_base, 0.0)
        }
        _ => 0.0,
    }
}

/// Total logical margin of `margin` on `axis`.
#[must_use]
pub(super) fn margin_axis_px(margin: &UiRect, axis: RuntimeAxis, percent_base: f32) -> f32 {
    let (start, end) = match axis {
        RuntimeAxis::Width => (margin.left, margin.right),
        RuntimeAxis::Height => (margin.top, margin.bottom),
    };
    margin_value_px(start, percent_base) + margin_value_px(end, percent_base)
}

/// Whether two logical extents differ by more than [`RUNTIME_DELTA`].
#[must_use]
pub(super) fn extent_changed(actual: f32, target: f32) -> bool {
    (actual - target).abs() > RUNTIME_DELTA && target.is_finite() && actual.is_finite()
}

/// Whether `value` is a percentage/viewport/font bound the runtime passes
/// must not rewrite in pixels: Taffy resolves those against the parent
/// or window, and the reconstructed interval cannot price them here.
/// `Percent(100)` is exempt — it is the spawned form of a
/// tight-at-infinity bound, which the enforce pass resolves.
pub(super) const fn is_unresolved_bound(value: Val) -> bool {
    match value {
        Val::Percent(percent) => (percent - 100.0).abs() > EXACT_F32_EPSILON,
        Val::Vw(_) | Val::Vh(_) | Val::VMin(_) | Val::VMax(_) | Val::Em(_) | Val::Rem(_) => true,
        _ => false,
    }
}

/// The finite, non-negative pixel value of a bound, if it is one.
pub(super) const fn px_bound(value: Val) -> Option<f32> {
    match value {
        Val::Px(px) if px.is_finite() => Some(px.max(0.0)),
        _ => None,
    }
}

/// Whether `current` is the pixel value `recorded` (within epsilon).
pub(super) fn px_matches_recorded(current: Val, recorded: Option<f32>) -> bool {
    matches!(
        (current, recorded),
        (Val::Px(px), Some(fill)) if (px - fill).abs() <= EXACT_F32_EPSILON
    )
}

/// Whether writing `desired` over `current` changes the node (pixel
/// values compare within [`RUNTIME_DELTA`], everything else exactly).
pub(super) fn bound_changed(current: Val, desired: Val) -> bool {
    match (current, desired) {
        (Val::Px(current_px), Val::Px(desired_px)) => {
            (current_px - desired_px).abs() > RUNTIME_DELTA
        }
        _ => current != desired,
    }
}

/// Writes one min/max bound unless the current value is an unresolved
/// percentage/viewport bound (see [`is_unresolved_bound`]) or already
/// equals the desired value.
pub(super) fn write_bound(node: &mut Mut<'_, Node>, axis: RuntimeAxis, is_min: bool, desired: Val) {
    let current = if is_min {
        min_extent_of(node, axis)
    } else {
        axis.max_extent(node)
    };
    if is_unresolved_bound(current) || !bound_changed(current, desired) {
        return;
    }
    if is_min {
        set_min_extent(node, axis, desired);
    } else {
        set_max_extent(node, axis, desired);
    }
}

/// Whether `value` is the pixel extent `target` within epsilon.
pub(super) fn px_matches(value: Val, target: f32) -> bool {
    matches!(value, Val::Px(px) if (px - target).abs() <= EXACT_F32_EPSILON)
}

/// Writes tight `min = max = target` onto one node, gated like the
/// other passes: a settled node is only read, never rewritten, so
/// steady-state frames stay write-free.
pub(super) fn stamp_tight_gated(
    nodes: &mut Query<&mut Node>,
    entity: Entity,
    axis: RuntimeAxis,
    target: f32,
) {
    let settled = nodes.get(entity).is_ok_and(|node| {
        px_matches(min_extent_of(node, axis), target) && px_matches(axis.max_extent(node), target)
    });
    if settled {
        return;
    }
    if let Ok(mut node) = nodes.get_mut(entity) {
        set_tight_extents(&mut node, axis, Val::Px(target));
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AncestorInfo, RuntimeAxis, chain_has_definite_extent, extent_changed, margin_axis_px,
    };
    use bevy::ui::{FlexDirection, Overflow, OverflowAxis, UiRect, Val};

    fn info(width: Val, height: Val) -> AncestorInfo {
        AncestorInfo {
            width,
            height,
            ..AncestorInfo::default()
        }
    }

    fn column_info(height: Val) -> AncestorInfo {
        AncestorInfo {
            height,
            flex_direction: FlexDirection::Column,
            ..AncestorInfo::default()
        }
    }

    #[test]
    fn definite_chain_follows_flutter_bounded_rules() {
        // Flutter `flex.dart:1205-1206`: flexing is possible only when
        // `maxMainSize.isFinite` — a definite px ancestor bounds the axis,
        // and a percent chain up to it (or to the root) stays bounded.
        let px_parent = [info(Val::Auto, Val::Px(400.0))];
        assert!(chain_has_definite_extent(&px_parent, RuntimeAxis::Height));

        let percent_chain = [
            info(Val::Auto, Val::Percent(100.0)),
            info(Val::Auto, Val::Px(400.0)),
        ];
        assert!(chain_has_definite_extent(
            &percent_chain,
            RuntimeAxis::Height
        ));

        let percent_root = [info(Val::Percent(100.0), Val::Percent(100.0))];
        assert!(chain_has_definite_extent(&percent_root, RuntimeAxis::Width));

        // `Vh`/`Vw` extents are viewport-bound by construction.
        let viewport = [info(Val::Vw(50.0), Val::Vh(50.0))];
        assert!(chain_has_definite_extent(&viewport, RuntimeAxis::Height));
    }

    #[test]
    fn auto_chains_that_aggregate_along_the_axis_are_not_definite() {
        // A vertical flex container sizes its height from the sum of its
        // children, so filling a descendant to its content height would
        // grow it without bound — the Wave-8 auto-parent trap. The chain
        // must report "not definite" even above a px grandparent.
        let aggregating = [column_info(Val::Auto), info(Val::Auto, Val::Px(900.0))];
        assert!(!chain_has_definite_extent(
            &aggregating,
            RuntimeAxis::Height
        ));

        // A horizontal flex container takes the *largest* child on the
        // cross axis: propagating definiteness through it is a stable
        // fixed point.
        let cross = [
            AncestorInfo {
                flex_direction: FlexDirection::Row,
                ..AncestorInfo::default()
            },
            info(Val::Auto, Val::Px(400.0)),
        ];
        assert!(chain_has_definite_extent(&cross, RuntimeAxis::Height));

        // A bare auto chain ending at the root has no definite ancestor.
        let bare = [info(Val::Auto, Val::Auto)];
        assert!(!chain_has_definite_extent(&bare, RuntimeAxis::Height));
        assert!(!chain_has_definite_extent(&[], RuntimeAxis::Height));
    }

    #[test]
    fn scroll_overflow_breaks_definiteness_on_that_axis_only() {
        // Inside a scrolling ancestor the scroll axis is unbounded in
        // Flutter (a `ListView` hands children infinite main-axis room).
        let scrolling = [AncestorInfo {
            overflow: Overflow {
                x: OverflowAxis::Clip,
                y: OverflowAxis::Scroll,
            },
            ..AncestorInfo::default()
        }];
        assert!(!chain_has_definite_extent(&scrolling, RuntimeAxis::Height));

        let scrolling_width = [AncestorInfo {
            width: Val::Percent(100.0),
            overflow: Overflow {
                x: OverflowAxis::Scroll,
                y: OverflowAxis::Visible,
            },
            ..AncestorInfo::default()
        }];
        assert!(!chain_has_definite_extent(
            &scrolling_width,
            RuntimeAxis::Width
        ));
    }

    #[test]
    fn margin_and_delta_helpers_match_pixel_math() {
        let margin = UiRect {
            left: Val::Px(4.0),
            right: Val::Percent(10.0),
            top: Val::Px(-2.0),
            bottom: Val::Px(6.0),
        };
        // Horizontal: 4px + 10% of a 200px base = 24px; vertical keeps the
        // legitimate negative margin.
        assert_eq!(margin_axis_px(&margin, RuntimeAxis::Width, 200.0), 24.0);
        assert_eq!(margin_axis_px(&margin, RuntimeAxis::Height, 200.0), 4.0);

        assert!(!extent_changed(100.0, 100.005));
        assert!(extent_changed(100.0, 101.0));
        assert!(!extent_changed(100.0, f32::NAN));
    }
}
