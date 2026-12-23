//! Shared incoming-interval pricing and child stamps for the
//! delegate-driven multi-child containers (`Flow` and
//! `CustomMultiChildLayout`, WP-27-2/C-L21).
//!
//! Both widgets follow Flutter's `RenderFlow` /
//! `RenderCustomMultiChildLayoutBox` shape: the delegate fixes the
//! container size from the incoming constraints (`getSize`, then
//! `constraints.constrain`, `rendering/flow.dart:267-270` and
//! `rendering/custom_layout.dart:360-363`) and then decides every
//! child's constraints and placement. Bevy/Taffy exposes neither the
//! incoming constraints nor a mid-layout delegate call, so the
//! post-layout passes reconstruct the incoming interval from the
//! ancestor styles (`runtime_common::parent_probe`, WP-2) exactly
//! like the `FittedBox` and intrinsic passes, deflate it into the
//! content box, and write the delegate's decisions onto the child
//! `Node`s in pixels. The writes land in the next layout pass —
//! the accepted one-pass lag of every runtime system here.

use super::box_constraints::BoxConstraints;
use super::runtime_common::{
    AXES, EXACT_F32_EPSILON, PassThroughNode, RUNTIME_DELTA, RuntimeAxis, axis_index,
    content_extent, margin_axis_px, padding_border_extent, parent_probe,
};
use super::runtime_flex::{FlexChildKind, FlexContainerNode};
use crate::numeric::finite_or;
use bevy::ecs::change_detection::Mut;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::system::Query;
use bevy::math::Vec2;
use bevy::ui::{BoxSizing, ComputedNode, Node, PositionType, Val};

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

/// The priced content-box interval for one delegate-driven root,
/// plus the snapshot values the extent writes need.
pub(super) struct PricedInterval {
    /// Content-box incoming constraints handed to the delegate.
    pub(super) constraints: BoxConstraints,
    /// Own padding plus border per axis (`[width, height]`).
    pub(super) pad_border: [f32; 2],
    /// Measured content-box size per axis.
    pub(super) measured_content: [f32; 2],
    /// The root's current `width`/`height` extents.
    pub(super) extents: [Val; 2],
}

/// Prices the content-box incoming interval for `entity`: pixel
/// minima from its own bounds floored by the parent pixel minimum,
/// pixel maxima cut by the reconstructed definite maximum (WP-2)
/// minus own margins; padding/border deflate the interval for a
/// border-box root (the `FittedBox` pricing shape).
#[allow(
    clippy::too_many_arguments,
    reason = "the pricing shares the runtime query set with the other PostLayout systems"
)]
pub(super) fn price_multi_child_interval(
    entity: Entity,
    parents: &Query<&ChildOf>,
    children: &Query<&Children>,
    computed: &Query<&ComputedNode>,
    nodes: &Query<&mut Node>,
    flex_containers: &Query<&FlexContainerNode>,
    flex_children: &Query<&FlexChildKind>,
    pass_throughs: &Query<&PassThroughNode>,
    viewport: Vec2,
) -> Option<PricedInterval> {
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
    );
    let (margin, extents, min_bounds, max_bounds, content_box) = nodes
        .get(entity)
        .map(|node| {
            (
                node.margin,
                [node.width, node.height],
                [node.min_width, node.min_height],
                [node.max_width, node.max_height],
                node.box_sizing == BoxSizing::ContentBox,
            )
        })
        .ok()?;
    let own_computed = computed.get(entity).ok()?;
    let pad_border = [0usize, 1].map(|index| padding_border_extent(own_computed, AXES[index]));
    let measured_content = [
        content_extent(own_computed, RuntimeAxis::Width),
        content_extent(own_computed, RuntimeAxis::Height),
    ];
    let mut low = [0.0_f32; 2];
    let mut high = [f32::INFINITY; 2];
    for axis in AXES {
        let index = axis_index(axis);
        let mut axis_low = px_bound(min_bounds[index]).unwrap_or(0.0);
        if let Some(probe) = &probe {
            axis_low = axis_low.max(probe.fallback_min_px[index]);
        }
        let mut axis_high = px_bound(max_bounds[index]).unwrap_or(f32::INFINITY);
        if let Some(probe) = &probe
            && let Some(max) = probe.effective_max(axis)
        {
            let available =
                (max - margin_axis_px(&margin, axis, probe.percent_base_width())).max(0.0);
            axis_high = axis_high.min(available);
        }
        low[index] = axis_low.min(axis_high);
        high[index] = axis_high;
    }
    if content_box {
        return Some(PricedInterval {
            constraints: BoxConstraints::new(low[0], high[0], low[1], high[1]),
            pad_border,
            measured_content,
            extents,
        });
    }
    let deflate = |value: f32, pad: f32| {
        if value.is_finite() {
            (value - pad).max(0.0)
        } else {
            f32::INFINITY
        }
    };
    let content_low = [
        deflate(low[0], pad_border[0]),
        deflate(low[1], pad_border[1]),
    ];
    let content_high = [
        deflate(high[0], pad_border[0]).max(content_low[0]),
        deflate(high[1], pad_border[1]).max(content_low[1]),
    ];
    Some(PricedInterval {
        constraints: BoxConstraints::new(
            content_low[0],
            content_high[0],
            content_low[1],
            content_high[1],
        ),
        pad_border,
        measured_content,
        extents,
    })
}

/// Resolves the delegate-driven root size: `constraints.constrain(
/// delegateSize)` per axis (Flutter's `_getSize`,
/// `rendering/flow.dart:269`), written in border-box pixels on axes
/// the runtime owns (`auto`, a `100%` spawn fill, or the recorded
/// pixel fill). A host-chosen extent on an axis always wins and the
/// measured content size is authoritative there. A non-finite
/// constrained size (the default `biggest` under an unbounded axis)
/// writes nothing and releases a stale recorded fill back to
/// `auto`. Returns the own content-box size the delegate context
/// works in.
pub(super) fn resolve_own_size(
    entity: Entity,
    nodes: &mut Query<&mut Node>,
    priced: &PricedInterval,
    delegate_size: Vec2,
    applied: &mut [Option<f32>; 2],
) -> Vec2 {
    let target = priced
        .constraints
        .constrain_size(delegate_size.x, delegate_size.y);
    let mut own = [0.0_f32; 2];
    for axis in AXES {
        let index = axis_index(axis);
        let recorded = applied[index];
        let current = priced.extents[index];
        let host_extent = current != Val::Auto
            && current != Val::Percent(100.0)
            && !px_matches_recorded(current, recorded);
        let target_axis = [target.x, target.y][index];
        if host_extent {
            own[index] = priced.measured_content[index];
            applied[index] = None;
            continue;
        }
        if !target_axis.is_finite() {
            own[index] = priced.measured_content[index];
            if px_matches_recorded(current, recorded)
                && let Ok(mut node) = nodes.get_mut(entity)
            {
                match axis {
                    RuntimeAxis::Width => node.width = Val::Auto,
                    RuntimeAxis::Height => node.height = Val::Auto,
                }
                applied[index] = None;
            }
            continue;
        }
        own[index] = target_axis;
        let border_target = target_axis + priced.pad_border[index];
        let settled =
            px_bound(current).is_some_and(|px| (px - border_target).abs() <= RUNTIME_DELTA);
        if !settled && let Ok(mut node) = nodes.get_mut(entity) {
            match axis {
                RuntimeAxis::Width => node.width = Val::Px(border_target),
                RuntimeAxis::Height => node.height = Val::Px(border_target),
            }
        }
        applied[index] = Some(border_target);
    }
    Vec2::new(own[0], own[1])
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

/// Writes one bound when it actually changes.
fn write_bound(
    node: &mut Mut<'_, Node>,
    set: impl FnOnce(&mut Node, Val),
    current: Val,
    desired: Val,
) {
    if bound_changed(current, desired) {
        set(node, desired);
    }
}

/// Stamps the delegate's child [`BoxConstraints`] onto a child root
/// in pixels: finite minima write `Px`, finite maxima write `Px`,
/// an infinite maximum clears the bound to `auto`. The delegate
/// owns these bounds (the `layoutChild` / `getConstraintsForChild`
/// decision), so a host pixel/percent stamp on the child root is
/// superseded on the next pass.
pub(super) fn stamp_child_constraints(
    nodes: &mut Query<&mut Node>,
    child: Entity,
    constraints: BoxConstraints,
) {
    let constraints = constraints.normalize();
    let Ok(mut node) = nodes.get_mut(child) else {
        return;
    };
    let min_width = Val::Px(finite_or(constraints.min_width, 0.0).max(0.0));
    let max_width = if constraints.max_width.is_finite() {
        Val::Px(constraints.max_width.max(0.0))
    } else {
        Val::Auto
    };
    let min_height = Val::Px(finite_or(constraints.min_height, 0.0).max(0.0));
    let max_height = if constraints.max_height.is_finite() {
        Val::Px(constraints.max_height.max(0.0))
    } else {
        Val::Auto
    };
    let (current_min_width, current_max_width, current_min_height, current_max_height) = (
        node.min_width,
        node.max_width,
        node.min_height,
        node.max_height,
    );
    write_bound(
        &mut node,
        |node, value| node.min_width = value,
        current_min_width,
        min_width,
    );
    write_bound(
        &mut node,
        |node, value| node.max_width = value,
        current_max_width,
        max_width,
    );
    write_bound(
        &mut node,
        |node, value| node.min_height = value,
        current_min_height,
        min_height,
    );
    write_bound(
        &mut node,
        |node, value| node.max_height = value,
        current_max_height,
        max_height,
    );
}

/// Stamps a delegate `positionChild` offset onto a child root:
/// `left`/`top` in pixels (non-finite components read as `0.0`),
/// trailing insets cleared so the offset alone places the child.
/// The child is absolutized here (the one choke point both delegate
/// passes stamp through): a child appended after spawn arrives
/// relative, and Taffy would flow-place it so its flex slot adds on
/// top of the delegate offset — mirroring the spawn path, which
/// absolutizes builder children at the origin.
pub(super) fn stamp_child_position(nodes: &mut Query<&mut Node>, child: Entity, offset: Vec2) {
    let Ok(mut node) = nodes.get_mut(child) else {
        return;
    };
    if node.position_type != PositionType::Absolute {
        node.position_type = PositionType::Absolute;
    }
    let left = Val::Px(finite_or(offset.x, 0.0));
    let top = Val::Px(finite_or(offset.y, 0.0));
    let (current_left, current_top, current_right, current_bottom) =
        (node.left, node.top, node.right, node.bottom);
    write_bound(
        &mut node,
        |node, value| node.left = value,
        current_left,
        left,
    );
    write_bound(&mut node, |node, value| node.top = value, current_top, top);
    write_bound(
        &mut node,
        |node, value| node.right = value,
        current_right,
        Val::Auto,
    );
    write_bound(
        &mut node,
        |node, value| node.bottom = value,
        current_bottom,
        Val::Auto,
    );
}
