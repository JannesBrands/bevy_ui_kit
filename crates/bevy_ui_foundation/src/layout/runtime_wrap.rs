//! Post-layout constraint pass for `Wrap` (WP-11/C30, WP-22-4/F-07).
//!
//! Flutter's `RenderWrap` finishes layout with
//! `constraints.constrain(...)` on its computed size
//! (`rendering/wrap.dart:687-690`): a wrap whose natural size exceeds
//! the incoming maximum is capped by it, and a tight incoming minimum
//! raises it. The constraint is re-derived from the incoming
//! `BoxConstraints` on every layout, so a wrap that shrinks or whose
//! parent grows follows immediately.
//!
//! Bevy/Taffy exposes no incoming-constraint probe, so
//! [`sync_wrap_runtime_system`] reconstructs the interval from the
//! ancestor styles (WP-2, `runtime_interval`) in
//! `UiSystems::PostLayout`. WP-22-4 changed *how* the reconstructed
//! interval is applied, deliberately choosing the bound-stamp
//! variant over the original pixel-extent clamp:
//!
//! - **Stamps, not extents.** The pass never writes the wrap's
//!   `width`/`height`. It stamps the interval ends onto the native
//!   `min_*`/`max_*` bounds (`max_width = high`, and
//!   `min_width = low` when a genuine minimum prescription exists)
//!   and lets Taffy enforce them inside the next layout pass. The
//!   wrap root keeps its `auto` extents and shrink-wraps to its runs
//!   between the stamps, exactly as Flutter re-derives
//!   `constrain(natural)` per layout.
//! - **Why not release a recorded pixel extent?** The WP-11 pass
//!   wrote `Px(clamped)` when the measured size sat outside the
//!   interval and only released it on indefinite axes. Once clamped,
//!   `measured == Px(fill)` sits inside the interval by construction
//!   forever, so content shrink and parent grow never re-derived
//!   (F-07). Releasing whenever the *root's* measurement is inside
//!   the interval would oscillate instead: releasing returns the
//!   overflowing content size, which re-clamps next frame (the same
//!   self-measurement trap the escape pass documents for its outer
//!   clamp in `runtime_escape`). A stamp is a pure function of the
//!   interval alone — never of the measured size — so it cannot
//!   oscillate, and content or parent changes re-derive through
//!   Taffy's own layout. This matches the neighbouring passes, which
//!   stamp native bounds for the same reason (the sizing pass's
//!   recorded `applied_outer_max_*` caps, the escape pass's inner
//!   bound stamps, the flex pass's loose-child `max_*`).
//!
//! Stamp ownership mirrors those passes: a bound is only written
//! when it is still `auto` or still holds the exact pixel value this
//! pass last stamped (recorded in [`WrapNode`]); any other bound is
//! a host (or earlier-pass) choice and wins, dropping the record.
//! An explicit non-`auto` extent on the wrap root likewise releases
//! any recorded stamps. A stamp with no current prescription (an
//! indefinite axis, a scrolling ancestor, a removed minimum) is
//! cleared back to `auto` — again only when this pass still owns it.
//! Until the first stamp lands the write keeps the accepted
//! one-pass lag of the other runtime systems; afterwards Taffy
//! enforces the bounds inside layout itself. The pricing is
//! unchanged from WP-11 (see the system docs), including the
//! measured-parent fallback for axes the reconstruction cannot
//! price (`runtime_common::parent_probe`).
//!
//! On an indefinite axis with no minimum prescription nothing is
//! stamped: Flutter hands cross-axis children an unbounded maximum
//! there, which Taffy's `auto` already approximates; a percentage
//! cross-axis child therefore still resolves against the wrap's
//! content size instead of erroring, the documented Bevy divergence
//! (WP-11/C30).

use super::runtime_common::{
    AXES, EXACT_F32_EPSILON, PassThroughNode, ProbeContext, RuntimeAxis, extent_changed,
    margin_axis_px, min_extent_of, parent_probe, set_max_extent, set_min_extent,
};
use super::runtime_flex::{FlexChildKind, FlexContainerNode};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::system::Query;
use bevy::ui::{ComputedNode, Node, Val};

/// Live wrap state for a [`Wrap`](super::Wrap) root.
///
/// Always inserted at spawn; consumed by
/// [`sync_wrap_runtime_system`]. The `applied_*` fields record the
/// pixel bound this system last stamped per bound, so a later frame
/// can tell its own stamp from a host bound: a bound still holding
/// the recorded value is runtime-owned (re-stamped when the interval
/// moves, cleared to `auto` when no prescription remains), any other
/// bound is a host choice that always wins. The wrap's
/// `width`/`height` extents are never recorded because the pass never
/// writes them (WP-22-4/F-07). Hosts should not insert or edit the
/// record by hand.
#[derive(Debug, Clone, Copy, PartialEq, Component, Default)]
pub struct WrapNode {
    /// Runtime-stamped minimum width in logical pixels, if written.
    pub applied_min_width: Option<f32>,
    /// Runtime-stamped maximum width in logical pixels, if written.
    pub applied_max_width: Option<f32>,
    /// Runtime-stamped minimum height in logical pixels, if written.
    pub applied_min_height: Option<f32>,
    /// Runtime-stamped maximum height in logical pixels, if written.
    pub applied_max_height: Option<f32>,
}

impl WrapNode {
    /// The recorded stamp on one bound, if any.
    #[must_use]
    const fn stamp_of(self, axis: RuntimeAxis, is_min: bool) -> Option<f32> {
        match (axis, is_min) {
            (RuntimeAxis::Width, true) => self.applied_min_width,
            (RuntimeAxis::Width, false) => self.applied_max_width,
            (RuntimeAxis::Height, true) => self.applied_min_height,
            (RuntimeAxis::Height, false) => self.applied_max_height,
        }
    }

    /// Returns this record with one bound's stamp replaced by `value`.
    const fn with_stamp(mut self, axis: RuntimeAxis, is_min: bool, value: Option<f32>) -> Self {
        match (axis, is_min) {
            (RuntimeAxis::Width, true) => self.applied_min_width = value,
            (RuntimeAxis::Width, false) => self.applied_max_width = value,
            (RuntimeAxis::Height, true) => self.applied_min_height = value,
            (RuntimeAxis::Height, false) => self.applied_max_height = value,
        }
        self
    }
}

/// Whether `current` is the pixel value `recorded` (within the exact
/// comparison epsilon every runtime pass shares).
fn px_matches(current: Val, recorded: Option<f32>) -> bool {
    matches!(
        (current, recorded),
        (Val::Px(px), Some(fill)) if (fill - px).abs() <= EXACT_F32_EPSILON
    )
}

/// The current bound [`Val`] of `node` on one side of `axis`.
const fn current_bound(node: &Node, axis: RuntimeAxis, is_min: bool) -> Val {
    if is_min {
        min_extent_of(node, axis)
    } else {
        axis.max_extent(node)
    }
}

/// Writes one bound of `node` on `axis`.
const fn write_bound(node: &mut Node, axis: RuntimeAxis, is_min: bool, value: Val) {
    if is_min {
        set_min_extent(node, axis, value);
    } else {
        set_max_extent(node, axis, value);
    }
}

/// Re-derives one bound stamp from the priced interval end `desired`
/// (`None` = no prescription on this bound, clear a recorded stamp).
///
/// Only a bound this pass still owns is rewritten: `auto`, or the
/// exact pixel value recorded in `marker`. Any other value (a host
/// pixel/percentage/viewport bound, or an earlier pass's stamp) wins
/// and drops the record, so the pass stops tracking it until the
/// host returns the bound to `auto`. A settled owned pixel bound is
/// left untouched (and keeps its recorded value) so steady-state
/// frames stay write-free.
fn sync_bound_stamp(
    marker: &mut WrapNode,
    nodes: &mut Query<&mut Node>,
    entity: Entity,
    axis: RuntimeAxis,
    is_min: bool,
    desired: Option<f32>,
) {
    let recorded = marker.stamp_of(axis, is_min);
    let current = match nodes.get(entity) {
        Ok(node) => current_bound(node, axis, is_min),
        Err(_) => return,
    };
    let Some(desired_px) = desired else {
        if px_matches(current, recorded)
            && let Ok(mut node) = nodes.get_mut(entity)
        {
            write_bound(&mut node, axis, is_min, Val::Auto);
            *marker = marker.with_stamp(axis, is_min, None);
        } else if !px_matches(current, recorded) {
            // A host bound replaced the stamp (or none was written):
            // stop tracking it without touching the value.
            *marker = marker.with_stamp(axis, is_min, None);
        }
        return;
    };
    match current {
        Val::Auto => {
            if let Ok(mut node) = nodes.get_mut(entity) {
                write_bound(&mut node, axis, is_min, Val::Px(desired_px));
                *marker = marker.with_stamp(axis, is_min, Some(desired_px));
            }
        }
        Val::Px(current_px) if px_matches(current, recorded) => {
            if extent_changed(current_px, desired_px)
                && let Ok(mut node) = nodes.get_mut(entity)
            {
                write_bound(&mut node, axis, is_min, Val::Px(desired_px));
                *marker = marker.with_stamp(axis, is_min, Some(desired_px));
            }
        }
        // Host-owned bound (any other pixel value, or an unresolved
        // percentage/viewport/font bound): leave it and drop the record.
        _ => *marker = marker.with_stamp(axis, is_min, None),
    }
}

/// Stamps every [`Wrap`](super::Wrap) root's native bounds from its
/// reconstructed incoming interval (see the module docs); registered
/// by `UiFoundationPlugin` in `UiSystems::PostLayout`.
///
/// Per axis the bound pair is the interval's effective maximum (WP-2
/// reconstruction, falling back to the measured parent content on a
/// definite chain) and a *loose* interval minimum: a tight point
/// interval (`min == max`, a definite ancestor box that is loose for
/// its children in Taffy) never raises the wrap — only a genuine
/// minimum prescription (a loose interval floored by an ancestor
/// `min_*`) does, mirroring `constraints.constrain`
/// (`rendering/wrap.dart:687-690`). The wrap's own margins come off
/// both bounds, since the interval describes the space its margin
/// box may occupy. Stamps are re-derived from the interval every
/// frame and written whether or not the current content fits: a
/// maximum stamp is an upper bound only, so a fitting wrap keeps
/// shrink-wrapping, while content shrink, content growth, and parent
/// resizes all take effect through Taffy on the next layout
/// (WP-22-4/F-07). An axis whose extent the host sized explicitly
/// (not `auto`) is never stamped; any stamps recorded while it was
/// `auto` are released.
pub fn sync_wrap_runtime_system(
    mut wraps: Query<(Entity, &mut WrapNode)>,
    parents: Query<&ChildOf>,
    computed: Query<&ComputedNode>,
    mut nodes: Query<&mut Node>,
    flex_containers: Query<&FlexContainerNode>,
    flex_children: Query<&FlexChildKind>,
    pass_throughs: Query<&PassThroughNode>,
    all_children: Query<&Children>,
    context: ProbeContext,
) {
    for (entity, mut marker) in wraps.iter_mut() {
        let Some(probe) = parent_probe(
            entity,
            &parents,
            &all_children,
            &computed,
            &nodes,
            &flex_containers,
            &flex_children,
            &pass_throughs,
            context.viewport_for(entity),
        ) else {
            continue;
        };
        for axis in AXES {
            let Ok(node_snapshot) = nodes.get(entity) else {
                continue;
            };
            let (extent, margin) = (axis.extent(node_snapshot), node_snapshot.margin);
            if extent != Val::Auto {
                // An explicitly sized root owns its bounds: release
                // any stamps recorded while the axis was `auto`.
                sync_bound_stamp(&mut marker, &mut nodes, entity, axis, true, None);
                sync_bound_stamp(&mut marker, &mut nodes, entity, axis, false, None);
                continue;
            }
            let interval = probe.interval(axis);
            // A loose minimum prescribes a floor; a tight point
            // interval (definite ancestor, loose for children) does
            // not — see the system docs.
            let loose_min = interval
                .min
                .filter(|min| interval.max.is_none_or(|max| *min < max));
            let margin_px = margin_axis_px(&margin, axis, probe.percent_base_width());
            let low = loose_min
                .map(|min| (min - margin_px).max(0.0))
                .filter(|value| *value > 0.0);
            let high = probe
                .effective_max(axis)
                .map(|max| (max - margin_px).max(low.unwrap_or(0.0)));
            sync_bound_stamp(&mut marker, &mut nodes, entity, axis, true, low);
            sync_bound_stamp(&mut marker, &mut nodes, entity, axis, false, high);
        }
    }
}
