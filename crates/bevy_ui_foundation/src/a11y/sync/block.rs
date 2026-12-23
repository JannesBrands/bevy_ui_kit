//! `BlockSemantics` runtime toggle sync (WP-16/SEM-04, WP-29-1/SEM-05).

use super::super::semantics::{SemanticsProperties, accessibility_sync_enabled};
use super::super::semantics_fields::is_container_boundary;
use super::ExcludeSemanticsNode;
use crate::core::MAX_ANCESTOR_WALK;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::query::With;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::ecs::world::DeferredWorld;
use bevy::window::PrimaryWindow;
use bevy_a11y::{AccessibilityNode, AccessibilityRequested};
use std::collections::{HashMap, HashSet};

/// Runtime semantics blocker.
///
/// Flutter's `BlockSemantics{blocking}` (`basic.dart:8067-8103`): while
/// `blocking` is true, every semantic entity painted before this one in
/// its semantic container has its root node hidden.
///
/// The painted-before set is the `Children`-order depth-first subtree
/// of the nearest ancestor semantics boundary (or the topmost ancestor
/// when none carries boundary properties), stopping at the blocker.
///
/// Assistive technology therefore cannot reach what sits behind the
/// blocking widget (a modal barrier, an open drawer), including
/// cousins in earlier sibling subtrees.
///
/// Ancestors of the blocker stay exposed. Unblocking (or removing the
/// component) restores exactly the nodes this blocker hid. The
/// [`BlockSemantics`](crate::layout::BlockSemantics) builder inserts
/// this component on its root (WP-16/SEM-04, WP-29-1/SEM-05).
#[derive(Component, Debug, Clone, PartialEq, Eq)]
#[component(
    on_remove = unhide_blocked_on_removed,
    on_despawn = unhide_blocked_on_removed
)]
pub struct BlockSemanticsNode {
    /// Whether earlier-painted semantics are blocked.
    pub blocking: bool,
    /// Entities whose root node this blocker hid (sync-owned restore
    /// list; hosts should not edit it).
    pub blocked: Vec<Entity>,
}

impl BlockSemanticsNode {
    /// Creates the blocker with the given initial value.
    #[must_use]
    pub const fn new(blocking: bool) -> Self {
        Self {
            blocking,
            blocked: Vec::new(),
        }
    }
}

impl Default for BlockSemanticsNode {
    /// Defaults to blocking (Flutter's `blocking = true`).
    fn default() -> Self {
        Self::new(true)
    }
}

/// Unhides exactly the nodes a removed blocker hid (`on_remove`/
/// `on_despawn` hook), unless the entity is excluded on its own behalf.
fn unhide_blocked_on_removed(mut world: DeferredWorld, context: HookContext) {
    let blocked = world
        .get::<BlockSemanticsNode>(context.entity)
        .map_or_else(Vec::new, |blocker| blocker.blocked.clone());
    for entity in blocked {
        let excluded = world
            .get::<ExcludeSemanticsNode>(entity)
            .is_some_and(|marker| marker.excluding);
        if excluded {
            continue;
        }
        if let Some(mut node) = world.get_mut::<AccessibilityNode>(entity)
            && node.0.is_hidden()
        {
            node.0.clear_hidden();
        }
    }
}

/// The nearest semantics container of `blocker`: the nearest strict
/// ancestor whose [`SemanticsProperties`] form a semantic boundary, or
/// the topmost ancestor when no ancestor carries boundary properties
/// (WP-29-1/SEM-05, mirroring Flutter's `isBlockingPreviousSibling`
/// propagation up to a semantic boundary, `rendering/object.dart:5735`).
fn nearest_semantics_container(
    blocker: Entity,
    parents: &Query<&ChildOf>,
    properties: &Query<&SemanticsProperties>,
) -> Option<Entity> {
    let mut current = parents.get(blocker).ok()?.parent();
    for _ in 0..MAX_ANCESTOR_WALK {
        if properties.get(current).is_ok_and(is_container_boundary) {
            return Some(current);
        }
        if let Ok(parent) = parents.get(current) {
            current = parent.parent();
        } else {
            return Some(current);
        }
    }
    Some(current)
}

/// Every semantic entity painted before `blocker` in its container's
/// `Children`-order depth-first paint order (WP-29-1/SEM-05).
///
/// The walk starts at the container's children, stops when it reaches
/// the blocker, skips the blocker's ancestors (they stay exposed), and
/// collects descendants of earlier sibling branches — including cousins
/// in other subtrees — that own a node or carry properties.
fn semantic_entities_painted_before(
    container: Entity,
    blocker: Entity,
    parents: &Query<&ChildOf>,
    children: &Query<&Children>,
    properties: &Query<&SemanticsProperties>,
    nodes: &Query<&mut AccessibilityNode>,
) -> Vec<Entity> {
    let mut ancestors_of_blocker: HashSet<Entity> = HashSet::new();
    let mut cursor = blocker;
    for _ in 0..MAX_ANCESTOR_WALK {
        let Ok(parent) = parents.get(cursor) else {
            break;
        };
        let parent = parent.parent();
        if parent == container {
            break;
        }
        ancestors_of_blocker.insert(parent);
        cursor = parent;
    }
    let mut blocked_entities: Vec<Entity> = Vec::new();
    let Ok(container_children) = children.get(container) else {
        return blocked_entities;
    };
    let mut stack: Vec<Entity> = container_children.iter().rev().copied().collect();
    let mut visited: HashSet<Entity> = HashSet::new();
    while let Some(entity) = stack.pop() {
        if entity == blocker {
            break;
        }
        if !visited.insert(entity) {
            continue;
        }
        if !ancestors_of_blocker.contains(&entity)
            && (properties.contains(entity) || nodes.contains(entity))
        {
            blocked_entities.push(entity);
        }
        if let Ok(entity_children) = children.get(entity) {
            stack.extend(entity_children.iter().rev().copied());
        }
    }
    blocked_entities
}

/// Synchronises [`BlockSemanticsNode`] toggles.
///
/// WP-16/SEM-04 + WP-29-1/SEM-05: hides the root nodes of every
/// semantic entity painted before the blocker in its container's
/// `Children`-order depth-first paint order (earlier siblings and their
/// descendants, including cousins in other subtrees) and records them
/// on the blocker for exact restore when the toggle lifts or the
/// blocker is removed.
///
/// Entities carrying properties but no node yet receive a hidden node
/// built from their properties, so the block holds even before the
/// properties sync reaches them.
///
/// The pass diffs the globally desired blocked set (the union over all
/// still-blocking blockers, first blocker in iteration order owns each
/// entity) against the previously recorded union and only writes the
/// difference.
///
/// Entities that leave the set are exposed, entities that enter (or
/// whose node state actually differs) are hidden, and an unchanged
/// blocked set writes nothing — no per-frame clear-and-re-hide churn
/// on the blocked nodes.
///
/// With several blockers covering the same entity, ownership sits
/// with the first one; when it lifts, the next still-blocking
/// blocker's desired set keeps (or re-acquires) the entity in the same
/// pass.
pub fn sync_blocked_semantics_system(
    mut commands: Commands,
    requested: Option<Res<AccessibilityRequested>>,
    primary_windows: Query<(), With<PrimaryWindow>>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    sibling_properties: Query<&SemanticsProperties>,
    excluded: Query<&ExcludeSemanticsNode>,
    mut blockers: Query<(Entity, &mut BlockSemanticsNode)>,
    mut nodes: Query<&mut AccessibilityNode>,
) {
    let has_primary_window = primary_windows.iter().next().is_some();
    if !accessibility_sync_enabled(requested.as_deref(), has_primary_window) {
        return;
    }
    // Snapshot the recorded restore lists first: the desired sets are
    // computed from the immutable hierarchy queries, and the blocker
    // lists are only rewritten at the end when they actually changed.
    let recorded: Vec<(Entity, bool, Vec<Entity>)> = blockers
        .iter()
        .map(|(entity, blocker)| (entity, blocker.blocking, blocker.blocked.clone()))
        .collect();
    let previous: HashSet<Entity> = recorded
        .iter()
        .flat_map(|(_, _, blocked)| blocked.iter().copied())
        .collect();

    let mut desired_union: HashSet<Entity> = HashSet::new();
    let mut desired_by_blocker: HashMap<Entity, Vec<Entity>> = HashMap::new();
    for (entity, blocking, _) in &recorded {
        let mut owned: Vec<Entity> = Vec::new();
        if *blocking
            && let Some(container) =
                nearest_semantics_container(*entity, &parents, &sibling_properties)
        {
            for blocked in semantic_entities_painted_before(
                container,
                *entity,
                &parents,
                &children,
                &sibling_properties,
                &nodes,
            ) {
                if desired_union.insert(blocked) {
                    owned.push(blocked);
                }
            }
        }
        desired_by_blocker.insert(*entity, owned);
    }

    // Expose siblings that left the desired set (unless excluded on
    // their own behalf, whose hidden state is owned by the exclude
    // sync).
    for blocked in previous.difference(&desired_union) {
        let excluded = excluded.get(*blocked).is_ok_and(|marker| marker.excluding);
        if !excluded
            && let Ok(mut node) = nodes.get_mut(*blocked)
            && node.0.is_hidden()
        {
            node.0.clear_hidden();
        }
    }

    // Hide desired siblings whose node state actually differs: a
    // still-blocked sibling whose node is already hidden (or still
    // absent without properties) is left completely untouched.
    for owned in desired_by_blocker.values() {
        for sibling in owned {
            match nodes.get_mut(*sibling) {
                Ok(mut node) => {
                    if !node.0.is_hidden() {
                        node.0.set_hidden();
                    }
                }
                Err(_) => {
                    if let Ok(properties) = sibling_properties.get(*sibling) {
                        let mut fresh = properties.to_accesskit_node();
                        fresh.set_hidden();
                        commands.entity(*sibling).insert(AccessibilityNode(fresh));
                    }
                }
            }
        }
    }

    // Rewrite each blocker's restore list only when it changed, so an
    // unchanged blocked set does not bump the blocker's change tick
    // either.
    for (entity, mut blocker) in &mut blockers {
        let desired = desired_by_blocker.remove(&entity).unwrap_or_default();
        if blocker.blocked != desired {
            blocker.blocked = desired;
        }
    }
}
