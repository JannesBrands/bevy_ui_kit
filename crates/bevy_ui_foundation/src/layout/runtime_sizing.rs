//! Post-layout sizing for proxy/shifted boxes (WP-6: L05-runtime, L06,
//! L07, L21).
//!
//! Flutter's proxy and shifted render boxes know their incoming
//! `BoxConstraints` while laying out:
//!
//! - `RenderLimitedBox` caps only unbounded axes
//!   (`rendering/proxy_box.dart` › `_limitConstraints`);
//! - `RenderFractionallySizedOverflowBox` sizes itself to its child
//!   (`constraints.constrain(child.size)`, `rendering/shifted_box.dart`);
//! - `RenderAlign` shrink-wraps to `child * factor` when a factor is set;
//! - `RenderConstrainedBox` enforces its additional constraints inside the
//!   incoming interval.
//!
//! Bevy/Taffy exposes no incoming-constraint probe at spawn time, so
//! [`sync_sizing_boxes_system`] reconstructs those sizes in
//! `UiSystems::PostLayout` (WP-13/A-18) from this frame's fresh
//! [`ComputedNode`] sizes. Its `Node` writes land in the next layout pass:
//! the same accepted one-pass lag as `OverflowBar` and the WP-5
//! flex/stack systems.
//!
//! Since WP-2 the incoming maxima/minima come from the reconstructed
//! ancestor *interval* (`runtime_interval`, via
//! `runtime_common::parent_probe`) instead of the parent's measured
//! content alone.
//!
//! The definite-parent predicate (`runtime_common`
//! `chain_has_definite_extent`, via `parent_probe`) is retained as the
//! fallback for axes the reconstruction cannot resolve (a scroll ancestor
//! makes its axis unbounded, exactly like Flutter's infinite scroll
//! constraints).
//!
//! Fractional sizing note: the outer fractional box stays `auto` and
//! shrink-wraps its inner node, so the system sizes the *inner* node to
//! `factor * parent content` on definite axes instead of writing the
//! outer extent.
//!
//! Writing the outer extent from the inner node's percentage size would
//! decay geometrically (each frame the inner percentage would apply to
//! the already-shrunk outer box).
//!
//! Sizing the inner node in pixels is the fixed point, and the outer box
//! then follows by shrink-wrapping, which is exactly Flutter's
//! `size = constraints.constrain(child.size)` for loose incoming
//! constraints. On indefinite axes the inner percentage of an `auto`
//! outer already resolves to the child's size, so no write happens.

use super::align::Alignment;
use super::box_constraints::BoxConstraints;
use super::runtime_common::{
    AXES, PassThroughNode, ProbeContext, RUNTIME_DELTA, RuntimeAxis, axis_index,
    axis_is_known_unbounded, bound_changed, content_extent, logical_size, margin_axis_px,
    padding_border_extent, parent_probe, px_matches, set_extent, set_max_extent, stamp_tight_gated,
    write_bound,
};
use super::runtime_flex::{FlexChildKind, FlexContainerNode};
use crate::motion::AnimatedFractionallySizedBoxState;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::system::Query;
use bevy::ui::{ComputedNode, Node, PositionType, Val};

/// Live cap state for a [`LimitedBox`](super::LimitedBox) root.
///
/// Spawned by `LimitedBox` from its final style maxima and consumed by
/// [`sync_sizing_boxes_system`]: a finite cap is neutralised to `auto`
/// while the parent chain is definite on that axis and restored while it
/// is not (Flutter caps only an unbounded axis).
///
/// The fields are public so hosts can retune a cap at runtime; `None`
/// means no cap on that axis.
#[derive(Debug, Clone, Copy, PartialEq, Component)]
pub struct LimitedBoxNode {
    /// Maximum width in logical pixels (`None` = uncapped).
    pub max_width: Option<f32>,
    /// Maximum height in logical pixels (`None` = uncapped).
    pub max_height: Option<f32>,
}

/// Live factor state for a `FractionallySizedBox`/`AnimatedFractionallySizedBox`
/// outer root.
///
/// Spawned by the fractional widgets for each axis whose outer extent was
/// left `auto` (an explicit outer size keeps the classic percentage
/// behaviour and drops the factor here) and consumed by
/// [`sync_sizing_boxes_system`].
///
/// For an animated box the step system remains authoritative for the
/// inner percentage; the sizing system reads the *current* factor from
/// [`AnimatedFractionallySizedBoxState`] when present instead of this
/// spawn-time copy. `None` on an axis means pass-through.
///
/// A factor above `1` sizes the *inner* node past the parent extent
/// (Flutter's tight `max * factor`, `rendering/shifted_box.dart` ›
/// `_getInnerConstraints`); the outer box is then capped at the definite
/// parent extent so the box itself stays inside its parent while the
/// child overflows visibly.
///
/// The last cap this system wrote per axis is recorded in
/// `applied_outer_max_*` so the cap can be removed again (parent becomes
/// indefinite, or the factor drops to `<= 1`) without touching a
/// host-authored maximum.
#[derive(Debug, Clone, Copy, PartialEq, Component)]
pub struct FractionalSizedBoxNode {
    /// Width fraction of the definite parent's content width.
    pub width_factor: Option<f32>,
    /// Height fraction of the definite parent's content height.
    pub height_factor: Option<f32>,
    /// Outer `max_width` last written by the sizing system (`None` = the
    /// system currently owns no width cap on the outer box).
    pub applied_outer_max_width: Option<f32>,
    /// Outer `max_height` last written by the sizing system (`None` = the
    /// system currently owns no height cap on the outer box).
    pub applied_outer_max_height: Option<f32>,
}

/// Live state for an `Align`/`Center` root (WP-7/C02/C15).
///
/// Spawned by every `Align`/`Center` root; consumed by
/// [`sync_sizing_boxes_system`]:
///
/// - a factored axis shrink-wraps the outer box to `child * factor`;
/// - an unfactored expand axis (spawn extent `auto`/`100%`) fills a
///   definite parent to the interval maximum in pixels and releases a
///   known-unbounded axis back to `auto`, exactly `RenderAlign`'s
///   biggest/shrink-wrap rule (`rendering/shifted_box.dart:454-456`):
///   unbounded means a scrolling ancestor (WP-7/C15) or this axis
///   being the main axis of a marked flex parent this root sits on as
///   a non-flex child (WP-25-8/C-L02 — Flutter hands non-flex
///   children an unbounded main axis, `rendering/flex.dart:873`,
///   through pass-through proxy nodes, WP-24-2; inside an
///   `Expanded`/`Flexible` wrapper the allocation stays bounded and
///   the fill stands);
/// - a continuous [`Alignment::Custom`] positions the first child with
///   absolute pixel insets from [`Alignment::along_offset`].
///
/// The fields are public so hosts can retune an existing align at
/// runtime; setting an explicit extent on the node (other than the
/// recorded runtime fill) makes the pass leave that axis alone.
/// Adding the expand/alignment/applied fields is a breaking change for
/// external struct literals (WP-7).
#[derive(Debug, Clone, Copy, PartialEq, Component)]
pub struct AlignNode {
    /// Multiple of the child's width the outer width becomes.
    pub width_factor: Option<f32>,
    /// Multiple of the child's height the outer height becomes.
    pub height_factor: Option<f32>,
    /// Whether the width axis expands to the definite parent maximum
    /// (spawn extent was `auto`/`100%` with no width factor).
    pub expand_width: bool,
    /// Whether the height axis expands to the definite parent maximum.
    pub expand_height: bool,
    /// Alignment of the root (`Center` for a `Center` widget); a
    /// [`Alignment::Custom`] value positions the first child
    /// fractionally at runtime.
    pub alignment: Alignment,
    /// Width extent in pixels last written by the expand fill
    /// (`None` = this pass owns no width fill; the recorded value is
    /// how the pass tells its own fill from a host pixel size).
    pub applied_width: Option<f32>,
    /// Height extent in pixels last written by the expand fill.
    pub applied_height: Option<f32>,
    /// Whether this pass positioned the first child absolutely for a
    /// custom alignment (so a later switch back to a discrete
    /// alignment can restore the relative placement).
    pub custom_position_applied: bool,
}

/// Original additional interval of a
/// [`ConstrainedBox`](super::ConstrainedBox) inner pass-through node.
///
/// Spawned on the inner node whenever any authored bound deviates from
/// the default interval (`0..∞`); consumed by
/// [`sync_sizing_boxes_system`] to write the *enforced* interval
/// (`additional.enforce(incoming)`, `rendering/box.dart` › `enforce`)
/// in pixels onto the outer root, the inner node, and the child roots.
///
/// Each bound is the authored pixel bound: `None` means the default
/// bound (minimum `0`, maximum unbounded), a finite value is an authored
/// pixel extent, and [`f32::INFINITY`] is a tight-at-infinity bound
/// (`BoxConstraints::expand`, spawned as `100%`) that resolves to the
/// definite incoming maximum at runtime.
///
/// Percentage/viewport bounds below `100%` keep their spawned [`Val`] on
/// the nodes (Taffy resolves them against the parent) and are not
/// rewritten in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Component)]
pub struct ConstrainedBoxNode {
    /// Authored additional minimum width in logical pixels.
    pub min_width: Option<f32>,
    /// Authored additional maximum width in logical pixels.
    pub max_width: Option<f32>,
    /// Authored additional minimum height in logical pixels.
    pub min_height: Option<f32>,
    /// Authored additional maximum height in logical pixels.
    pub max_height: Option<f32>,
}

/// One concrete [`SizedBox`](super::SizedBox) axis extent, captured at
/// spawn for the runtime enforce pass (`widgets/basic.dart` ›
/// `SizedBox._additionalConstraints` is `BoxConstraints.tightFor`).
#[derive(Debug, Clone, Copy, PartialEq, Component)]
pub enum SizedBoxAxisExtent {
    /// Tight pixel extent, enforced into the incoming interval as-is.
    Px(f32),
    /// Tight percentage extent, resolved against the definite incoming
    /// maximum at runtime.
    Percent(f32),
    /// Any other concrete extent (viewport/font units): Taffy resolves
    /// the box itself, and the runtime pass tightens the child to the
    /// box's measured content extent.
    Other,
}

/// Live sized-axis state for a [`SizedBox`](super::SizedBox) root.
///
/// Spawned on the root for each concrete (non-`auto`) axis; consumed by
/// [`sync_sizing_boxes_system`] to clamp the tight extent into the
/// incoming interval (`additional.enforce(constraints)`,
/// `rendering/proxy_box.dart` › `RenderConstrainedBox`, which `SizedBox`
/// builds).
///
/// It also forces the child roots tight onto the enforced extent, so an
/// explicit child size loses against the `SizedBox` size like in
/// Flutter. `None` on an axis means the axis passes through unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Component)]
pub struct SizedBoxNode {
    /// Concrete width extent, if the box sized its width.
    pub width: Option<SizedBoxAxisExtent>,
    /// Concrete height extent, if the box sized its height.
    pub height: Option<SizedBoxAxisExtent>,
}

/// Live ratio state for an [`AspectRatio`](super::AspectRatio) root.
///
/// Spawned whenever the ratio is valid (finite and positive).
///
/// When both box axes were `auto` at spawn, `owns_extents` is `true` and
/// the runtime pass sizes the box with Flutter's `_applyAspectRatio`
/// iteration (`rendering/proxy_box.dart`) on the reconstructed incoming
/// interval, writing pixel extents — only while that interval prices
/// the box.
///
/// When the interval stops pricing it (both axes unbounded, e.g. after a
/// reparent into a scrolling or shrink-wrapping ancestor), the pass
/// restores the native Taffy `aspect_ratio` (`marker.ratio`) onto the
/// node and releases its own recorded pixel extents back to `auto`, so
/// the Taffy fallback the pricing comment promises actually takes over
/// instead of a stale pixel size freezing the box.
///
/// Otherwise Taffy's own `aspect_ratio` keeps sizing the box and the
/// runtime pass only tightens the children to the measured content
/// extent (Flutter hands the child `BoxConstraints.tight(size)`).
///
/// The fields are public so hosts can retune an existing box at
/// runtime; changing `ratio` re-prices on the next pass. An invalid
/// ratio disables the constraint and releases the owned extents.
/// Adding the `applied_*`/`has_been_priced` fields is a breaking
/// change for external struct literals.
#[derive(Debug, Clone, Copy, PartialEq, Component)]
pub struct AspectRatioNode {
    /// Width-over-height ratio the box maintains.
    pub ratio: f32,
    /// Whether the runtime pass owns the box extents (both axes were
    /// `auto` at spawn).
    pub owns_extents: bool,
    /// Border-box width in logical pixels last written by the pass
    /// (`None` = the pass currently owns no width fill; the recorded
    /// value is how the pass tells its own fill from a host-chosen
    /// size when releasing it).
    pub applied_width: Option<f32>,
    /// Border-box height in logical pixels last written by the pass.
    pub applied_height: Option<f32>,
    /// Whether the pass has ever priced the extents. A box born
    /// doubly-unbounded still asserts like Flutter
    /// (`rendering/proxy_box.dart:525-534`); a box that was priced by
    /// a definite interval and later becomes unbounded falls back to
    /// the restored native ratio instead.
    pub has_been_priced: bool,
}

/// Clamps one authored bound into the incoming interval `[low, high]`
/// (Flutter's `enforce`: every bound is clamped into the other
/// interval, `rendering/box.dart:222-229`). `high` may be infinite for
/// an indefinite axis; a tight-at-infinity authored bound (`Some(∞)`)
/// then stays a `100%` fill instead of a pixel value.
const fn enforced_bound(authored: Option<f32>, is_min: bool, low: f32, high: f32) -> Val {
    let point = match authored {
        Some(value) if value.is_finite() => value.clamp(low, high),
        Some(_) => {
            // Tight at infinity (`expand`): against a definite maximum
            // it clamps to that maximum; indefinite it stays a fill.
            if high.is_finite() {
                high.max(low)
            } else {
                return Val::Percent(100.0);
            }
        }
        None if is_min => low,
        None => {
            return if high.is_finite() {
                Val::Px(high)
            } else {
                Val::Auto
            };
        }
    };
    Val::Px(point.max(0.0))
}

/// Incoming interval ends for an enforce pass.
///
/// `low` is the parent pixel minimum the pre-existing passes used as
/// their clamp floor: a definite ancestor *size* is loose for its
/// children in Taffy, so the reconstructed interval minimum must not
/// raise the floor (see the old pass-4 note). `high` is the available
/// definite maximum (incoming maximum minus the box's own margins) or
/// infinite.
fn incoming_ends(
    probe: &super::runtime_common::ParentProbe,
    own_margin: &bevy::ui::UiRect,
    axis: RuntimeAxis,
) -> (f32, f32) {
    let index = axis_index(axis);
    let low = probe.fallback_min_px[index];
    let high = probe.effective_max(axis).map_or(f32::INFINITY, |max| {
        available_content(max, probe.percent_base_width(), own_margin, axis).max(low)
    });
    (low, high)
}

/// Ports Flutter's `RenderAspectRatio._applyAspectRatio`
/// (`rendering/proxy_box.dart:522-579`) onto the WP-1 helper
/// [`BoxConstraints::constrain_size_and_attempt_to_preserve_aspect_ratio`].
///
/// It starts from the largest allowed width (or from the height when the
/// width is unbounded), then lets the helper apply Flutter's iteration
/// order (max width, max height, min width, min height, final clamp).
/// Tight constraints return the smallest size, and conflicting minima may
/// break the ratio in the last step.
///
/// Returns `None` when the ratio is invalid or both axes are unbounded
/// (Flutter throws there; the runtime pass debug-asserts for a box born
/// doubly-unbounded and otherwise restores the Taffy fallback — see
/// [`AspectRatioNode::has_been_priced`]).
#[must_use]
pub(super) fn apply_aspect_ratio(
    constraints: BoxConstraints,
    ratio: f32,
) -> Option<bevy::math::Vec2> {
    if !ratio.is_finite() || ratio <= 0.0 {
        return None;
    }
    if !constraints.has_bounded_width() && !constraints.has_bounded_height() {
        return None;
    }
    let (width, height) = if constraints.max_width.is_finite() {
        (constraints.max_width, constraints.max_width / ratio)
    } else {
        (constraints.max_height * ratio, constraints.max_height)
    };
    Some(constraints.constrain_size_and_attempt_to_preserve_aspect_ratio(width, height))
}

/// Returns the `LimitedBox` cap on `axis`, if the marker has one.
const fn cap_of(marker: &LimitedBoxNode, axis: RuntimeAxis) -> Option<f32> {
    match axis {
        RuntimeAxis::Width => marker.max_width,
        RuntimeAxis::Height => marker.max_height,
    }
}

/// Picks the width or height factor for `axis` from a per-axis factor pair.
const fn factor_of(
    width_factor: Option<f32>,
    height_factor: Option<f32>,
    axis: RuntimeAxis,
) -> Option<f32> {
    match axis {
        RuntimeAxis::Width => width_factor,
        RuntimeAxis::Height => height_factor,
    }
}

/// Availability-adjusted incoming maximum for `entity`'s own box on
/// `axis`: the effective parent maximum (reconstructed interval, WP-2,
/// with the measured-content fallback) minus the entity's margins on
/// that axis. Margin percentages resolve against the parent width.
fn available_content(
    effective_max: f32,
    percent_base_width: f32,
    own_margin: &bevy::ui::UiRect,
    axis: RuntimeAxis,
) -> f32 {
    (effective_max - margin_axis_px(own_margin, axis, percent_base_width)).max(0.0)
}

/// Applies the WP-6 post-layout sizing rules to every marker in the
/// world.
///
/// Like [`update_overflow_bars_system`](super::update_overflow_bars_system)
/// and the WP-5 systems, this runs in `UiSystems::PostLayout`
/// (WP-13/A-18). It is registered by
/// [`UiFoundationPlugin`](crate::UiFoundationPlugin) immediately after the
/// fractionally-sized motion step in the same `PostLayout` chain, reads
/// this frame's fresh [`ComputedNode`] sizes, and its writes land in the
/// next layout pass.
///
/// Hosts that skip the plugin should register it by hand in
/// `PostUpdate`/`UiSystems::PostLayout`, after that step.
///
/// - **`LimitedBox`** (`rendering/proxy_box.dart` › `_limitConstraints`):
///   the stored cap is written back as a pixel maximum while the parent
///   chain is indefinite on that axis (including under a scroll
///   ancestor) and neutralised to `auto` while it is definite, so a
///   bounded parent's size wins over the cap.
/// - **`FractionallySizedBox`**: on a definite axis the inner node is
///   sized to `factor * available parent content` *unclamped* — a
///   factor above `1` overflows like Flutter's tight
///   `factor * max` (`rendering/shifted_box.dart`) — and the children
///   are tightened onto that extent.
/// - **`FractionallySizedBox` outer cap**: only the outer box is capped
///   at the available extent while the inner extent overflows it (the
///   cap is recorded on the marker and removed when it stops applying).
///   Only axes whose outer extent is still `auto` are runtime-sized;
///   indefinite axes already shrink-wrap through the inner percentage.
/// - **Align/Center** (`rendering/shifted_box.dart` › `RenderAlign`):
///   - a factored axis becomes `child extent * factor` plus own
///     padding/border, clamped to the definite parent's available
///     content;
///   - an unfactored expand axis fills a definite parent to the interval
///     maximum in pixels (recorded on the marker so a resize refills and
///     a known-unbounded scrolling axis releases back to `auto`:
///     `shrinkWrap = factor != null || max == infinity`, lines 454-456);
///   - a continuous [`Alignment::Custom`] stamps the first child absolute
///     at its [`Alignment::along_offset`] insets (delta-gated);
///   - axes sized explicitly at spawn are never touched.
/// - **`ConstrainedBox`** (`rendering/box.dart` › `enforce`): the full
///   authored interval (tight and loose bounds alike) is enforced
///   into the incoming interval and written in pixels onto the outer
///   root, the inner node, and the child roots on every deviating
///   axis; an indefinite axis keeps the authored finite bounds.
/// - **`SizedBox`** (`tightFor` enforced like `RenderConstrainedBox`):
///   the concrete extent is clamped into the incoming interval onto
///   the box's own min/max, and the children are forced tight onto
///   the enforced extent — an explicit child size loses.
/// - **`AspectRatio`** (`rendering/proxy_box.dart` ›
///   `_applyAspectRatio`):
///   - a box that spawned with both axes `auto` is sized by the ported
///     iteration on the incoming interval while that interval prices it
///     (dropping Taffy's ratio and writing the recorded pixel extents)
///     and its children are tightened onto the resulting size;
///   - when the interval stops pricing it (both axes unbounded) the pass
///     restores the native ratio from the marker and releases its
///     recorded pixel extents back to `auto`;
///   - other boxes keep Taffy's ratio and only tighten the children onto
///     the measured content extent.
///
/// Writes are gated on the current style extent, so settled boxes are
/// left untouched in steady state (an animated fractional box rewrites
/// its inner pixel size each frame after the fractional motion step
/// writes its percentage in the same `PostLayout` chain — two writes,
/// stable computed sizes).
pub fn sync_sizing_boxes_system(
    parents: Query<&ChildOf>,
    limited: Query<(Entity, &LimitedBoxNode)>,
    mut fractionals: Query<(
        Entity,
        &mut FractionalSizedBoxNode,
        Option<&Children>,
        Option<&AnimatedFractionallySizedBoxState>,
    )>,
    mut aligns: Query<(Entity, &mut AlignNode, Option<&Children>)>,
    constrained_inners: Query<(Entity, &ConstrainedBoxNode, Option<&Children>)>,
    sized_boxes: Query<(Entity, &SizedBoxNode, Option<&Children>)>,
    mut aspect_ratios: Query<(Entity, &mut AspectRatioNode, Option<&Children>)>,
    inner_children: Query<&Children>,
    computed: Query<&ComputedNode>,
    mut nodes: Query<&mut Node>,
    flex_containers: Query<&FlexContainerNode>,
    flex_children: Query<&FlexChildKind>,
    pass_throughs: Query<&PassThroughNode>,
    context: ProbeContext,
) {
    sync_limited_box_caps(
        &limited,
        &parents,
        &inner_children,
        &computed,
        &mut nodes,
        &flex_containers,
        &flex_children,
        &pass_throughs,
        &context,
    );
    sync_fractional_boxes(
        &mut fractionals,
        &parents,
        &inner_children,
        &computed,
        &mut nodes,
        &flex_containers,
        &flex_children,
        &pass_throughs,
        &context,
    );
    sync_align_factors(
        &mut aligns,
        &parents,
        &inner_children,
        &computed,
        &mut nodes,
        &flex_containers,
        &flex_children,
        &pass_throughs,
        &context,
    );
    sync_constrained_boxes(
        &constrained_inners,
        &parents,
        &inner_children,
        &computed,
        &mut nodes,
        &flex_containers,
        &flex_children,
        &pass_throughs,
        &context,
    );
    sync_sized_boxes(
        &sized_boxes,
        &parents,
        &inner_children,
        &computed,
        &mut nodes,
        &flex_containers,
        &flex_children,
        &pass_throughs,
        &context,
    );
    sync_aspect_ratio_boxes(
        &mut aspect_ratios,
        &parents,
        &inner_children,
        &computed,
        &mut nodes,
        &flex_containers,
        &flex_children,
        &pass_throughs,
        &context,
    );
}

/// Pass 1 of [`sync_sizing_boxes_system`]: `LimitedBox` caps follow
/// parent definiteness.
fn sync_limited_box_caps(
    limited: &Query<(Entity, &LimitedBoxNode)>,
    parents: &Query<&ChildOf>,
    inner_children: &Query<&Children>,
    computed: &Query<&ComputedNode>,
    nodes: &mut Query<&mut Node>,
    flex_containers: &Query<&FlexContainerNode>,
    flex_children: &Query<&FlexChildKind>,
    pass_throughs: &Query<&PassThroughNode>,
    context: &ProbeContext,
) {
    for (entity, marker) in limited.iter() {
        // One probe per box (one ancestor walk) serves both axes.
        let probe = parent_probe(
            entity,
            parents,
            inner_children,
            computed,
            nodes,
            flex_containers,
            flex_children,
            pass_throughs,
            context.viewport_for(entity),
        );
        for axis in AXES {
            let Some(cap) = cap_of(marker, axis) else {
                continue;
            };
            if !cap.is_finite() || cap < 0.0 {
                continue;
            }
            // Definite = a finite reconstructed maximum (WP-2) or the
            // pre-existing definite chain (the fallback for axes the
            // reconstruction cannot resolve, e.g. viewport units) —
            // exactly `ParentProbe::is_definite`.
            let definite = probe.is_some_and(|probe| probe.is_definite(axis));
            let current = match nodes.get(entity) {
                Ok(node) => axis.max_extent(node),
                Err(_) => continue,
            };
            let target = if definite { Val::Auto } else { Val::Px(cap) };
            if current == target {
                continue;
            }
            // Only the cap this marker owns is rewritten: an extent the
            // host changed to some other value is left alone.
            if !definite && current != Val::Auto {
                continue;
            }
            if definite && !px_matches(current, cap) {
                continue;
            }
            if let Ok(mut node) = nodes.get_mut(entity) {
                set_max_extent(&mut node, axis, target);
            }
        }
    }
}

/// Pass 2 of [`sync_sizing_boxes_system`]: fractional inner sizing on
/// definite axes.
#[allow(
    clippy::too_many_lines,
    reason = "inner sizing, grandchild tightening, and the outer cap share the fractional queries"
)]
fn sync_fractional_boxes(
    fractionals: &mut Query<(
        Entity,
        &mut FractionalSizedBoxNode,
        Option<&Children>,
        Option<&AnimatedFractionallySizedBoxState>,
    )>,
    parents: &Query<&ChildOf>,
    inner_children: &Query<&Children>,
    computed: &Query<&ComputedNode>,
    nodes: &mut Query<&mut Node>,
    flex_containers: &Query<&FlexContainerNode>,
    flex_children: &Query<&FlexChildKind>,
    pass_throughs: &Query<&PassThroughNode>,
    context: &ProbeContext,
) {
    // A factor above `1` keeps its full `factor * available` inner
    // extent (Flutter lets the child overflow the outer box,
    // `rendering/shifted_box.dart`
    // › `size = constraints.constrain(child.size)`); only the outer box
    // is capped at the definite parent extent, recorded on the marker
    // so the cap is removed again when it stops applying.
    for (entity, mut marker, children, animated) in fractionals.iter_mut() {
        let Some(inner) = children.and_then(|children| children.iter().next().copied()) else {
            continue;
        };
        let Some(probe) = parent_probe(
            entity,
            parents,
            inner_children,
            computed,
            nodes,
            flex_containers,
            flex_children,
            pass_throughs,
            context.viewport_for(entity),
        ) else {
            continue;
        };
        let (own_extent, own_margin, own_padding_border) =
            match (nodes.get(entity), computed.get(entity)) {
                (Ok(node), Ok(own_computed)) => (
                    [node.width, node.height],
                    node.margin,
                    [
                        padding_border_extent(own_computed, RuntimeAxis::Width),
                        padding_border_extent(own_computed, RuntimeAxis::Height),
                    ],
                ),
                _ => continue,
            };
        for axis in AXES {
            let index = axis_index(axis);
            let factor = animated.map_or_else(
                || factor_of(marker.width_factor, marker.height_factor, axis),
                |state| match axis {
                    RuntimeAxis::Width => state.width_factor_value(),
                    RuntimeAxis::Height => state.height_factor_value(),
                },
            );
            let Some(factor) = factor else {
                continue;
            };
            // An explicitly sized outer axis keeps the percentage model.
            let recorded_cap = match axis {
                RuntimeAxis::Width => marker.applied_outer_max_width,
                RuntimeAxis::Height => marker.applied_outer_max_height,
            };
            // The available extent is the reconstructed incoming maximum
            // (WP-2) minus own margins, falling back to the measured
            // parent content on a definite chain.
            let definite = probe.is_definite(axis) && probe.effective_max(axis).is_some();
            if own_extent[index] != Val::Auto || !definite {
                // Remove a cap this pass wrote earlier once it no longer
                // applies (indefinite parent or explicit outer size);
                // a host-authored maximum is never touched.
                if let Some(cap) = recorded_cap
                    && let Ok(mut node) = nodes.get_mut(entity)
                    && px_matches(axis.max_extent(&node), cap)
                {
                    set_max_extent(&mut node, axis, Val::Auto);
                }
                if recorded_cap.is_some() {
                    match axis {
                        RuntimeAxis::Width => marker.applied_outer_max_width = None,
                        RuntimeAxis::Height => marker.applied_outer_max_height = None,
                    }
                }
                continue;
            }
            let Some(parent_max) = probe.effective_max(axis) else {
                continue;
            };
            let available =
                available_content(parent_max, probe.percent_base_width(), &own_margin, axis);
            // No clamp to `available`: a factor above `1` overflows the
            // outer box in Flutter (tight `factor * max`), and the outer
            // cap written below keeps the box itself inside the parent.
            let content_target = (factor * available).max(0.0);
            let target = (content_target - own_padding_border[index]).max(0.0);
            let inner_current = match nodes.get(inner) {
                Ok(node) => axis.extent(node),
                Err(_) => continue,
            };
            // Style-based gate (not computed-based): for an animated box
            // the fractionally-sized motion step rewrites the inner
            // percentage earlier in the same `PostLayout` chain (WP-13),
            // so a computed-size match must not skip the pixel write —
            // the percentage of an `auto` outer would not reproduce
            // the target next layout.
            if !px_matches(inner_current, target)
                && let Ok(mut node) = nodes.get_mut(inner)
            {
                set_extent(&mut node, axis, Val::Px(target));
            }
            // Tighten the inner node's children onto the fractional
            // extent (Flutter hands the child tight inner constraints):
            // an explicit child size loses against the fraction.
            if let Ok(grand_children) = inner_children.get(inner) {
                for grand_child in grand_children.iter().copied() {
                    let is_relative = nodes
                        .get(grand_child)
                        .is_ok_and(|node| node.position_type == PositionType::Relative);
                    if is_relative {
                        stamp_tight_gated(&mut *nodes, grand_child, axis, target);
                    }
                }
            }
            // Outer cap: only an inner extent that actually overflows
            // the available space caps the outer box (at the available
            // extent); the recorded value lets the branch above remove
            // exactly this cap later.
            let desired_cap = (content_target > available).then_some(available);
            match (desired_cap, recorded_cap) {
                (Some(cap), _) => {
                    if !recorded_cap.is_some_and(|old| px_matches(Val::Px(old), cap))
                        && let Ok(mut node) = nodes.get_mut(entity)
                    {
                        set_max_extent(&mut node, axis, Val::Px(cap));
                    }
                    match axis {
                        RuntimeAxis::Width => marker.applied_outer_max_width = Some(cap),
                        RuntimeAxis::Height => marker.applied_outer_max_height = Some(cap),
                    }
                }
                (None, Some(cap)) => {
                    if let Ok(mut node) = nodes.get_mut(entity)
                        && px_matches(axis.max_extent(&node), cap)
                    {
                        set_max_extent(&mut node, axis, Val::Auto);
                    }
                    match axis {
                        RuntimeAxis::Width => marker.applied_outer_max_width = None,
                        RuntimeAxis::Height => marker.applied_outer_max_height = None,
                    }
                }
                _ => {}
            }
        }
    }
}

/// Pass 3 of [`sync_sizing_boxes_system`]: Align/Center factors, expand
/// fills, and fractional (`Custom`) positioning (WP-7/C02/C15).
fn sync_align_factors(
    aligns: &mut Query<(Entity, &mut AlignNode, Option<&Children>)>,
    parents: &Query<&ChildOf>,
    inner_children: &Query<&Children>,
    computed: &Query<&ComputedNode>,
    nodes: &mut Query<&mut Node>,
    flex_containers: &Query<&FlexContainerNode>,
    flex_children: &Query<&FlexChildKind>,
    pass_throughs: &Query<&PassThroughNode>,
    context: &ProbeContext,
) {
    for (entity, mut marker, children) in aligns.iter_mut() {
        let factored = marker.width_factor.is_some() || marker.height_factor.is_some();
        // Keep the measured child stable (see `spawn_align_like`): pin
        // any child attached after spawn, change-gated. Only factored
        // axes need the pin (an absolute custom-positioned child is no
        // longer a flex item, and discrete placement keeps flex shrink).
        if factored && let Some(children) = children {
            for child in children {
                if let Ok(mut child_node) = nodes.get_mut(*child)
                    && child_node.flex_shrink != 0.0
                {
                    child_node.flex_shrink = 0.0;
                }
            }
        }
        let Ok(own_computed) = computed.get(entity) else {
            continue;
        };
        let own_margin = match nodes.get(entity) {
            Ok(node) => node.margin,
            Err(_) => continue,
        };
        let child = children.and_then(|children| children.iter().next().copied());
        // Fractional positioning: a continuous alignment stamps the
        // first child absolute at `along_offset` of the own content
        // box (Flutter `alignChild`, `rendering/shifted_box.dart:364-371`).
        // Absolute children do not feed back into an auto-sized parent,
        // so the measured sizes converge instead of oscillating.
        sync_align_custom_position(&mut marker, child, own_computed, computed, nodes);
        let probe = parent_probe(
            entity,
            parents,
            inner_children,
            computed,
            nodes,
            flex_containers,
            flex_children,
            pass_throughs,
            context.viewport_for(entity),
        );
        for axis in AXES {
            if let Some(factor) = factor_of(marker.width_factor, marker.height_factor, axis) {
                let Some(probe) = &probe else {
                    continue;
                };
                let child_extent = child.map_or(0.0, |child| {
                    computed.get(child).map_or(0.0, |child_computed| {
                        let child_margin = nodes.get(child).map_or(0.0, |node| {
                            margin_axis_px(&node.margin, axis, probe.percent_base_width())
                        });
                        logical_size(child_computed, axis) + child_margin
                    })
                });
                let mut target =
                    child_extent.mul_add(factor, padding_border_extent(own_computed, axis));
                if probe.is_definite(axis)
                    && let Some(parent_max) = probe.effective_max(axis)
                {
                    let available = available_content(
                        parent_max,
                        probe.percent_base_width(),
                        &own_margin,
                        axis,
                    );
                    target = target.min(available);
                }
                let target = target.max(0.0);
                let current = match nodes.get(entity) {
                    Ok(node) => axis.extent(node),
                    Err(_) => continue,
                };
                if px_matches(current, target) {
                    continue;
                }
                if let Ok(mut node) = nodes.get_mut(entity) {
                    set_extent(&mut node, axis, Val::Px(target));
                }
                continue;
            }
            let Some(probe) = &probe else {
                continue;
            };
            sync_align_expand_axis(
                entity,
                axis,
                &mut marker,
                probe.effective_max(axis),
                probe.percent_base_width(),
                &own_margin,
                parents,
                nodes,
                flex_containers,
                flex_children,
            );
        }
    }
}

/// Applies or releases fractional (`Alignment::Custom`) absolute positioning
/// on an `Align`/`Center` root's first child.
fn sync_align_custom_position(
    marker: &mut AlignNode,
    child: Option<Entity>,
    own_computed: &ComputedNode,
    computed: &Query<&ComputedNode>,
    nodes: &mut Query<&mut Node>,
) {
    if matches!(marker.alignment, Alignment::Custom { .. }) {
        if let Some(child) = child
            && let Ok(child_computed) = computed.get(child)
        {
            let offset = marker.alignment.along_offset(
                bevy::math::Vec2::new(
                    content_extent(own_computed, RuntimeAxis::Width),
                    content_extent(own_computed, RuntimeAxis::Height),
                ),
                bevy::math::Vec2::new(
                    logical_size(child_computed, RuntimeAxis::Width),
                    logical_size(child_computed, RuntimeAxis::Height),
                ),
            );
            let settled = nodes.get(child).is_ok_and(|node| {
                node.position_type == PositionType::Absolute
                    && matches!(node.left, Val::Px(px) if (px - offset.x).abs() <= RUNTIME_DELTA)
                    && matches!(node.top, Val::Px(px) if (px - offset.y).abs() <= RUNTIME_DELTA)
                    && node.right == Val::Auto
                    && node.bottom == Val::Auto
            });
            if !settled && let Ok(mut child_node) = nodes.get_mut(child) {
                child_node.position_type = PositionType::Absolute;
                child_node.left = Val::Px(offset.x);
                child_node.top = Val::Px(offset.y);
                child_node.right = Val::Auto;
                child_node.bottom = Val::Auto;
            }
            if !marker.custom_position_applied {
                marker.custom_position_applied = true;
            }
        }
    } else if marker.custom_position_applied {
        // Alignment retuned back to a discrete value: hand the
        // first child back to Taffy placement.
        if let Some(child) = child
            && let Ok(mut child_node) = nodes.get_mut(child)
            && child_node.position_type == PositionType::Absolute
            && matches!(child_node.left, Val::Px(_))
        {
            child_node.position_type = PositionType::Relative;
            child_node.left = Val::Auto;
            child_node.right = Val::Auto;
            child_node.top = Val::Auto;
            child_node.bottom = Val::Auto;
        }
        marker.custom_position_applied = false;
    }
}

/// Applies or releases an `Align`/`Center` expand fill along one axis.
fn sync_align_expand_axis(
    entity: Entity,
    axis: RuntimeAxis,
    marker: &mut AlignNode,
    effective_max: Option<f32>,
    percent_base_width: f32,
    own_margin: &bevy::ui::UiRect,
    parents: &Query<&ChildOf>,
    nodes: &mut Query<&mut Node>,
    flex_containers: &Query<&FlexContainerNode>,
    flex_children: &Query<&FlexChildKind>,
) {
    let expand = match axis {
        RuntimeAxis::Width => marker.expand_width,
        RuntimeAxis::Height => marker.expand_height,
    };
    if !expand {
        return;
    }
    let recorded = match axis {
        RuntimeAxis::Width => marker.applied_width,
        RuntimeAxis::Height => marker.applied_height,
    };
    let current = match nodes.get(entity) {
        Ok(node) => axis.extent(node),
        Err(_) => return,
    };
    let runtime_filled = matches!(current, Val::Px(px) if recorded.is_some_and(|filled| (filled - px).abs() <= f32::EPSILON));
    // Only the spawn fill (`auto`/`100%`) and this pass's own
    // recorded pixel fill are runtime-owned; any other extent
    // is an explicit host choice and wins.
    if !(current == Val::Auto || current == Val::Percent(100.0) || runtime_filled) {
        return;
    }
    // WP-25-8/C-L02: a *known*-unbounded axis shrink-wraps
    // (`RenderAlign`'s rule, `rendering/shifted_box.dart:454-456`)
    // instead of filling — a scrolling ancestor, or this root sitting
    // as a non-flex child on a marked flex parent's main axis (through
    // pass-through proxy nodes, WP-24-2; Flutter hands non-flex
    // children an unbounded main axis, `rendering/flex.dart:873`).
    // This releases before the fill below even when the measured
    // fallback supplied a parent-content maximum: on a flex parent's
    // main axis that content size is the container's, not the
    // unbounded interval Flutter hands this child. Inside an
    // `Expanded`/`Flexible` wrapper the predicate stops (the
    // allocation is definite), so tight/loose fills stand.
    if axis_is_known_unbounded(entity, axis, parents, nodes, flex_containers, flex_children) {
        if current != Val::Auto
            && let Ok(mut node) = nodes.get_mut(entity)
        {
            set_extent(&mut node, axis, Val::Auto);
        }
        match axis {
            RuntimeAxis::Width => marker.applied_width = None,
            RuntimeAxis::Height => marker.applied_height = None,
        }
        return;
    }
    match effective_max {
        Some(parent_max) => {
            let target =
                available_content(parent_max, percent_base_width, own_margin, axis).max(0.0);
            if !px_matches(current, target)
                && let Ok(mut node) = nodes.get_mut(entity)
            {
                set_extent(&mut node, axis, Val::Px(target));
            }
            if recorded != Some(target) {
                match axis {
                    RuntimeAxis::Width => marker.applied_width = Some(target),
                    RuntimeAxis::Height => marker.applied_height = Some(target),
                }
            }
        }
        None => {
            // Only a recorded pixel fill releases here (this pass owns
            // the value); a spawn `100%` on a merely *unknown* axis
            // keeps resolving against the parent's final size — the
            // known-unbounded release above already handled the
            // scrolling and flex-parent cases.
            if runtime_filled {
                if let Ok(mut node) = nodes.get_mut(entity) {
                    set_extent(&mut node, axis, Val::Auto);
                }
                match axis {
                    RuntimeAxis::Width => marker.applied_width = None,
                    RuntimeAxis::Height => marker.applied_height = None,
                }
            }
        }
    }
}

/// Pass 4 of [`sync_sizing_boxes_system`]: `ConstrainedBox`
/// full-interval enforce.
fn sync_constrained_boxes(
    constrained_inners: &Query<(Entity, &ConstrainedBoxNode, Option<&Children>)>,
    parents: &Query<&ChildOf>,
    inner_children: &Query<&Children>,
    computed: &Query<&ComputedNode>,
    nodes: &mut Query<&mut Node>,
    flex_containers: &Query<&FlexContainerNode>,
    flex_children: &Query<&FlexChildKind>,
    pass_throughs: &Query<&PassThroughNode>,
    context: &ProbeContext,
) {
    // Every deviating axis writes both enforced bounds
    // (`additional.enforce(incoming)`, `rendering/box.dart:222-229`)
    // onto the outer root, the inner pass-through node, and the child
    // roots — tight and loose bounds alike, clamped at the low end by
    // the grandparent's own pixel minimum and at the high end by the
    // definite incoming maximum (minus the outer root's margins). An
    // indefinite axis keeps the authored finite bounds in pixels (an
    // infinite bound stays a `100%` fill); percentage/viewport bounds
    // below `100%` are skipped per bound (see `write_bound`). The low
    // end deliberately stays the grandparent pixel minimum: a tight
    // interval minimum from a definite ancestor extent describes that
    // ancestor's size (loose for its children in Taffy), not a minimum
    // imposed on the constrained box, so it must not raise the floor.
    // A parent-less box keeps its spawned authored bounds.
    for (inner, marker, children) in constrained_inners.iter() {
        let Ok(outer_parent) = parents.get(inner) else {
            continue;
        };
        let outer = outer_parent.parent();
        let Some(probe) = parent_probe(
            outer,
            parents,
            inner_children,
            computed,
            nodes,
            flex_containers,
            flex_children,
            pass_throughs,
            context.viewport_for(outer),
        ) else {
            continue;
        };
        let outer_margin = match nodes.get(outer) {
            Ok(node) => node.margin,
            Err(_) => continue,
        };
        for axis in AXES {
            let (authored_min, authored_max) = match axis {
                RuntimeAxis::Width => (marker.min_width, marker.max_width),
                RuntimeAxis::Height => (marker.min_height, marker.max_height),
            };
            if authored_min.is_none() && authored_max.is_none() {
                continue;
            }
            let (low, high) = incoming_ends(&probe, &outer_margin, axis);
            let desired_min = enforced_bound(authored_min, true, low, high);
            let desired_max = enforced_bound(authored_max, false, low, high);
            // Fixed targets first (inner pass-through, outer root),
            // then relative child roots — no per-frame allocation.
            for target_entity in [inner, outer] {
                if let Ok(mut node) = nodes.get_mut(target_entity) {
                    write_bound(&mut node, axis, true, desired_min);
                    write_bound(&mut node, axis, false, desired_max);
                }
            }
            if let Some(children) = children {
                // Child roots only on axes the box constrains, and only
                // relative roots (an absolute root keeps its insets).
                for child in children.iter().copied() {
                    if nodes
                        .get(child)
                        .is_ok_and(|node| node.position_type == PositionType::Relative)
                        && let Ok(mut node) = nodes.get_mut(child)
                    {
                        write_bound(&mut node, axis, true, desired_min);
                        write_bound(&mut node, axis, false, desired_max);
                    }
                }
            }
        }
    }
}

/// Pass 5 of [`sync_sizing_boxes_system`]: `SizedBox` tight enforce
/// (`tightFor` enforced into the incoming interval, like
/// `RenderConstrainedBox`).
fn sync_sized_boxes(
    sized_boxes: &Query<(Entity, &SizedBoxNode, Option<&Children>)>,
    parents: &Query<&ChildOf>,
    inner_children: &Query<&Children>,
    computed: &Query<&ComputedNode>,
    nodes: &mut Query<&mut Node>,
    flex_containers: &Query<&FlexContainerNode>,
    flex_children: &Query<&FlexChildKind>,
    pass_throughs: &Query<&PassThroughNode>,
    context: &ProbeContext,
) {
    for (entity, marker, children) in sized_boxes.iter() {
        let probe = parent_probe(
            entity,
            parents,
            inner_children,
            computed,
            nodes,
            flex_containers,
            flex_children,
            pass_throughs,
            context.viewport_for(entity),
        );
        let own_margin = match nodes.get(entity) {
            Ok(node) => node.margin,
            Err(_) => continue,
        };
        let own_padding_border = computed.get(entity).map_or([0.0, 0.0], |own_computed| {
            [
                padding_border_extent(own_computed, RuntimeAxis::Width),
                padding_border_extent(own_computed, RuntimeAxis::Height),
            ]
        });
        for axis in AXES {
            let index = axis_index(axis);
            let extent = match axis {
                RuntimeAxis::Width => marker.width,
                RuntimeAxis::Height => marker.height,
            };
            let Some(extent) = extent else {
                continue;
            };
            // Border-box target in pixels, when the authored extent and
            // the incoming interval price it; `None` falls back to the
            // measured content extent below.
            let mut target_border: Option<f32> = None;
            match extent {
                SizedBoxAxisExtent::Px(px) => {
                    let (low, high) = probe.as_ref().map_or((0.0, f32::INFINITY), |probe| {
                        incoming_ends(probe, &own_margin, axis)
                    });
                    let mut clamped = px.clamp(low, high);
                    if !high.is_finite()
                        && let Ok(own_computed) = computed.get(entity)
                    {
                        // Indefinite incoming interval (flex/grid main
                        // axis, scroll): the measured border box is the
                        // allocation Taffy actually granted — cap the
                        // authored extent at it so a shrunk flex slot
                        // wins, exactly like an enforced interval would.
                        clamped = clamped.min(logical_size(own_computed, axis));
                    }
                    target_border = Some(clamped.max(0.0));
                }
                SizedBoxAxisExtent::Percent(percent) => {
                    if let Some(probe) = &probe
                        && let Some(parent_max) = probe.effective_max(axis)
                    {
                        let (low, high) = incoming_ends(probe, &own_margin, axis);
                        let authored = percent / 100.0 * parent_max;
                        target_border = Some(authored.clamp(low, high).max(0.0));
                    }
                }
                SizedBoxAxisExtent::Other => {}
            }
            let content_target = match target_border {
                Some(border) => {
                    // Stamp the enforced tight interval on the box
                    // itself: a `Px(800)` box in a 400 parent becomes
                    // 400, a larger parent keeps 800 (runtime-owned
                    // min/max, recomputed from the authored extent).
                    if let Ok(mut node) = nodes.get_mut(entity) {
                        write_bound(&mut node, axis, true, Val::Px(border));
                        write_bound(&mut node, axis, false, Val::Px(border));
                    }
                    (border - own_padding_border[index]).max(0.0)
                }
                None => match computed.get(entity) {
                    // Percent axis without a definite incoming maximum,
                    // or a viewport/viewport-relative axis: the box's
                    // measured content extent is the resolved size, and
                    // only the child is tightened onto it.
                    Ok(own_computed) => content_extent(own_computed, axis),
                    Err(_) => continue,
                },
            };
            if let Some(children) = children {
                for child in children.iter().copied() {
                    if nodes
                        .get(child)
                        .is_ok_and(|node| node.position_type == PositionType::Relative)
                    {
                        stamp_tight_gated(&mut *nodes, child, axis, content_target);
                    }
                }
            }
        }
    }
}

/// Pass 6 of [`sync_sizing_boxes_system`]: `AspectRatio`
/// `_applyAspectRatio` sizing plus the tight child.
#[allow(
    clippy::too_many_lines,
    reason = "owned-extent pricing, the unbounded fallback, and child tightening share the queries"
)]
fn sync_aspect_ratio_boxes(
    aspect_ratios: &mut Query<(Entity, &mut AspectRatioNode, Option<&Children>)>,
    parents: &Query<&ChildOf>,
    inner_children: &Query<&Children>,
    computed: &Query<&ComputedNode>,
    nodes: &mut Query<&mut Node>,
    flex_containers: &Query<&FlexContainerNode>,
    flex_children: &Query<&FlexChildKind>,
    pass_throughs: &Query<&PassThroughNode>,
    context: &ProbeContext,
) {
    for (entity, mut marker, children) in aspect_ratios.iter_mut() {
        let probe = parent_probe(
            entity,
            parents,
            inner_children,
            computed,
            nodes,
            flex_containers,
            flex_children,
            pass_throughs,
            context.viewport_for(entity),
        );
        let own_margin = match nodes.get(entity) {
            Ok(node) => node.margin,
            Err(_) => continue,
        };
        let own_padding_border = computed.get(entity).map_or([0.0, 0.0], |own_computed| {
            [
                padding_border_extent(own_computed, RuntimeAxis::Width),
                padding_border_extent(own_computed, RuntimeAxis::Height),
            ]
        });
        // Owned extents: price the size from the incoming interval.
        // Minima stay the parent pixel minima (the definite ancestor
        // *size* is loose for its children in Taffy, see pass 4);
        // maxima are the available definite maxima, infinite when the
        // reconstruction cannot price the axis.
        let mut owned_size: Option<bevy::math::Vec2> = None;
        // Owned box whose interval no longer prices it: the `None`
        // arm below restores the native ratio and releases the
        // recorded pixel extents (see `AspectRatioNode`).
        let mut restore_native = false;
        if marker.owns_extents {
            let (mut min_width, mut max_width) = (0.0_f32, f32::INFINITY);
            let (mut min_height, mut max_height) = (0.0_f32, f32::INFINITY);
            // A tight fit stamped onto this very box (e.g. by a parent
            // `SizedBox`) is a genuine incoming minimum/maximum: pricing
            // it makes the iteration return the tight smallest size.
            if let Ok(node) = nodes.get(entity) {
                if let Val::Px(px) = node.min_width
                    && px.is_finite()
                {
                    min_width = px.max(0.0);
                }
                if let Val::Px(px) = node.min_height
                    && px.is_finite()
                {
                    min_height = px.max(0.0);
                }
                if let Val::Px(px) = node.max_width
                    && px.is_finite()
                {
                    max_width = px.max(0.0);
                }
                if let Val::Px(px) = node.max_height
                    && px.is_finite()
                {
                    max_height = px.max(0.0);
                }
            }
            if let Some(probe) = &probe {
                min_width = min_width.max(probe.fallback_min_px[0]);
                min_height = min_height.max(probe.fallback_min_px[1]);
                if let Some(max) = probe.effective_max(RuntimeAxis::Width) {
                    max_width = max_width.min(available_content(
                        max,
                        probe.percent_base_width(),
                        &own_margin,
                        RuntimeAxis::Width,
                    ));
                }
                if let Some(max) = probe.effective_max(RuntimeAxis::Height) {
                    max_height = max_height.min(available_content(
                        max,
                        probe.percent_base_width(),
                        &own_margin,
                        RuntimeAxis::Height,
                    ));
                }
            }
            min_width = min_width.min(max_width);
            min_height = min_height.min(max_height);
            let constraints = BoxConstraints::new(min_width, max_width, min_height, max_height);
            if let Some(size) = apply_aspect_ratio(constraints, marker.ratio) {
                owned_size = Some(size);
            } else {
                restore_native = true;
                // Both axes unbounded: Flutter throws in
                // `RenderAspectRatio` (`rendering/proxy_box.dart:525-534`).
                // A box born that way still asserts here; a box a
                // definite interval previously priced (and that later
                // became unbounded, e.g. by reparenting) instead falls
                // back to the restored Taffy `aspect_ratio` below and
                // shrink-wraps the content instead of guessing.
                let unbounded =
                    !constraints.has_bounded_width() && !constraints.has_bounded_height();
                debug_assert!(
                    !unbounded || probe.is_none() || marker.has_been_priced,
                    "AspectRatio has unbounded constraints on both axes; \
                     falling back to the content size"
                );
            }
        }
        let content_target: [f32; 2] = if let Some(size) = owned_size {
            if let Ok(mut node) = nodes.get_mut(entity) {
                // The runtime owns the extents now: drop Taffy's
                // hard ratio so a final min/max clamp in Flutter's
                // iteration order is not re-imposed by Taffy.
                if node.aspect_ratio.is_some() {
                    node.aspect_ratio = None;
                }
                if bound_changed(node.width, Val::Px(size.x)) {
                    node.width = Val::Px(size.x);
                }
                if bound_changed(node.height, Val::Px(size.y)) {
                    node.height = Val::Px(size.y);
                }
            }
            // Record the pixel fill this pass owns (and that the
            // interval priced the box) so a later unbounded frame
            // can release exactly these extents and restore the
            // native ratio.
            if !marker.has_been_priced {
                marker.has_been_priced = true;
            }
            if marker.applied_width != Some(size.x) {
                marker.applied_width = Some(size.x);
            }
            if marker.applied_height != Some(size.y) {
                marker.applied_height = Some(size.y);
            }
            [
                (size.x - own_padding_border[0]).max(0.0),
                (size.y - own_padding_border[1]).max(0.0),
            ]
        } else {
            if restore_native {
                // The interval no longer prices this owned box
                // (both axes unbounded, or the ratio was retuned
                // invalid): hand sizing back to Taffy. Restore the
                // native ratio the priced path dropped (an invalid
                // ratio disables the constraint, as at spawn) and
                // release only the pixel extents this pass wrote —
                // a host-chosen extent, and every extent of a
                // never-priced box, stays untouched.
                let applied = [marker.applied_width, marker.applied_height];
                let desired_ratio =
                    (marker.ratio.is_finite() && marker.ratio > 0.0).then_some(marker.ratio);
                if let Ok(mut node) = nodes.get_mut(entity) {
                    if node.aspect_ratio != desired_ratio {
                        node.aspect_ratio = desired_ratio;
                    }
                    for axis in AXES {
                        let index = axis_index(axis);
                        if let Some(px) = applied[index]
                            && px_matches(axis.extent(&node), px)
                        {
                            set_extent(&mut node, axis, Val::Auto);
                        }
                    }
                }
                if marker.applied_width.is_some() {
                    marker.applied_width = None;
                }
                if marker.applied_height.is_some() {
                    marker.applied_height = None;
                }
            }
            match computed.get(entity) {
                // Not runtime-owned, or the unbounded fallback: tighten
                // the child onto the measured content extent (Flutter
                // hands the child `tight(size)` either way).
                Ok(own_computed) => [
                    content_extent(own_computed, RuntimeAxis::Width),
                    content_extent(own_computed, RuntimeAxis::Height),
                ],
                Err(_) => continue,
            }
        };
        if let Some(children) = children {
            for child in children.iter().copied() {
                if !nodes
                    .get(child)
                    .is_ok_and(|node| node.position_type == PositionType::Relative)
                {
                    continue;
                }
                stamp_tight_gated(&mut *nodes, child, RuntimeAxis::Width, content_target[0]);
                stamp_tight_gated(&mut *nodes, child, RuntimeAxis::Height, content_target[1]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{apply_aspect_ratio, enforced_bound};
    use crate::layout::BoxConstraints;
    use bevy::math::Vec2;
    use bevy::ui::Val;

    #[test]
    fn aspect_ratio_picks_the_largest_allowed_width() {
        // Flutter `_applyAspectRatio` (`rendering/proxy_box.dart:546-579`):
        // loose 800x600 at ratio 2 starts at max width -> 800x400.
        let loose = BoxConstraints::loose(800.0, 600.0);
        assert_eq!(
            apply_aspect_ratio(loose, 2.0),
            Some(Vec2::new(800.0, 400.0))
        );
        // Height-capped: ratio 0.5 in 800x600 -> height binds at 600x1200
        // capped back to 300x600.
        assert_eq!(
            apply_aspect_ratio(loose, 0.5),
            Some(Vec2::new(300.0, 600.0))
        );
        // Unbounded width, bounded height: infer from the height.
        let tall = BoxConstraints::new(0.0, f32::INFINITY, 0.0, 600.0);
        assert_eq!(
            apply_aspect_ratio(tall, 2.0),
            Some(Vec2::new(1200.0, 600.0))
        );
    }

    #[test]
    fn aspect_ratio_tight_and_min_conflict_follow_flutters_order() {
        // Tight constraints return the smallest size (`proxy_box.dart:537-539`).
        let tight = BoxConstraints::tight(800.0, 600.0);
        assert_eq!(
            apply_aspect_ratio(tight, 2.0),
            Some(Vec2::new(800.0, 600.0))
        );
        // `minHeight: 500` in an 800x600 loose box: 800x400 raises the
        // height to 500 and width to 1000, then the final clamp breaks
        // the ratio at 800x500 — the observable iteration order.
        let floored = BoxConstraints::new(0.0, 800.0, 500.0, 600.0);
        assert_eq!(
            apply_aspect_ratio(floored, 2.0),
            Some(Vec2::new(800.0, 500.0))
        );
        // Doubly unbounded and invalid ratios price nothing.
        assert_eq!(apply_aspect_ratio(BoxConstraints::default(), 2.0), None);
        assert_eq!(
            apply_aspect_ratio(BoxConstraints::loose(800.0, 600.0), 0.0),
            None
        );
        assert_eq!(
            apply_aspect_ratio(BoxConstraints::loose(800.0, 600.0), f32::NAN),
            None
        );
    }

    #[test]
    fn enforced_bound_clamps_every_bound_into_the_incoming_interval() {
        // `BoxConstraints.enforce` (`rendering/box.dart:222-229`): loose
        // `0..1000` into `0..400` caps the maximum at 400.
        assert_eq!(
            enforced_bound(Some(1000.0), false, 0.0, 400.0),
            Val::Px(400.0)
        );
        // `minHeight: 50` survives a loose definite interval.
        assert_eq!(enforced_bound(Some(50.0), true, 0.0, 600.0), Val::Px(50.0));
        // `minWidth: 200` in a tight 100 incoming interval enforces to 100.
        assert_eq!(
            enforced_bound(Some(200.0), true, 0.0, 100.0),
            Val::Px(100.0)
        );
        assert_eq!(
            enforced_bound(Some(f32::INFINITY), false, 0.0, 100.0),
            Val::Px(100.0)
        );
        // Indefinite incoming interval: authored finite bounds stand,
        // an infinite maximum stays unbounded.
        assert_eq!(
            enforced_bound(Some(50.0), true, 0.0, f32::INFINITY),
            Val::Px(50.0)
        );
        assert_eq!(enforced_bound(None, false, 0.0, f32::INFINITY), Val::Auto);
        // Tight-at-infinity against an indefinite interval stays a fill.
        assert_eq!(
            enforced_bound(Some(f32::INFINITY), true, 0.0, f32::INFINITY),
            Val::Percent(100.0)
        );
    }
}
