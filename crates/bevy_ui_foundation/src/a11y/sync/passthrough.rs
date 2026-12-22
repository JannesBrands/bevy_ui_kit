//! Passthrough-node sync for the AccessKit tree (WP-23-5/SEM-01).
//!
//! [`sync_semantics_passthrough_system`] materialises plain
//! `Unknown` nodes on nodeless ancestors of semantic nodes so the
//! presented tree keeps the ECS hierarchy (see the system docs).

use super::{ExcludeSemanticsNode, apply_geometry};
use accesskit::{Node, Role};
use bevy::ecs::change_detection::Ref;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::{Or, With};
use bevy::ecs::system::{Commands, Query, Res};
use bevy::ui::{ComputedNode, UiGlobalTransform};
use bevy::window::{PrimaryWindow, Window};
use bevy_a11y::{AccessibilityNode, AccessibilityRequested};
use std::collections::{HashMap, HashSet};

use crate::a11y::semantics::{
    AnnounceOverride, MergeSemanticsNode, SemanticsProperties, accessibility_sync_enabled,
};
use crate::core::MAX_ANCESTOR_WALK;

/// Foundation-owned passthrough marker.
///
/// [`sync_semantics_passthrough_system`] inserts this marker together
/// with a plain `AccessibilityNode(Role::Unknown)` on every ancestor
/// of a semantic node that does not own a node of its own
/// (WP-23-5/SEM-01): Bevy's winit integration parents a node only
/// under its *immediate* ECS parent when that parent carries a node,
/// and directly under the window otherwise (`bevy_a11y` docs) — so
/// without a node on every intermediate entity, a semantic node
/// under a nodeless wrapper (an `ExcludeSemantics`, a plain layout
/// row) escapes its ancestors and reappears unhidden under the
/// window. The marker records foundation ownership so the sync can
/// maintain and later remove exactly the nodes it inserted; hosts
/// should not insert or remove it manually.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SemanticsPassthroughNode;

/// Per-entity snapshot the passthrough walk reads (one combined
/// query, so the system stays within Bevy's system-parameter limit).
struct PassthroughInfo {
    /// Another writer publishes this entity's node (see the system
    /// docs): the entity is a seed and never a passthrough target.
    owns_node: bool,
    /// An excluding marker or an `exclude_semantics` property sits
    /// on this entity itself.
    excluded_here: bool,
    /// Clone of the entity's current `AccessibilityNode`, if any.
    node: Option<Node>,
}

/// Whether `entity` or any ancestor up to (but not past) a window
/// entity is excluded — by an excluding
/// [`ExcludeSemanticsNode`] or an `exclude_semantics` property
/// (WP-23-5/SEM-01/02), read from the snapshot map.
fn excluded_at_or_above(
    entity: Entity,
    parents: &Query<&ChildOf>,
    info: &HashMap<Entity, PassthroughInfo>,
    windows: &Query<(), With<Window>>,
) -> bool {
    let mut current = entity;
    for _ in 0..MAX_ANCESTOR_WALK {
        if info.get(&current).is_some_and(|entry| entry.excluded_here) {
            return true;
        }
        if windows.contains(current) {
            return false;
        }
        match parents.get(current) {
            Ok(child_of) => current = child_of.parent(),
            Err(_) => return false,
        }
    }
    false
}

/// Whether `node` is still exactly the plain passthrough shape the
/// sync writes (an `Unknown` node with nothing but possibly
/// hidden/bounds/transform set), i.e. safe for the sync to remove
/// when the entity stops needing a passthrough: a node a host or
/// another system has since written content onto is left alone.
fn is_passthrough_shaped(node: &Node) -> bool {
    // AccessKit compares its sparse property storage by value, so a
    // set-then-cleared property still differs from a never-set one;
    // the `Debug` form prints only properties that are actually set,
    // which makes the cleared probe comparable to a fresh node.
    let mut probe = node.clone();
    probe.clear_hidden();
    probe.clear_bounds();
    probe.clear_transform();
    format!("{probe:?}") == format!("{:?}", Node::new(Role::Unknown))
}

/// Materialises passthrough nodes on ancestors of semantic nodes.
///
/// WP-23-5/SEM-01, following Flutter's implicit semantics-node
/// chain (`semantics.dart:2893` `SemanticsNode` tree assembly,
/// `basic.dart:8067-8126` exclude/block wrappers): every entity that
/// owns semantics this frame — an
/// [`AccessibilityNode`] not owned by this sync, [`SemanticsProperties`],
/// an excluding [`ExcludeSemanticsNode`], a
/// [`MergeSemanticsNode`], or an
/// [`AnnounceOverride`] — is a seed. For each seed, every strict
/// `ChildOf` ancestor that does not own a node of its own (and is not
/// a window entity, whose AccessKit root the winit adapter owns)
/// receives a [`SemanticsPassthroughNode`] marker and a plain
/// `AccessibilityNode(Role::Unknown)`, so the presented tree nests
/// seeds under their real ancestors instead of directly under the
/// window. Ancestors under an excluded subtree (an excluding
/// `ExcludeSemanticsNode` or an `exclude_semantics` property at or
/// above the passthrough entity) publish their passthrough hidden,
/// so e.g. `ExcludeSemantics → nodeless wrapper → Button` prunes the
/// button in the presented tree instead of resurfacing it under the
/// window. Bounds/transform follow the properties sync's scheme
/// (`apply_geometry` in the parent module), so tree-accumulated
/// rects stay correct once the chain is connected.
///
/// Maintenance is diff-based: idle frames write nothing (a desired
/// node equal to the snapshot is left untouched), and a passthrough
/// whose last semantic descendant goes away (properties removed,
/// entity reparented) loses its marker and — when nobody else owns
/// semantics on the entity and its node is still in the plain
/// passthrough shape — its node. A marked entity whose node was
/// rewritten by another writer (it no longer has that shape) is treated
/// as its owner instead: the marker is removed and the node kept.
/// Registered last in the foundation A11y chain (after the
/// properties/exclude/block/merge/announce syncs) and gated like the
/// other syncs.
pub fn sync_semantics_passthrough_system(
    mut commands: Commands,
    requested: Option<Res<AccessibilityRequested>>,
    primary_windows: Query<(), With<PrimaryWindow>>,
    windows: Query<(), With<Window>>,
    parents: Query<&ChildOf>,
    geometries: Query<(&ComputedNode, &UiGlobalTransform)>,
    accessible_transforms: Query<Ref<UiGlobalTransform>, With<AccessibilityNode>>,
    #[allow(
        clippy::type_complexity,
        reason = "the snapshot tuple mirrors the per-entity reads the walk needs in one query (Bevy caps system parameters); see PassthroughInfo"
    )]
    snapshots: Query<
        (
            Entity,
            Option<&AccessibilityNode>,
            Option<&SemanticsProperties>,
            Option<&ExcludeSemanticsNode>,
            Option<&MergeSemanticsNode>,
            Option<&AnnounceOverride>,
            Option<&SemanticsPassthroughNode>,
        ),
        Or<(
            With<AccessibilityNode>,
            With<SemanticsProperties>,
            With<ExcludeSemanticsNode>,
            With<MergeSemanticsNode>,
            With<AnnounceOverride>,
            With<SemanticsPassthroughNode>,
        )>,
    >,
) {
    let has_primary_window = primary_windows.iter().next().is_some();
    if !accessibility_sync_enabled(requested.as_deref(), has_primary_window) {
        return;
    }
    // Snapshot every semantics-relevant entity in one pass. An
    // entity owns its semantics (and therefore never receives a
    // passthrough node, but seeds the ancestor walk) when another
    // writer publishes its node: properties (the properties sync), a
    // non-passthrough node (Bevy widgets, design-crate syncs, host
    // nodes), an excluding marker, a merge root, or an announcement
    // (their syncs insert the hidden/merged/status node).
    let mut info: HashMap<Entity, PassthroughInfo> = HashMap::new();
    let mut existing_markers: HashSet<Entity> = HashSet::new();
    for (entity, node, properties, excluded, merge, announce, marker) in &snapshots {
        if marker.is_some() {
            existing_markers.insert(entity);
        }
        // The marker only claims the plain shape this sync writes. A node
        // with real content was written by someone else: keep it and give
        // up ownership (the marker is dropped in the maintenance pass).
        let foreign_node =
            marker.is_some() && node.is_some_and(|node| !is_passthrough_shaped(&node.0));
        let owns_node = properties.is_some()
            || (node.is_some() && (marker.is_none() || foreign_node))
            || excluded.is_some_and(|marker| marker.excluding)
            || merge.is_some()
            || announce.is_some();
        if !owns_node && marker.is_none() {
            continue;
        }
        info.insert(
            entity,
            PassthroughInfo {
                owns_node,
                excluded_here: excluded.is_some_and(|marker| marker.excluding)
                    || properties.is_some_and(|properties| properties.exclude_semantics),
                node: node.map(|node| node.0.clone()),
            },
        );
    }
    let owns_node = |entity: Entity| info.get(&entity).is_some_and(|entry| entry.owns_node);
    let seeds: Vec<Entity> = info
        .iter()
        .filter(|(_, entry)| entry.owns_node)
        .map(|(entity, _)| *entity)
        .collect();

    let mut desired: HashSet<Entity> = HashSet::new();
    for seed in seeds {
        let mut current = seed;
        for _ in 0..MAX_ANCESTOR_WALK {
            let Ok(child_of) = parents.get(current) else {
                break;
            };
            let ancestor = child_of.parent();
            if windows.contains(ancestor) {
                break;
            }
            if !owns_node(ancestor) {
                desired.insert(ancestor);
            }
            current = ancestor;
        }
    }

    for entity in &desired {
        let mut node = Node::new(Role::Unknown);
        if excluded_at_or_above(*entity, &parents, &info, &windows) {
            node.set_hidden();
        }
        let fallback = Node::new(Role::Unknown);
        let entry = info.get(entity);
        let existing_node = entry
            .and_then(|entry| entry.node.as_ref())
            .unwrap_or(&fallback);
        let geometry = geometries.get(*entity).ok();
        apply_geometry(
            existing_node,
            &mut node,
            geometry.map(|geometry| geometry.0),
            geometry.map(|geometry| geometry.1),
            parents.get(*entity).ok(),
            &accessible_transforms,
        );
        let needs_marker = !existing_markers.contains(entity);
        let needs_node = entry
            .and_then(|entry| entry.node.as_ref())
            .is_none_or(|current| current != &node);
        if needs_marker && needs_node {
            commands
                .entity(*entity)
                .insert((SemanticsPassthroughNode, AccessibilityNode(node)));
        } else if needs_marker {
            commands.entity(*entity).insert(SemanticsPassthroughNode);
        } else if needs_node {
            commands.entity(*entity).insert(AccessibilityNode(node));
        }
    }

    for entity in existing_markers.difference(&desired) {
        commands
            .entity(*entity)
            .remove::<SemanticsPassthroughNode>();
        if !owns_node(*entity)
            && info
                .get(entity)
                .and_then(|entry| entry.node.as_ref())
                .is_some_and(is_passthrough_shaped)
        {
            commands.entity(*entity).remove::<AccessibilityNode>();
        }
    }
}
