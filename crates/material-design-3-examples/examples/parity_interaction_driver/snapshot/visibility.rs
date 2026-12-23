//! Visibility helpers for the snapshot collector, split out of
//! `mod.rs` to keep that file under the LOC limit: picking-hover
//! propagation and effective (ancestor-aware) visibility.

use super::*;

/// `Some(true)` when the entity or a bounded-depth descendant is
/// picking-hovered/pressed, `Some(false)` when picking state exists
/// in the subtree but nothing is hovered, else `None`. Controls like
/// the cupertino slider split picking over a root + inner track
/// entity, so the root's own state alone reads stale.
pub(super) fn subtree_picking_hovered(
    entity: Entity,
    queries: &SnapshotQueries,
    depth: usize,
) -> Option<bool> {
    let own = queries.picking.get(entity).ok().map(|picking| {
        matches!(
            picking,
            PickingInteraction::Hovered | PickingInteraction::Pressed
        )
    });
    if own == Some(true) || depth == 0 {
        return own;
    }
    let Ok(children) = queries.children.get(entity) else {
        return own;
    };
    let mut found = own;
    for child in children.iter() {
        match subtree_picking_hovered(child, queries, depth - 1) {
            Some(true) => return Some(true),
            Some(false) => found = Some(false),
            None => {}
        }
    }
    found
}

/// Effective visibility: hidden when the entity or any ancestor is
/// `Visibility::Hidden` (`Inherited` defers upward) or has `Display::None`
/// (mounted but never painted).
pub(super) fn effectively_visible(entity: Entity, queries: &SnapshotQueries) -> bool {
    let mut current = Some(entity);
    for _ in 0..MAX_ANCESTORS {
        let Some(node) = current else { break };
        if let Ok(visibility) = queries.visibility.get(node)
            && matches!(*visibility, Visibility::Hidden)
        {
            return false;
        }
        // `Display::None` subtrees (e.g. the catalog while a section
        // filter is active) are mounted but never painted; the Flutter
        // collector does not emit them at all.
        if let Ok((ui_node, _, _)) = queries.nodes.get(node)
            && ui_node.display == Display::None
        {
            return false;
        }
        current = parent_of(node, queries);
    }
    true
}
