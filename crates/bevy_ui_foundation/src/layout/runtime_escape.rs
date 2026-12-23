//! Post-layout pass for the overflow escape hatches (WP-21-2: C-03, C-04,
//! C-05).
//!
//! Flutter's escape boxes separate the size a box reports to its parent
//! from the constraints its child is laid out with, and they know the
//! incoming [`BoxConstraints`] while laying out:
//!
//! - `RenderConstrainedOverflowBox` (`OverflowBox`) builds the child's
//!   constraints as `authored ?? incoming` per bound
//!   (`rendering/shifted_box.dart:708-714`, `_getInnerConstraints`); with
//!   `OverflowBoxFit.deferToChild` it sizes itself to
//!   `constraints.constrain(child.size)` (`:760`).
//! - `RenderSizedOverflowBox` sizes itself to
//!   `constraints.constrain(requestedSize)` and lays its child out under
//!   the *full incoming* constraints (`:1113-1116`).
//! - `RenderConstraintsTransformBox` — the render object behind both
//!   `ConstraintsTransformBox` and `UnconstrainedBox` — sizes itself to
//!   `constraints.constrain(child.size)` and lays its child out under
//!   `constraintsTransform(constraints)` (`:929-937`;
//!   `UnconstrainedBox` only picks the transform from `constrainedAxis`,
//!   `widgets/basic.dart:3218-3233`).
//!
//! Bevy/Taffy exposes no incoming-constraint probe, so
//! [`sync_escape_boxes_system`] reconstructs the incoming interval from
//! the ancestor styles (`runtime_interval`, via
//! `runtime_common::parent_probe`, WP-2) in `UiSystems::PostLayout`,
//! prices a content-box [`BoxConstraints`] for the box root, writes the
//! per-widget inner interval onto the inner node in pixels, and clamps
//! the outer extent where Flutter's `constrain` prescribes it. The
//! writes land in the next layout pass — the accepted one-pass lag of
//! every runtime system (there is no solver hook, unlike Flutter's
//! `performLayout`).
//!
//! Pricing mirrors the other sizing passes (`runtime_sizing`,
//! `runtime_wrap`): the high end is the effective incoming maximum
//! (reconstructed interval, measured-parent fallback on a definite
//! chain) minus own margins; the low end is a *loose* interval minimum
//! (a tight point interval describes a definite ancestor box that is
//! loose for its children in Taffy and must not raise the floor), the
//! direct parent's pixel minimum, and the root's own pixel `min_*`
//! stamps (a tight `SizedBox`/`ConstrainedBox` parent stamps those in
//! the sizing pass that runs earlier in the same `PostLayout` chain).
//! Own padding/border deflate the interval into the content box the
//! inner node receives.
//!
//! Deliberate boundaries, shared with the other runtime passes:
//!
//! - A root without a parent, or with a parent whose interval cannot be
//!   priced at all, keeps its spawn-time bounds: for `OverflowBox` that
//!   is the authored bounds with unset sides `auto`, for
//!   `SizedOverflowBox`/`UnconstrainedBox` the unbounded inner node.
//! - Flex/grid allocation arrives through the probe's measured
//!   allocation overlay (WP-21-1/C-02); axes neither reconstruction
//!   nor allocation price keep the measured-parent fallback on a
//!   definite chain only.
//! - An explicit pixel child keeps its pixels against a smaller inner
//!   maximum (its root is pinned with `flex_shrink: 0` at spawn, the
//!   pre-existing escape-hatch behaviour): the *outer* box is still
//!   clamped to the incoming interval, but a `Px(200)` child in a
//!   `0..100` inner box paints 200 px wide instead of being resized to
//!   100 px the way a Flutter render child would be constrained. Text
//!   and other measured children do wrap/shrink to the inner bounds.
//! - Outer clamps for `DeferToChild`/`UnconstrainedBox`/
//!   `ConstraintsTransformBox` only rewrite an extent when the
//!   measured child size itself sits *outside* the priced interval
//!   (and release the recorded pixel clamp back to `auto` once the
//!   child is back inside), so a Taffy stretch/flex allocation inside
//!   the interval is never overridden. `SizedOverflowBox` instead
//!   recomputes `constrain(requested)` every frame it owns the
//!   extent, like the `SizedBox` enforce pass.

use super::box_constraints::BoxConstraints;
use super::escape::OverflowBoxFit;
use super::runtime_common::{
    EXACT_F32_EPSILON, PassThroughNode, ProbeContext, RUNTIME_DELTA, RuntimeAxis, axis_index,
    logical_size, margin_axis_px, min_extent_of, padding_border_extent, parent_probe, set_extent,
    set_max_extent, set_min_extent,
};
use super::runtime_flex::{FlexChildKind, FlexContainerNode};
use super::wrap::Axis;
use crate::numeric::finite_or;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::system::Query;
use bevy::math::Vec2;
use bevy::ui::{ComputedNode, Node, Val};
use std::sync::Arc;

/// A constraints transform for a
/// [`ConstraintsTransformBox`](super::ConstraintsTransformBox).
///
/// It receives the reconstructed incoming [`BoxConstraints`] and
/// returns the constraints the child (inner node) is laid out under,
/// mirroring Flutter's `BoxConstraintsTransform`
/// (`rendering/shifted_box.dart` › `RenderConstraintsTransformBox`).
pub type BoxConstraintsTransformFn =
    Arc<dyn Fn(BoxConstraints) -> BoxConstraints + Send + Sync + 'static>;

/// Live authored bounds for an [`OverflowBox`](super::OverflowBox) root
/// (WP-21-2/C-03).
///
/// Spawned with the widget's authored pixel bounds (`None` = unset,
/// inherit the incoming bound at runtime, `rendering/shifted_box.dart`
/// › `_getInnerConstraints`) and consumed by
/// [`sync_escape_boxes_system`]. The fields are public so hosts can
/// retune the bounds at runtime; `applied_width`/`applied_height`
/// record the pixel extents the pass last wrote for a
/// [`OverflowBoxFit::DeferToChild`] outer clamp (how the pass tells its
/// own clamp from a host-chosen extent).
#[derive(Debug, Clone, Copy, PartialEq, Component)]
pub struct OverflowBoxNode {
    /// Authored minimum width given to the child (`None` = inherit).
    pub min_width: Option<f32>,
    /// Authored maximum width given to the child (`None` = inherit).
    pub max_width: Option<f32>,
    /// Authored minimum height given to the child (`None` = inherit).
    pub min_height: Option<f32>,
    /// Authored maximum height given to the child (`None` = inherit).
    pub max_height: Option<f32>,
    /// Outer sizing policy (`Max` leaves the spawn fill alone,
    /// `DeferToChild` clamps the outer extent per frame).
    pub fit: OverflowBoxFit,
    /// Outer width in logical pixels last written by the pass.
    pub applied_width: Option<f32>,
    /// Outer height in logical pixels last written by the pass.
    pub applied_height: Option<f32>,
}

/// Live requested size for a [`SizedOverflowBox`](super::SizedOverflowBox)
/// root (WP-21-2/C-04).
///
/// Captured at spawn from the root's pixel extents (`None` on an axis
/// whose extent was not a finite pixel value — that axis then keeps
/// whatever extent the host chose) and consumed by
/// [`sync_escape_boxes_system`] to write
/// `constrain(requested)` (`rendering/shifted_box.dart:1113-1116`) onto
/// the root while the pass owns the extent. `applied_*` records the
/// pixel extent last written, distinguishing the pass's own clamp from
/// a host retune.
#[derive(Debug, Clone, Copy, PartialEq, Component)]
pub struct SizedOverflowBoxNode {
    /// Requested width in logical pixels, if concrete at spawn.
    pub requested_width: Option<f32>,
    /// Requested height in logical pixels, if concrete at spawn.
    pub requested_height: Option<f32>,
    /// Outer width in logical pixels last written by the pass.
    pub applied_width: Option<f32>,
    /// Outer height in logical pixels last written by the pass.
    pub applied_height: Option<f32>,
}

/// Live axis state for an [`UnconstrainedBox`](super::UnconstrainedBox)
/// root (WP-21-2/C-05).
///
/// `constrained_axis` is the axis whose incoming interval the child
/// retains (`Some(Axis::Horizontal)` keeps the width interval and
/// frees the height, and vice versa — Flutter's `_axisToTransform`,
/// `widgets/basic.dart:3218-3233`); `None` frees both axes.
/// `applied_*` records the pixel extents the pass last wrote for the
/// outer `constrain(child)` clamp.
#[derive(Debug, Clone, Copy, PartialEq, Component)]
pub struct UnconstrainedBoxNode {
    /// Axis retaining the incoming constraints, if any.
    pub constrained_axis: Option<Axis>,
    /// Outer width in logical pixels last written by the pass.
    pub applied_width: Option<f32>,
    /// Outer height in logical pixels last written by the pass.
    pub applied_height: Option<f32>,
}

/// Live transform state for a
/// [`ConstraintsTransformBox`](super::ConstraintsTransformBox) root
/// (WP-21-2/C-05).
///
/// Consumed by [`sync_escape_boxes_system`]: the transform is applied
/// to the priced incoming constraints and the result written onto the
/// inner node in pixels; `applied_*` records the pixel extents last
/// written for the outer `constrain(child)` clamp. Hosts may replace
/// `transform` at runtime (like Flutter's `constraintsTransform`
/// setter); the next pass then prices the child under the new transform.
#[derive(Component, Clone)]
pub struct ConstraintsTransformBoxNode {
    /// Transform from incoming to child constraints.
    pub transform: BoxConstraintsTransformFn,
    /// Outer width in logical pixels last written by the pass.
    pub applied_width: Option<f32>,
    /// Outer height in logical pixels last written by the pass.
    pub applied_height: Option<f32>,
}

impl PartialEq for ConstraintsTransformBoxNode {
    /// Transforms are equal if they are the same allocation.
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.transform, &other.transform)
            && self.applied_width == other.applied_width
            && self.applied_height == other.applied_height
    }
}

impl std::fmt::Debug for ConstraintsTransformBoxNode {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ConstraintsTransformBoxNode")
            .field("transform", &"<fn>")
            .field("applied_width", &self.applied_width)
            .field("applied_height", &self.applied_height)
            .finish()
    }
}

/// The finite, non-negative pixel value of a bound, if it is one.
const fn px_bound(value: Val) -> Option<f32> {
    match value {
        Val::Px(px) if px.is_finite() => Some(px.max(0.0)),
        _ => None,
    }
}

/// Whether `current` is the pixel value `recorded` (within epsilon).
fn px_matches_recorded(current: Val, recorded: Option<f32>) -> bool {
    matches!(
        (current, recorded),
        (Val::Px(px), Some(fill)) if (px - fill).abs() <= EXACT_F32_EPSILON
    )
}

/// Clamps a finite point into `[low, high]` (either bound may be
/// infinite on the high side).
fn clamp_point(value: f32, low: f32, high: f32) -> f32 {
    if value < low {
        low
    } else if value > high {
        high
    } else {
        value
    }
}

/// Normalizes one interval pair Flutter-style (`normalize` in
/// `rendering/box.dart`: a maximum below the minimum rises to it).
const fn normalize_pair(min: f32, max: f32) -> (f32, f32) {
    if min > max { (min, min) } else { (min, max) }
}

/// The intrinsic [`BoxConstraints`] ends of `constraints` on `axis`,
/// normalized first (a hand-built literal may hold raw ends).
const fn axis_ends(constraints: BoxConstraints, axis: RuntimeAxis) -> (f32, f32) {
    let normalized = constraints.normalize();
    match axis {
        RuntimeAxis::Width => (normalized.min_width, normalized.max_width),
        RuntimeAxis::Height => (normalized.min_height, normalized.max_height),
    }
}

/// Sanitizes one priced bound end for a pixel write: finite values
/// clamp to `>= 0.0`, anything else collapses to `0.0` for a minimum
/// (maxima are handled by the caller mapping infinity to `auto`).
const fn finite_bound(value: f32) -> f32 {
    finite_or(value, 0.0).max(0.0)
}

/// Whether `value` is a percentage/viewport/font bound the escape pass
/// must not rewrite in pixels (same guard as the sizing passes'
/// `write_bound`): Taffy resolves those against the parent or window.
const fn is_unresolved_bound(value: Val) -> bool {
    match value {
        Val::Percent(percent) => (percent - 100.0).abs() > EXACT_F32_EPSILON,
        Val::Vw(_) | Val::Vh(_) | Val::VMin(_) | Val::VMax(_) | Val::Em(_) | Val::Rem(_) => true,
        _ => false,
    }
}

/// Whether writing `desired` over `current` changes the node (pixel
/// values compare within [`RUNTIME_DELTA`], everything else exactly).
fn bound_changed(current: Val, desired: Val) -> bool {
    match (current, desired) {
        (Val::Px(current_px), Val::Px(desired_px)) => {
            (current_px - desired_px).abs() > RUNTIME_DELTA
        }
        _ => current != desired,
    }
}

/// Writes one inner-node bound in pixels, gated like the other passes:
/// an unresolved percentage/viewport bound already on the node (a host
/// stamp) is left alone, and a settled value is never rewritten.
fn write_inner_bound(
    nodes: &mut Query<&mut Node>,
    inner: Entity,
    axis: RuntimeAxis,
    is_min: bool,
    desired: Val,
) {
    let Ok(mut node) = nodes.get_mut(inner) else {
        return;
    };
    let current = if is_min {
        min_extent_of(&node, axis)
    } else {
        axis.max_extent(&node)
    };
    if is_unresolved_bound(current) || !bound_changed(current, desired) {
        return;
    }
    if is_min {
        set_min_extent(&mut node, axis, desired);
    } else {
        set_max_extent(&mut node, axis, desired);
    }
}

/// Writes the inner interval `[min, max]` on `axis` in pixels (a
/// non-finite maximum clears the bound to `auto`, the unbounded side).
fn write_inner_interval(
    nodes: &mut Query<&mut Node>,
    inner: Entity,
    axis: RuntimeAxis,
    min: f32,
    max: f32,
) {
    let (min, max) = normalize_pair(finite_bound(min), max);
    write_inner_bound(nodes, inner, axis, true, Val::Px(min));
    let desired_max = if max.is_finite() {
        Val::Px(max.max(0.0))
    } else {
        Val::Auto
    };
    write_inner_bound(nodes, inner, axis, false, desired_max);
}

/// The priced incoming interval for one escape-box root: border-box
/// ends `[low, high]` per axis, the deflated content-box
/// [`BoxConstraints`] the inner node receives, own padding/border per
/// axis, and whether each axis carries definite pricing (a finite
/// maximum or a positive minimum) at all.
struct Priced {
    content: BoxConstraints,
    low_border: [f32; 2],
    high_border: [f32; 2],
    pad_border: [f32; 2],
    definite: [bool; 2],
}

/// Prices the incoming interval for `entity` (see the module docs for
/// the low/high rules). Returns `None` for a parent-less root, whose
/// spawn bounds then stay authoritative.
fn price_incoming(
    entity: Entity,
    parents: &Query<&ChildOf>,
    children: &Query<&Children>,
    computed: &Query<&ComputedNode>,
    nodes: &Query<&mut Node>,
    flex_containers: &Query<&FlexContainerNode>,
    flex_children: &Query<&FlexChildKind>,
    pass_throughs: &Query<&PassThroughNode>,
    viewport: Vec2,
) -> Option<Priced> {
    let probe = parent_probe(
        entity,
        parents,
        children,
        computed,
        nodes,
        flex_containers,
        flex_children,
        pass_throughs,
        viewport,
    )?;
    let (margin, min_bounds, max_bounds) = nodes
        .get(entity)
        .map(|node| {
            (
                node.margin,
                [node.min_width, node.min_height],
                [node.max_width, node.max_height],
            )
        })
        .ok()?;
    let pad_border = [0usize, 1].map(|index| {
        computed
            .get(entity)
            .map_or(0.0, |own| padding_border_extent(own, AXES_LEN[index]))
    });
    let mut low_border = [0.0_f32; 2];
    let mut high_border = [f32::INFINITY; 2];
    let mut content_low = [0.0_f32; 2];
    let mut content_high = [f32::INFINITY; 2];
    let mut definite = [false; 2];
    for axis in [RuntimeAxis::Width, RuntimeAxis::Height] {
        let index = axis_index(axis);
        // A loose interval minimum prescribes a floor; a tight point
        // interval (definite ancestor, loose for children) does not —
        // the same rule `sync_wrap_runtime_system` prices with.
        let interval = probe.interval(axis);
        let loose_min = interval
            .min
            .filter(|min| interval.max.is_none_or(|max| *min < max));
        let mut low = loose_min
            .unwrap_or(0.0)
            .max(probe.fallback_min_px[index])
            .max(px_bound(min_bounds[index]).unwrap_or(0.0));
        let mut high = px_bound(max_bounds[index]).unwrap_or(f32::INFINITY);
        if let Some(max) = probe.effective_max(axis) {
            let available =
                (max - margin_axis_px(&margin, axis, probe.percent_base_width())).max(0.0);
            high = high.min(available);
        }
        if high.is_finite() {
            low = low.min(high);
        }
        low_border[index] = finite_bound(low);
        high_border[index] = high;
        content_low[index] = (low_border[index] - pad_border[index]).max(0.0);
        content_high[index] = if high.is_finite() {
            (high - pad_border[index]).max(content_low[index])
        } else {
            f32::INFINITY
        };
        definite[index] = high.is_finite() || low_border[index] > 0.0;
    }
    Some(Priced {
        content: BoxConstraints::new(
            finite_bound(content_low[0]),
            content_high[0],
            finite_bound(content_low[1]),
            content_high[1],
        ),
        low_border,
        high_border,
        pad_border,
        definite,
    })
}

/// Both axes in `[width, height]` order (local mirror of the runtime
/// passes' shared iteration order, indexed by [`axis_index`]).
const AXES_LEN: [RuntimeAxis; 2] = [RuntimeAxis::Width, RuntimeAxis::Height];

/// The inner node of an escape-box root: the first child spawned by
/// the widget (`None` before the spawn flush or on a hand-built root).
fn inner_of(children: Option<&Children>) -> Option<Entity> {
    children.and_then(|children| children.iter().next().copied())
}

/// Clamps the outer extent on `axis` to the priced interval when the
/// measured inner size (plus own padding/border) sits outside it —
/// Flutter's `size = constraints.constrain(child.size)`
/// (`DeferToChild`, `UnconstrainedBox`, `ConstraintsTransformBox`).
///
/// Only runtime-owned extents are rewritten: `auto`, or the pixel
/// extent recorded in `applied`. When the child itself is back inside
/// the interval a recorded clamp is released to `auto` so the box
/// follows its child again instead of staying pinned at a stale size;
/// an indefinite axis releases a recorded clamp the same way (the
/// wrap pass's release rule). A Taffy stretch/flex allocation inside
/// the interval is left alone (the child-within-interval case never
/// writes a non-recorded extent). A host-chosen extent always wins.
fn constrain_outer_axis(
    nodes: &mut Query<&mut Node>,
    root: Entity,
    axis: RuntimeAxis,
    priced: &Priced,
    inner_measured_border: f32,
    applied: &mut Option<f32>,
) {
    let index = axis_index(axis);
    let low = priced.low_border[index];
    let high = priced.high_border[index];
    let current = axis.extent(match nodes.get(root) {
        Ok(node) => node,
        Err(_) => return,
    });
    let runtime_owned = current == Val::Auto || px_matches_recorded(current, *applied);
    if !runtime_owned {
        *applied = None;
        return;
    }
    if !priced.definite[index] {
        if px_matches_recorded(current, *applied)
            && let Ok(mut node) = nodes.get_mut(root)
        {
            set_extent(&mut node, axis, Val::Auto);
            *applied = None;
        }
        return;
    }
    let desired = inner_measured_border + priced.pad_border[index];
    let desired_within = desired >= low - RUNTIME_DELTA && desired <= high + RUNTIME_DELTA;
    if desired_within {
        if px_matches_recorded(current, *applied)
            && let Ok(mut node) = nodes.get_mut(root)
        {
            // The child itself is back inside the interval; the
            // recorded pixel clamp would only pin its stale size.
            // (Releasing on the *root* being inside would oscillate:
            // the recorded clamp is inside by construction, while the
            // child still overflows past it.)
            set_extent(&mut node, axis, Val::Auto);
            *applied = None;
        }
        return;
    }
    let target = clamp_point(finite_bound(desired), low, high);
    if bound_changed(current, Val::Px(target))
        && let Ok(mut node) = nodes.get_mut(root)
    {
        set_extent(&mut node, axis, Val::Px(target));
        *applied = Some(target);
    }
}

/// Measured border-box size of `entity` on `axis`, if it was laid out.
fn measured_border(
    computed: &Query<&ComputedNode>,
    entity: Entity,
    axis: RuntimeAxis,
) -> Option<f32> {
    computed.get(entity).ok().map(|own| logical_size(own, axis))
}

/// Applies the WP-21-2 escape-box pricing to every marker in the
/// world.
///
/// Registered by [`UiFoundationPlugin`](crate::UiFoundationPlugin) in
/// `UiSystems::PostLayout`, immediately after
/// [`sync_sizing_boxes_system`](super::sync_sizing_boxes_system) so a
/// tight parent's pixel stamps on these roots are already visible when
/// the incoming interval is priced. Hosts that skip the plugin should
/// register it by hand in `PostUpdate`/`UiSystems::PostLayout` after
/// the sizing pass.
///
/// Per widget, with the priced incoming content interval `C`:
///
/// - **`OverflowBox`**: the inner node receives `authored ?? C` per
///   bound (`rendering/shifted_box.dart:708-714`); a
///   [`OverflowBoxFit::DeferToChild`] outer extent is clamped to
///   `C.constrain(child)` when it sits outside `C` (`:760`), while
///   `Max` keeps its spawn-time `100%` fill.
/// - **`SizedOverflowBox`**: the inner node receives the full `C`
///   (`:1113-1116`); the outer pixel extent is rewritten to
///   `constrain(requested)` per priced axis whenever the pass owns it.
/// - **`UnconstrainedBox`** / **`ConstraintsTransformBox`**: the inner
///   node receives the transformed interval (axis-preserved for
///   `UnconstrainedBox`, the marker's closure for
///   `ConstraintsTransformBox`, `widgets/basic.dart:3218-3233`); the
///   outer extent is clamped like `DeferToChild` (`:929-937`).
pub fn sync_escape_boxes_system(
    mut overflows: Query<(Entity, &mut OverflowBoxNode, Option<&Children>)>,
    mut sized: Query<(Entity, &mut SizedOverflowBoxNode, Option<&Children>)>,
    mut unconstrained: Query<(Entity, &mut UnconstrainedBoxNode, Option<&Children>)>,
    mut transformed: Query<(Entity, &mut ConstraintsTransformBoxNode, Option<&Children>)>,
    parents: Query<&ChildOf>,
    computed: Query<&ComputedNode>,
    mut nodes: Query<&mut Node>,
    flex_containers: Query<&FlexContainerNode>,
    flex_children: Query<&FlexChildKind>,
    pass_throughs: Query<&PassThroughNode>,
    all_children: Query<&Children>,
    context: ProbeContext,
) {
    sync_overflow_boxes(
        &mut overflows,
        &parents,
        &all_children,
        &computed,
        &mut nodes,
        &flex_containers,
        &flex_children,
        &pass_throughs,
        &context,
    );
    sync_sized_overflow_boxes(
        &mut sized,
        &parents,
        &all_children,
        &computed,
        &mut nodes,
        &flex_containers,
        &flex_children,
        &pass_throughs,
        &context,
    );
    sync_unconstrained_boxes(
        &mut unconstrained,
        &parents,
        &all_children,
        &computed,
        &mut nodes,
        &flex_containers,
        &flex_children,
        &pass_throughs,
        &context,
    );
    sync_transformed_boxes(
        &mut transformed,
        &parents,
        &all_children,
        &computed,
        &mut nodes,
        &flex_containers,
        &flex_children,
        &pass_throughs,
        &context,
    );
}

/// `OverflowBox` pass: authored-or-inherited inner bounds, plus the
/// `DeferToChild` outer clamp.
fn sync_overflow_boxes(
    overflows: &mut Query<(Entity, &mut OverflowBoxNode, Option<&Children>)>,
    parents: &Query<&ChildOf>,
    all_children: &Query<&Children>,
    computed: &Query<&ComputedNode>,
    nodes: &mut Query<&mut Node>,
    flex_containers: &Query<&FlexContainerNode>,
    flex_children: &Query<&FlexChildKind>,
    pass_throughs: &Query<&PassThroughNode>,
    context: &ProbeContext,
) {
    for (root, mut marker, children) in overflows.iter_mut() {
        let Some(priced) = price_incoming(
            root,
            parents,
            all_children,
            computed,
            nodes,
            flex_containers,
            flex_children,
            pass_throughs,
            context.viewport_for(root),
        ) else {
            continue;
        };
        let Some(inner) = inner_of(children) else {
            continue;
        };
        for axis in AXES_LEN {
            let (authored_min, authored_max) = match axis {
                RuntimeAxis::Width => (marker.min_width, marker.max_width),
                RuntimeAxis::Height => (marker.min_height, marker.max_height),
            };
            let (incoming_min, incoming_max) = axis_ends(priced.content, axis);
            let desired_min = authored_min.unwrap_or(incoming_min);
            let desired_max = authored_max.unwrap_or(incoming_max);
            write_inner_interval(nodes, inner, axis, desired_min, desired_max);
        }
        if marker.fit == OverflowBoxFit::DeferToChild {
            let mut applied = [marker.applied_width, marker.applied_height];
            clamp_outer_to_inner(nodes, computed, root, inner, &priced, &mut applied);
            marker.applied_width = applied[0];
            marker.applied_height = applied[1];
        }
    }
}

/// `SizedOverflowBox` pass: full incoming interval inside,
/// `constrain(requested)` outside.
fn sync_sized_overflow_boxes(
    sized: &mut Query<(Entity, &mut SizedOverflowBoxNode, Option<&Children>)>,
    parents: &Query<&ChildOf>,
    all_children: &Query<&Children>,
    computed: &Query<&ComputedNode>,
    nodes: &mut Query<&mut Node>,
    flex_containers: &Query<&FlexContainerNode>,
    flex_children: &Query<&FlexChildKind>,
    pass_throughs: &Query<&PassThroughNode>,
    context: &ProbeContext,
) {
    for (root, mut marker, children) in sized.iter_mut() {
        let Some(priced) = price_incoming(
            root,
            parents,
            all_children,
            computed,
            nodes,
            flex_containers,
            flex_children,
            pass_throughs,
            context.viewport_for(root),
        ) else {
            continue;
        };
        let Some(inner) = inner_of(children) else {
            continue;
        };
        for axis in AXES_LEN {
            let index = axis_index(axis);
            let (incoming_min, incoming_max) = axis_ends(priced.content, axis);
            write_inner_interval(nodes, inner, axis, incoming_min, incoming_max);
            let requested = match axis {
                RuntimeAxis::Width => marker.requested_width,
                RuntimeAxis::Height => marker.requested_height,
            };
            let Some(requested) = requested else {
                continue;
            };
            let applied = match axis {
                RuntimeAxis::Width => &mut marker.applied_width,
                RuntimeAxis::Height => &mut marker.applied_height,
            };
            clamp_requested_axis(nodes, root, &priced, index, requested, applied);
        }
    }
}

/// `UnconstrainedBox` pass: the retained axis keeps the incoming
/// interval, the other axis is freed (`0..∞`), and the outer extent
/// is clamped to the incoming interval.
fn sync_unconstrained_boxes(
    unconstrained: &mut Query<(Entity, &mut UnconstrainedBoxNode, Option<&Children>)>,
    parents: &Query<&ChildOf>,
    all_children: &Query<&Children>,
    computed: &Query<&ComputedNode>,
    nodes: &mut Query<&mut Node>,
    flex_containers: &Query<&FlexContainerNode>,
    flex_children: &Query<&FlexChildKind>,
    pass_throughs: &Query<&PassThroughNode>,
    context: &ProbeContext,
) {
    for (root, mut marker, children) in unconstrained.iter_mut() {
        let Some(priced) = price_incoming(
            root,
            parents,
            all_children,
            computed,
            nodes,
            flex_containers,
            flex_children,
            pass_throughs,
            context.viewport_for(root),
        ) else {
            continue;
        };
        let Some(inner) = inner_of(children) else {
            continue;
        };
        for axis in AXES_LEN {
            let retained = matches!(
                (axis, marker.constrained_axis),
                (RuntimeAxis::Width, Some(Axis::Horizontal))
                    | (RuntimeAxis::Height, Some(Axis::Vertical))
            );
            if retained {
                let (incoming_min, incoming_max) = axis_ends(priced.content, axis);
                write_inner_interval(nodes, inner, axis, incoming_min, incoming_max);
            } else {
                write_inner_interval(nodes, inner, axis, 0.0, f32::INFINITY);
            }
        }
        let mut applied = [marker.applied_width, marker.applied_height];
        clamp_outer_to_inner(nodes, computed, root, inner, &priced, &mut applied);
        marker.applied_width = applied[0];
        marker.applied_height = applied[1];
    }
}

/// `ConstraintsTransformBox` pass: the marker closure transforms the
/// priced incoming interval for the inner node; the outer extent is
/// clamped like `UnconstrainedBox`.
fn sync_transformed_boxes(
    transformed: &mut Query<(Entity, &mut ConstraintsTransformBoxNode, Option<&Children>)>,
    parents: &Query<&ChildOf>,
    all_children: &Query<&Children>,
    computed: &Query<&ComputedNode>,
    nodes: &mut Query<&mut Node>,
    flex_containers: &Query<&FlexContainerNode>,
    flex_children: &Query<&FlexChildKind>,
    pass_throughs: &Query<&PassThroughNode>,
    context: &ProbeContext,
) {
    for (root, mut marker, children) in transformed.iter_mut() {
        let Some(priced) = price_incoming(
            root,
            parents,
            all_children,
            computed,
            nodes,
            flex_containers,
            flex_children,
            pass_throughs,
            context.viewport_for(root),
        ) else {
            continue;
        };
        let Some(inner) = inner_of(children) else {
            continue;
        };
        let child_constraints = (marker.transform)(priced.content).normalize();
        for axis in AXES_LEN {
            let (child_min, child_max) = axis_ends(child_constraints, axis);
            write_inner_interval(nodes, inner, axis, child_min, child_max);
        }
        let mut applied = [marker.applied_width, marker.applied_height];
        clamp_outer_to_inner(nodes, computed, root, inner, &priced, &mut applied);
        marker.applied_width = applied[0];
        marker.applied_height = applied[1];
    }
}

/// Runs [`constrain_outer_axis`] on both axes from the measured inner
/// border size (skipped per axis when either node was not laid out).
/// `applied[axis_index(axis)]` carries each marker's recorded outer
/// clamp; callers pass one array instead of two disjoint field borrows
/// through their Bevy `Mut` marker (which the borrow checker rejects).
fn clamp_outer_to_inner(
    nodes: &mut Query<&mut Node>,
    computed: &Query<&ComputedNode>,
    root: Entity,
    inner: Entity,
    priced: &Priced,
    applied: &mut [Option<f32>; 2],
) {
    for axis in AXES_LEN {
        let Some(inner_measured) = measured_border(computed, inner, axis) else {
            continue;
        };
        constrain_outer_axis(
            nodes,
            root,
            axis,
            priced,
            inner_measured,
            &mut applied[axis_index(axis)],
        );
    }
}

/// Rewrites a `SizedOverflowBox` outer axis to
/// `constrain(requested)` while the pass owns the extent (the spawn
/// pixel extent or its own recorded clamp); a host retune wins and
/// clears the record.
fn clamp_requested_axis(
    nodes: &mut Query<&mut Node>,
    root: Entity,
    priced: &Priced,
    index: usize,
    requested: f32,
    applied: &mut Option<f32>,
) {
    let axis = AXES_LEN[index];
    let current = axis.extent(match nodes.get(root) {
        Ok(node) => node,
        Err(_) => return,
    });
    let owned =
        px_matches_recorded(current, Some(requested)) || px_matches_recorded(current, *applied);
    if !owned {
        *applied = None;
        return;
    }
    let target = clamp_point(
        finite_bound(requested),
        priced.low_border[index],
        priced.high_border[index],
    );
    if bound_changed(current, Val::Px(target))
        && let Ok(mut node) = nodes.get_mut(root)
    {
        set_extent(&mut node, axis, Val::Px(target));
        *applied = Some(target);
    }
}

#[cfg(test)]
mod tests {
    use super::{inner_of, normalize_pair, px_bound};
    use bevy::ecs::hierarchy::Children;
    use bevy::ui::Val;

    #[test]
    fn px_bound_and_normalize_pair_match_flutters_clamps() {
        // Flutter `BoxConstraints.normalize` (`rendering/box.dart`):
        // a maximum below the minimum rises to the minimum.
        assert_eq!(normalize_pair(100.0, 90.0), (100.0, 100.0));
        assert_eq!(normalize_pair(10.0, f32::INFINITY), (10.0, f32::INFINITY));
        assert_eq!(px_bound(Val::Px(12.5)), Some(12.5));
        assert_eq!(px_bound(Val::Px(-1.0)), Some(0.0));
        assert_eq!(px_bound(Val::Percent(50.0)), None);
        assert_eq!(px_bound(Val::Auto), None);
    }

    #[test]
    fn first_child_is_the_inner_node() {
        // `Children` derefs to a slice of entities; the escape widgets
        // spawn their inner node first.
        let mut world = bevy::ecs::world::World::new();
        let root = world.spawn_empty().id();
        let inner = world.spawn_empty().id();
        let other = world.spawn_empty().id();
        world.entity_mut(root).add_child(inner);
        world.entity_mut(root).add_child(other);
        let children = world.get::<Children>(root);
        assert_eq!(inner_of(children), Some(inner));
        assert_eq!(inner_of(None), None);
    }
}
