//! Keyboard focus traversal scope state.

use super::focus_tree::{
    DirectionalCandidate, extreme_directional_candidate, pick_directional_candidate,
    wrap_directional_candidate,
};
use crate::core::MAX_ANCESTOR_WALK;
use crate::layout::TextDirection;
use bevy::ecs::resource::Resource;
use bevy::math::Vec2;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

/// Focus transfer behavior at the edges of a [`FocusScopeState`], mirroring
/// Flutter's `TraversalEdgeBehavior`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TraversalEdgeBehavior {
    /// Wrap around to the opposite edge (Flutter's default, `closedLoop`).
    #[default]
    ClosedLoop,
    /// Clear focus when traversing past the last / first entry (`leaveFlutterView`).
    Leave,
    /// Keep the current focus at the edge (`stop`).
    Stop,
    /// Transfer focus to the parent scope at the edge (`parentScope`).
    ///
    /// Requesting the next focus past the last entry of a nested scope
    /// unfocuses that scope and lands on the first traversable node after
    /// the scope in its parent scope, never on the scope entry itself
    /// (WP-10/FOK-04; Flutter `focus_traversal.dart:617-653`). Symmetrically
    /// backwards at the first entry.
    ///
    /// When no enclosing parent scope (or no neighbor in it) exists, Flutter
    /// falls back to `closedLoop` — so does this variant.
    ParentScope,
}

/// Direction of a [`FocusScopeState::focus_in_direction`] move, mirroring
/// Flutter's `TraversalDirection` (`focus_traversal.dart`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FocusDirection {
    /// Move focus to a node above the focused one.
    Up,
    /// Move focus to a node below the focused one.
    Down,
    /// Move focus to a node left of the focused one.
    Left,
    /// Move focus to a node right of the focused one.
    Right,
}

/// How far [`FocusScopeState::unfocus`] clears focus, mirroring Flutter's
/// `UnfocusDisposition`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum UnfocusDisposition {
    /// Clear focus for the current scope (Flutter's default).
    #[default]
    Scope,
    /// Restore focus to the previously focused child, if one is remembered.
    PreviouslyFocusedChild,
    /// Clear focus for the whole view, forgetting the focus history.
    #[deprecated(
        note = "Flutter has no `View` disposition; use `Scope`, which clears the focus history (Scope+Clear)"
    )]
    View,
}

/// Per-node traversal order key, mirroring Flutter's `FocusOrder`
/// (`NumericFocusOrder` / `LexicalFocusOrder` in `focus_traversal.dart`).
///
/// Keys are only comparable within the same variant: Flutter asserts when
/// mixed numeric and lexical keys are sorted together. This string-scope
/// adaptation keeps the sort total instead — numeric keys order before
/// lexical ones — and flags the mix with a `debug_assert`.
#[derive(Debug, Clone, PartialEq)]
pub enum FocusOrderKey {
    /// Orders numerically; lower values traverse first.
    Numeric(f64),
    /// Orders lexically by string; lower values traverse first.
    Lexical(String),
}

impl FocusOrderKey {
    /// Creates a numeric order key.
    #[must_use]
    pub const fn numeric(order: f64) -> Self {
        Self::Numeric(order)
    }

    /// Creates a lexical order key.
    #[must_use]
    pub fn lexical(order: impl Into<String>) -> Self {
        Self::Lexical(order.into())
    }
}

/// Compares two order keys of (normally) the same variant.
fn compare_order_keys(left: &FocusOrderKey, right: &FocusOrderKey) -> Ordering {
    debug_assert_eq!(
        std::mem::discriminant(left),
        std::mem::discriminant(right),
        "FocusOrderKey variants must be comparable; mixing numeric and lexical keys is undefined in Flutter and ordered numeric-first here"
    );
    match (left, right) {
        (FocusOrderKey::Numeric(a), FocusOrderKey::Numeric(b)) => {
            a.partial_cmp(b).unwrap_or(Ordering::Equal)
        }
        (FocusOrderKey::Lexical(a), FocusOrderKey::Lexical(b)) => a.cmp(b),
        (FocusOrderKey::Numeric(_), FocusOrderKey::Lexical(_)) => Ordering::Less,
        (FocusOrderKey::Lexical(_), FocusOrderKey::Numeric(_)) => Ordering::Greater,
    }
}

/// How [`FocusScopeState`] orders IDs for Tab traversal.
///
/// Mirrors Flutter's `FocusTraversalPolicy` family
/// (`WidgetOrderTraversalPolicy`, `ReadingOrderTraversalPolicy`,
/// `OrderedTraversalPolicy`).
///
/// The default is [`TraversalPolicy::WidgetOrder`] — registration order —
/// matching the behavior this scope had before the policy existed. Flutter's
/// own default is reading order, but without entity geometry that order is
/// not computable here, so hosts opt in explicitly.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum TraversalPolicy {
    /// Traversal follows registration ([`FocusScopeState::order`]) order.
    #[default]
    WidgetOrder,
    /// Traversal follows geometry bands: top-to-bottom, then in reading
    /// direction within a horizontal band.
    ///
    /// The rects come from [`FocusScopeState::set_rect`], and the reading
    /// direction from [`FocusScopeState::text_direction`] (WP-10/FOK-05: LTR
    /// left-edge ascending, RTL right-edge descending, mirroring Flutter's
    /// `sortWithDirectionality`, `focus_traversal.dart:1490-1501`). IDs
    /// without a rect keep their widget order as the final block after all
    /// rect-bearing IDs.
    ReadingOrder,
    /// Traversal follows the per-ID [`FocusOrderKey`]s.
    ///
    /// Keyed IDs come first in key order (ties in widget order), then unkeyed
    /// IDs in widget order. This is the secondary policy of this adaptation;
    /// Flutter's `OrderedTraversalPolicy` defaults its secondary to reading
    /// order.
    Ordered {
        /// `(id, key)` pairs in declaration order; first key per ID wins.
        keys: Vec<(String, FocusOrderKey)>,
    },
}

/// Ordered keyboard focus traversal state for a scope (dialog, form, panel).
///
/// IDs are registered in visual or logical order. Traversal methods return
/// `None` when there is no traversable target.
///
/// Forward and backward traversal honor [`Self::skipped`] (Flutter's
/// `skipTraversal`), focusability/exclusion flags, [`Self::edge_behavior`]
/// (sequential) / [`Self::directional_edge_behavior`] (directional), and the
/// effective order from [`Self::traversal_policy`] (widget order by default).
///
/// Parent links ([`Self::register_child`]) model Flutter's focus tree closely
/// enough for ancestor queries: [`Self::has_focus`] is true for the primary
/// focus and all of its ancestors, while [`Self::has_primary_focus`] is true
/// only for the focused node.
///
/// `descendants_are_focusable` / `descendants_are_traversable` exclude whole
/// subtrees just like the corresponding `FocusNode` flags.
///
/// # Relationship to `bevy_input_focus`
///
/// Bevy 0.20.1's entity-based system covers part of this surface.
///
/// Configured with `TabIndex` + `TabGroup`, `TabNavigation` gives entities a
/// tab order (group order, then `TabIndex`, then hierarchy order),
/// sequential-skip via a negative `TabIndex` (direct focusing still allowed),
/// always-wrapping next/previous plus first/last, modal groups that cycle
/// internally, and ancestor checks (`is_focus_within`) over `ChildOf`.
///
/// `DirectionalNavigation` adds arrow/gamepad navigation over entity graphs;
/// this type offers the string-scope analogue instead
/// ([`Self::focus_in_direction`] over rects, filled from bound entities by
/// `sync_focus_rects_system`).
///
/// What Bevy does not provide, and what keeps this model separate:
///
/// - String IDs detached from entities (no `TabGroup` ancestor, window, or
///   spawned node required).
/// - `Leave`/`Stop` edge behavior (Bevy tabbing always wraps).
/// - `canRequestFocus` and the `descendantsAreFocusable` /
///   `descendantsAreTraversable` subtree flags.
/// - A focus-history stack with [`UnfocusDisposition`].
/// - A `ButtonInput` trigger that works headless. Bevy's observer instead
///   needs `KeyboardInput` messages dispatched to a primary window.
///
/// For bound entities the two models stay in sync both ways (FOK-01):
/// [`super::FocusSurface`] spawns a `TabIndex`, and
/// [`super::mirror_input_focus_system`] mirrors focus between this scope and
/// `InputFocus`.
///
/// While the [`super::focus_navigation::NativeTabNavigationActive`] probe
/// reports Bevy's native tab engine registered (tab navigation plus input
/// dispatch) and a primary window exists for its observer, Bevy owns Tab and
/// the scope follows.
///
/// The headless message-routed traversal runs in every other shape (no
/// native engine, headless hosts included; a primary window alone never
/// decides).
///
/// While the probe reports the native engine registered,
/// [`super::sync_focus_tab_indices_system`] also publishes this scope's
/// effective order ([`Self::traversal_ids`]: widget, reading, or ordered
/// policy, lexical keys included) as distinct `TabIndex` ranks on bound
/// surfaces.
///
/// Non-traversable surfaces get `-1`, and explicit builder indices are exempt
/// (WP-21-1/FOK-01), so the native observer steps in the scope's order, not
/// hierarchy order over truncated spawn indices.
///
/// The sequential/directional edge split (FOK-02) applies to this scope's own
/// traversal. Under the native engine, a non-`closedLoop` sequential edge
/// (`leaveFlutterView`/`stop`/`parentScope`) is owned by the foundation
/// dispatch terminal step (WP-23-3), which computes the target from this
/// scope and stops the bubble before the window step.
///
/// Bevy's always-wrapping observer only owns `closedLoop` (Flutter's
/// default), where wrapping is the policy.
///
/// The `Vec` fields are public API, so no derived index (e.g.
/// `HashMap<String, usize>`) is cached on the struct: direct field mutation
/// would silently stale it.
///
/// Indexes are built per call where they pay off ([`Self::set_order`],
/// [`Self::unfocus`]), and ancestor checks walk the parent chain without
/// allocating.
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct FocusScopeState {
    /// Registered focusable IDs in traversal order.
    pub order: Vec<String>,
    /// Currently focused ID, if any.
    pub focused: Option<String>,
    /// Registered IDs that are excluded from Tab traversal
    /// (Flutter's `FocusNode.skipTraversal`).
    pub skipped: Vec<String>,
    /// Behavior when sequential traversal (Tab / Shift+Tab,
    /// [`Self::focus_next`] / [`Self::focus_prev`]) runs past the first or
    /// last entry.
    ///
    /// Mirrors Flutter's `traversalEdgeBehavior`
    /// (`focus_manager.dart:1365`, default `closedLoop`).
    pub edge_behavior: TraversalEdgeBehavior,
    /// Behavior when directional traversal ([`Self::focus_in_direction`])
    /// runs past the edge.
    ///
    /// Mirrors Flutter's `directionalTraversalEdgeBehavior`
    /// (`focus_manager.dart:1366`, default `stop`: directional moves stay at
    /// the edge instead of wrapping like sequential Tab).
    pub directional_edge_behavior: TraversalEdgeBehavior,
    /// Previously focused IDs, most recent last (Flutter's focus history).
    pub history: Vec<String>,
    /// Per-scope focused-child history stacks (WP-10/FOK-04), keyed by
    /// enclosing scope ID — `""` is the root scope — each stack deduped
    /// with the most recent focused child last.
    ///
    /// Mirrors Flutter's `_focusedChildren`, `focus_manager.dart:1409-1411`,
    /// maintained by `_setAsFocusedChildForScope`, `:1231-1235`. The legacy
    /// flat [`Self::history`] stack above stays maintained alongside for
    /// compatibility; [`UnfocusDisposition::PreviouslyFocusedChild`] restores
    /// from the enclosing scope's stack first.
    pub scope_histories: HashMap<String, Vec<String>>,
    /// `(child, parent)` focus-tree links.
    pub parents: Vec<(String, String)>,
    /// IDs that cannot request focus (Flutter's `canRequestFocus: false`).
    pub cannot_request_focus: Vec<String>,
    /// IDs whose descendants cannot request focus
    /// (Flutter's `descendantsAreFocusable: false`).
    pub unfocusable_subtrees: Vec<String>,
    /// IDs whose descendants are excluded from traversal
    /// (Flutter's `descendantsAreTraversable: false`).
    pub untraversable_subtrees: Vec<String>,
    /// Effective traversal order policy (default [`TraversalPolicy::WidgetOrder`]).
    pub traversal_policy: TraversalPolicy,
    /// `(id, origin, size)` geometry used by
    /// [`TraversalPolicy::ReadingOrder`] and [`Self::focus_in_direction`].
    ///
    /// Supplied via [`Self::set_rect`] (hosts read these from layout;
    /// `sync_focus_rects_system` fills them from bound entities'
    /// `ComputedNode` + `UiGlobalTransform`).
    pub rects: Vec<(String, Vec2, Vec2)>,
    /// Focus requests for not-yet-registered IDs, flushed by
    /// [`Self::register`] (Flutter's deferred `requestFocus` for detached
    /// nodes, `focus_manager.dart` marked-for-focus).
    pub pending_focus: Vec<String>,
    /// Registered ID of the enclosing scope node that
    /// [`UnfocusDisposition::Scope`] focuses first when designated.
    ///
    /// Flutter unfocuses to the nearest enclosing `FocusScopeNode`. Without
    /// a designation, `Scope` lands on the first traversable node after the
    /// enclosing scope in its parent scope (the `parentScope` edge target,
    /// WP-10/FOK-04); with neither, it simply clears focus. Hosts designate
    /// via [`Self::set_scope_parent`]; bound surfaces derive their enclosing
    /// scope from the `ChildOf` chain instead (see
    /// `sync_focus_tree_links_system`).
    pub scope_parent: Option<String>,
    /// Reading direction of this scope's subtree root (WP-10/FOK-05).
    ///
    /// Mirrors [`TraversalPolicy::ReadingOrder`] band ordering: LTR picks
    /// left edges ascending, RTL right edges descending (Flutter's ambient
    /// `Directionality` of the traversal group,
    /// `focus_traversal.dart:1490-1501`). Hosts set it directly or via
    /// [`Self::set_text_direction`]; the surface sync derives it from a
    /// top-level surface's `Node.direction`.
    pub text_direction: TextDirection,
    /// Whether the keyboard focus indicator should be shown for the
    /// focused ID (the `FocusHighlightMode` lite of WP-10).
    ///
    /// Mirrors Flutter's `FocusManager.highlightMode`,
    /// `focus_manager.dart:1551-1567`: `true` after keyboard traversal,
    /// `false` after pointer or assistive-technology focus.
    ///
    /// Maintained by the foundation systems (polling traversal, the
    /// `InputFocus` mirror, the accessibility handler, and `FocusSurface`
    /// autofocus); direct [`Self::focus`] calls do not change it.
    pub focus_visible: bool,
    /// Sequential-focus navigation starting point (WP-16/SEM-05).
    ///
    /// The registered ID assistive technology last marked via AccessKit
    /// `SetSequentialFocusNavigationStartingPoint` (the `sortKey` substitute
    /// — AccessKit 0.24 carries no sort key).
    ///
    /// While nothing is focused, sequential traversal resumes after (forward)
    /// or before (backward) this anchor instead of entering at the scope's
    /// remembered child / first or last entry; the anchor itself need not be
    /// traversable. `None` keeps the classic re-entry behaviour.
    pub sequential_focus_starting_point: Option<String>,
}

impl Default for FocusScopeState {
    /// Creates an empty scope with Flutter's edge defaults.
    ///
    /// Sequential traversal wraps (`closedLoop`, `focus_manager.dart:1365`)
    /// while directional traversal stops at the edge (`stop`, `:1366`) — the
    /// split the derived `Default` cannot express from one enum default.
    fn default() -> Self {
        Self {
            order: Vec::new(),
            focused: None,
            skipped: Vec::new(),
            edge_behavior: TraversalEdgeBehavior::ClosedLoop,
            directional_edge_behavior: TraversalEdgeBehavior::Stop,
            history: Vec::new(),
            scope_histories: HashMap::new(),
            parents: Vec::new(),
            cannot_request_focus: Vec::new(),
            unfocusable_subtrees: Vec::new(),
            untraversable_subtrees: Vec::new(),
            traversal_policy: TraversalPolicy::default(),
            rects: Vec::new(),
            pending_focus: Vec::new(),
            scope_parent: None,
            text_direction: TextDirection::Ltr,
            focus_visible: false,
            sequential_focus_starting_point: None,
        }
    }
}

impl FocusScopeState {
    /// Creates an empty focus scope.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a focusable ID at the end of the traversal order.
    ///
    /// Registering an already known ID is a no-op and keeps its position.
    /// A queued [`Self::focus`] request for `id` (see [`Self::pending_focus`])
    /// flushes immediately once the ID is registered.
    pub fn register(&mut self, id: impl Into<String>) {
        let id = id.into();
        if !self.order.iter().any(|existing| existing == &id) {
            self.order.push(id.clone());
            if let Some(position) = self.pending_focus.iter().position(|queued| queued == &id) {
                self.pending_focus.remove(position);
                let _ = self.focus(&id);
            }
        }
    }

    /// Returns `true` when `id` is registered in [`Self::order`].
    #[must_use]
    pub fn is_registered(&self, id: &str) -> bool {
        self.order.iter().any(|existing| existing == id)
    }

    /// Removes `id` from the scope entirely, purging every list that can
    /// mention it.
    ///
    /// That covers traversal order, skipped/flag lists, focus history,
    /// parent links (as child and as parent), reading-order rects,
    /// pending-focus queue, ordered-policy keys, and the scope-parent
    /// designation.
    ///
    /// If `id` held primary focus, focus is restored like
    /// [`UnfocusDisposition::PreviouslyFocusedChild`] over the purged
    /// history. Returns `true` when `id` was registered in [`Self::order`]
    /// (a merely queued or rect-only ID is still purged, but reports
    /// `false`).
    pub fn unregister(&mut self, id: impl Into<String>) -> bool {
        let id = id.into();
        let was_registered = self.order.iter().any(|existing| existing == &id);
        let was_focused = self.focused.as_deref() == Some(id.as_str());
        self.order.retain(|existing| existing != &id);
        self.skipped.retain(|existing| existing != &id);
        self.cannot_request_focus.retain(|existing| existing != &id);
        self.unfocusable_subtrees.retain(|existing| existing != &id);
        self.untraversable_subtrees
            .retain(|existing| existing != &id);
        self.history.retain(|existing| existing != &id);
        self.scope_histories.remove(&id);
        for stack in self.scope_histories.values_mut() {
            stack.retain(|existing| existing != &id);
        }
        self.pending_focus.retain(|existing| existing != &id);
        self.rects.retain(|(rect_id, _, _)| rect_id != &id);
        self.parents
            .retain(|(child, parent)| child != &id && parent != &id);
        if self.scope_parent.as_deref() == Some(id.as_str()) {
            self.scope_parent = None;
        }
        if let TraversalPolicy::Ordered { keys } = &mut self.traversal_policy {
            keys.retain(|(keyed_id, _)| keyed_id != &id);
        }
        if was_focused {
            self.restore_previous_focus();
        }
        was_registered
    }

    /// Records the layout rect of `id` for [`TraversalPolicy::ReadingOrder`]
    /// and [`Self::focus_in_direction`].
    ///
    /// Flutter's reading-order and directional sorts consume `RenderBox`
    /// geometry; in this string scope the host supplies `(origin, size)`
    /// instead (`sync_focus_rects_system` fills these from bound entities'
    /// `ComputedNode`).
    ///
    /// The rect is stored even when `id` is not registered yet, so geometry
    /// may precede [`Self::register`]; returns `true` when `id` is already
    /// registered in [`Self::order`].
    pub fn set_rect(&mut self, id: impl Into<String>, origin: Vec2, size: Vec2) -> bool {
        let id = id.into();
        let registered = self.order.iter().any(|existing| existing == &id);
        if let Some(rect) = self.rects.iter_mut().find(|(rect_id, _, _)| rect_id == &id) {
            rect.1 = origin;
            rect.2 = size;
        } else {
            self.rects.push((id, origin, size));
        }
        registered
    }

    /// Returns the rect recorded for `id` by [`Self::set_rect`], if any.
    #[must_use]
    pub fn rect_of(&self, id: &str) -> Option<(Vec2, Vec2)> {
        self.rects
            .iter()
            .find(|(rect_id, _, _)| rect_id == id)
            .map(|(_, origin, size)| (*origin, *size))
    }

    /// Sets the effective traversal order policy.
    pub fn set_traversal_policy(&mut self, policy: TraversalPolicy) {
        self.traversal_policy = policy;
    }

    /// Sets the subtree-root reading direction used by
    /// [`TraversalPolicy::ReadingOrder`] band ordering (WP-10/FOK-05).
    ///
    /// Mirrors Flutter's ambient `Directionality` of the enclosing traversal
    /// group, `focus_traversal.dart:1463-1465,1496-1499`.
    pub const fn set_text_direction(&mut self, direction: TextDirection) {
        self.text_direction = direction;
    }

    /// Assigns `key` to `id` for [`TraversalPolicy::Ordered`], switching the
    /// policy to `Ordered` when it is not already.
    ///
    /// Mirrors Flutter's `FocusTraversalOrder` widget, which assigns a
    /// `FocusOrder` per subtree.
    ///
    /// Returns `false` when `id` is not registered.
    pub fn set_order_key(&mut self, id: impl Into<String>, key: FocusOrderKey) -> bool {
        let id = id.into();
        if !self.order.iter().any(|existing| existing == &id) {
            return false;
        }
        if matches!(self.traversal_policy, TraversalPolicy::Ordered { .. }) {
            if let TraversalPolicy::Ordered { keys } = &mut self.traversal_policy
                && let Some(existing) = keys.iter_mut().find(|(keyed_id, _)| keyed_id == &id)
            {
                existing.1 = key;
                return true;
            }
            if let TraversalPolicy::Ordered { keys } = &mut self.traversal_policy {
                keys.push((id, key));
            }
        } else {
            self.traversal_policy = TraversalPolicy::Ordered {
                keys: vec![(id, key)],
            };
        }
        true
    }

    /// Designates the registered scope-parent ID that
    /// [`UnfocusDisposition::Scope`] focuses (see [`Self::scope_parent`]).
    ///
    /// Returns `false` when `id` is not registered.
    pub fn set_scope_parent(&mut self, id: impl Into<String>) -> bool {
        let id = id.into();
        if !self.order.iter().any(|existing| existing == &id) {
            return false;
        }
        self.scope_parent = Some(id);
        true
    }

    /// Registers an ID that can be focused programmatically but is skipped by
    /// Tab traversal (Flutter's `skipTraversal`).
    pub fn register_skipped(&mut self, id: impl Into<String>) {
        let id = id.into();
        self.register(id.clone());
        if !self.skipped.iter().any(|existing| existing == &id) {
            self.skipped.push(id);
        }
    }

    /// Registers `id` as a child of `parent` in the focus tree.
    ///
    /// Both IDs are registered. The link powers [`Self::has_focus`],
    /// [`Self::ancestors`], and the inherited subtree flags.
    pub fn register_child(&mut self, id: impl Into<String>, parent: impl Into<String>) {
        let id = id.into();
        let parent = parent.into();
        self.register(id.clone());
        self.register(parent.clone());
        if let Some(link) = self.parents.iter_mut().find(|link| link.0 == id) {
            link.1 = parent;
        } else {
            self.parents.push((id, parent));
        }
    }

    /// Returns the parent of `id` in the focus tree, if one was registered.
    #[must_use]
    pub fn parent_of(&self, id: &str) -> Option<&str> {
        self.parents
            .iter()
            .find(|(child, _)| child.as_str() == id)
            .map(|(_, parent)| parent.as_str())
    }

    /// Returns the ancestors of `id`, nearest parent first
    /// (Flutter's `FocusNode.ancestors`).
    #[must_use]
    pub fn ancestors(&self, id: &str) -> Vec<&str> {
        let mut result = Vec::new();
        let mut current = self.parent_of(id);
        while let Some(parent) = current {
            if result.contains(&parent)
                || result.len() > self.parents.len()
                || result.len() >= MAX_ANCESTOR_WALK
            {
                break;
            }
            result.push(parent);
            current = self.parent_of(parent);
        }
        result
    }

    /// Returns `true` when any ancestor of `id` satisfies `predicate`.
    ///
    /// Walks the parent chain without allocating; the step bound mirrors the
    /// cycle guard in [`Self::ancestors`] — with a cyclic link the walk
    /// revisits nodes, which cannot change the boolean result.
    fn has_ancestor_matching(&self, id: &str, mut predicate: impl FnMut(&str) -> bool) -> bool {
        let mut current = self.parent_of(id);
        let mut steps = 0;
        while let Some(parent) = current {
            if steps > self.parents.len() || steps >= MAX_ANCESTOR_WALK {
                break;
            }
            if predicate(parent) {
                return true;
            }
            steps += 1;
            current = self.parent_of(parent);
        }
        false
    }

    /// Sets whether `id` may request focus (Flutter's `canRequestFocus`).
    ///
    /// Disabling unfocuses first (the flag is set before the unfocus runs,
    /// mirroring `focus_manager.dart`): when `id` has focus — directly or
    /// as an ancestor of the focused node — focus moves to the previously
    /// focused child that can still request focus.
    ///
    /// Returns `false` when `id` is not registered.
    pub fn set_can_request_focus(&mut self, id: &str, can_request: bool) -> bool {
        if !self.order.iter().any(|existing| existing == id) {
            return false;
        }
        let listed = self
            .cannot_request_focus
            .iter()
            .any(|existing| existing == id);
        if !can_request && !listed {
            self.cannot_request_focus.push(id.to_owned());
        } else if can_request && listed {
            self.cannot_request_focus.retain(|existing| existing != id);
        }
        if !can_request && self.has_focus(id) {
            let _ = self.unfocus(UnfocusDisposition::PreviouslyFocusedChild);
        }
        true
    }

    /// Returns `true` when `id` may request focus: it is registered, not
    /// excluded itself, and no ancestor disabled descendant focusability.
    #[must_use]
    pub fn can_request_focus(&self, id: &str) -> bool {
        self.order.iter().any(|existing| existing == id)
            && !self
                .cannot_request_focus
                .iter()
                .any(|existing| existing == id)
            && !self.has_ancestor_matching(id, |ancestor| {
                self.unfocusable_subtrees
                    .iter()
                    .any(|excluded| excluded.as_str() == ancestor)
            })
    }

    /// Sets whether descendants of `id` may request focus
    /// (Flutter's `descendantsAreFocusable`).
    ///
    /// Disabling unfocuses first (the flag is set before the unfocus runs,
    /// mirroring `focus_manager.dart`): when `id` has focus — including
    /// through a focused descendant — focus moves to the previously
    /// focused child that can still request focus.
    ///
    /// Returns `false` when `id` is not registered.
    pub fn set_descendants_focusable(&mut self, id: &str, focusable: bool) -> bool {
        let registered =
            Self::set_subtree_flag(&self.order, &mut self.unfocusable_subtrees, id, !focusable);
        if registered && !focusable && self.has_focus(id) {
            let _ = self.unfocus(UnfocusDisposition::PreviouslyFocusedChild);
        }
        registered
    }

    /// Returns `true` when `id` itself does not disable descendant focusability.
    #[must_use]
    pub fn descendants_are_focusable(&self, id: &str) -> bool {
        !self
            .unfocusable_subtrees
            .iter()
            .any(|existing| existing == id)
    }

    /// Sets whether descendants of `id` take part in Tab traversal
    /// (Flutter's `descendantsAreTraversable`).
    ///
    /// Returns `false` when `id` is not registered.
    pub fn set_descendants_traversable(&mut self, id: &str, traversable: bool) -> bool {
        Self::set_subtree_flag(
            &self.order,
            &mut self.untraversable_subtrees,
            id,
            !traversable,
        )
    }

    /// Returns `true` when `id` itself does not disable descendant traversal.
    #[must_use]
    pub fn descendants_are_traversable(&self, id: &str) -> bool {
        !self
            .untraversable_subtrees
            .iter()
            .any(|existing| existing == id)
    }

    /// Adds or removes `id` from one subtree-exclusion list.
    fn set_subtree_flag(
        order: &[String],
        flags: &mut Vec<String>,
        id: &str,
        excluded: bool,
    ) -> bool {
        if !order.iter().any(|existing| existing == id) {
            return false;
        }
        let listed = flags.iter().any(|existing| existing == id);
        if excluded && !listed {
            flags.push(id.to_owned());
        } else if !excluded && listed {
            flags.retain(|existing| existing != id);
        }
        true
    }

    /// Returns `true` when `id` is reachable by Tab traversal: not skipped
    /// (including via an ancestor's untraversable subtree, see
    /// [`Self::is_skipped`]) and able to request focus.
    #[must_use]
    pub fn is_traversable(&self, id: &str) -> bool {
        !self.is_skipped(id) && self.can_request_focus(id)
    }

    /// Sets or clears `skipTraversal` for a registered ID.
    ///
    /// Returns `false` when `id` is not registered.
    pub fn set_skip_traversal(&mut self, id: &str, skip: bool) -> bool {
        if !self.order.iter().any(|existing| existing == id) {
            return false;
        }
        let already = self.skipped.iter().any(|existing| existing == id);
        if skip && !already {
            self.skipped.push(id.to_owned());
        } else if !skip && already {
            self.skipped.retain(|existing| existing != id);
        }
        true
    }

    /// Returns `true` when `id` is excluded from traversal.
    ///
    /// That is the case when either its own `skipTraversal` flag is set, or
    /// an ancestor disabled descendant traversal (Flutter's `skipTraversal`
    /// getter folds in every ancestor's `!descendantsAreTraversable`).
    #[must_use]
    pub fn is_skipped(&self, id: &str) -> bool {
        self.skipped.iter().any(|existing| existing == id)
            || self.has_ancestor_matching(id, |ancestor| {
                self.untraversable_subtrees
                    .iter()
                    .any(|excluded| excluded.as_str() == ancestor)
            })
    }

    /// Sets the sequential traversal edge behavior (Flutter's
    /// `traversalEdgeBehavior`, `focus_manager.dart:1365`; default
    /// `closedLoop`).
    ///
    /// Directional moves use [`Self::set_directional_edge_behavior`] instead
    /// (FOK-02).
    pub const fn set_edge_behavior(&mut self, behavior: TraversalEdgeBehavior) {
        self.edge_behavior = behavior;
    }

    /// Sets the directional traversal edge behavior (Flutter's
    /// `directionalTraversalEdgeBehavior`, `focus_manager.dart:1366`;
    /// default `stop`).
    ///
    /// Sequential Tab keeps using [`Self::set_edge_behavior`].
    pub const fn set_directional_edge_behavior(&mut self, behavior: TraversalEdgeBehavior) {
        self.directional_edge_behavior = behavior;
    }

    /// Returns the indices of [`Self::order`] in effective traversal order
    /// for [`Self::traversal_policy`].
    ///
    /// Indices, not IDs, so public-field mutation can never stale a cached
    /// permutation.
    pub(crate) fn sorted_indices(&self) -> Vec<usize> {
        match &self.traversal_policy {
            TraversalPolicy::WidgetOrder => (0..self.order.len()).collect(),
            TraversalPolicy::ReadingOrder => self.reading_order_indices(),
            TraversalPolicy::Ordered { keys } => {
                let key_of = |id: &str| {
                    keys.iter()
                        .find(|(keyed_id, _)| keyed_id == id)
                        .map(|(_, key)| key)
                };
                let mut keyed: Vec<usize> = self
                    .order
                    .iter()
                    .enumerate()
                    .filter(|(_, id)| key_of(id).is_some())
                    .map(|(index, _)| index)
                    .collect();
                keyed.sort_by(|&left, &right| {
                    let ordering = match (key_of(&self.order[left]), key_of(&self.order[right])) {
                        (Some(left_key), Some(right_key)) => {
                            compare_order_keys(left_key, right_key)
                        }
                        _ => Ordering::Equal,
                    };
                    ordering.then_with(|| left.cmp(&right))
                });
                let unkeyed: Vec<usize> = self
                    .order
                    .iter()
                    .enumerate()
                    .filter(|(_, id)| key_of(id).is_none())
                    .map(|(index, _)| index)
                    .collect();
                keyed.into_iter().chain(unkeyed).collect()
            }
        }
    }

    /// Returns the registered IDs that participate in traversal, in
    /// effective ([`Self::traversal_policy`]) order.
    #[must_use]
    pub fn traversal_ids(&self) -> Vec<&str> {
        self.sorted_indices()
            .into_iter()
            .filter(|&index| self.is_traversable(&self.order[index]))
            .map(|index| self.order[index].as_str())
            .collect()
    }

    /// Replaces the traversal order with `ids`, keeping only registered IDs and
    /// appending any registered IDs that are missing from `ids`.
    ///
    /// Mirrors Flutter's `FocusTraversalOrder` / `OrderedTraversalPolicy`: the
    /// scope keeps every focusable entry, only their traversal position changes.
    pub fn set_order(&mut self, ids: &[&str]) {
        // Per-call index (see the struct docs): built fresh so direct `order`
        // mutation through the public field can never stale it.
        let registered: HashSet<&str> = self.order.iter().map(String::as_str).collect();
        let mut seen: HashSet<&str> = HashSet::with_capacity(self.order.len());
        let mut next: Vec<String> = Vec::with_capacity(self.order.len());
        for &id in ids {
            if registered.contains(id) && seen.insert(id) {
                next.push(id.to_owned());
            }
        }
        for id in &self.order {
            if seen.insert(id.as_str()) {
                next.push(id.clone());
            }
        }
        self.order = next;
    }

    /// Moves focus to `id` if it is registered and can request focus,
    /// returning `true` on success.
    ///
    /// Skipped IDs can still be focused explicitly, matching Flutter. The
    /// previously focused ID is remembered for
    /// [`UnfocusDisposition::PreviouslyFocusedChild`].
    ///
    /// Focusing an unregistered ID queues the request in
    /// [`Self::pending_focus`] (Flutter's deferred `requestFocus` on a
    /// detached node) and returns `false`; [`Self::register`] flushes it.
    /// A registered ID that cannot request focus is never queued.
    pub fn focus(&mut self, id: &str) -> bool {
        if !self.order.iter().any(|existing| existing == id) {
            if !self.pending_focus.iter().any(|queued| queued == id) {
                self.pending_focus.push(id.to_owned());
            }
            return false;
        }
        if !self.can_request_focus(id) {
            return false;
        }
        self.pending_focus.retain(|queued| queued != id);
        if self.focused.as_deref() != Some(id)
            && let Some(previous) = self.focused.clone()
        {
            self.history.push(previous);
        }
        self.focused = Some(id.to_owned());
        // Per-scope focused-child stacks (WP-10/FOK-04): recording runs
        // on every successful focus, refocusing the same ID dedups in
        // place instead of growing the stack.
        self.record_scope_focus(id);
        true
    }

    /// Clears active focus without unregistering any IDs.
    pub fn blur(&mut self) {
        self.focused = None;
    }

    /// The scope-parent ID [`UnfocusDisposition::Scope`] focuses, when one
    /// was designated via [`Self::set_scope_parent`] and can still request
    /// focus.
    fn valid_scope_parent(&self) -> Option<String> {
        let parent = self.scope_parent.as_ref()?;
        self.can_request_focus(parent).then(|| parent.clone())
    }

    /// Restores the most recent remembered focus that can still request focus,
    /// skipping the outgoing ID itself and entries that became unfocusable.
    ///
    /// Tries the enclosing-scope history, then a focusable ancestor scope and
    /// its remembered leaf, then the flat history. Falls back to the validated
    /// scope parent.
    fn restore_previous_focus(&mut self) {
        let outgoing = self.focused.clone();
        // Enclosing-scope stack first (WP-10/FOK-04; Flutter restores
        // the previously focused child of the enclosing scope,
        // `focus_manager.dart:946-956`); the legacy flat stack below is
        // the fallback for hand-mutated `history` fields.
        if let Some(previous) = self.take_remembered_focus(outgoing.as_deref())
            && Some(previous.as_str()) != outgoing.as_deref()
        {
            self.history.retain(|id| id != &previous);
            self.focused = Some(previous.clone());
            self.record_scope_focus(&previous);
            return;
        }
        // No remembered child in the enclosing scope: Flutter focuses
        // the (nearest focusable) enclosing scope itself
        // (`focus_manager.dart:946-956,1508-1524` — the scope's
        // `_doRequestFocus(findFirstFocus: true)` with no usable
        // `focusedChild` lands on the scope), descended to that
        // scope's remembered leaf when one survives.
        if let Some(outgoing_id) = outgoing.clone()
            && let Some(scope_node) = self
                .ancestors(&outgoing_id)
                .into_iter()
                .map(ToOwned::to_owned)
                .find(|ancestor| self.can_request_focus(ancestor))
        {
            let previous = self.descend_remembered_focus(scope_node, outgoing.as_deref());
            if Some(previous.as_str()) != outgoing.as_deref() {
                self.history.retain(|id| id != &previous);
                self.focused = Some(previous.clone());
                self.record_scope_focus(&previous);
                return;
            }
        }
        while let Some(previous) = self.history.pop() {
            if outgoing.as_deref() == Some(previous.as_str()) {
                continue;
            }
            if self.can_request_focus(&previous) {
                self.focused = Some(previous.clone());
                self.record_scope_focus(&previous);
                return;
            }
        }
        self.focused = self.valid_scope_parent();
    }

    /// Clears focus according to Flutter's [`UnfocusDisposition`], returning
    /// the ID focused afterwards.
    ///
    /// The return is `None` (the false-equivalent) when nothing, or no
    /// nonexistent-then-restorable ID, remains focused.
    ///
    /// `Scope` clears the enclosing scope's focus history plus the legacy
    /// flat stack (Flutter clears `_focusedChildren`,
    /// `focus_manager.dart:932-945`), then focuses the registered
    /// scope-parent designated via [`Self::set_scope_parent`] if any.
    ///
    /// Otherwise it focuses the first traversable node after the enclosing
    /// scope in its parent scope (the `parentScope` edge target,
    /// WP-10/FOK-04), or nothing. `PreviouslyFocusedChild` restores the most
    /// recent history entry that can still request focus, falling back to
    /// `Scope`. `View` is a deprecated alias for `Scope`+Clear.
    #[allow(
        deprecated,
        reason = "`View` is retained as a deprecated Scope+Clear alias and handled here"
    )]
    pub fn unfocus(&mut self, disposition: UnfocusDisposition) -> Option<String> {
        match disposition {
            UnfocusDisposition::Scope | UnfocusDisposition::View => {
                let outgoing = self.focused.clone();
                let scope_key = outgoing
                    .as_deref()
                    .map_or_else(String::new, |id| self.enclosing_scope_of(id));
                if let Some(stack) = self.scope_histories.get_mut(&scope_key) {
                    stack.clear();
                }
                self.history.clear();
                self.focused = self.valid_scope_parent().or_else(|| {
                    outgoing
                        .as_deref()
                        .and_then(|id| self.parent_scope_edge_target(id, true))
                });
                if let Some(focused) = self.focused.clone() {
                    self.record_scope_focus(&focused);
                }
            }
            UnfocusDisposition::PreviouslyFocusedChild => {
                if self.focused.is_some() {
                    self.restore_previous_focus();
                }
            }
        }
        self.focused.clone()
    }

    /// Returns the currently focused ID, if any.
    #[must_use]
    pub fn focused_id(&self) -> Option<&str> {
        self.focused.as_deref()
    }

    /// Returns `true` when `id` currently owns focus.
    #[must_use]
    pub fn is_focused(&self, id: &str) -> bool {
        self.focused.as_deref() == Some(id)
    }

    /// Returns `true` when `id` has primary focus (Flutter's
    /// `FocusNode.hasPrimaryFocus`).
    #[deprecated(note = "exact alias of `is_focused`; use `is_focused`")]
    #[must_use]
    pub fn has_primary_focus(&self, id: &str) -> bool {
        self.is_focused(id)
    }

    /// Returns `true` when `id` is focused or is an ancestor of the focused
    /// node (Flutter's `FocusNode.hasFocus`).
    #[must_use]
    pub fn has_focus(&self, id: &str) -> bool {
        if self.is_focused(id) {
            return true;
        }
        let Some(focused) = self.focused.as_deref() else {
            return false;
        };
        self.has_ancestor_matching(focused, |ancestor| ancestor == id)
    }

    /// Returns the position of the focused ID within [`Self::order`].
    #[must_use]
    pub fn focused_index(&self) -> Option<usize> {
        let focused = self.focused.as_deref()?;
        self.order.iter().position(|id| id == focused)
    }

    /// Moves focus to the next traversable ID.
    ///
    /// Focuses the first traversable ID when nothing is focused yet. At the end,
    /// [`Self::edge_behavior`] decides whether focus wraps, stays, or clears.
    pub fn focus_next(&mut self) -> Option<&str> {
        self.advance(false);
        self.focused.as_deref()
    }

    /// Moves focus to the previous traversable ID.
    ///
    /// Focuses the last traversable ID when nothing is focused yet. At the start,
    /// [`Self::edge_behavior`] decides whether focus wraps, stays, or clears.
    pub fn focus_prev(&mut self) -> Option<&str> {
        self.advance(true);
        self.focused.as_deref()
    }

    /// Focuses the first traversable ID.
    pub fn focus_first(&mut self) -> Option<&str> {
        let first = self.traversal_ids().first().map(|id| (*id).to_owned());
        if let Some(first) = first {
            let _ = self.focus(&first);
        }
        self.focused.as_deref()
    }

    /// Focuses the last traversable ID.
    pub fn focus_last(&mut self) -> Option<&str> {
        let last = self.traversal_ids().last().map(|id| (*id).to_owned());
        if let Some(last) = last {
            let _ = self.focus(&last);
        }
        self.focused.as_deref()
    }

    /// Moves focus to the nearest traversable ID in `direction`, using the
    /// rects recorded via [`Self::set_rect`] (bound entities get theirs
    /// from `sync_focus_rects_system`).
    ///
    /// Mirrors Flutter's directional traversal
    /// (`DirectionalFocusTraversalPolicyMixin`, `focus_traversal.dart`).
    ///
    /// Candidates are the traversable IDs whose center lies beyond the
    /// focused rect's edge in that direction (Flutter's
    /// `_sortAndFilter{Vertically,Horizontally}`). Among them, IDs
    /// intersecting the focused rect's band on the cross axis win, picked by
    /// center distance along the direction (ties: cross-axis distance, then
    /// traversal position).
    ///
    /// Without an in-band candidate, Flutter picks the rect whose closest
    /// edge is nearest horizontally (vertical moves;
    /// `_sortClosestEdgesByDistancePreferHorizontal`) or vertically
    /// (horizontal moves), ties by center distance on the other axis.
    ///
    /// With no focused rect, the extreme rect in the direction is picked
    /// (topmost for `Down`, bottommost for `Up`, leftmost for `Right`,
    /// rightmost for `Left`), like `findFirstFocusInDirection`.
    ///
    /// At the edge, [`Self::directional_edge_behavior`] applies (Flutter's
    /// `directionalTraversalEdgeBehavior`, `focus_manager.dart:1366`,
    /// default `stop` — FOK-02, independent of the sequential
    /// [`Self::edge_behavior`]).
    ///
    /// `Stop` stays, `Leave` clears, `ClosedLoop` wraps to the far side, and
    /// `ParentScope` moves to the first traversable node after the enclosing
    /// scope in its parent scope (falling back to the wrap). Returns the
    /// focused ID afterwards.
    pub fn focus_in_direction(&mut self, direction: FocusDirection) -> Option<&str> {
        let candidates = self.directional_candidates();
        if candidates.is_empty() {
            return self.focused.as_deref();
        }
        let current = self.focused.clone();
        let current_rect = current.as_deref().and_then(|id| self.rect_of(id));
        let target: Option<String> = match current_rect {
            None => extreme_directional_candidate(&candidates, direction),
            Some((origin, size)) => {
                match pick_directional_candidate(
                    &candidates,
                    direction,
                    current.as_deref(),
                    origin,
                    size,
                ) {
                    Some(picked) => Some(picked),
                    None => match self.directional_edge_behavior {
                        TraversalEdgeBehavior::Stop => return self.focused.as_deref(),
                        TraversalEdgeBehavior::Leave => {
                            if let Some(previous) = self.focused.clone() {
                                self.history.push(previous);
                            }
                            self.focused = None;
                            return None;
                        }
                        TraversalEdgeBehavior::ClosedLoop => {
                            wrap_directional_candidate(&candidates, direction, current.as_deref())
                        }
                        TraversalEdgeBehavior::ParentScope => {
                            // Same parent-scope edge target as sequential
                            // traversal (WP-10/FOK-04): the first
                            // traversable node after the enclosing scope
                            // in its parent scope, in the step direction;
                            // falls back to the directional wrap.
                            let forward =
                                matches!(direction, FocusDirection::Down | FocusDirection::Right);
                            current
                                .as_deref()
                                .and_then(|cur| self.parent_scope_edge_target(cur, forward))
                                .or_else(|| {
                                    wrap_directional_candidate(
                                        &candidates,
                                        direction,
                                        current.as_deref(),
                                    )
                                })
                        }
                    },
                }
            }
        };
        if let Some(target) = target {
            let _ = self.focus(&target);
        }
        self.focused.as_deref()
    }

    /// Snapshot of traversable rect-bearing IDs as
    /// `(traversal index, id, origin, size)` for directional picks.
    fn directional_candidates(&self) -> Vec<DirectionalCandidate> {
        self.order
            .iter()
            .enumerate()
            .filter(|(_, id)| self.is_traversable(id))
            .filter_map(|(index, id)| {
                self.rect_of(id)
                    .map(|(origin, size)| (index, id.clone(), origin, size))
            })
            .collect()
    }

    /// Applies one Tab / Shift+Tab step.
    ///
    /// The step positions itself in the full effective order (including
    /// non-traversable IDs), so Tab from an explicitly focused skipped
    /// node lands on its successor/predecessor instead of jumping to the
    /// first/last entry (Flutter keeps the current node in the sorted
    /// descendants for exactly this lookup).
    fn advance(&mut self, backward: bool) {
        // Clone only the target ID: the scan borrows `self`, so it is
        // materialized inside this block before `self` is mutated.
        let next: Option<String> = {
            let order: Vec<String> = self
                .sorted_indices()
                .into_iter()
                .map(|index| self.order[index].clone())
                .collect();
            let first_traversable = order.iter().find(|id| self.is_traversable(id)).cloned();
            let last_traversable = order
                .iter()
                .rev()
                .find(|id| self.is_traversable(id))
                .cloned();
            let current = self
                .focused
                .as_deref()
                .and_then(|focused| order.iter().position(|id| id == focused));
            match current {
                None => {
                    // No current focus in the order: the sequential-
                    // focus starting point (WP-16/SEM-05) resumes
                    // traversal right after/before the anchor when one
                    // is recorded (AccessKit: "pressing Tab moves to
                    // the next element following this one"); else
                    // re-enter the scope-remembered focused child when
                    // one survives (Flutter `findFirstFocus`/
                    // `findLastFocus`, `focus_traversal.dart:298-350` —
                    // WP-10/FOK-04), else the first/last traversable.
                    let anchored = self
                        .sequential_focus_starting_point
                        .as_deref()
                        .and_then(|anchor| order.iter().position(|id| id == anchor))
                        .and_then(|anchor_index| {
                            if backward {
                                order[..anchor_index]
                                    .iter()
                                    .rev()
                                    .find(|id| self.is_traversable(id))
                                    .cloned()
                            } else {
                                order[anchor_index + 1..]
                                    .iter()
                                    .find(|id| self.is_traversable(id))
                                    .cloned()
                            }
                        });
                    anchored
                        .or_else(|| self.remembered_focused_child())
                        .or(if backward {
                            last_traversable
                        } else {
                            first_traversable
                        })
                }
                Some(index) => {
                    let scanned = if backward {
                        order[..index]
                            .iter()
                            .rev()
                            .find(|id| self.is_traversable(id))
                            .cloned()
                    } else {
                        order[index + 1..]
                            .iter()
                            .find(|id| self.is_traversable(id))
                            .cloned()
                    };
                    match scanned {
                        Some(found) => Some(found),
                        None => match self.edge_behavior {
                            TraversalEdgeBehavior::ClosedLoop => {
                                if backward {
                                    last_traversable
                                } else {
                                    first_traversable
                                }
                            }
                            TraversalEdgeBehavior::Leave => None,
                            TraversalEdgeBehavior::Stop => Some(order[index].clone()),
                            TraversalEdgeBehavior::ParentScope => {
                                // Flutter `parentScope` (focus_traversal.dart
                                // :617-653, WP-10/FOK-04): unfocus the child
                                // scope and land on the first traversable
                                // node after it in the parent scope — never
                                // on the scope entry itself. No valid
                                // parent scope (or no neighbor in it)
                                // falls back to closedLoop, like Flutter.
                                let current_id = order[index].clone();
                                self.parent_scope_edge_target(&current_id, !backward).or(
                                    if backward {
                                        last_traversable
                                    } else {
                                        first_traversable
                                    },
                                )
                            }
                        },
                    }
                }
            }
        };
        if self.focused != next
            && let Some(previous) = self.focused.clone()
        {
            self.history.push(previous);
        }
        self.focused = next;
        if let Some(focused) = self.focused.clone() {
            self.record_scope_focus(&focused);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::focus_navigation::NativeTabNavigationActive;
    use super::{
        FocusDirection, FocusOrderKey, FocusScopeState, TraversalEdgeBehavior, TraversalPolicy,
        UnfocusDisposition,
    };
    use bevy::MinimalPlugins;
    use bevy::app::App;
    use bevy::ecs::hierarchy::ChildOf;
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
    use bevy::input_focus::InputDispatchPlugin;
    use bevy::input_focus::tab_navigation::{TabGroup, TabIndex, TabNavigationPlugin};
    use bevy::input_focus::{FocusCause, InputFocus, InputFocusPlugin};
    use bevy::math::Vec2;
    use bevy::window::{PrimaryWindow, Window};

    /// With the native engine registered (tab navigation + dispatch)
    /// and a primary window present, the probe reports the engine
    /// active and Bevy's observer owns Tab: one press advances
    /// `InputFocus` exactly once (first tab stop -> second) and the
    /// foundation scope — which the gate makes skip polling — does
    /// not step at all. Without the gate this press would
    /// double-step the scope (WP-6/A-10: the gate is the plugin
    /// probe conjoined with the window, not the window alone).
    #[test]
    fn native_tab_navigation_probe_gates_foundation_tab_polling() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::input::InputPlugin,
            InputFocusPlugin,
            InputDispatchPlugin,
            TabNavigationPlugin,
            crate::UiFoundationPlugin,
        ));
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        let group = app.world_mut().spawn(TabGroup::new(0)).id();
        let first = app.world_mut().spawn((TabIndex(0), ChildOf(group))).id();
        let second = app.world_mut().spawn((TabIndex(1), ChildOf(group))).id();
        let _third = app.world_mut().spawn((TabIndex(2), ChildOf(group))).id();
        // First update runs Startup (Bevy attaches its tab observer to
        // the primary window) and resolves initial focus.
        app.update();

        {
            let mut scope = app.world_mut().resource_mut::<FocusScopeState>();
            scope.register("first");
            scope.register("second");
            scope.register("third");
            assert!(scope.focus("first"));
        }
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(first, FocusCause::Navigated);

        // One real Tab press through the standard message path: the
        // input plugin records ButtonInput, dispatch bubbles the
        // FocusedInput to the window observer, and Update runs the
        // (gated) foundation traversal system.
        assert!(
            app.world_mut()
                .write_message(KeyboardInput {
                    key_code: KeyCode::Tab,
                    logical_key: Key::Tab,
                    state: ButtonState::Pressed,
                    text: None,
                    repeat: false,
                    window,
                })
                .is_some()
        );
        app.update();

        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(second),
            "Bevy tab navigation advances exactly one stop"
        );
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("first"),
            "the probe gate stops foundation polling from double-stepping"
        );
        assert_eq!(
            app.world().resource::<NativeTabNavigationActive>(),
            &NativeTabNavigationActive(true),
            "TabNavigationPlugin was registered before the foundation plugin, so the build-time probe latches on"
        );
    }

    /// WP-22-1/F-01 gate half: the native engine is registered and a
    /// primary window exists, but *no* `TabGroup` gathers a stop (the
    /// root group spawned on the window at `Startup` gathers nothing —
    /// the scope stops are not window descendants), so upstream's
    /// observer fails with `NoTabGroups` and can never step. Polling
    /// must stay the one stepping engine here: gating on probe+window
    /// alone was the dead-Tab default-app shape.
    #[test]
    fn engine_without_gatherable_group_keeps_polling_active() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::input::InputPlugin,
            InputFocusPlugin,
            InputDispatchPlugin,
            TabNavigationPlugin,
            crate::UiFoundationPlugin,
        ));
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        // First update runs Startup (root group spawn + observer attach).
        app.update();
        assert!(
            app.world().get::<TabGroup>(window).is_some(),
            "the root TabGroup is on the window, but gathers nothing yet"
        );
        assert_eq!(
            app.world().resource::<NativeTabNavigationActive>(),
            &NativeTabNavigationActive(true),
            "engine registered: the probe half of the gate holds"
        );
        {
            let mut scope = app.world_mut().resource_mut::<FocusScopeState>();
            scope.register("name");
            scope.register("email");
        }
        let send_tab = |app: &mut App, state: ButtonState| {
            assert!(
                app.world_mut()
                    .write_message(KeyboardInput {
                        key_code: KeyCode::Tab,
                        logical_key: Key::Tab,
                        state,
                        text: None,
                        repeat: false,
                        window,
                    })
                    .is_some()
            );
            app.update();
        };
        send_tab(&mut app, ButtonState::Pressed);
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("name"),
            "polling steps the scope while no group gathers (F-01)"
        );
        send_tab(&mut app, ButtonState::Released);
        send_tab(&mut app, ButtonState::Pressed);
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("email"),
            "exactly one polling step per press, no upstream double-step"
        );
    }

    /// The old primary-window gate's dead-Tab case (A-10): a primary
    /// window exists but nobody registered `TabNavigationPlugin`, so
    /// Bevy's observer can never fire — the probe now reports the
    /// native engine absent and foundation polling steps exactly once.
    #[test]
    fn primary_window_without_tab_navigation_plugin_still_polls() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::UiFoundationPlugin));
        app.insert_resource(bevy::input::ButtonInput::<KeyCode>::default());
        // A primary window is present (the old gate's trigger) but no
        // TabNavigationPlugin was ever registered.
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        {
            let mut scope = app.world_mut().resource_mut::<FocusScopeState>();
            scope.register("name");
            scope.register("email");
        }
        assert_eq!(
            app.world().resource::<NativeTabNavigationActive>(),
            &NativeTabNavigationActive(false),
            "no native tab engine: the probe stays off despite the window"
        );
        app.world_mut()
            .resource_mut::<bevy::input::ButtonInput<KeyCode>>()
            .press(KeyCode::Tab);
        app.update();
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("name"),
            "foundation polling is the one stepping engine here"
        );
        assert!(app.world().resource::<FocusScopeState>().focus_visible);
    }

    /// Probe latch fix (the A-02 pattern applied to focus, WP-6): the
    /// foundation plugin built *before* the native tab engine latches
    /// the probe off in `build`; `finish` — which real runners call
    /// before the first frame — re-evaluates it against the final
    /// plugin set. The engine is both halves (tab navigation *and*
    /// input dispatch), so both must arrive late.
    #[test]
    fn probe_refreshes_in_finish_when_tab_navigation_arrives_late() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::UiFoundationPlugin));
        assert_eq!(
            app.world().resource::<NativeTabNavigationActive>(),
            &NativeTabNavigationActive(false),
            "build-time probe: no native tab engine yet"
        );
        app.add_plugins((TabNavigationPlugin, InputDispatchPlugin));
        assert_eq!(
            app.world().resource::<NativeTabNavigationActive>(),
            &NativeTabNavigationActive(false),
            "still latched until finish re-evaluates"
        );
        app.finish();
        assert_eq!(
            app.world().resource::<NativeTabNavigationActive>(),
            &NativeTabNavigationActive(true),
            "finish sees the final plugin set"
        );
    }

    /// Headless variant (WP-6 acceptance): the native engine is
    /// registered, but with no primary window upstream's `Startup`
    /// setup has no entity to attach the tab observer to — it can
    /// never fire. Foundation polling must therefore still step,
    /// exactly once per press (gating on the probe alone would leave
    /// headless `Tab` dead, the mirror image of the old window gate).
    #[test]
    fn headless_tab_navigation_without_window_still_polls_once_per_press() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::input::InputPlugin,
            InputFocusPlugin,
            InputDispatchPlugin,
            TabNavigationPlugin,
            crate::UiFoundationPlugin,
        ));
        {
            let mut scope = app.world_mut().resource_mut::<FocusScopeState>();
            scope.register("name");
            scope.register("email");
        }
        assert_eq!(
            app.world().resource::<NativeTabNavigationActive>(),
            &NativeTabNavigationActive(true),
            "the native engine is registered, but no window exists"
        );
        // Send real Tab presses through the message path (the input
        // plugin owns `ButtonInput` clearing between frames, so direct
        // resource presses would be wiped before `Update`). The dummy
        // entity stands in for the message's window field only — it
        // deliberately carries no `PrimaryWindow`, so upstream's
        // observer is attached nowhere and dispatch goes nowhere.
        let not_a_window = app.world_mut().spawn_empty().id();
        let send_key = |app: &mut App, state: ButtonState| {
            assert!(
                app.world_mut()
                    .write_message(KeyboardInput {
                        key_code: KeyCode::Tab,
                        logical_key: Key::Tab,
                        state,
                        text: None,
                        repeat: false,
                        window: not_a_window,
                    })
                    .is_some()
            );
        };
        send_key(&mut app, ButtonState::Pressed);
        app.update();
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("name"),
            "polling steps exactly once with no window to observe on"
        );
        send_key(&mut app, ButtonState::Released);
        send_key(&mut app, ButtonState::Pressed);
        app.update();
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("email"),
            "second press, second single step"
        );
    }

    /// Window present and `TabNavigationPlugin` registered, but no
    /// `InputDispatchPlugin` to feed its observer: the observer can
    /// never fire, so polling remains the one stepping engine (the
    /// shape the Md3 traversal gate covers from its side).
    #[test]
    fn window_with_tab_navigation_but_no_dispatch_still_polls() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TabNavigationPlugin,
            crate::UiFoundationPlugin,
        ));
        app.insert_resource(bevy::input::ButtonInput::<KeyCode>::default());
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        {
            let mut scope = app.world_mut().resource_mut::<FocusScopeState>();
            scope.register("name");
            scope.register("email");
        }
        assert_eq!(
            app.world().resource::<NativeTabNavigationActive>(),
            &NativeTabNavigationActive(false),
            "no dispatch: the native engine cannot fire, probe stays off"
        );
        app.world_mut()
            .resource_mut::<bevy::input::ButtonInput<KeyCode>>()
            .press(KeyCode::Tab);
        app.update();
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("name"),
            "foundation polling is the one stepping engine here"
        );
    }

    fn scope_with(ids: &[&str]) -> FocusScopeState {
        let mut scope = FocusScopeState::new();
        for id in ids {
            scope.register(*id);
        }
        scope
    }

    #[test]
    fn reading_order_policy_sorts_by_geometry_bands() {
        let mut scope = scope_with(&["c", "b", "a"]);
        assert_eq!(
            scope.traversal_ids(),
            vec!["c", "b", "a"],
            "widget order default"
        );
        assert!(scope.set_rect("a", Vec2::new(0.0, 0.0), Vec2::new(10.0, 10.0)));
        assert!(scope.set_rect("b", Vec2::new(20.0, 0.0), Vec2::new(10.0, 10.0)));
        assert!(scope.set_rect("c", Vec2::new(0.0, 20.0), Vec2::new(10.0, 10.0)));
        scope.set_traversal_policy(TraversalPolicy::ReadingOrder);
        assert_eq!(scope.traversal_ids(), vec!["a", "b", "c"]);
        assert_eq!(scope.focus_next(), Some("a"));
        assert_eq!(scope.focus_next(), Some("b"));
        assert_eq!(scope.focus_next(), Some("c"));
    }

    #[test]
    fn sequential_focus_starting_point_anchors_unfocused_traversal() {
        // WP-16/SEM-05: with nothing focused, Tab resumes after the
        // AccessKit starting-point anchor instead of entering at the
        // first entry; Shift+Tab resumes before it.
        let mut scope = scope_with(&["a", "b", "c", "d"]);
        scope.sequential_focus_starting_point = Some("b".to_owned());
        assert_eq!(
            scope.focus_next(),
            Some("c"),
            "Tab resumes after the anchor"
        );

        let mut scope = scope_with(&["a", "b", "c", "d"]);
        scope.sequential_focus_starting_point = Some("c".to_owned());
        assert_eq!(
            scope.focus_prev(),
            Some("b"),
            "Shift+Tab resumes before the anchor"
        );

        // An anchor at the last entry has no successor: the classic
        // re-entry (first traversable) applies.
        let mut scope = scope_with(&["a", "b"]);
        scope.sequential_focus_starting_point = Some("b".to_owned());
        assert_eq!(scope.focus_next(), Some("a"));
    }

    #[test]
    fn reading_order_policy_mirrors_bands_in_rtl() {
        // Flutter `ReadingOrderTraversalPolicy` sorts each horizontal
        // band with directionality (`sortWithDirectionality`,
        // `focus_traversal.dart:1490-1501`): LTR left edges ascending,
        // RTL right edges descending (WP-10/FOK-05). Rect-less IDs
        // keep widget order as the final block in both directions.
        let mut scope = scope_with(&["left", "mid", "right", "below", "norect"]);
        assert!(scope.set_rect("left", Vec2::new(0.0, 0.0), Vec2::new(10.0, 10.0)));
        assert!(scope.set_rect("mid", Vec2::new(20.0, 0.0), Vec2::new(10.0, 10.0)));
        assert!(scope.set_rect("right", Vec2::new(40.0, 0.0), Vec2::new(10.0, 10.0)));
        assert!(scope.set_rect("below", Vec2::new(0.0, 20.0), Vec2::new(10.0, 10.0)));
        scope.set_traversal_policy(TraversalPolicy::ReadingOrder);
        assert_eq!(
            scope.traversal_ids(),
            vec!["left", "mid", "right", "below", "norect"],
            "LTR band: left-to-right, then the next band, rect-less last"
        );
        scope.set_text_direction(crate::layout::TextDirection::Rtl);
        assert_eq!(
            scope.traversal_ids(),
            vec!["right", "mid", "left", "below", "norect"],
            "RTL band: right-to-left within the band, bands stay top-to-bottom"
        );
    }

    #[test]
    fn ordered_policy_sorts_by_keys_then_widget_order() {
        let mut scope = scope_with(&["a", "b", "c"]);
        assert!(scope.set_order_key("c", FocusOrderKey::numeric(1.0)));
        assert!(scope.set_order_key("b", FocusOrderKey::numeric(2.0)));
        assert_eq!(scope.traversal_ids(), vec!["c", "b", "a"], "unkeyed last");

        let mut lexical = scope_with(&["a", "b", "c"]);
        lexical.set_traversal_policy(TraversalPolicy::Ordered {
            keys: vec![
                ("b".to_owned(), FocusOrderKey::lexical("first")),
                ("a".to_owned(), FocusOrderKey::lexical("second")),
            ],
        });
        assert_eq!(lexical.traversal_ids(), vec!["b", "a", "c"]);
        assert!(!lexical.set_order_key("missing", FocusOrderKey::numeric(0.0)));
    }

    #[test]
    fn tab_from_skipped_node_lands_on_next_traversable() {
        let mut scope = scope_with(&["a", "b", "c"]);
        scope.register_skipped("b");
        assert!(
            scope.focus("b"),
            "explicit focus on a skipped node is allowed"
        );
        assert_eq!(
            scope.focus_next(),
            Some("c"),
            "successor, not a wrap to first"
        );
        assert!(scope.focus("b"));
        assert_eq!(
            scope.focus_prev(),
            Some("a"),
            "predecessor, not a wrap to last"
        );
    }

    #[test]
    fn is_skipped_includes_ancestor_untraversable_subtree() {
        let mut scope = FocusScopeState::new();
        scope.register_child("field", "panel");
        assert!(scope.set_descendants_traversable("panel", false));
        assert!(
            scope.is_skipped("field"),
            "ancestor excludes the descendant"
        );
        assert!(!scope.is_skipped("panel"));
        assert!(!scope.is_traversable("field"));
        assert!(
            scope.can_request_focus("field"),
            "still explicitly focusable"
        );
        assert!(scope.focus("field"));
        scope.register("other");
        assert_eq!(
            scope.focus_next(),
            Some("panel"),
            "panel itself stays traversable; only its descendants are excluded"
        );
        assert_eq!(scope.focus_next(), Some("other"));
    }

    #[test]
    fn disabling_focusability_unfocuses_and_restores_previous() {
        let mut scope = scope_with(&["a", "b"]);
        assert!(scope.focus("a"));
        assert!(scope.focus("b"));
        assert!(scope.set_can_request_focus("b", false));
        assert_eq!(scope.focused_id(), Some("a"), "previous restored");
        assert!(!scope.focus("b"));

        let mut tree = FocusScopeState::new();
        tree.register_child("field", "panel");
        tree.register("other");
        assert!(tree.focus("field"));
        assert!(tree.focus("other"));
        assert!(tree.focus("field"));
        assert!(tree.set_descendants_focusable("panel", false));
        assert_eq!(
            tree.focused_id(),
            Some("panel"),
            "per-scope history (WP-10/FOK-04): the enclosing scope has no \
             previous distinct child, so PreviouslyFocusedChild falls back \
             to the scope itself (Flutter `focus_manager.dart:898-902,946-956`), \
             not the flat-history `other`"
        );
        assert!(!tree.can_request_focus("field"));
    }

    #[test]
    fn unfocus_scope_clears_history_and_focuses_scope_parent() {
        let mut scope = scope_with(&["form", "field"]);
        assert!(scope.set_scope_parent("form"));
        assert!(!scope.set_scope_parent("missing"));
        assert!(scope.focus("form"));
        assert!(scope.focus("field"));
        assert_eq!(
            scope.unfocus(UnfocusDisposition::Scope),
            Some("form".to_owned()),
            "scope disposition focuses the designated scope-parent"
        );
        assert_eq!(scope.history.len(), 0);
        scope.blur();
        assert_eq!(
            scope.unfocus(UnfocusDisposition::Scope),
            Some("form".to_owned())
        );
        let mut bare = scope_with(&["only"]);
        assert!(bare.focus("only"));
        assert_eq!(
            bare.unfocus(UnfocusDisposition::PreviouslyFocusedChild),
            None,
            "no history and no scope-parent clears focus"
        );
    }

    #[test]
    #[allow(
        deprecated,
        reason = "verifies the deprecated View alias behaves as Scope+Clear"
    )]
    fn view_is_scope_plus_clear_alias() {
        let mut scope = scope_with(&["form", "field"]);
        assert!(scope.set_scope_parent("form"));
        assert!(scope.focus("form"));
        assert!(scope.focus("field"));
        assert_eq!(
            scope.unfocus(UnfocusDisposition::View),
            Some("form".to_owned())
        );
        assert_eq!(scope.history.len(), 0);
    }

    #[test]
    fn previously_focused_child_skips_unfocusable_history() {
        let mut scope = scope_with(&["a", "b", "c"]);
        assert!(scope.focus("a"));
        assert!(scope.focus("b"));
        assert!(scope.focus("c"));
        assert!(scope.set_can_request_focus("b", false));
        assert_eq!(
            scope.focused_id(),
            Some("c"),
            "disabling a sibling does not move focus"
        );
        assert_eq!(
            scope.unfocus(UnfocusDisposition::PreviouslyFocusedChild),
            Some("a".to_owned()),
            "history entry b is skipped because it can no longer request focus"
        );
    }

    #[test]
    fn unregister_purges_every_list_and_restores_focus() {
        let mut scope = scope_with(&["a", "b"]);
        assert!(scope.focus("a"));
        assert!(scope.focus("b"));
        assert!(scope.unregister("b"));
        assert_eq!(scope.order, vec!["a"]);
        assert_eq!(
            scope.focused_id(),
            Some("a"),
            "focus restored from purged history"
        );
        assert!(!scope.history.contains(&"b".to_owned()));

        let mut rich = FocusScopeState::new();
        rich.register_child("child", "parent");
        rich.skipped.push("child".to_owned());
        rich.cannot_request_focus.push("child".to_owned());
        rich.unfocusable_subtrees.push("child".to_owned());
        rich.untraversable_subtrees.push("child".to_owned());
        rich.history.push("child".to_owned());
        rich.pending_focus.push("child".to_owned());
        assert!(rich.set_rect("child", Vec2::ZERO, Vec2::ONE));
        assert!(rich.set_order_key("parent", FocusOrderKey::numeric(1.0)));
        assert!(rich.unregister("child"));
        assert!(!rich.order.contains(&"child".to_owned()));
        assert!(!rich.skipped.contains(&"child".to_owned()));
        assert!(!rich.cannot_request_focus.contains(&"child".to_owned()));
        assert!(!rich.unfocusable_subtrees.contains(&"child".to_owned()));
        assert!(!rich.untraversable_subtrees.contains(&"child".to_owned()));
        assert!(!rich.history.contains(&"child".to_owned()));
        assert!(!rich.pending_focus.contains(&"child".to_owned()));
        assert!(rich.rect_of("child").is_none());
        assert!(
            rich.parents
                .iter()
                .all(|(c, p)| c != "child" && p != "child")
        );
        assert!(
            !rich.unregister("child"),
            "second unregister reports not registered"
        );
    }

    #[test]
    fn pending_focus_flushes_on_register_and_purges_on_unregister() {
        let mut scope = FocusScopeState::new();
        assert!(
            !scope.focus("x"),
            "unregistered focus queues instead of focusing"
        );
        assert_eq!(scope.pending_focus, vec!["x"]);
        assert!(
            !scope.focus("x"),
            "duplicate queue entries are deduplicated"
        );
        assert_eq!(scope.pending_focus.len(), 1);
        scope.register("y");
        assert_eq!(
            scope.focused_id(),
            None,
            "unrelated registration does not flush"
        );
        scope.register("x");
        assert_eq!(
            scope.focused_id(),
            Some("x"),
            "registration flushes the queued focus"
        );
        assert_eq!(scope.pending_focus.len(), 0);

        let mut ghost = FocusScopeState::new();
        assert!(!ghost.focus("ghost"));
        assert!(!ghost.unregister("ghost"));
        assert_eq!(ghost.pending_focus.len(), 0);
        ghost.register("ghost");
        assert_eq!(
            ghost.focused_id(),
            None,
            "purged queue does not resurrect focus"
        );
    }

    #[test]
    fn parent_scope_edge_lands_after_scope_in_parent_scope() {
        // Flutter `traversalEdgeBehavior: parentScope`
        // (focus_traversal.dart:617-653, WP-10/FOK-04): at the edge of a
        // nested scope, focus unfocuses the child scope and lands on
        // the first traversable node after it in the parent scope —
        // never on the scope entry (`panel`) itself.
        let mut scoped = FocusScopeState::new();
        scoped.register_child("before", "form");
        scoped.register_child("panel", "form");
        scoped.register_child("a", "panel");
        scoped.register_child("b", "panel");
        scoped.register_child("after", "form");
        scoped.register("form");
        scoped.register_skipped("form");
        scoped.set_order(&["before", "panel", "a", "b", "after", "form"]);
        scoped.set_edge_behavior(TraversalEdgeBehavior::ParentScope);
        assert!(scoped.focus("b"));
        assert_eq!(
            scoped.focus_next(),
            Some("after"),
            "forward edge lands on the node after the inner scope in the outer scope"
        );

        // Backward arrangement: the inner entries sit first in flat
        // order so the backward scan finds nothing and the edge fires.
        let mut backward = FocusScopeState::new();
        backward.register_child("before", "form");
        backward.register_child("panel", "form");
        backward.register_child("a", "panel");
        backward.register_child("b", "panel");
        backward.register_child("after", "form");
        backward.register("form");
        backward.register_skipped("form");
        backward.set_order(&["a", "b", "before", "panel", "after", "form"]);
        backward.set_edge_behavior(TraversalEdgeBehavior::ParentScope);
        assert!(backward.focus("a"));
        assert_eq!(
            backward.focus_prev(),
            Some("before"),
            "backward edge lands on the node before the inner scope in the outer scope"
        );
    }

    #[test]
    fn parent_scope_without_parent_scope_falls_back_into_the_scope() {
        // No enclosing parent scope above `panel`: Flutter falls back
        // to closedLoop within the scope (focus_traversal.dart:625-630),
        // wrapping to the scope's first/last entry — not the scope
        // entry itself (WP-10/FOK-04).
        let mut scoped = FocusScopeState::new();
        scoped.register_child("a", "panel");
        scoped.register_child("b", "panel");
        scoped.register("panel");
        scoped.set_order(&["a", "panel", "b"]);
        scoped.set_edge_behavior(TraversalEdgeBehavior::ParentScope);
        assert!(scoped.focus("b"));
        assert_eq!(
            scoped.focus_next(),
            Some("a"),
            "forward edge wraps inside the scope (closedLoop fallback)"
        );
        assert!(scoped.focus("a"));
        assert_eq!(
            scoped.focus_prev(),
            Some("b"),
            "backward edge wraps inside the scope (closedLoop fallback)"
        );
    }

    #[test]
    fn parent_scope_without_parent_falls_back_to_closed_loop() {
        let mut scope = scope_with(&["a", "b"]);
        scope.set_edge_behavior(TraversalEdgeBehavior::ParentScope);
        assert!(scope.focus("b"));
        assert_eq!(
            scope.focus_next(),
            Some("a"),
            "no parent link: Flutter falls back to closedLoop"
        );
        assert!(scope.focus("a"));
        assert_eq!(scope.focus_prev(), Some("b"));
    }

    #[test]
    fn focus_in_direction_prefers_the_focused_band() {
        // Flutter `_findNextFocusInDirection` (focus_traversal.dart:811+):
        // in-band candidates (x-overlapping for vertical moves) win over
        // nearer out-of-band ones.
        let mut scope = FocusScopeState::new();
        for id in ["top", "below-left", "below-mid", "below-right", "far-mid"] {
            scope.register(id);
        }
        scope.set_rect("top", Vec2::new(50.0, 0.0), Vec2::new(40.0, 20.0));
        scope.set_rect("below-left", Vec2::new(0.0, 30.0), Vec2::new(40.0, 20.0));
        scope.set_rect("below-mid", Vec2::new(55.0, 60.0), Vec2::new(30.0, 20.0));
        scope.set_rect("below-right", Vec2::new(100.0, 30.0), Vec2::new(40.0, 20.0));
        scope.set_rect("far-mid", Vec2::new(55.0, 200.0), Vec2::new(30.0, 20.0));
        assert!(scope.focus("top"));
        assert_eq!(
            scope.focus_in_direction(FocusDirection::Down),
            Some("below-mid"),
            "nearest in-band center below (y=70) beats the nearer out-of-band rows"
        );
        assert_eq!(
            scope.focus_in_direction(FocusDirection::Down),
            Some("far-mid"),
            "continuing down stays in the column"
        );
    }

    #[test]
    fn focus_in_direction_out_of_band_uses_closest_edge() {
        let mut scope = FocusScopeState::new();
        for id in ["cur", "near-left", "lower-right"] {
            scope.register(id);
        }
        scope.set_rect("cur", Vec2::new(0.0, 0.0), Vec2::new(20.0, 20.0));
        scope.set_rect("near-left", Vec2::new(-60.0, 30.0), Vec2::new(20.0, 20.0));
        scope.set_rect("lower-right", Vec2::new(30.0, 100.0), Vec2::new(20.0, 20.0));
        assert!(scope.focus("cur"));
        // Both candidates are out of the x-band. Flutter's
        // _sortClosestEdgesByDistancePreferHorizontal compares the closest
        // horizontal edge to the focused center x=10: near-left's right
        // edge (-40) is 50 away, lower-right's left edge (30) is 20 away.
        assert_eq!(
            scope.focus_in_direction(FocusDirection::Down),
            Some("lower-right")
        );
    }

    #[test]
    fn focus_in_direction_out_of_band_tie_prefers_main_axis_nearest_down() {
        // Issue #43: both candidates share the closest horizontal edge
        // (x=30, 20 from the focused center x=10), so Flutter's
        // `_sortClosestEdgesByDistancePreferHorizontal` secondary key —
        // main-axis (vertical) center distance — decides: near (20)
        // beats far (190), even though far's center is nearer on the
        // cross axis (25 vs 55) and far registered first.
        let mut scope = FocusScopeState::new();
        for id in ["cur", "far", "near"] {
            scope.register(id);
        }
        scope.set_rect("cur", Vec2::ZERO, Vec2::splat(20.0));
        scope.set_rect("far", Vec2::new(30.0, 190.0), Vec2::new(10.0, 20.0));
        scope.set_rect("near", Vec2::new(30.0, 20.0), Vec2::new(70.0, 20.0));
        assert!(scope.focus("cur"));
        assert_eq!(scope.focus_in_direction(FocusDirection::Down), Some("near"));
    }

    #[test]
    fn focus_in_direction_out_of_band_tie_prefers_main_axis_nearest_up() {
        // Mirrored issue geometry: same closest-edge tie (x=30, 20 from
        // the focused center x=10) with both candidates above.
        let mut scope = FocusScopeState::new();
        for id in ["cur", "far-up", "near-up"] {
            scope.register(id);
        }
        scope.set_rect("cur", Vec2::new(0.0, 200.0), Vec2::splat(20.0));
        scope.set_rect("far-up", Vec2::new(30.0, 10.0), Vec2::new(10.0, 20.0));
        scope.set_rect("near-up", Vec2::new(30.0, 180.0), Vec2::new(70.0, 20.0));
        assert!(scope.focus("cur"));
        assert_eq!(
            scope.focus_in_direction(FocusDirection::Up),
            Some("near-up")
        );
    }

    #[test]
    fn focus_in_direction_out_of_band_tie_prefers_main_axis_nearest_right() {
        // Transposed issue geometry: same closest vertical edge tie
        // (y=30, 20 from the focused center y=10), candidates right.
        let mut scope = FocusScopeState::new();
        for id in ["cur", "far-right", "near-right"] {
            scope.register(id);
        }
        scope.set_rect("cur", Vec2::ZERO, Vec2::splat(20.0));
        scope.set_rect("far-right", Vec2::new(190.0, 30.0), Vec2::new(20.0, 10.0));
        scope.set_rect("near-right", Vec2::new(20.0, 30.0), Vec2::new(20.0, 70.0));
        assert!(scope.focus("cur"));
        assert_eq!(
            scope.focus_in_direction(FocusDirection::Right),
            Some("near-right")
        );
    }

    #[test]
    fn focus_in_direction_out_of_band_tie_prefers_main_axis_nearest_left() {
        // Transposed and mirrored: same closest vertical edge tie
        // (y=30, 20 from the focused center y=10), candidates left.
        let mut scope = FocusScopeState::new();
        for id in ["cur", "far-left", "near-left"] {
            scope.register(id);
        }
        scope.set_rect("cur", Vec2::new(200.0, 0.0), Vec2::splat(20.0));
        scope.set_rect("far-left", Vec2::new(10.0, 30.0), Vec2::new(20.0, 10.0));
        scope.set_rect("near-left", Vec2::new(180.0, 30.0), Vec2::new(20.0, 70.0));
        assert!(scope.focus("cur"));
        assert_eq!(
            scope.focus_in_direction(FocusDirection::Left),
            Some("near-left")
        );
    }

    #[test]
    fn focus_in_direction_in_band_tie_still_prefers_cross_axis_nearest() {
        // In-band stays `_sortByDistancePreferVertical`: primary
        // main-axis center distance, secondary cross-axis. Both
        // in-band candidates tie at 50 vertically, so the nearer one
        // horizontally (registered second) wins, and the nearer
        // out-of-band candidate still loses to the band.
        let mut scope = FocusScopeState::new();
        for id in ["cur", "in-cross-far", "in-cross-near", "out-near"] {
            scope.register(id);
        }
        scope.set_rect("cur", Vec2::new(50.0, 0.0), Vec2::new(40.0, 20.0));
        scope.set_rect("in-cross-far", Vec2::new(50.0, 50.0), Vec2::new(10.0, 20.0));
        scope.set_rect(
            "in-cross-near",
            Vec2::new(55.0, 50.0),
            Vec2::new(30.0, 20.0),
        );
        scope.set_rect("out-near", Vec2::new(120.0, 25.0), Vec2::new(20.0, 20.0));
        assert!(scope.focus("cur"));
        assert_eq!(
            scope.focus_in_direction(FocusDirection::Down),
            Some("in-cross-near")
        );
    }

    #[test]
    fn focus_in_direction_out_of_band_primary_edge_decides() {
        // Primary key alone decides: the edge-nearer candidate wins
        // even though it is much farther along the main axis (190 vs
        // 20) and registered second.
        let mut scope = FocusScopeState::new();
        for id in ["cur", "edge-far-main-near", "edge-near-main-far"] {
            scope.register(id);
        }
        scope.set_rect("cur", Vec2::ZERO, Vec2::splat(20.0));
        scope.set_rect(
            "edge-far-main-near",
            Vec2::new(20.0, 60.0),
            Vec2::new(20.0, 10.0),
        );
        scope.set_rect(
            "edge-near-main-far",
            Vec2::new(190.0, 25.0),
            Vec2::new(20.0, 10.0),
        );
        assert!(scope.focus("cur"));
        assert_eq!(
            scope.focus_in_direction(FocusDirection::Right),
            Some("edge-near-main-far")
        );
    }

    #[test]
    fn focus_in_direction_without_focus_picks_the_extreme_rect() {
        let mut scope = FocusScopeState::new();
        scope.register("bottom");
        scope.register("top");
        scope.set_rect("bottom", Vec2::new(0.0, 100.0), Vec2::new(10.0, 10.0));
        scope.set_rect("top", Vec2::new(0.0, 0.0), Vec2::new(10.0, 10.0));
        // Flutter findFirstFocusInDirection: down -> topmost,
        // up -> bottommost (focus_traversal.dart:772-804).
        assert_eq!(scope.focus_in_direction(FocusDirection::Down), Some("top"));
        scope.blur();
        assert_eq!(scope.focus_in_direction(FocusDirection::Up), Some("bottom"));
        scope.blur();
        assert_eq!(
            scope.focus_in_direction(FocusDirection::Right),
            Some("bottom"),
            "equal lefts keep traversal order"
        );
    }

    #[test]
    fn focus_in_direction_edges_follow_directional_edge_behavior() {
        let mut scope = FocusScopeState::new();
        scope.register_child("only", "panel");
        scope.register("panel");
        scope.set_rect("only", Vec2::new(0.0, 0.0), Vec2::new(10.0, 10.0));
        scope.set_rect("panel", Vec2::new(0.0, 50.0), Vec2::new(10.0, 10.0));
        scope.set_directional_edge_behavior(TraversalEdgeBehavior::ParentScope);
        assert!(scope.focus("panel"));
        assert_eq!(
            scope.focus_in_direction(FocusDirection::Down),
            Some("only"),
            "panel has no parent entry: parentScope falls back to the closedLoop wrap"
        );
        assert!(scope.focus("only"));
        // panel sits below "only" and is in-band, so this is a normal step.
        assert_eq!(
            scope.focus_in_direction(FocusDirection::Down),
            Some("panel")
        );

        let mut edges = FocusScopeState::new();
        edges.register("a");
        edges.register("b");
        edges.set_rect("a", Vec2::new(0.0, 0.0), Vec2::new(10.0, 10.0));
        edges.set_rect("b", Vec2::new(0.0, 50.0), Vec2::new(10.0, 10.0));
        edges.set_directional_edge_behavior(TraversalEdgeBehavior::Stop);
        assert!(edges.focus("b"));
        assert_eq!(
            edges.focus_in_direction(FocusDirection::Down),
            Some("b"),
            "stop keeps focus at the edge"
        );
        edges.set_directional_edge_behavior(TraversalEdgeBehavior::ClosedLoop);
        assert_eq!(
            edges.focus_in_direction(FocusDirection::Down),
            Some("a"),
            "closedLoop wraps to the far side"
        );
        edges.set_directional_edge_behavior(TraversalEdgeBehavior::Leave);
        assert!(edges.focus("b"));
        assert_eq!(
            edges.focus_in_direction(FocusDirection::Down),
            None,
            "leave clears focus at the edge"
        );
        edges.set_directional_edge_behavior(TraversalEdgeBehavior::ParentScope);
        edges.register_child("a", "b");
        assert!(edges.focus("a"));
        assert_eq!(
            edges.focus_in_direction(FocusDirection::Up),
            Some("b"),
            "parentScope at the edge moves to the parent entry"
        );
    }

    #[test]
    fn edge_defaults_split_sequential_wrap_from_directional_stop() {
        // Flutter `FocusScopeNode` defaults (focus_manager.dart:1365-1366):
        // sequential `traversalEdgeBehavior = closedLoop`, directional
        // `directionalTraversalEdgeBehavior = stop` (FOK-02).
        let mut scope = FocusScopeState::new();
        assert_eq!(scope.edge_behavior, TraversalEdgeBehavior::ClosedLoop);
        assert_eq!(scope.directional_edge_behavior, TraversalEdgeBehavior::Stop);
        scope.register("a");
        scope.register("b");
        scope.set_rect("a", Vec2::new(0.0, 0.0), Vec2::new(10.0, 10.0));
        scope.set_rect("b", Vec2::new(0.0, 50.0), Vec2::new(10.0, 10.0));
        assert!(scope.focus("b"));
        assert_eq!(
            scope.focus_in_direction(FocusDirection::Down),
            Some("b"),
            "directional default stop stays at the edge"
        );
        assert_eq!(
            scope.focus_next(),
            Some("a"),
            "sequential default closedLoop wraps from the same edge"
        );
        // The setters are independent: stopping sequential Tab does not
        // change the (default stop) directional side either way, and
        // opting directional into closedLoop leaves sequential alone.
        scope.set_edge_behavior(TraversalEdgeBehavior::Stop);
        scope.set_directional_edge_behavior(TraversalEdgeBehavior::ClosedLoop);
        assert!(scope.focus("b"));
        assert_eq!(
            scope.focus_in_direction(FocusDirection::Down),
            Some("a"),
            "explicit directional closedLoop wraps"
        );
        assert!(scope.focus("b"));
        assert_eq!(scope.focus_next(), Some("b"), "sequential stop still stays");
    }

    #[test]
    fn polling_tab_sets_focus_visible() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::UiFoundationPlugin));
        app.insert_resource(bevy::input::ButtonInput::<KeyCode>::default());
        {
            let mut scope = app.world_mut().resource_mut::<FocusScopeState>();
            scope.register("name");
            scope.register("email");
        }
        app.world_mut()
            .resource_mut::<bevy::input::ButtonInput<KeyCode>>()
            .press(KeyCode::Tab);
        app.update();
        let scope = app.world().resource::<FocusScopeState>();
        assert_eq!(scope.focused_id(), Some("name"));
        assert!(
            scope.focus_visible,
            "keyboard polling traversal shows the focus indicator"
        );
    }

    /// Without a primary window the gate stays open: the existing
    /// headless polling behaviour (bare `ButtonInput`, foundation
    /// plugin only) still traverses the scope.
    #[test]
    fn headless_tab_polling_still_traverses() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::UiFoundationPlugin));
        app.insert_resource(bevy::input::ButtonInput::<KeyCode>::default());
        {
            let mut scope = app.world_mut().resource_mut::<FocusScopeState>();
            scope.register("name");
            scope.register("email");
        }
        app.world_mut()
            .resource_mut::<bevy::input::ButtonInput<KeyCode>>()
            .press(KeyCode::Tab);
        app.update();
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("name")
        );
    }

    /// WP-10/FOK-03: traversal is message-routed — a bare `Tab`
    /// `KeyboardInput` message (no `ButtonInput` press edge) steps
    /// focus, and a `Shift` press in the same message batch makes it
    /// backward (Flutter dispatches key events, not polls).
    #[test]
    fn tab_keyboard_message_steps_focus_without_button_input_press() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::UiFoundationPlugin));
        app.add_message::<KeyboardInput>();
        {
            let mut scope = app.world_mut().resource_mut::<FocusScopeState>();
            scope.register("name");
            scope.register("email");
        }
        let tab_message = |key_code| KeyboardInput {
            key_code,
            logical_key: Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: bevy::ecs::entity::Entity::PLACEHOLDER,
        };
        app.world_mut().write_message(tab_message(KeyCode::Tab));
        app.update();
        let scope = app.world().resource::<FocusScopeState>();
        assert_eq!(
            scope.focused_id(),
            Some("name"),
            "Tab message steps forward"
        );
        assert!(scope.focus_visible, "message traversal shows the indicator");

        app.world_mut()
            .write_message(tab_message(KeyCode::ShiftLeft));
        app.world_mut().write_message(tab_message(KeyCode::Tab));
        app.update();
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("email"),
            "Shift+Tab messages step backward (closedLoop wrap)"
        );
    }

    /// WP-21-1/FOK-05: `Shift+Tab` direction comes from the folded
    /// message-stream modifier state — a `Shift` press delivered in an
    /// earlier frame (no `ButtonInput` snapshot presses at all) still
    /// counts, and its release message clears it.
    #[test]
    fn shift_tab_uses_shift_pressed_in_an_earlier_frame() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::UiFoundationPlugin));
        app.add_message::<KeyboardInput>();
        {
            let mut scope = app.world_mut().resource_mut::<FocusScopeState>();
            scope.register("name");
            scope.register("email");
        }
        let key_message = |key_code, state| KeyboardInput {
            key_code,
            logical_key: Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
            state,
            text: None,
            repeat: false,
            window: bevy::ecs::entity::Entity::PLACEHOLDER,
        };
        app.update();
        app.world_mut()
            .write_message(key_message(KeyCode::ShiftLeft, ButtonState::Pressed));
        app.update();
        app.world_mut()
            .write_message(key_message(KeyCode::Tab, ButtonState::Pressed));
        app.update();
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("email"),
            "earlier-frame Shift makes Tab step backward to the last entry"
        );

        app.world_mut()
            .write_message(key_message(KeyCode::ShiftLeft, ButtonState::Released));
        app.update();
        app.world_mut()
            .write_message(key_message(KeyCode::Tab, ButtonState::Pressed));
        app.update();
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("name"),
            "the release message clears Shift; Tab wraps forward again"
        );
    }
}
