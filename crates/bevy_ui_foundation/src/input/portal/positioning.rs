//! Portal positioning: Bevy popover delegation, the foundation fallback,
//! and popover re-attach after a conversion (WP-12/FOK-10).

use super::{
    OverlayFlipToFit, OverlayMenuPlacement, OverlayOpenPosition, OverlayPortal,
    OverlayRootViewport, PortalCacheEntry,
};
use crate::BevyPopoverRegistered;
use crate::core::{logical_rect, logical_rect_with_scale};
use crate::input::overlay_anchor::{
    AnchorAlign, AnchorSide, OverlayAnchorPlacement, ancestor_root_rect, anchored_menu_position,
    anchored_position, anchored_position_flipped, anchored_position_in_viewport,
};
use crate::numeric::positive_or;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::Has;
use bevy::ecs::system::{Commands, Local, Query, Res};
use bevy::math::{Rect, Vec2};
use bevy::ui::{ComputedNode, Node, PositionType, UiGlobalTransform, UiTransform, Val, Val2};
use bevy::ui_widgets::popover::{Popover, PopoverAlign, PopoverPlacement, PopoverSide};
use std::collections::{HashMap, HashSet};

/// Maps a foundation placement onto Bevy's [`PopoverPlacement`], or returns
/// `None` when the placement has a component Bevy cannot express (a non-zero
/// or non-finite cross-axis offset, or a non-finite main-axis gap).
fn bevy_popover_placement(placement: OverlayAnchorPlacement) -> Option<PopoverPlacement> {
    let cross_axis_offset = placement.cross_axis_offset();
    let gap = placement.main_axis_gap();
    if !cross_axis_offset.is_finite() || cross_axis_offset != 0.0 || !gap.is_finite() {
        return None;
    }
    Some(PopoverPlacement {
        side: match placement.side {
            AnchorSide::Below => PopoverSide::Bottom,
            AnchorSide::Above => PopoverSide::Top,
            AnchorSide::Left => PopoverSide::Left,
            AnchorSide::Right => PopoverSide::Right,
        },
        align: match placement.align {
            AnchorAlign::Start => PopoverAlign::Start,
            AnchorAlign::Center => PopoverAlign::Center,
            AnchorAlign::End => PopoverAlign::End,
        },
        gap,
    })
}

/// Returns the Bevy placement to spawn with when the portal shape is
/// delegable (see the module docs), or `None` for foundation positioning:
/// the portal must be anchored, placed under its anchor, free of an explicit
/// open position and of a flip-to-fit or menu-placement marker, and
/// expressible as a [`PopoverPlacement`].
pub(super) fn delegated_popover_placement(
    anchor: Option<Entity>,
    placement: Option<OverlayAnchorPlacement>,
    open_position: Option<Vec2>,
    parent: Option<Entity>,
    flip_to_fit: Option<OverlayFlipToFit>,
    menu_placement: Option<OverlayMenuPlacement>,
) -> Option<PopoverPlacement> {
    let (anchor, placement) = (anchor?, placement?);
    if open_position.is_some()
        || flip_to_fit.is_some()
        || menu_placement.is_some()
        || parent != Some(anchor)
    {
        return None;
    }
    bevy_popover_placement(placement)
}

/// Whether `popover` currently delegates this portal to Bevy's placement:
/// a non-empty placement list present, the portal parented to its anchor,
/// and no explicit open position overriding the placement.
fn is_delegated_popover(
    portal: &OverlayPortal,
    popover: Option<&Popover>,
    parent: Option<Entity>,
    has_open_position: bool,
) -> bool {
    popover.is_some_and(|popover| !popover.positions.is_empty())
        && !has_open_position
        && portal.anchor.is_some()
        && portal.anchor == parent
}

/// Whether a delegated (child-of-anchor) portal placement would overhang
/// the root viewport.
///
/// It compares the unclamped [`anchored_position`] against the foundation
/// oracle it would be clamped/flipped to.
///
/// Returns `None` while the overhang is undecidable (missing anchor,
/// placement, parent, or viewport rect, or a zero-sized rect from the first
/// layout frame), so callers never convert or re-attach on undecidable
/// evidence.
///
/// A flip-to-fit portal reports `Some(true)` as soon as the flipped oracle
/// differs from the unclamped placement.
#[allow(
    clippy::too_many_arguments,
    reason = "positioning inputs are read straight from the system queries; grouping them into a struct would only hide the fingerprint fields"
)]
fn delegated_portal_overhangs(
    anchor: Option<Entity>,
    placement: Option<OverlayAnchorPlacement>,
    parent: Option<Entity>,
    flip_to_fit: Option<&OverlayFlipToFit>,
    menu_placement: Option<&OverlayMenuPlacement>,
    portal_size: Vec2,
    scale: f32,
    nodes: &Query<(&ComputedNode, &UiGlobalTransform)>,
    // The already-resolved root rect (the caller's fingerprint value),
    // so the overhang check does not walk to the root a second time.
    viewport: Option<Rect>,
) -> Option<bool> {
    let (anchor, placement) = (anchor?, placement?);
    let _parent = parent?;
    let (anchor_computed, anchor_transform) = nodes.get(anchor).ok()?;
    let viewport = viewport?;
    let anchor_rect = logical_rect_with_scale(anchor_computed, anchor_transform, scale);
    let anchor_size = anchor_rect.size();
    if portal_size.x <= 0.0
        || portal_size.y <= 0.0
        || anchor_size.x <= 0.0
        || anchor_size.y <= 0.0
        || viewport.width() <= 0.0
        || viewport.height() <= 0.0
    {
        return None;
    }
    let oracle = menu_placement.map_or_else(
        || {
            flip_to_fit.map_or_else(
                || anchored_position_in_viewport(anchor_rect, portal_size, placement, viewport),
                |flip| {
                    anchored_position_flipped(
                        anchor_rect,
                        portal_size,
                        placement,
                        viewport,
                        flip.margin,
                    )
                },
            )
        },
        |menu| {
            anchored_menu_position(
                anchor_rect,
                portal_size,
                viewport,
                menu.overlay_padding,
                menu.attachment_offset,
            )
        },
    );
    Some(anchored_position(anchor_rect, portal_size, placement) != oracle)
}

/// Every input [`position_overlay_portals_system`] reads, captured as
/// values so an unchanged frame can skip the recomputation and the
/// `Node` writes.
///
/// The fields are exactly the quantities the positioning math consumes:
/// the anchor entity and placement, the flip-to-fit marker, the explicit
/// open position, the portal's own laid-out size and scale factor, the
/// parent rect, the root (viewport) rect, and the anchor rect.
///
/// The last three are already resolved through `ComputedNode` +
/// `UiGlobalTransform`, so anchor motion (layout, `UiTransform`/`Transform`
/// animation, window resize) surfaces here on the next frame after the
/// layout pass.
///
/// `carries_popover`, its position count, and the Bevy-popover registration
/// flag cover the delegation/conversion branch: a viewport resize changes
/// the root rect, so delegated portals are re-evaluated for overhang
/// instead of staying skipped, and a conversion frame can never hit the
/// cache because removing the `Popover` flips `carries_popover` on the next
/// frame.
///
/// The portal `UiTransform` is deliberately not a fingerprint field: this
/// system only resets it while converting a delegated portal (or handing
/// one back on re-attach), and those one-shot transitions are fenced by
/// the `carries_popover` flip above. Delegated-interior portals leave the
/// transform to Bevy's placement.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct PortalFingerprint {
    anchor: Option<Entity>,
    anchor_placement: Option<OverlayAnchorPlacement>,
    flip_to_fit: Option<OverlayFlipToFit>,
    menu_placement: Option<OverlayMenuPlacement>,
    root_viewport: bool,
    explicit_position: Option<Vec2>,
    parent: Option<Entity>,
    parent_rect: Option<Rect>,
    root_rect: Option<Rect>,
    anchor_rect: Option<Rect>,
    portal_size: Vec2,
    scale: f32,
    carries_popover: bool,
    popover_positions: usize,
    popover_active: bool,
}

/// What the positioning pass did for a portal under its fingerprint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum PortalOutcome {
    /// Bevy popover placement owns the portal this frame; nothing written.
    DelegatedSkip,
    /// Anchor placement is missing or unresolvable; nothing written.
    NoWrite,
    /// Absolute `left`/`top` written to the portal node. A cache hit also
    /// requires the node to still carry these values, so an external write
    /// to the node re-triggers positioning instead of being skipped over.
    Wrote { left: Val, top: Val },
}

/// Positions anchored [`OverlayPortal`]s next to their anchor entity.
///
/// Portals spawned under their anchor whose placement delegates to Bevy
/// (see the module docs) are positioned by Bevy's popover placement system
/// and skipped here.
///
/// The exception is a placement that would overhang the root rect: Bevy
/// never shifts a portal back inside the viewport, so those portals are
/// converted to foundation positioning (their `Popover` is removed and the
/// `UiTransform` Bevy wrote is reset) and clamped through
/// [`anchored_position_in_viewport`], matching Flutter's toolbar layout
/// delegate.
///
/// The conversion is not permanent (WP-12/FOK-10): once the placement fits
/// the root rect again, the `Popover` is re-attached and Bevy owns the
/// portal again (see the re-attach branch below).
///
/// Portals carrying [`OverlayFlipToFit`] instead flip to the opposite
/// anchor side through [`anchored_position_flipped`] when the requested
/// side does not fit (mirroring Flutter's `positionDependentBox`), and a
/// marker inserted at runtime converts a delegated portal to that
/// foundation path the same way an overhang does. When Bevy's
/// `PopoverPlugin` is not registered through
/// [`crate::UiFoundationPlugin`] (no [`BevyPopoverRegistered`] resource),
/// every portal keeps foundation positioning.
///
/// The foundation path reads the anchor's resolved [`ComputedNode`] rect
/// and [`UiGlobalTransform`], applies [`OverlayAnchorPlacement`] through
/// [`anchored_position_in_viewport`] (clamped to the parent's rect — or the
/// root rect for child-of-anchor portals and [`OverlayRootViewport`]), and writes absolute `left` / `top`
/// on the portal node in logical pixels relative to the portal's parent. An
/// explicit [`OverlayOpenPosition`] (Flutter's
/// `MenuController.open(position: ...)`) overrides the anchor placement and
/// converts a delegated portal back to foundation positioning.
///
/// Runs in `Update` (registered by
/// [`crate::input::AppInteractionUiExt::register_interaction_primitives`]),
/// so the foundation path uses the layout resolved in the previous frame —
/// the same one-frame contract as [`super::sync_overlay_portals_system`].
/// Delegated portals instead take Bevy's current-frame placement in
/// `PostUpdate`.
///
/// The pass stays unfiltered (anchor geometry can move without any portal
/// component changing), but a per-portal fingerprint cache skips the
/// recomputation and the `Node` writes while every positioning input is
/// unchanged; entries for despawned portals are pruned each run.
#[allow(
    clippy::too_many_lines,
    reason = "single routing pass over delegated and fallback portals"
)]
#[allow(
    clippy::implicit_hasher,
    reason = "the fingerprint cache is concrete per-system Local state, not a caller-facing hasher-generic API"
)]
pub fn position_overlay_portals_system(
    popover_active: Option<Res<BevyPopoverRegistered>>,
    mut portals: Query<(
        Entity,
        &OverlayPortal,
        &mut Node,
        Option<&mut UiTransform>,
        Option<&ComputedNode>,
        Option<&ChildOf>,
        Option<&OverlayOpenPosition>,
        Option<&Popover>,
        Option<&OverlayFlipToFit>,
        Option<&OverlayMenuPlacement>,
        Has<OverlayRootViewport>,
    )>,
    nodes: Query<(&ComputedNode, &UiGlobalTransform)>,
    child_ofs: Query<&ChildOf>,
    mut commands: Commands,
    mut cache: Local<HashMap<Entity, PortalCacheEntry>>,
) {
    let mut current = HashSet::new();
    for (
        entity,
        portal,
        mut node,
        mut ui_transform,
        portal_computed,
        child_of,
        open_position,
        popover,
        flip_to_fit,
        menu_placement,
        root_viewport,
    ) in &mut portals
    {
        current.insert(entity);
        if !portal.open {
            cache.remove(&entity);
            continue;
        }
        let scale = portal_computed.map_or(1.0, |computed| computed.inverse_scale_factor);
        let scale = positive_or(scale, 1.0);
        let portal_size = portal_computed.map_or_default(|computed| computed.size() * scale);
        let parent = child_of.map(ChildOf::parent);
        let parent_rect = parent
            .and_then(|parent| nodes.get(parent).ok())
            .map(|(computed, transform)| logical_rect(computed, transform));
        // Resolved once here and reused by the fingerprint, the
        // delegated-overhang check, and the viewport selection below
        // (previously each walked `ancestor_root_rect` separately).
        let root_rect = parent.and_then(|parent| ancestor_root_rect(parent, &child_ofs, &nodes));
        let explicit_position = open_position.and_then(|position| position.0);
        let carries_popover = popover.is_some_and(|popover| !popover.positions.is_empty());
        // Fingerprint every input the routing and placement math below
        // reads (see `PortalFingerprint`); the root/anchor rects duplicate
        // the lookups the branches perform, which is still cheaper than
        // the `Commands` writes and change-detection churn of a recompute.
        let fingerprint = PortalFingerprint {
            anchor: portal.anchor,
            anchor_placement: portal.anchor_placement,
            flip_to_fit: flip_to_fit.copied(),
            menu_placement: menu_placement.copied(),
            root_viewport,
            explicit_position,
            parent,
            parent_rect,
            root_rect,
            anchor_rect: portal
                .anchor
                .and_then(|anchor| nodes.get(anchor).ok())
                .map(|(computed, transform)| logical_rect_with_scale(computed, transform, scale)),
            portal_size,
            scale,
            carries_popover,
            popover_positions: popover.map_or(0, |popover| popover.positions.len()),
            popover_active: popover_active.is_some(),
        };
        if let Some(entry) = cache.get(&entity)
            && entry.fingerprint == fingerprint
        {
            match entry.outcome {
                PortalOutcome::DelegatedSkip | PortalOutcome::NoWrite => continue,
                PortalOutcome::Wrote { left, top } => {
                    if node.position_type == PositionType::Absolute
                        && node.left == left
                        && node.top == top
                    {
                        continue;
                    }
                }
            }
        }
        if carries_popover && popover_active.is_some() {
            let delegated =
                is_delegated_popover(portal, popover, parent, explicit_position.is_some());
            // Child-of-anchor portals clamp against the root rect; the
            // delegated placement stays Bevy-owned only while it does not
            // overhang that viewport. An undecidable overhang (first layout
            // frame) never converts.
            let overhangs = delegated
                && delegated_portal_overhangs(
                    portal.anchor,
                    portal.anchor_placement,
                    parent,
                    flip_to_fit,
                    menu_placement,
                    portal_size,
                    scale,
                    &nodes,
                    root_rect,
                ) == Some(true);
            if delegated && !overhangs {
                cache.insert(
                    entity,
                    PortalCacheEntry {
                        fingerprint,
                        outcome: PortalOutcome::DelegatedSkip,
                    },
                );
                continue;
            }
            // Foundation owns this portal from here on: remove the Popover
            // so Bevy's placement cannot fight the fallback writes, and
            // reset the UiTransform Bevy accumulated so the fallback
            // left/top offsets apply exactly.
            commands.entity(entity).remove::<Popover>();
            if let Some(transform) = ui_transform.as_deref_mut()
                && transform.translation != Val2::ZERO
            {
                transform.translation = Val2::ZERO;
            }
        } else if !carries_popover && popover_active.is_some() {
            // Popover re-attach (WP-12/FOK-10): a portal converted to
            // foundation positioning by an overhang hands back to Bevy's
            // placement once the placement fits again (the anchor moved
            // back inside, the viewport grew, or an explicit open position
            // was cleared) instead of staying converted for life. Only
            // shapes that are delegable at all (the spawn-time predicate)
            // can re-attach, and only on decidable evidence
            // (`Some(false)`), so the conversion and re-attach decisions
            // share one oracle and cannot oscillate frame to frame.
            if let Some(bevy_placement) = delegated_popover_placement(
                portal.anchor,
                portal.anchor_placement,
                explicit_position,
                parent,
                flip_to_fit.copied(),
                menu_placement.copied(),
            ) && delegated_portal_overhangs(
                portal.anchor,
                portal.anchor_placement,
                parent,
                flip_to_fit,
                menu_placement,
                portal_size,
                scale,
                &nodes,
                root_rect,
            ) == Some(false)
            {
                commands.entity(entity).insert(Popover {
                    positions: vec![bevy_placement],
                    window_margin: 0.0,
                });
                // Hand the offsets back to Bevy: clear the foundation
                // left/top writes and the UiTransform, exactly as a
                // freshly spawned delegated portal starts.
                node.left = Val::Auto;
                node.top = Val::Auto;
                if let Some(transform) = ui_transform.as_deref_mut() {
                    transform.translation = Val2::ZERO;
                }
                cache.insert(
                    entity,
                    PortalCacheEntry {
                        fingerprint,
                        outcome: PortalOutcome::DelegatedSkip,
                    },
                );
                continue;
            }
        }
        let anchored_to_parent = portal.anchor.is_some() && portal.anchor == parent;
        let viewport_rect = if anchored_to_parent || root_viewport {
            root_rect.or(parent_rect)
        } else {
            parent_rect
        };
        let target = if let Some(position) = explicit_position {
            position
        } else if let Some(menu) = menu_placement {
            // Flutter Cupertino menu delegate (`_MenuLayoutDelegate`):
            // ratio side/alignment with flip across the anchor midpoint,
            // viewport = the portal's parent rect (the inset-0 scrim
            // under the overlay host). A degenerate/missing viewport
            // keeps the delegate's unclamped desired position.
            let Some(anchor_rect) = fingerprint.anchor_rect else {
                cache.insert(
                    entity,
                    PortalCacheEntry {
                        fingerprint,
                        outcome: PortalOutcome::NoWrite,
                    },
                );
                continue;
            };
            anchored_menu_position(
                anchor_rect,
                portal_size,
                viewport_rect.unwrap_or_default(),
                menu.overlay_padding,
                menu.attachment_offset,
            )
        } else {
            let (Some(_anchor), Some(placement)) = (portal.anchor, portal.anchor_placement) else {
                cache.insert(
                    entity,
                    PortalCacheEntry {
                        fingerprint,
                        outcome: PortalOutcome::NoWrite,
                    },
                );
                continue;
            };
            // Reuse the fingerprint's anchor rect (same `scale`-based
            // resolution) instead of re-reading the anchor geometry.
            let Some(anchor_rect) = fingerprint.anchor_rect else {
                cache.insert(
                    entity,
                    PortalCacheEntry {
                        fingerprint,
                        outcome: PortalOutcome::NoWrite,
                    },
                );
                continue;
            };
            viewport_rect.map_or_else(
                || anchored_position(anchor_rect, portal_size, placement),
                |viewport| {
                    flip_to_fit.map_or_else(
                        || {
                            anchored_position_in_viewport(
                                anchor_rect,
                                portal_size,
                                placement,
                                viewport,
                            )
                        },
                        |flip| {
                            anchored_position_flipped(
                                anchor_rect,
                                portal_size,
                                placement,
                                viewport,
                                flip.margin,
                            )
                        },
                    )
                },
            )
        };
        let parent_origin = parent_rect.map_or_default(|rect| rect.min);
        let local = target - parent_origin;
        if node.position_type != PositionType::Absolute {
            node.position_type = PositionType::Absolute;
        }
        node.left = Val::Px(local.x);
        node.top = Val::Px(local.y);
        cache.insert(
            entity,
            PortalCacheEntry {
                fingerprint,
                outcome: PortalOutcome::Wrote {
                    left: node.left,
                    top: node.top,
                },
            },
        );
    }
    // Prune despawned portals so the cache cannot grow without bound.
    cache.retain(|entity, _| current.contains(entity));
}
