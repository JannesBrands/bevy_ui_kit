//! Focus-tree derivations over [`super::FocusScopeState`]: reading-order
//! and directional geometry helpers, per-scope focus history, the
//! `parentScope` edge target, RTL reading order, and the message-routed
//! headless traversal fallback.
//!
//! Split out of `focus.rs` (WP-10, FOK-03/04/05): the string scope's
//! tree semantics (enclosing scopes, remembered `focusedChild`
//! histories, parent-scope edges) live here while `focus.rs` keeps the
//! scope state and its core traversal steps.

use super::focus::{FocusDirection, FocusScopeState};
use super::focus_keys::{
    FocusKeyFrameState, KeyDispatchSuspended, collect_pressed_key_events_with_modifiers,
};
use super::focus_navigation::{NativeTabNavigationActive, TabGroupGatherable};
use super::focus_surface::{FocusEntityMap, FocusSurfaceState, bound_entity};
use super::shortcuts::FocusId;
use super::shortcuts::Modifiers;
use crate::core::self_and_ancestors;
use crate::layout::FocusExcluded;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::message::MessageReader;
use bevy::ecs::query::With;
use bevy::ecs::system::{Local, Query, Res, ResMut};
use bevy::input::ButtonInput;
use bevy::input::keyboard::{KeyCode, KeyboardInput};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::math::Vec2;
use bevy::window::PrimaryWindow;
use std::cmp::Ordering;
use std::collections::HashSet;

impl FocusScopeState {
    /// Reading-order permutation of the scope's IDs.
    ///
    /// Repeatedly picks the topmost remaining rect, then the rect closest
    /// to the start of the reading direction in its horizontal band
    /// (Flutter's `ReadingOrderTraversalPolicy` "pick next" loop,
    /// `focus_traversal.dart:1490-1501`: LTR compares left edges
    /// ascending, RTL compares right edges descending). Rect-less IDs keep
    /// widget order as the final block.
    pub(crate) fn reading_order_indices(&self) -> Vec<usize> {
        // Snapshot rects aligned with `order` so the pick loop never needs
        // an indexing panic path (and never goes stale: built per call).
        let rects: Vec<Option<(Vec2, Vec2)>> =
            self.order.iter().map(|id| self.rect_of(id)).collect();
        let rtl = self.text_direction.is_rtl();
        // Direction-aware horizontal compare (FOK-05): LTR left-edge
        // ascending; RTL right-edge descending (Flutter's
        // `sortWithDirectionality`, `focus_traversal.dart:1496-1499`).
        let x_cmp = |left: usize, right: usize| {
            let (origin_left, size_left) = rects[left].unwrap_or_default();
            let (origin_right, size_right) = rects[right].unwrap_or_default();
            if rtl {
                (origin_right.x + size_right.x).partial_cmp(&(origin_left.x + size_left.x))
            } else {
                origin_left.x.partial_cmp(&origin_right.x)
            }
            .unwrap_or(Ordering::Equal)
        };
        let rect_cmp = |left: usize, right: usize, by_x_first: bool| {
            let by_y_then_x = |a: usize, b: usize| {
                let (origin_a, _) = rects[a].unwrap_or_default();
                let (origin_b, _) = rects[b].unwrap_or_default();
                origin_a
                    .y
                    .partial_cmp(&origin_b.y)
                    .unwrap_or(Ordering::Equal)
                    .then_with(|| x_cmp(a, b))
                    .then_with(|| a.cmp(&b))
            };
            if by_x_first {
                x_cmp(left, right).then_with(|| by_y_then_x(left, right))
            } else {
                by_y_then_x(left, right)
            }
        };
        let mut remaining: Vec<usize> = (0..self.order.len()).collect();
        let mut result: Vec<usize> = Vec::with_capacity(remaining.len());
        while !remaining.is_empty() {
            let with_rect: Vec<usize> = remaining
                .iter()
                .copied()
                .filter(|&index| rects[index].is_some())
                .collect();
            let Some(&topmost) = with_rect
                .iter()
                .min_by(|&&left, &&right| rect_cmp(left, right, false))
            else {
                result.extend(remaining);
                break;
            };
            let Some((band_origin, band_size)) = rects[topmost] else {
                result.extend(remaining);
                break;
            };
            let band_bottom = band_origin.y + band_size.y;
            let in_band: Vec<usize> = if band_bottom <= band_origin.y {
                vec![topmost]
            } else {
                with_rect
                    .iter()
                    .copied()
                    .filter(|&index| match rects[index] {
                        Some((origin, size)) => {
                            origin.y < band_bottom && origin.y + size.y > band_origin.y
                        }
                        None => false,
                    })
                    .collect()
            };
            let pick = if in_band.len() <= 1 {
                topmost
            } else {
                in_band
                    .iter()
                    .copied()
                    .min_by(|&left, &right| rect_cmp(left, right, true))
                    .unwrap_or(topmost)
            };
            let Some(position) = remaining.iter().position(|&index| index == pick) else {
                result.extend(remaining);
                break;
            };
            result.push(remaining.remove(position));
        }
        result
    }

    /// Returns the enclosing scope ID of `id`, or `""` for the root scope.
    ///
    /// This is `id`'s nearest parent in the focus tree ([`Self::parent_of`]),
    /// or the root scope (`""` key in [`Self::scope_histories`]) when `id`
    /// has no parent. In this string model every parent link denotes an
    /// enclosing scope surface, which is what
    /// `sync_focus_tree_links_system` derives from the `ChildOf` chain of
    /// bound surfaces (FOK-04).
    #[must_use]
    pub fn enclosing_scope_of(&self, id: &str) -> String {
        self.parent_of(id)
            .map_or_else(String::new, ToOwned::to_owned)
    }

    /// Records `incoming` as the focused child of each enclosing scope.
    ///
    /// The update covers every scope on the ancestor path plus the root
    /// scope, mirroring Flutter's `_setAsFocusedChildForScope`
    /// (`focus_manager.dart:1231-1235`): the child is removed from the
    /// scope's history stack wherever it was, then re-added
    /// most-recent-last. So each scope stack holds every child at most
    /// once, and its tail is the scope's `focusedChild`.
    pub(crate) fn record_scope_focus(&mut self, incoming: &str) {
        // Path from the focused node up: [incoming, parent, grandparent, …].
        let mut path: Vec<String> = vec![incoming.to_owned()];
        let mut current = self.parent_of(incoming).map(ToOwned::to_owned);
        while let Some(parent) = current {
            if path.contains(&parent) || path.len() > self.parents.len() {
                break;
            }
            current = self.parent_of(&parent).map(ToOwned::to_owned);
            path.push(parent);
        }
        // Every ancestor is a scope whose focused child on this path is
        // the path element directly below it; the root scope (`""`) gets
        // the top-level element.
        for window in path.windows(2) {
            let (child, scope) = (&window[0], &window[1]);
            push_scope_history(&mut self.scope_histories, scope, child);
        }
        if let Some(top_level) = path.last() {
            push_scope_history(&mut self.scope_histories, "", top_level);
        }
    }

    /// Pops the most recent remembered focused child of `outgoing`'s
    /// enclosing scope that can still request focus.
    ///
    /// `outgoing` itself and entries that became unfocusable are skipped
    /// (WP-10/FOK-04). When the remembered child is itself a scope node,
    /// the search descends that scope's own history to its remembered leaf
    /// (Flutter's `focusedChild` descent in
    /// `FocusScopeNode._doRequestFocus(findFirstFocus: true)`,
    /// `focus_manager.dart:1503-1524`). Returning the scope entry itself
    /// would strand focus on an ancestor instead of the leaf that was
    /// focused inside it.
    ///
    /// Returns `None` when the enclosing scope's history has no usable
    /// entry; callers then fall back to the enclosing scope itself, like
    /// Flutter.
    pub(crate) fn take_remembered_focus(&mut self, outgoing: Option<&str>) -> Option<String> {
        // Snapshot the scope key first so the borrow collapses to owned data.
        let scope_key = outgoing.map_or_else(String::new, |id| self.enclosing_scope_of(id));
        // The stack is taken out of the map while scanning so the
        // `can_request_focus` borrow cannot conflict with it.
        let mut stack = self.scope_histories.remove(&scope_key)?;
        let mut found: Option<String> = None;
        while let Some(candidate) = stack.pop() {
            if Some(candidate.as_str()) == outgoing {
                continue;
            }
            if self.can_request_focus(&candidate) {
                found = Some(self.descend_remembered_focus(candidate, outgoing));
                break;
            }
        }
        if !stack.is_empty() {
            self.scope_histories.insert(scope_key, stack);
        }
        found
    }

    /// Descends `candidate`'s scope history to its deepest usable
    /// remembered child.
    ///
    /// While the candidate is a scope node with a remembered focused child
    /// that can still request focus, focus moves to that child, popping
    /// entries that became unfocusable or are `outgoing` (mirroring
    /// Flutter's cull loop, `focus_manager.dart:1503-1506`). Returns the
    /// deepest usable descendant, or `candidate` itself when no usable
    /// remembered child remains (WP-10/FOK-04).
    pub(crate) fn descend_remembered_focus(
        &mut self,
        mut candidate: String,
        outgoing: Option<&str>,
    ) -> String {
        let mut visited: Vec<String> = Vec::new();
        loop {
            if visited.contains(&candidate) {
                break;
            }
            visited.push(candidate.clone());
            let Some(mut stack) = self.scope_histories.remove(&candidate) else {
                break;
            };
            let mut next: Option<String> = None;
            while let Some(child) = stack.pop() {
                if Some(child.as_str()) == outgoing || !self.can_request_focus(&child) {
                    continue;
                }
                next = Some(child);
                break;
            }
            if !stack.is_empty() {
                self.scope_histories.insert(candidate.clone(), stack);
            }
            match next {
                Some(child) => candidate = child,
                None => break,
            }
        }
        candidate
    }

    /// Non-mutating [`Self::descend_remembered_focus`]: peeks each
    /// scope's stack for its newest entry that can still request focus
    /// instead of popping.
    fn descend_remembered_peek(&self, mut candidate: String) -> String {
        let mut visited: Vec<String> = Vec::new();
        loop {
            if visited.contains(&candidate) {
                break;
            }
            visited.push(candidate.clone());
            let Some(stack) = self.scope_histories.get(&candidate) else {
                break;
            };
            let Some(next) = stack.iter().rev().find(|id| self.can_request_focus(id)) else {
                break;
            };
            candidate.clone_from(next);
        }
        candidate
    }

    /// Returns the scope-remembered focused child, descended to its
    /// remembered leaf.
    ///
    /// Reads the most recent entry of the root scope's history that can
    /// still request focus, descended through nested scope histories like
    /// Flutter's `focusedChild` chain
    /// (`focus_manager.dart:1400-1411,1508-1524`). When the root has no
    /// usable entry, the most recent usable entry of any other scope is
    /// used (keys scanned in sorted order for determinism). `None` when
    /// nothing is remembered. WP-10/FOK-04.
    #[must_use]
    pub fn remembered_focused_child(&self) -> Option<String> {
        if let Some(stack) = self.scope_histories.get("")
            && let Some(candidate) = stack.iter().rev().find(|id| self.can_request_focus(id))
        {
            return Some(self.descend_remembered_peek(candidate.clone()));
        }
        let mut keys: Vec<&String> = self.scope_histories.keys().collect();
        keys.sort();
        for key in keys {
            if key.is_empty() {
                continue;
            }
            if let Some(stack) = self.scope_histories.get(key)
                && let Some(candidate) = stack.iter().rev().find(|id| self.can_request_focus(id))
            {
                return Some(self.descend_remembered_peek(candidate.clone()));
            }
        }
        None
    }

    /// Returns the first focus target for Tab entry into this scope
    /// (Flutter's `findFirstFocus`, `focus_traversal.dart:298-350`): the
    /// scope-remembered focused child when one survives, otherwise the
    /// first traversable ID in effective order.
    #[deprecated(
        note = "no production callers in the workspace; use `remembered_focused_child` with `traversal_ids`, or the `focus_next`/`focus_prev` entry points"
    )]
    #[must_use]
    pub fn find_first_focus(&self) -> Option<String> {
        self.remembered_focused_child()
            .or_else(|| self.traversal_ids().first().map(|id| (*id).to_owned()))
    }

    /// Returns the last focus target for backward Tab entry into this
    /// scope (Flutter's `findLastFocus`, `focus_traversal.dart:323-350`):
    /// the scope-remembered focused child when one survives, otherwise
    /// the last traversable ID in effective order.
    #[deprecated(
        note = "no production callers in the workspace; use `remembered_focused_child` with `traversal_ids`, or the `focus_next`/`focus_prev` entry points"
    )]
    #[must_use]
    pub fn find_last_focus(&self) -> Option<String> {
        self.remembered_focused_child()
            .or_else(|| self.traversal_ids().last().map(|id| (*id).to_owned()))
    }

    /// Returns `true` when `id` sits below `ancestor` in the focus tree.
    pub(crate) fn is_descendant_of(&self, id: &str, ancestor: &str) -> bool {
        self.ancestors(id).contains(&ancestor)
    }

    /// The `parentScope` edge target after `scope_node`.
    ///
    /// Returns the first traversable ID after (`forward`) or before
    /// (`!forward`) the scope node itself in the effective order that
    /// belongs to the scope's parent scope and is not inside
    /// `scope_node`'s subtree.
    ///
    /// Flutter unfocuses the child scope and calls `nextFocus` /
    /// `previousFocus` on the parent scope (`focus_traversal.dart:617-653`),
    /// landing on the node next to the scope, never on the scope entry
    /// itself.
    ///
    /// `None` when the scope has no parent scope or no such neighbor
    /// exists; callers fall back to `closedLoop`, like Flutter.
    pub(crate) fn after_scope_target(&self, scope_node: &str, forward: bool) -> Option<String> {
        let parent_scope = self.parent_of(scope_node)?.to_owned();
        let order: Vec<String> = self
            .sorted_indices()
            .into_iter()
            .map(|index| self.order[index].clone())
            .collect();
        let scope_position = order.iter().position(|id| id == scope_node)?;
        let mut candidates: Box<dyn Iterator<Item = &String>> = if forward {
            Box::new(order[scope_position + 1..].iter())
        } else {
            Box::new(order[..scope_position].iter().rev())
        };
        candidates
            .find(|id| {
                id.as_str() != scope_node
                    && !self.is_descendant_of(id, scope_node)
                    && self.is_descendant_of(id, &parent_scope)
                    && self.is_traversable(id)
            })
            .cloned()
    }

    /// The `parentScope` edge target for a step away from `current`:
    /// the [`Self::after_scope_target`] of `current`'s enclosing scope.
    /// `None` without an enclosing (parented) scope — pure root-level
    /// steps fall back to `closedLoop` in the callers, like Flutter.
    pub(crate) fn parent_scope_edge_target(&self, current: &str, forward: bool) -> Option<String> {
        let scope_node = self.parent_of(current)?;
        self.after_scope_target(scope_node, forward)
    }
}

/// Pushes `child` onto `scope`'s history stack deduped (remove-then-add,
/// Flutter's `_focusedChildren` maintenance, `focus_manager.dart:1231-1235`).
fn push_scope_history(
    histories: &mut std::collections::HashMap<String, Vec<String>>,
    scope: &str,
    child: &str,
) {
    let stack = histories.entry(scope.to_owned()).or_default();
    stack.retain(|existing| existing != child);
    stack.push(child.to_owned());
}

/// Repairs [`FocusScopeState`] parent links from the live hierarchy.
///
/// WP-10/FOK-04: every frame, each bound surface's nearest enclosing
/// surface becomes its registered parent, and stale links (after ECS
/// reparenting or despawn of the enclosing surface) are dropped — so
/// the scope-parent derivation follows reparenting automatically
/// instead of only running on the spawn `Added` pass in
/// `sync_focus_surfaces_system`.
///
/// No-op without both resources. Registered by
/// [`super::AppInteractionUiExt::register_interaction_primitives`]
/// after the spawn sync and before the `InputFocus` mirror.
pub fn sync_focus_tree_links_system(
    map: Option<Res<FocusEntityMap>>,
    mut scope: Option<ResMut<FocusScopeState>>,
    surfaces: Query<(Entity, &FocusSurfaceState, Option<&ChildOf>)>,
    child_ofs: Query<&ChildOf>,
) {
    let (Some(map), Some(scope)) = (map.as_deref(), scope.as_deref_mut()) else {
        return;
    };
    // No snapshot needed: the surfaces/child_ofs queries only read
    // components while the rewrite mutates the (disjoint) scope
    // resource, so the pass iterates the query directly instead of
    // cloning every bound ID into a Vec first.
    for (entity, state, parent) in &surfaces {
        let id = &state.id;
        if map.entity_of(id) != Some(entity) {
            continue;
        }
        // Nearest enclosing surface along the ChildOf chain (skipping
        // plain containers and the surface itself), bounded like
        // every ancestor walk here.
        let desired: Option<String> = parent.and_then(|child_of| {
            self_and_ancestors(child_of.parent(), &child_ofs).find_map(|current| {
                (current != entity)
                    .then(|| map.focus_id_of(current).map(ToOwned::to_owned))
                    .flatten()
            })
        });
        if scope.parent_of(id).map(ToOwned::to_owned) == desired {
            continue;
        }
        scope.parents.retain(|(child, _)| child != id);
        if let Some(parent_id) = desired
            && parent_id != *id
        {
            scope.register_child(id.clone(), parent_id);
        }
    }
}

/// One directional-traversal candidate: traversal index, ID, origin, size.
pub(super) type DirectionalCandidate = (usize, String, Vec2, Vec2);

/// Picks the extreme candidate in `direction` (used with no focused rect):
/// topmost for `Down`, bottommost for `Up`, leftmost for `Right`,
/// rightmost for `Left`; ties keep traversal position.
pub(super) fn extreme_directional_candidate(
    candidates: &[DirectionalCandidate],
    direction: FocusDirection,
) -> Option<String> {
    let key = |c: &DirectionalCandidate| match direction {
        FocusDirection::Down => c.2.y,
        FocusDirection::Up => -(c.2.y + c.3.y),
        FocusDirection::Right => c.2.x,
        FocusDirection::Left => -(c.2.x + c.3.x),
    };
    candidates
        .iter()
        .min_by(|a, b| {
            key(a)
                .partial_cmp(&key(b))
                .unwrap_or(Ordering::Equal)
                .then_with(|| a.0.cmp(&b.0))
        })
        .map(|c| c.1.clone())
}

/// Wrap target for closedLoop-style edges: the farthest center in the
/// requested direction among the candidates other than `current`.
pub(super) fn wrap_directional_candidate(
    candidates: &[DirectionalCandidate],
    direction: FocusDirection,
    current: Option<&str>,
) -> Option<String> {
    let key = |c: &DirectionalCandidate| {
        let center = c.2 + c.3 * 0.5;
        match direction {
            FocusDirection::Down => -center.y,
            FocusDirection::Up => center.y,
            FocusDirection::Right => -center.x,
            FocusDirection::Left => center.x,
        }
    };
    candidates
        .iter()
        .filter(|c| Some(c.1.as_str()) != current)
        .min_by(|a, b| {
            key(a)
                .partial_cmp(&key(b))
                .unwrap_or(Ordering::Equal)
                .then_with(|| a.0.cmp(&b.0))
        })
        .map(|c| c.1.clone())
}

/// Picks the nearest eligible candidate from the focused rect
/// `(origin, size)` in `direction`, or `None` at the edge (no candidate
/// center beyond the focused rect's edge). In-band candidates win.
pub(super) fn pick_directional_candidate(
    candidates: &[DirectionalCandidate],
    direction: FocusDirection,
    current: Option<&str>,
    origin: Vec2,
    size: Vec2,
) -> Option<String> {
    let center = origin + size * 0.5;
    let right = origin.x + size.x;
    let bottom = origin.y + size.y;
    let center_of = |c: &DirectionalCandidate| c.2 + c.3 * 0.5;
    let eligible: Vec<&DirectionalCandidate> = candidates
        .iter()
        .filter(|c| Some(c.1.as_str()) != current)
        .filter(|c| {
            let cc = center_of(c);
            match direction {
                FocusDirection::Down => cc.y >= bottom,
                FocusDirection::Up => cc.y <= origin.y,
                FocusDirection::Right => cc.x >= right,
                FocusDirection::Left => cc.x <= origin.x,
            }
        })
        .collect();
    if eligible.is_empty() {
        return None;
    }
    let in_band: Vec<&DirectionalCandidate> = eligible
        .iter()
        .filter(|c| match direction {
            FocusDirection::Down | FocusDirection::Up => c.2.x < right && c.2.x + c.3.x > origin.x,
            FocusDirection::Left | FocusDirection::Right => {
                c.2.y < bottom && c.2.y + c.3.y > origin.y
            }
        })
        .copied()
        .collect();
    let prefer_band = !in_band.is_empty();
    let pool = if prefer_band { in_band } else { eligible };
    // Closest-edge distance on the cross axis (Flutter's
    // `_horizontal/verticalCompareClosestEdge`).
    let edge_distance = |c: &DirectionalCandidate| {
        let (lo, hi, at) = match direction {
            FocusDirection::Down | FocusDirection::Up => (c.2.x, c.2.x + c.3.x, center.x),
            FocusDirection::Left | FocusDirection::Right => (c.2.y, c.2.y + c.3.y, center.y),
        };
        let coord = if (lo - at).abs() < (hi - at).abs() {
            lo
        } else {
            hi
        };
        (coord - at).abs()
    };
    // Center distances along the main (movement) and cross axes.
    let main_axis = |p: Vec2| match direction {
        FocusDirection::Down | FocusDirection::Up => (p.y - center.y).abs(),
        FocusDirection::Left | FocusDirection::Right => (p.x - center.x).abs(),
    };
    let cross_axis = |p: Vec2| match direction {
        FocusDirection::Down | FocusDirection::Up => (p.x - center.x).abs(),
        FocusDirection::Left | FocusDirection::Right => (p.y - center.y).abs(),
    };
    pool.iter()
        .min_by(|a, b| {
            let (ac, bc) = (center_of(a), center_of(b));
            // Flutter key order (`focus_traversal.dart`): in-band sorts by
            // main-axis center distance, then cross-axis; out-of-band sorts
            // by cross-axis closest edge, then main-axis center distance.
            let primary = if prefer_band {
                main_axis(ac).partial_cmp(&main_axis(bc))
            } else {
                edge_distance(a).partial_cmp(&edge_distance(b))
            }
            .unwrap_or(Ordering::Equal);
            let secondary = if prefer_band {
                cross_axis(ac).partial_cmp(&cross_axis(bc))
            } else {
                main_axis(ac).partial_cmp(&main_axis(bc))
            }
            .unwrap_or(Ordering::Equal);
            primary.then(secondary).then_with(|| a.0.cmp(&b.0))
        })
        .map(|c| c.1.clone())
}

/// Whether `entity` or one of its ancestors carries [`FocusExcluded`]
/// (bounded by the shared ancestor-walk budget).
fn entity_is_focus_excluded(
    entity: Entity,
    excluded: &Query<(), With<FocusExcluded>>,
    parents: &Query<&ChildOf>,
) -> bool {
    self_and_ancestors(entity, parents).any(|current| excluded.get(current).is_ok())
}

/// Makes [`FocusScopeState`] traversal and [`InputFocus`] respect
/// [`FocusExcluded`] subtrees (WP-21-3/C-06 — Flutter's `ExcludeFocus`
/// around hidden `Visibility`/`IndexedStack` children).
///
/// For every bound surface under a marked ancestor (including the
/// surface itself), the scope flags are forced to
/// `canRequestFocus == false` + `skipTraversal == true` on entry. The
/// setters unfocus a held focus toward the previously focused child,
/// like Flutter.
///
/// The flags are restored from the surface's authored state when the
/// mark leaves. Only transitions write, so a host's direct scope flag
/// changes are never fought per frame.
///
/// An [`InputFocus`] pointing into a marked subtree (bound surface or
/// not — design-crate widgets drive it directly) is cleared.
///
/// Registered by `register_interaction_primitives` chained after
/// `mirror_input_focus_system`, so a focus the mirror just published
/// into an excluded subtree is cleared in the same frame and the
/// mirror's loop guard absorbs the clear without resurrecting it.
///
/// Bevy's native tab engine does not read the marker; under it this
/// sync still clears the mirrored `InputFocus`/scope pair.
#[allow(
    clippy::implicit_hasher,
    reason = "the Local HashSet is system-private scratch state, not a caller-facing hasher-generic API"
)]
pub fn sync_focus_excluded_system(
    mut scope: Option<ResMut<FocusScopeState>>,
    mut input_focus: Option<ResMut<InputFocus>>,
    surfaces: Query<(Entity, &FocusSurfaceState)>,
    excluded: Query<(), With<FocusExcluded>>,
    parents: Query<&ChildOf>,
    mut excluded_surfaces: Local<HashSet<Entity>>,
) {
    // Snapshot first: the scope writes below mutate in lockstep with
    // the state reads, and the surface query must stay usable for the
    // stale-entry prune at the end.
    let pending: Vec<(Entity, String, bool, bool)> = surfaces
        .iter()
        .map(|(entity, state)| {
            (
                entity,
                state.id.clone(),
                state.can_request_focus,
                state.skip_traversal,
            )
        })
        .collect();
    if let Some(scope) = scope.as_deref_mut() {
        for (entity, id, can_request, skip) in &pending {
            let is_excluded = entity_is_focus_excluded(*entity, &excluded, &parents);
            if is_excluded && !excluded_surfaces.contains(entity) {
                scope.set_can_request_focus(id, false);
                scope.set_skip_traversal(id, true);
                excluded_surfaces.insert(*entity);
            } else if !is_excluded && excluded_surfaces.remove(entity) {
                scope.set_can_request_focus(id, *can_request);
                scope.set_skip_traversal(id, *skip);
            }
        }
    }
    if let Some(focus) = input_focus.as_deref_mut()
        && let Some(entity) = focus.get()
        && entity_is_focus_excluded(entity, &excluded, &parents)
    {
        focus.clear();
    }
    // Prune surfaces that no longer exist so the local cannot grow
    // without bound over a long-lived app.
    excluded_surfaces.retain(|entity| surfaces.get(*entity).is_ok());
}

/// Moves [`FocusScopeState`] focus on `Tab` / `Shift+Tab`.
///
/// `Tab` focuses the next traversable ID, `Shift+Tab` the previous one, in
/// the effective order of [`FocusScopeState::traversal_policy`]: widget
/// (registration) order by default, geometry-band reading order with
/// [`super::focus::TraversalPolicy::ReadingOrder`] (rects from
/// [`FocusScopeState::set_rect`]), or per-ID order keys with
/// [`super::focus::TraversalPolicy::Ordered`].
///
/// Entries registered via [`FocusScopeState::register_skipped`] are
/// skipped, and [`FocusScopeState::edge_behavior`] decides what happens at
/// the ends. The system is optional-input safe: without a
/// [`FocusScopeState`] resource it does nothing (message reads are still
/// drained).
///
/// Message-routed (WP-10/FOK-03): the step is driven by pressed `Tab`
/// [`KeyboardInput`] events (synthesized from bare `ButtonInput` press
/// edges in headless shapes with no message this frame). This differs
/// from `bevy_input_focus`'s tab observer, which reacts to messages
/// dispatched through the focused entity (requiring the input-dispatch
/// and tab-navigation plugins plus a primary window).
///
/// It works with a bare `ButtonInput<KeyCode>` resource, headless
/// included. See the [`FocusScopeState`] docs for the full split.
///
/// Double-step gate (WP-6/A-10, WP-22-1/F-01, WP-25-3/FOK-18): Bevy owns
/// `Tab`/`Shift+Tab` only when all three conditions hold:
///
/// * The [`NativeTabNavigationActive`] probe is set.
///   [`crate::UiFoundationPlugin`] latches it from whether Bevy's native
///   tab engine (`TabNavigationPlugin` + `InputDispatchPlugin`) is
///   registered.
/// * A primary window is present.
/// * The native engine gathers *from the current focus*
///   ([`TabGroupGatherable::is_gatherable_for`]).
///
/// Plugin presence plus a window is not sufficient for the third
/// condition: upstream `navigate` fails with
/// `NoTabGroups`/`NoFocusableEntities` until a group actually gathers a
/// stop.
///
/// A gathered stop *elsewhere* must also not silence polling for a focus
/// outside every group, which upstream would otherwise jump into a
/// foreign group.
///
/// While all three hold, Bevy's observer (attached to the primary window
/// at `Startup`, fed by dispatch) owns `Tab`/`Shift+Tab` and this system
/// skips stepping entirely; stepping here too would advance focus twice
/// per press.
///
/// Parentless UI root containers carry the materialized root group
/// (F-38), so their focuses gather natively; focuses in roots without one
/// keep polling.
///
/// In every other shape this system is the one stepping engine, including:
///
/// * windowed apps that never registered the engine (the previous
///   window-only gate left those with a dead `Tab`: stepping off, no
///   observer either);
/// * windowed apps whose engine is registered but no group gathers yet
///   (the F-01 default-app shape);
/// * headless hosts whose registered observer has no window to attach
///   to;
/// * stacks with tab navigation but no dispatch to feed it.
///
/// An absent probe resource (this system used standalone without the
/// plugin) steps: the headless-first default. Register
/// [`crate::UiFoundationPlugin`] for the native-owned shapes. Under the
/// native engine the scope is a mirror: Bevy moves `InputFocus`, and
/// `mirror_input_focus_system` follows it into this scope for bound
/// entities. A processed `Tab` press also sets
/// [`FocusScopeState::focus_visible`].
///
/// `Shift+Tab` direction comes from the per-event held-modifier state of
/// the message fold (FOK-05, see `super::focus_keys`): a `Shift` pressed
/// in an earlier frame still counts, and its release clears it.
/// Message-only hosts need no `ButtonInput` snapshot for either.
///
/// Ordering (WP-23-3/FOK-03): traversal is the terminal intent step, so
/// the interaction registration chains this system after the
/// handler/shortcut passes in both engines. A `Tab` that was stopped,
/// shortcut-consumed, or already traversed by the dispatch terminal step
/// (FOK-02) is recorded in [`FocusKeyFrameState`] and never steps here,
/// and suspended dispatch never traverses.
///
/// Stepped results publish to `InputFocus` in the same frame (the
/// mirror's scope-side branch, since the mirror itself now runs before
/// this pass).
pub fn handle_focus_traversal_system(
    mut messages: Option<MessageReader<KeyboardInput>>,
    keyboard: Option<Res<ButtonInput<KeyCode>>>,
    mut scope: Option<ResMut<FocusScopeState>>,
    native_tab_navigation: Option<Res<NativeTabNavigationActive>>,
    suspended: Option<Res<KeyDispatchSuspended>>,
    frame: Option<Res<FocusKeyFrameState>>,
    mut input_focus: Option<ResMut<InputFocus>>,
    map: Option<Res<FocusEntityMap>>,
    gatherable: TabGroupGatherable,
    primary_windows: Query<Entity, With<PrimaryWindow>>,
    focus_entities: Query<(Entity, &FocusId)>,
    mut tracked_modifiers: Local<Modifiers>,
) {
    // Collected (and the reader drained, modifiers folded) before any
    // early return, so a `Tab` message queued while the scope resource
    // is absent can never step focus stale on a later frame, and a
    // modifier release is never missed while gated off.
    let events = collect_pressed_key_events_with_modifiers(
        &mut messages,
        keyboard.as_deref(),
        &mut tracked_modifiers,
    );
    let Some(scope) = scope.as_mut() else {
        return;
    };
    // WP-25-3/FOK-18: the gate is per focused entity — the bound
    // scope focus first (the entity this system would step from),
    // then `InputFocus` (an unbound native stop), with a primary
    // window standing in for no focus (upstream recovers a window
    // focus onto the first gathered stop). A focus outside every
    // group keeps polling even when grouped stops exist elsewhere.
    let bound_current = scope
        .focused
        .as_deref()
        .and_then(|id| bound_entity(map.as_deref(), &focus_entities, id));
    let gate_current = bound_current
        .or_else(|| input_focus.as_deref().and_then(InputFocus::get))
        .filter(|entity| !primary_windows.contains(*entity));
    let native_engine_can_fire = native_tab_navigation.is_some_and(|probe| probe.0)
        && !primary_windows.is_empty()
        && gatherable.is_gatherable_for(gate_current);
    if native_engine_can_fire {
        return;
    }
    let tab_events: Vec<Modifiers> = events
        .iter()
        .filter(|(event, _)| event.key_code == KeyCode::Tab)
        .map(|(_, modifiers)| *modifiers)
        .collect();
    if tab_events.is_empty() {
        return;
    }
    // Keyboard traversal shows the focus indicator (Flutter switches the
    // highlight mode on the key event itself, `focus_manager.dart`
    // `_HighlightModeManager`), whether or not the step moves focus.
    scope.focus_visible = true;
    // WP-23-3/FOK-03: traversal is the terminal intent step. The
    // interaction registration chains this system *after* the
    // handler/shortcut passes (merged interleaved walk on the
    // polling path, the `FocusedInput` bubble on the dispatch
    // path), so the shared frame marks are fresh in both shapes:
    // a `Tab` a focus handler handled or skipped, a consuming
    // shortcut owned, or the dispatch terminal step already
    // traversed (FOK-02) must not step again here. Suspended
    // dispatch likewise never traverses. (Pre-WP-23-3 this system
    // ran first in the chain and the guard was dispatch-only,
    // because the marks were not fresh yet on the polling path —
    // a handled `Tab` still traversed there.)
    if suspended.is_some_and(|suspended| suspended.0) {
        return;
    }
    if frame.as_deref().is_some_and(|frame| {
        frame.stops(KeyCode::Tab)
            || frame.shortcut_consumed(KeyCode::Tab)
            || frame.traversal_consumed(KeyCode::Tab)
    }) {
        return;
    }
    let previous_focused = scope.focused.clone();
    for modifiers in tab_events {
        if modifiers.contains(Modifiers::SHIFT) {
            let _ = scope.focus_prev();
        } else {
            let _ = scope.focus_next();
        }
    }
    // Publish the stepped scope focus to `InputFocus` in the same
    // frame (WP-23-3/FOK-03): traversal now runs after the mirror,
    // so the mirror's scope-side publish would land a frame late.
    // This mirrors `mirror_input_focus_system`'s scope-side branch
    // exactly — bound target set with `FocusCause::Auto`, a cleared
    // scope focus drops a dangling `InputFocus` still pointing at
    // the previously bound entity, unbound IDs never touch it. The
    // mirror's observed-pair guard absorbs the publication next
    // frame without reverting it.
    if let Some(focus) = input_focus.as_deref_mut() {
        if let Some(id) = scope.focused.as_deref() {
            if let Some(entity) = bound_entity(map.as_deref(), &focus_entities, id)
                && focus.get() != Some(entity)
            {
                focus.set(entity, FocusCause::Auto);
            }
        } else {
            let previous_entity = previous_focused
                .as_deref()
                .and_then(|id| bound_entity(map.as_deref(), &focus_entities, id));
            if previous_entity.is_some() && focus.get() == previous_entity {
                focus.clear();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::focus_surface::FocusSurface;
    use crate::UiFoundationPlugin;
    use crate::core::{IntoUiElement, ParentElement};
    use crate::input::FocusScopeState;
    use crate::layout::{FocusExcluded, Visibility};
    use bevy::MinimalPlugins;
    use bevy::app::App;
    use bevy::input_focus::{FocusCause, InputFocus};

    fn focus_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, UiFoundationPlugin));
        app
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on spawned ECS state"
    )]
    fn hidden_visibility_subtree_is_unfocusable_and_traversal_skips_it() {
        // WP-21-3/C-06: a hidden `Visibility` subtree without
        // `maintain_focusability` carries `FocusExcluded`; the scope
        // sync refuses its surface focus and traversal skips it, while
        // the visible sibling stays traversable.
        let mut app = focus_app();
        let (hidden_surface, _visible_surface) = {
            let mut commands = app.world_mut().commands();
            Visibility::new(false)
                .maintain_state(true)
                .child(FocusSurface::new("hidden-field"))
                .spawn_into(&mut commands, None);
            Visibility::new(true)
                .child(FocusSurface::new("visible-field"))
                .spawn_into(&mut commands, None);
            app.world_mut().flush();
            // The surface entities are the wrappers' (grand)children:
            // resolve them through the scope's entity map after a sync.
            app.update();
            let map = app.world().resource::<crate::input::FocusEntityMap>();
            (
                map.entity_of("hidden-field").unwrap(),
                map.entity_of("visible-field").unwrap(),
            )
        };
        let scope = app.world().resource::<FocusScopeState>();
        assert!(
            !scope.can_request_focus("hidden-field"),
            "a hidden subtree without maintain_focusability cannot request focus"
        );
        assert!(
            scope.can_request_focus("visible-field"),
            "the visible sibling stays focusable"
        );
        assert_eq!(
            scope.traversal_ids(),
            vec!["visible-field"],
            "traversal skips the excluded subtree entirely"
        );
        // Direct focus attempts fail on both authorities.
        {
            let mut scope = app.world_mut().resource_mut::<FocusScopeState>();
            assert!(!scope.focus("hidden-field"));
        }
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(hidden_surface, FocusCause::Auto);
        app.update();
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            None,
            "an InputFocus held inside an excluded subtree is cleared"
        );
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on spawned ECS state"
    )]
    fn focus_excluded_toggle_blocks_then_restores_focusability() {
        // Runtime toggle (the indexed-stack pattern): stamping the
        // marker over a focused surface clears the held focus; removing
        // it restores the authored flags without a respawn.
        let mut app = focus_app();
        let (wrapper, surface) = {
            let mut commands = app.world_mut().commands();
            let wrapper = Visibility::new(true)
                .maintain_state(true)
                .maintain_focusability(true)
                .child(FocusSurface::new("field"))
                .spawn_into(&mut commands, None);
            app.world_mut().flush();
            app.update();
            let map = app.world().resource::<crate::input::FocusEntityMap>();
            (wrapper, map.entity_of("field").unwrap())
        };
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(surface, FocusCause::Auto);
        app.update();
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(surface),
            "a maintain_focusability subtree holds focus"
        );
        // Exclude the subtree at runtime.
        app.world_mut().entity_mut(wrapper).insert(FocusExcluded);
        app.update();
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            None,
            "excluding the subtree clears the held focus"
        );
        {
            let scope = app.world().resource::<FocusScopeState>();
            assert!(!scope.can_request_focus("field"));
            assert_eq!(scope.traversal_ids(), Vec::<&str>::new());
        }
        // Restore: authored flags come back.
        app.world_mut()
            .entity_mut(wrapper)
            .remove::<FocusExcluded>();
        app.update();
        let scope = app.world().resource::<FocusScopeState>();
        assert!(
            scope.can_request_focus("field"),
            "removing the marker restores focusability"
        );
        assert_eq!(scope.traversal_ids(), vec!["field"]);
    }
}
