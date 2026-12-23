//! Entity binding for [`FocusScopeState`]: the [`FocusSurface`] element.
//!
//! The string scope ([`super::FocusScopeState`]) tracks focus by string ID
//! without entities. This module is the thin binding between that scope and
//! Bevy's entity-based [`InputFocus`] (WP-10, findings F-05-lite, F-09,
//! SEM-03 — `plans/found-motion-gestures-a11y.md`), modeled on Flutter's
//! `Focus` widget (`focus_scope.dart`):
//!
//! * Spawning a [`FocusSurface`] puts a [`FocusId`], a
//!   [`FocusSurfaceState`], and a Bevy `TabIndex` on the entity. The index
//!   is derived by `super::focus_navigation::derived_tab_index`: explicit
//!   [`FocusSurface::tab_index`] > `skip_traversal` ⇒ `-1` > numeric
//!   [`FocusSurface::order_key`] > `0`. An explicit index also marks the
//!   surface exempt from rank ownership.
//! * The builder's [`FocusSurface::tab_group`] option adds a `TabGroup`: the
//!   surface then groups its descendants. Bevy excludes `TabGroup` entities
//!   themselves from tab stops, so a group surface is traversable only over
//!   its subtree.
//! * An `Added` sync registers the ID in the scope (applying the
//!   focusability/traversal builder flags) and records the ID ↔ entity pair
//!   in [`FocusEntityMap`]. A component remove/despawn hook unregisters
//!   again, so the scope and the map can never leak a despawned surface.
//! * `autofocus(bool)` mirrors Flutter's `Focus.autofocus`
//!   (`focus_scope.dart:206-216`): on the first sync it requests focus only
//!   when the *enclosing* scope has no focused child yet, then sets both the
//!   scope and [`InputFocus`] (when that resource exists).
//! * The autofocus gate matches Flutter's `_Autofocus.applyIfValid`, which
//!   checks `scope.focusedChild == null` (`focus_manager.dart:152-170`):
//!   nested scopes autofocus independently, while top-level surfaces keep
//!   first-wins.
//! * Mirroring is bidirectional (FOK-01) in one system,
//!   [`mirror_input_focus_system`]:
//!   * It focuses the bound ID whenever [`InputFocus`] points at a bound
//!     entity.
//!   * It writes `InputFocus::set(.., FocusCause::Auto)` when the scope's
//!     focused ID changes programmatically (`scope.focus(..)`, headless
//!     polling steps, …).
//!   * One shared last-synced-pair baseline serves both directions: neither
//!     side reverts the other, and an external `InputFocus::clear()` is not
//!     re-pushed.
//!   * Unbound entities are never counteracted. Widgets that drive
//!     [`InputFocus`] directly, as the design-system crates do heavily,
//!     stay authoritative for themselves.
//! * A `FocusGained` observer maintains the scope's `focus_visible`
//!   highlight flag from [`FocusCause`]: keyboard navigation shows the
//!   indicator, pointer presses hide it (Flutter's
//!   `FocusHighlightMode.traditional` vs `touch`,
//!   `focus_manager.dart:1551-1567`).
//! * The reverse sync's `Auto` cause leaves the flag untouched, matching
//!   direct `scope.focus(..)` calls.
//! * While Bevy's `TabNavigationPlugin` is registered, its observer stays
//!   authoritative for `Tab`, and the mirror above keeps the string scope in
//!   step. The foundation polling traversal is gated by the
//!   [`super::NativeTabNavigationActive`] probe (see
//!   [`super::handle_focus_traversal_system`] and
//!   [`super::focus_navigation`]).
//! * One authority, one order (WP-21-1/FOK-01): while the probe reports the
//!   native engine registered, [`super::sync_focus_tab_indices_system`]
//!   publishes the scope's effective traversal order (widget, reading, or
//!   ordered, lexical keys included) as distinct `TabIndex` ranks on bound
//!   surfaces and `-1` on non-traversable ones.
//! * It updates those ranks when registration, policy, flags, or layout
//!   rects change; explicit builder indices are exempt.
//! * Because surfaces spawn their `TabIndex`, Bevy tabbing lands on them
//!   without host wiring once a `TabGroup` ancestor gathers them
//!   (WP-22-1/F-01 + WP-25-3/F-38). The interaction registrations spawn the
//!   non-modal root group on the primary window at `Startup`, which gathers
//!   window-parented subtrees, and materialize the same root group on
//!   parentless UI root containers, which the window group cannot reach.
//! * A subtree outside every `Node` root still needs a real group ancestor
//!   (a group container entity, or an enclosing surface built with
//!   [`FocusSurface::tab_group`]) for Bevy's gathering to walk. Its focuses
//!   stay on the fallback engines per the per-entity gate, WP-25-3/FOK-18.
//! * Until a group gathers the current focus, the polling traversal runs as
//!   the one stepping engine (gated by
//!   [`super::TabGroupGatherable::is_gatherable_for`]) and its steps publish
//!   to `InputFocus` when bound. Without the plugin (headless hosts
//!   included) it always does.

use super::focus::{FocusOrderKey, FocusScopeState};
use super::focus_dispatch::{WindowTabCorrection, apply_window_tab_correction};
use super::focus_navigation::{derived_tab_index, enclosing_scope_has_focused_child};
use super::shortcuts::FocusId;
use crate::core::{
    AnyUiElement, IntoUiElement, ParentElement, Styled, UiStyle, logical_rect_with_scale,
    self_and_ancestors,
};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::observer::On;
use bevy::ecs::query::{Added, Changed};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Local, Query, Res, ResMut};
use bevy::ecs::world::DeferredWorld;
use bevy::input_focus::tab_navigation::{TabGroup, TabIndex};
use bevy::input_focus::{FocusCause, FocusGained, InputFocus};
use bevy::ui::{ComputedNode, InlineDirection, Node, UiGlobalTransform};
use std::collections::HashMap;
use std::fmt;

/// Binding state carried by every [`FocusSurface`] entity.
///
/// The `id` registered in [`FocusScopeState`] and recorded in
/// [`FocusEntityMap`]; it is authoritative for the binding (the sibling
/// [`FocusId`] component mirrors it at spawn for query/gating
/// compatibility, e.g. [`super::Shortcuts::focus_id`] surfaces).
///
/// Removal hooks unregister the ID from the scope and the map (guarded by
/// map ownership: if a newer surface replaced this entity for the same ID,
/// removing the stale one leaves the binding alone).
///
/// Runtime mutation is supported for the `id` and the focusability /
/// traversal flags: a `Changed` pass in [`sync_focus_surfaces_system`]
/// unregisters the previous ID (when this entity still owns it) and
/// registers the new state — including the sibling [`FocusId`] mirror —
/// but never re-fires autofocus.
///
/// One spawn-time derivation is *not* recomputed on mutation: which
/// surfaces carry an explicit builder `TabIndex` (see `ExplicitTabIndex`)
/// is fixed at spawn, and clearing a previously set `order_key` at runtime
/// is not supported (setting or changing a key is).
///
/// The spawned `TabIndex` value itself is only the initial derivation:
/// while Bevy's native tab engine is registered,
/// [`super::sync_focus_tab_indices_system`] republishes the scope's
/// effective traversal order as distinct ranks on non-explicit surfaces
/// (FOK-01).
// No `Eq`: the optional `FocusOrderKey` carries an `f64` numeric order
// (Flutter's `NumericFocusOrder`), which has no total equality.
#[derive(Component, Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "autofocus/skip_traversal/descendants_*/can_request_focus are independent Flutter Focus flags (focus_scope.dart) carried as pub fields for the sync pass; the builder exposes each as its own setter"
)]
#[component(
    on_remove = unregister_focus_surface,
    on_despawn = unregister_focus_surface
)]
pub struct FocusSurfaceState {
    /// String ID this surface is registered under in [`FocusScopeState`].
    pub id: String,
    /// Whether the first sync should autofocus (see the module docs).
    pub autofocus: bool,
    /// Whether the ID registers as skipped by Tab traversal
    /// (Flutter's `skipTraversal`).
    pub skip_traversal: bool,
    /// Whether descendants may request focus
    /// (Flutter's `descendantsAreFocusable`, default `true`).
    pub descendants_focusable: bool,
    /// Whether descendants take part in Tab traversal
    /// (Flutter's `descendantsAreTraversable`, default `true`).
    pub descendants_traversable: bool,
    /// Whether this surface itself may request focus
    /// (Flutter's `canRequestFocus`, default `true`).
    pub can_request_focus: bool,
    /// Explicit Flutter `FocusOrder` key (`NumericFocusOrder` /
    /// `LexicalFocusOrder`, `focus_traversal.dart:1847,1884`), when the
    /// builder set one. Applied to the string scope's ordered policy
    /// at sync; a numeric key also derives the spawned `TabIndex`
    /// (see [`FocusSurface::order_key`]).
    pub order_key: Option<FocusOrderKey>,
}

/// Marks a surface whose Bevy `TabIndex` was set explicitly by the host
/// (builder [`FocusSurface::tab_index`]).
///
/// [`super::sync_focus_tab_indices_system`] owns the `TabIndex` of every
/// bound surface under the native tab engine, publishing the scope's
/// effective traversal order.
///
/// Marked surfaces are left untouched: an explicit index is the host taking
/// responsibility for that stop's position relative to the ranked ones.
/// Spawn-derived indices (skip traversal, numeric order key, default) are
/// not marked.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ExplicitTabIndex;

/// Unregisters a removed/despawned [`FocusSurfaceState`] from the scope and
/// the map, and clears [`InputFocus`] if it pointed at the entity.
///
/// Runs from both the `on_remove` and `on_despawn` hooks (whichever path a
/// removal takes); every step is idempotent, so a double run is harmless.
/// The ownership guard keeps a stale surface (its ID was re-bound to a
/// newer entity) from unregistering the replacement's binding.
fn unregister_focus_surface(mut world: DeferredWorld, context: HookContext) {
    let entity = context.entity;
    let Some(id) = world
        .get::<FocusSurfaceState>(entity)
        .map(|state| state.id.clone())
    else {
        return;
    };
    // No map: the Added sync never ran (or the plugin stack is partial),
    // so there is no newer binding to protect — best-effort cleanup of a
    // possibly hand-registered ID still applies below.
    let owns_binding = world
        .get_resource::<FocusEntityMap>()
        .is_none_or(|map| map.entity_of(&id) == Some(entity));
    if !owns_binding {
        return;
    }
    if let Some(mut map) = world.get_resource_mut::<FocusEntityMap>() {
        map.remove(&id);
    }
    if let Some(mut scope) = world.get_resource_mut::<FocusScopeState>() {
        scope.unregister(&id);
    }
    if let Some(mut focus) = world.get_resource_mut::<InputFocus>()
        && focus.get() == Some(entity)
    {
        focus.clear();
    }
}

/// Bidirectional lookup between string focus IDs and their bound entities.
///
/// Filled by [`sync_focus_surfaces_system`] for every [`FocusSurface`]
/// entity and pruned by the [`FocusSurfaceState`] removal hook. Insertion
/// order is preserved (entries are a small `Vec` scanned linearly: focus
/// surfaces are form/panel-scale, not per-row widgets).
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub struct FocusEntityMap {
    /// `(id, entity)` pairs in insertion order; IDs and entities are unique.
    entries: Vec<(String, Entity)>,
}

impl FocusEntityMap {
    /// Creates an empty map.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Binds `id` to `entity`, replacing any previous binding for the ID
    /// and dropping the entity's previous ID (bindings stay 1:1).
    pub fn insert(&mut self, id: impl Into<String>, entity: Entity) {
        let id = id.into();
        self.entries.retain(|(existing_id, existing_entity)| {
            *existing_id != id && *existing_entity != entity
        });
        self.entries.push((id, entity));
    }

    /// Returns the entity bound to `id`, if any.
    #[must_use]
    pub fn entity_of(&self, id: &str) -> Option<Entity> {
        self.entries
            .iter()
            .find(|(existing_id, _)| existing_id == id)
            .map(|(_, entity)| *entity)
    }

    /// Returns the ID bound to `entity`, if any.
    #[must_use]
    pub fn focus_id_of(&self, entity: Entity) -> Option<&str> {
        self.entries
            .iter()
            .find(|(_, existing_entity)| *existing_entity == entity)
            .map(|(id, _)| id.as_str())
    }

    /// Removes the binding for `id`, returning the entity it pointed at.
    pub fn remove(&mut self, id: &str) -> Option<Entity> {
        let position = self
            .entries
            .iter()
            .position(|(existing_id, _)| existing_id == id)?;
        Some(self.entries.remove(position).1)
    }

    /// Removes the binding for `entity`, returning its ID.
    pub fn remove_entity(&mut self, entity: Entity) -> Option<String> {
        let position = self
            .entries
            .iter()
            .position(|(_, existing_entity)| *existing_entity == entity)?;
        Some(self.entries.remove(position).0)
    }

    /// Iterates `(id, entity)` bindings in insertion order.
    pub fn entries(&self) -> impl Iterator<Item = (&str, Entity)> + '_ {
        self.entries
            .iter()
            .map(|(id, entity)| (id.as_str(), *entity))
    }

    /// Returns the number of bindings.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` when no bindings exist.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Focusable surface binding a string ID to an entity, modeled on Flutter's
/// `Focus` widget (the entity-binding subset only; see the module docs).
///
/// ```ignore
/// FocusSurface::new("email")
///     .autofocus(true)
///     .child(text_field)
/// ```
///
/// The spawned entity carries [`FocusId`], [`FocusSurfaceState`], and a
/// Bevy `TabIndex`. The index is derived from `skip_traversal`, a numeric
/// [`Self::order_key`], or an explicit [`Self::tab_index`] override
/// (precedence in `super::focus_navigation::derived_tab_index`); the first
/// [`sync_focus_surfaces_system`] pass registers the ID in
/// [`FocusScopeState`] (and records [`FocusEntityMap`]).
///
/// Nested surfaces (a surface spawned under another surface) link their IDs
/// with `register_child` at sync time, which powers
/// [`super::TraversalEdgeBehavior::ParentScope`] edges and ancestor focus
/// queries.
#[allow(
    clippy::struct_excessive_bools,
    reason = "builder mirrors FocusSurfaceState's independent Flutter Focus flags one setter each; grouping them would change the fluent API shape"
)]
pub struct FocusSurface {
    /// Layout and visual style of the surface node.
    style: UiStyle,
    /// Children spawned inside the surface.
    children: Vec<AnyUiElement>,
    /// String focus ID to register while syncing (`FocusNode.debugLabel`
    /// is the closest Flutter analogue; here the ID is the identity).
    id: String,
    /// Flutter's `autofocus` (`focus_scope.dart:216`).
    autofocus: bool,
    /// Flutter's `skipTraversal`.
    skip_traversal: bool,
    /// Flutter's `descendantsAreFocusable` (default `true`).
    descendants_focusable: bool,
    /// Flutter's `descendantsAreTraversable` (default `true`).
    descendants_traversable: bool,
    /// Flutter's `canRequestFocus` for this surface (default `true`).
    can_request_focus: bool,
    /// Explicit Bevy `TabIndex` override; derived from `skip_traversal`
    /// when unset.
    tab_index: Option<i32>,
    /// Bevy `TabGroup` for this surface's subtree (group container
    /// semantics; see [`Self::tab_group`]).
    tab_group: Option<TabGroup>,
    /// Flutter `FocusOrder` key for this surface (see
    /// [`Self::order_key`]); `None` keeps the derived index/scope order.
    order_key: Option<FocusOrderKey>,
}

impl FocusSurface {
    /// Creates a focus surface bound to `id`.
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            style: UiStyle::default(),
            children: Vec::new(),
            id: id.into(),
            autofocus: false,
            skip_traversal: false,
            descendants_focusable: true,
            descendants_traversable: true,
            can_request_focus: true,
            tab_index: None,
            tab_group: None,
            order_key: None,
        }
    }

    /// Sets whether this surface takes focus on its first sync when the
    /// scope has no focused child yet (Flutter's `autofocus`, default
    /// `false`). The first autofocused surface in a frame wins; later ones
    /// observe an already-focused scope and do nothing
    /// (`focus_manager.dart:166-178`).
    #[must_use]
    pub const fn autofocus(mut self, autofocus: bool) -> Self {
        self.autofocus = autofocus;
        self
    }

    /// Sets whether the ID is skipped by Tab traversal while staying
    /// explicitly focusable (Flutter's `skipTraversal`, default `false`).
    /// Also drives the derived Bevy `TabIndex(-1)` (see [`Self::tab_index`]).
    #[must_use]
    pub const fn skip_traversal(mut self, skip_traversal: bool) -> Self {
        self.skip_traversal = skip_traversal;
        self
    }

    /// Sets the explicit Bevy sequential-focus index spawned on the
    /// surface (negative values stay out of Bevy tab order but remain
    /// directly focusable).
    ///
    /// Without this call the index derives from [`Self::skip_traversal`] and
    /// [`Self::order_key`]: `-1` when skipped, else the numeric order key's
    /// clamped value, else `0`. The full precedence lives in one place:
    /// `super::focus_navigation::derived_tab_index`.
    ///
    /// With that derived `0`, Bevy's `TabNavigation` lands on plain surfaces
    /// with no host wiring beyond a `TabGroup` ancestor (FOK-01).
    ///
    /// Setting an index also exempts this surface from tab-index rank
    /// ownership (WP-21-1/FOK-01): while the native tab engine is registered,
    /// [`super::sync_focus_tab_indices_system`] republishes the scope's
    /// effective traversal order as ranks on every bound surface *except*
    /// explicit ones.
    ///
    /// The host's explicit value therefore survives, and its position
    /// relative to the ranked stops is the host's responsibility.
    #[must_use]
    pub const fn tab_index(mut self, index: i32) -> Self {
        self.tab_index = Some(index);
        self
    }

    /// Assigns a Flutter `FocusOrder` key to this surface
    /// (`NumericFocusOrder` / `LexicalFocusOrder`,
    /// `focus_traversal.dart:1847,1884` — the `FocusTraversalOrder`
    /// widget's per-subtree order).
    ///
    /// The key registers into the string scope's ordered policy at sync. A
    /// numeric key additionally derives the spawned Bevy `TabIndex` (clamped
    /// to `>= 0`, unless an explicit [`Self::tab_index`] or
    /// [`Self::skip_traversal`] wins) as the *initial* value.
    ///
    /// While the native tab engine is registered,
    /// [`super::sync_focus_tab_indices_system`] then republishes the scope's
    /// effective order as distinct ranks (WP-21-1/FOK-01).
    ///
    /// That native order also covers lexical keys, fractional or negative
    /// numeric keys, and the ordered policy's unkeyed tail, replacing the
    /// spawn-time truncation/clamp and hierarchy tie-breaks.
    ///
    /// Setting any key switches the scope to ordered traversal (keyed
    /// surfaces first, the rest in widget order), mirroring Flutter's
    /// `OrderedTraversalPolicy`.
    #[must_use]
    pub fn order_key(mut self, key: FocusOrderKey) -> Self {
        self.order_key = Some(key);
        self
    }

    /// Marks this surface as a Bevy tab group for its subtree (Flutter's
    /// `FocusTraversalGroup` grouping, `focus_traversal.dart:2099`).
    ///
    /// Descendant surfaces tab within this group: `order` sorts groups
    /// against each other, and `modal` cycles internally like a dialog
    /// scope.
    ///
    /// Bevy gathering excludes entities carrying `TabGroup` from tab stops
    /// themselves, so a group surface is reached through its children, not
    /// as a stop. The usual shape is a group surface wrapping the tabbable
    /// surfaces. Hosts that group under a plain container instead put
    /// `TabGroup` on that container once.
    #[must_use]
    pub const fn tab_group(mut self, order: i32, modal: bool) -> Self {
        self.tab_group = Some(TabGroup { order, modal });
        self
    }

    /// Sets whether descendant surfaces may request focus (Flutter's
    /// `descendantsAreFocusable`, default `true`). Applied to the string
    /// scope at sync; descendant entities keep their own `TabIndex`, so
    /// Bevy-native tabbing is not suppressed by this alone (use
    /// [`Self::skip_traversal`] per descendant for that).
    #[must_use]
    pub const fn descendants_focusable(mut self, focusable: bool) -> Self {
        self.descendants_focusable = focusable;
        self
    }

    /// Sets whether descendant surfaces take part in Tab traversal
    /// (Flutter's `descendantsAreTraversable`, default `true`; the
    /// `FocusTraversalGroup` / `ExcludeFocus` traversal switch,
    /// FOK-01/FEH-04). Applied to the string scope at sync.
    #[must_use]
    pub const fn descendants_traversable(mut self, traversable: bool) -> Self {
        self.descendants_traversable = traversable;
        self
    }

    /// Sets whether this surface itself may request focus (Flutter's
    /// `canRequestFocus`, default `true`).
    #[must_use]
    pub const fn can_request_focus(mut self, can_request_focus: bool) -> Self {
        self.can_request_focus = can_request_focus;
        self
    }

    /// Flutter's `ExcludeFocus` equivalent (`focus_scope.dart:958`): while
    /// `excluding`, descendants are neither focusable nor traversable, and
    /// this surface itself is skipped by traversal and cannot request focus.
    ///
    /// Setting `excluding` back to `false` restores all four flags (the
    /// builder-order caveat applies: later overlapping builder calls win over
    /// this one).
    #[must_use]
    pub const fn exclude_focus(mut self, excluding: bool) -> Self {
        self.descendants_focusable = !excluding;
        self.descendants_traversable = !excluding;
        self.skip_traversal = excluding;
        self.can_request_focus = !excluding;
        self
    }
}

impl Default for FocusSurface {
    fn default() -> Self {
        Self::new("")
    }
}

impl fmt::Debug for FocusSurface {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FocusSurface")
            .field("id", &self.id)
            .field("autofocus", &self.autofocus)
            .field("skip_traversal", &self.skip_traversal)
            .field("descendants_focusable", &self.descendants_focusable)
            .field("descendants_traversable", &self.descendants_traversable)
            .field("can_request_focus", &self.can_request_focus)
            .field("tab_index", &self.tab_index)
            .field("tab_group", &self.tab_group)
            .field("order_key", &self.order_key)
            .field("style", &self.style)
            .finish_non_exhaustive()
    }
}

impl Styled for FocusSurface {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for FocusSurface {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for FocusSurface {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            style,
            children,
            id,
            autofocus,
            skip_traversal,
            descendants_focusable,
            descendants_traversable,
            can_request_focus,
            tab_index,
            tab_group,
            order_key,
        } = self;
        let root = style.spawn_node_entity(commands, parent);
        // Bevy composition (FOK-01/WP-6): every surface is a tab stop
        // unless skipped — the derivation (explicit index >
        // skipTraversal > numeric order key > 0) lives in
        // `focus_navigation::derived_tab_index`. An explicit builder
        // index additionally marks the surface so the rank sync
        // (WP-21-1/FOK-01) leaves it untouched.
        let explicit_tab_index = tab_index.is_some();
        let tab_index = derived_tab_index(skip_traversal, tab_index, order_key.as_ref());
        commands.entity(root).insert((
            FocusId(id.clone()),
            FocusSurfaceState {
                id,
                autofocus,
                skip_traversal,
                descendants_focusable,
                descendants_traversable,
                can_request_focus,
                order_key,
            },
            TabIndex(tab_index),
        ));
        if explicit_tab_index {
            commands.entity(root).insert(ExplicitTabIndex);
        }
        if let Some(tab_group) = tab_group {
            commands.entity(root).insert(tab_group);
        }
        for child in children {
            child.spawn_into(commands, Some(root));
        }
        root
    }
}

/// The single write path pairing a string-scope focus with Bevy's
/// [`InputFocus`] for callers that must move both in one step
/// (autofocus, assistive-technology `Focus` requests).
///
/// It focuses `id` in the scope (when registered) and sets `InputFocus` to
/// `entity`.
///
/// `visible` drives the scope's keyboard-indicator flag: `Some(true)` shows
/// it only when the scope focus landed, `Some(false)` hides it whenever a
/// scope is present (AT focus always hides it), `None` leaves it untouched.
///
/// `always_set_input` publishes to `InputFocus` even when the scope side
/// could not focus (the AT contract); the autofocus caller passes `false` so
/// a rejected scope focus never moves `InputFocus` either. Returns whether
/// the scope focus landed.
///
/// The bidirectional mirror ([`mirror_input_focus_system`]) is *not* routed
/// through this helper: it is the loop-guard owner and only ever writes the
/// side that changed.
#[allow(
    clippy::too_many_arguments,
    reason = "one cohesive paired-focus write over the optional scope/input resources and their policies"
)]
#[allow(
    clippy::redundant_pub_crate,
    reason = "called from the sibling a11y module; the input module itself is private"
)]
pub(crate) fn focus_both(
    scope: Option<&mut FocusScopeState>,
    input_focus: Option<&mut InputFocus>,
    entity: Entity,
    id: Option<&str>,
    cause: FocusCause,
    visible: Option<bool>,
    always_set_input: bool,
) -> bool {
    let mut focused = false;
    if let Some(scope) = scope {
        if let Some(id) = id
            && scope.is_registered(id)
        {
            focused = scope.focus(id);
        }
        match visible {
            Some(true) if focused => scope.focus_visible = true,
            Some(false) => scope.focus_visible = false,
            _ => {}
        }
    }
    if (focused || always_set_input)
        && let Some(focus) = input_focus
    {
        focus.set(entity, cause);
    }
    focused
}

/// Registers newly spawned [`FocusSurface`] entities in
/// [`FocusScopeState`], records them in [`FocusEntityMap`], links nested
/// surfaces to their parent surface's ID, and applies autofocus.
///
/// Runtime-mutated states (`Changed` without `Added`) re-register through
/// the same passes minus autofocus: the previous ID is unregistered when
/// this entity still owns it, the new ID and flags are applied, and the
/// [`FocusId`] mirror follows.
///
/// See the [`FocusSurfaceState`] docs for the spawn-time derivations that
/// are deliberately not recomputed.
///
/// No-op without both resources (headless partial plugin stacks stay silent
/// instead of panicking). Registered by
/// [`super::AppInteractionUiExt::register_interaction_primitives`].
#[allow(
    clippy::too_many_arguments,
    reason = "ECS system signature: separate queries/resources per role keep the sync passes borrow-safe"
)]
#[allow(
    clippy::implicit_hasher,
    reason = "the Local HashMap is system-private scratch state, not a caller-facing hasher-generic API"
)]
#[allow(
    clippy::too_many_lines,
    reason = "the Added and Changed registration passes share the scope/map mirror and must stay in lockstep"
)]
pub fn sync_focus_surfaces_system(
    added: Query<(Entity, &FocusSurfaceState, Option<&ChildOf>), Added<FocusSurfaceState>>,
    changed: Query<(Entity, &FocusSurfaceState, Option<&ChildOf>), Changed<FocusSurfaceState>>,
    child_ofs: Query<&ChildOf>,
    nodes: Query<&Node>,
    mut commands: Commands,
    mut scope: Option<ResMut<FocusScopeState>>,
    mut map: Option<ResMut<FocusEntityMap>>,
    mut input_focus: Option<ResMut<InputFocus>>,
    mut registered_ids: Local<HashMap<Entity, String>>,
) {
    let (Some(scope), Some(map)) = (scope.as_deref_mut(), map.as_deref_mut()) else {
        return;
    };
    // Snapshot first: the passes below mutate both resources while the
    // query borrow is live.
    let pending: Vec<(Entity, FocusSurfaceState, Option<Entity>)> = added
        .iter()
        .map(|(entity, state, parent)| (entity, state.clone(), parent.map(ChildOf::parent)))
        .collect();
    // Changed-but-not-added surfaces (runtime mutation): `Added`
    // entities also report `Changed`, so they stay owned by the
    // passes below and are excluded here.
    let changed_pending: Vec<(Entity, FocusSurfaceState, Option<Entity>)> = changed
        .iter()
        .filter(|(entity, _, _)| {
            !pending
                .iter()
                .any(|(added_entity, _, _)| added_entity == entity)
        })
        .map(|(entity, state, parent)| (entity, state.clone(), parent.map(ChildOf::parent)))
        .collect();
    for (entity, state, parent_entity) in &pending {
        if state.skip_traversal {
            scope.register_skipped(state.id.clone());
        } else {
            scope.register(state.id.clone());
        }
        // Subtree-root reading direction (WP-10/FOK-05): a top-level
        // surface spawned with an RTL `Node.direction` mirrors the
        // scope's reading-order bands. Only the RTL derivation runs
        // here — an LTR root never overrides a host-set direction.
        if parent_entity.is_none()
            && nodes
                .get(*entity)
                .is_ok_and(|node| node.direction == InlineDirection::Rtl)
        {
            scope.set_text_direction(crate::layout::TextDirection::Rtl);
        }
        // Builder focusability/traversal flags (FOK-01/FEH-04): applied
        // after registration, so the scope setters see a registered ID.
        // `ExcludeFocus` surfaces land here with all three restricted.
        if !state.can_request_focus {
            scope.set_can_request_focus(&state.id, false);
        }
        if !state.descendants_focusable {
            scope.set_descendants_focusable(&state.id, false);
        }
        if !state.descendants_traversable {
            scope.set_descendants_traversable(&state.id, false);
        }
        // Flutter `FocusTraversalOrder` key (WP-6): registering it here
        // switches the scope to ordered traversal; a numeric key
        // already derived the Bevy `TabIndex` at spawn, a lexical key
        // lives only in this policy.
        if let Some(key) = &state.order_key {
            scope.set_order_key(state.id.clone(), key.clone());
        }
        map.insert(state.id.clone(), *entity);
        registered_ids.insert(*entity, state.id.clone());
    }
    // Changed pass (runtime mutation): move the registration to the
    // new state. Autofocus deliberately does not run here — see the
    // docs. An ID change unregisters the previous ID only when this
    // entity still owns its binding, so a newer surface that took the
    // old ID over is never purged from under its owner.
    for (entity, state, _parent_entity) in &changed_pending {
        let previous_id = registered_ids
            .get(entity)
            .cloned()
            .or_else(|| map.focus_id_of(*entity).map(ToOwned::to_owned));
        if previous_id.as_deref() != Some(state.id.as_str()) {
            if let Some(previous_id) = &previous_id
                && map.entity_of(previous_id) == Some(*entity)
            {
                scope.unregister(previous_id.clone());
                map.remove(previous_id);
            }
            commands.entity(*entity).insert(FocusId(state.id.clone()));
        }
        if state.skip_traversal {
            scope.register_skipped(state.id.clone());
        } else {
            scope.register(state.id.clone());
        }
        scope.set_skip_traversal(&state.id, state.skip_traversal);
        scope.set_can_request_focus(&state.id, state.can_request_focus);
        scope.set_descendants_focusable(&state.id, state.descendants_focusable);
        scope.set_descendants_traversable(&state.id, state.descendants_traversable);
        if let Some(key) = &state.order_key {
            scope.set_order_key(state.id.clone(), key.clone());
        }
        map.insert(state.id.clone(), *entity);
        registered_ids.insert(*entity, state.id.clone());
    }
    // Changed surfaces re-link to their nearest enclosing surface
    // under the (possibly new) ID, like the added pass below.
    for (_entity, state, parent_entity) in &changed_pending {
        let Some(parent_entity) = *parent_entity else {
            continue;
        };
        let parent_id = self_and_ancestors(parent_entity, &child_ofs)
            .find_map(|ancestor| map.focus_id_of(ancestor).map(ToOwned::to_owned));
        if let Some(parent_id) = parent_id
            && parent_id != state.id
        {
            scope.register_child(state.id.clone(), parent_id);
        }
    }
    // Second pass: nested surfaces link to their nearest enclosing
    // surface's ID once every binding of this frame exists in the map.
    // The ancestor walk passes through plain containers, so a surface
    // under a `Container` inside another surface still links to it.
    for (_entity, state, parent_entity) in &pending {
        let Some(parent_entity) = *parent_entity else {
            continue;
        };
        let parent_id = self_and_ancestors(parent_entity, &child_ofs)
            .find_map(|ancestor| map.focus_id_of(ancestor).map(ToOwned::to_owned));
        let Some(parent_id) = parent_id else {
            continue;
        };
        if parent_id != state.id {
            scope.register_child(state.id.clone(), parent_id);
        }
    }
    // Third pass — autofocus (Flutter `_Autofocus.applyIfValid`,
    // `focus_manager.dart:152-170`): runs after the parent links exist
    // so the gate can ask about the *enclosing* scope. A surface takes
    // focus only while its enclosing scope has no focused child yet:
    // top-level surfaces keep first-wins globally, nested surfaces
    // autofocus independently per scope (WP-6/F-06), and a focused
    // sibling under the same enclosing surface blocks later spawns.
    // Added surfaces only — the Changed pass above never autofocuses.
    for (entity, state, _) in &pending {
        if !state.autofocus {
            continue;
        }
        let parent_id = scope.parent_of(&state.id).map(ToOwned::to_owned);
        if enclosing_scope_has_focused_child(scope, parent_id.as_deref()) {
            continue;
        }
        let _ = focus_both(
            Some(&mut *scope),
            input_focus.as_deref_mut(),
            *entity,
            Some(&state.id),
            FocusCause::Auto,
            Some(true),
            false,
        );
    }
    // Prune mirror entries whose binding is gone (despawn/removal
    // hooks already unregistered them), so the local cannot grow
    // without bound over a long-lived app.
    registered_ids.retain(|entity, id| map.focus_id_of(*entity) == Some(id.as_str()));
}

/// Resolves the scope ID bound to `entity`: the [`FocusEntityMap`] first,
/// then a directly carried [`FocusId`] component (surfaces created by
/// hosts or [`super::Shortcuts`] gating instead of [`FocusSurface`]).
fn bound_focus_id(
    map: Option<&FocusEntityMap>,
    focus_ids: &Query<&FocusId>,
    entity: Entity,
) -> Option<String> {
    if let Some(id) = map.and_then(|map| map.focus_id_of(entity)) {
        return Some(id.to_owned());
    }
    focus_ids.get(entity).ok().map(|id| id.0.clone())
}

/// Last-synced pair baselines for [`mirror_input_focus_system`]: the
/// `InputFocus` side (`(entity, bound ID)`, `None` = no target) and the
/// scope side (`(focused ID, bound entity)`).
///
/// One shared baseline pair for both directions is the loop guard: after
/// either direction acts, both baselines are rewritten to the post-action
/// state, so the other direction cannot re-observe its own effect as a
/// fresh change.
#[derive(Debug, Default)]
pub struct InputFocusMirrorLocal {
    /// Last synced `InputFocus` pair (entity, bound ID).
    input: Option<(Entity, Option<String>)>,
    /// Last synced scope pair (focused ID, bound entity).
    scope: (Option<String>, Option<Entity>),
}

/// Mirrors focus bidirectionally between [`InputFocus`] and
/// [`FocusScopeState`] (FOK-01, the SEM-03/F-09 desync fix).
///
/// * `InputFocus` → scope: when input focus points at a bound entity (see
///   `bound_focus_id`) whose ID is registered, the scope follows it. Unbound
///   entities and a cleared focus leave the scope untouched, so widgets
///   driving `InputFocus` directly are never counteracted.
/// * Scope → `InputFocus`: a changed scope focus (programmatic
///   `scope.focus(..)`, headless polling steps, history restores) becomes
///   the `InputFocus` target with [`FocusCause::Auto`]. The `focus_visible`
///   indicator stays untouched, like a direct `scope.focus(..)` call.
/// * Clearing the scope focus (`blur`/`unfocus`) clears `InputFocus` when it
///   still points at the previously bound entity. Unbound (pure string)
///   scope IDs never touch `InputFocus`.
///
/// Loop guard: the system tracks the last synced pair on *both* sides
/// (`InputFocusMirrorLocal`) and acts only on the side that changed since
/// the sync. After acting it rewrites both baselines to the post-action
/// state in the same run.
///
/// Neither direction can therefore re-observe the other's effect as a new
/// change (no resurrection of a blurred scope focus, no re-push of an
/// externally cleared `InputFocus`). When both sides changed between runs,
/// the Bevy-native side wins: `InputFocus` is the authority under a primary
/// window, and the scope is pulled to match it.
pub fn mirror_input_focus_system(
    mut focus: Option<ResMut<InputFocus>>,
    map: Option<Res<FocusEntityMap>>,
    mut scope: Option<ResMut<FocusScopeState>>,
    focus_ids: Query<&FocusId>,
    focus_entities: Query<(Entity, &FocusId)>,
    mut window_tab_correction: Option<ResMut<WindowTabCorrection>>,
    mut local: Local<InputFocusMirrorLocal>,
) {
    // WP-27-2/FOK-02-rest, `Update` correction pass: a window-step
    // terminal Tab stashed its owned result because upstream's
    // same-step entity observer overwrote it with its wrap;
    // re-assert it before either side is read below (folded here
    // rather than a separate system — see
    // `super::focus_dispatch::apply_window_tab_correction`).
    apply_window_tab_correction(
        window_tab_correction.as_deref_mut(),
        focus.as_deref_mut(),
        scope.as_deref_mut(),
    );
    let (Some(focus), Some(scope)) = (focus.as_deref_mut(), scope.as_deref_mut()) else {
        return;
    };
    let map_ref = map.as_deref();
    let input_entity = focus.get();
    let input_id = input_entity.and_then(|entity| bound_focus_id(map_ref, &focus_ids, entity));
    let input_pair = input_entity.map(|entity| (entity, input_id.clone()));
    let scope_entity = scope
        .focused
        .as_deref()
        .and_then(|id| bound_entity(map_ref, &focus_entities, id));
    let scope_pair = (scope.focused.clone(), scope_entity);

    let input_changed = local.input != input_pair;
    let scope_changed = local.scope != scope_pair;
    if input_changed {
        // Bevy-native side changed (or won a both-sides change): pull
        // the scope to match. Unbound/no target leaves the scope alone.
        if let Some(id) = &input_id
            && scope.is_registered(id)
            && scope.focused_id() != Some(id.as_str())
        {
            let _ = scope.focus(id);
        }
        local.input = input_pair;
        local.scope = (
            scope.focused.clone(),
            scope
                .focused
                .as_deref()
                .and_then(|id| bound_entity(map_ref, &focus_entities, id)),
        );
        return;
    }
    if scope_changed {
        // Scope side only: publish to `InputFocus`.
        if let Some(entity) = scope_pair.1 {
            if focus.get() != Some(entity) {
                focus.set(entity, FocusCause::Auto);
            }
        } else {
            // Cleared scope focus: drop a dangling `InputFocus`
            // still pointing at the previously bound entity. An
            // unbound focused ID never touches `InputFocus`.
            let previous_entity = local.scope.1;
            if scope_pair.0.is_none() && previous_entity.is_some() && focus.get() == previous_entity
            {
                focus.clear();
            }
        }
        let new_entity = focus.get();
        let new_id = new_entity.and_then(|entity| bound_focus_id(map_ref, &focus_ids, entity));
        local.input = new_entity.map(|entity| (entity, new_id));
        local.scope = scope_pair;
    }
}

/// Resolves the entity bound to scope ID `id`: the [`FocusEntityMap`]
/// first, then a directly carried [`FocusId`] (the reverse direction of
/// [`bound_focus_id`]).
pub(super) fn bound_entity(
    map: Option<&FocusEntityMap>,
    focus_ids: &Query<(Entity, &FocusId)>,
    id: &str,
) -> Option<Entity> {
    if let Some(entity) = map.and_then(|map| map.entity_of(id)) {
        return Some(entity);
    }
    focus_ids
        .iter()
        .find(|(_, focus_id)| focus_id.0 == id)
        .map(|(entity, _)| entity)
}

/// `FocusGained` observer backing the scope's `focus_visible` flag:
/// keyboard navigation (`Navigated`) shows the indicator, pointer presses
/// (`Pressed`) hide it.
///
/// Programmatic assignment (`Auto` — autofocus and assistive-technology
/// focus, which [`bevy::input_focus`] cannot distinguish) leaves the flag to
/// whoever assigned focus. The gained ID also syncs into the scope, same as
/// [`mirror_input_focus_system`].
///
/// `FocusGained` auto-propagates up the hierarchy (upstream
/// `gained_and_lost.rs`), so this global observer also runs for every
/// ancestor of the gained entity, with `gained.entity` rewritten to that
/// ancestor.
///
/// Only the run on the original target may sync the scope: otherwise
/// focusing a nested surface would re-focus its enclosing surface in the
/// scope. That is the `original_event_target` guard the rest of the
/// workspace uses for propagated observers.
pub(super) fn sync_scope_on_focus_gained(
    gained: On<FocusGained>,
    map: Option<Res<FocusEntityMap>>,
    mut scope: Option<ResMut<FocusScopeState>>,
    focus_ids: Query<&FocusId>,
) {
    if gained.original_event_target() != gained.entity {
        return;
    }
    let Some(scope) = scope.as_deref_mut() else {
        return;
    };
    let Some(id) = bound_focus_id(map.as_deref(), &focus_ids, gained.entity) else {
        return;
    };
    if !scope.is_registered(&id) {
        return;
    }
    match gained.cause {
        FocusCause::Navigated => scope.focus_visible = true,
        FocusCause::Pressed => scope.focus_visible = false,
        FocusCause::Auto => {}
    }
    if scope.focused_id() != Some(id.as_str()) {
        let _ = scope.focus(&id);
    }
}

/// Fills [`FocusScopeState`] rects from bound entities' laid-out geometry.
///
/// The geometry is `ComputedNode` size + `UiGlobalTransform` center in
/// logical pixels, the same conversion `position_overlay_portals_system`
/// uses for anchor rects. `ReadingOrder` traversal and
/// [`FocusScopeState::focus_in_direction`] therefore work on spawned
/// surfaces without host wiring.
///
/// The read is the previous frame's layout, like the other foundation layout
/// consumers. Zero-sized (not yet laid out) nodes and already-current rects
/// are left alone.
pub fn sync_focus_rects_system(
    map: Option<Res<FocusEntityMap>>,
    mut scope: Option<ResMut<FocusScopeState>>,
    nodes: Query<(&ComputedNode, &UiGlobalTransform)>,
) {
    let (Some(map), Some(scope)) = (map.as_deref(), scope.as_deref_mut()) else {
        return;
    };
    for (id, entity) in map.entries() {
        let Ok((computed, transform)) = nodes.get(entity) else {
            continue;
        };
        if computed.is_empty() {
            continue;
        }
        // The sanitized-scale guard above is this caller's fallback
        // contract (skip degenerate scales); the rect itself comes
        // from the shared logical-rect helper with that scale.
        let inverse = computed.inverse_scale_factor();
        if !inverse.is_finite() || inverse <= 0.0 {
            continue;
        }
        let rect = logical_rect_with_scale(computed, transform, inverse);
        if scope.rect_of(id) == Some((rect.min, rect.size())) {
            continue;
        }
        scope.set_rect(id, rect.min, rect.size());
    }
}

#[cfg(test)]
mod tests {
    use super::{FocusEntityMap, FocusSurface, FocusSurfaceState};
    use crate::core::{IntoUiElement, ParentElement, Styled};
    use crate::input::FocusId;
    use crate::input::focus::FocusScopeState;
    use bevy::MinimalPlugins;
    use bevy::app::App;
    use bevy::ecs::entity::Entity;
    use bevy::input::ButtonInput;
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
    use bevy::input_focus::tab_navigation::{TabGroup, TabIndex};
    use bevy::input_focus::{FocusCause, InputFocus, InputFocusPlugin};
    use bevy::math::Vec2;
    use bevy::ui::{ComputedNode, UiGlobalTransform};
    use bevy::window::{PrimaryWindow, Window};

    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::drop_non_drop,
        reason = "test assertions on spawned ECS state"
    )]
    fn spawn_surface(app: &mut App, surface: FocusSurface, parent: Option<Entity>) -> Entity {
        let mut commands = app.world_mut().commands();
        let entity = surface.spawn_into(&mut commands, parent);
        drop(commands);
        app.world_mut().flush();
        entity
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on spawned ECS state"
    )]
    fn spawn_registers_in_scope_and_map_and_links_nested_parents() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::UiFoundationPlugin));
        let panel = spawn_surface(&mut app, FocusSurface::new("panel"), None);
        let field = spawn_surface(
            &mut app,
            FocusSurface::new("field").child(FocusSurface::new("inner")),
            None,
        );
        let nested = spawn_surface(&mut app, FocusSurface::new("nested"), Some(panel));
        app.update();

        {
            let scope = app.world().resource::<FocusScopeState>();
            assert!(scope.is_registered("panel"));
            assert!(scope.is_registered("field"));
            // Nested surfaces register their parent link (register_child).
            assert_eq!(scope.parent_of("nested"), Some("panel"));
            assert_eq!(scope.parent_of("inner"), Some("field"));
        }

        {
            let map = app.world().resource::<FocusEntityMap>();
            assert_eq!(map.entity_of("panel"), Some(panel));
            assert_eq!(map.entity_of("field"), Some(field));
            assert_eq!(map.focus_id_of(nested), Some("nested"));
        }

        assert_eq!(
            app.world().get::<FocusId>(field).expect("FocusId").0,
            "field"
        );
        assert_eq!(
            app.world()
                .get::<FocusSurfaceState>(field)
                .expect("state")
                .id,
            "field"
        );
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on spawned ECS state"
    )]
    fn nested_surface_under_plain_container_links_to_enclosing_surface() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::UiFoundationPlugin));
        let panel = spawn_surface(&mut app, FocusSurface::new("panel"), None);
        let container = app.world_mut().spawn_empty().id();
        {
            let mut commands = app.world_mut().commands();
            commands.entity(panel).add_child(container);
        }
        app.world_mut().flush();
        spawn_surface(&mut app, FocusSurface::new("deep"), Some(container));
        app.update();

        assert_eq!(
            app.world().resource::<FocusScopeState>().parent_of("deep"),
            Some("panel"),
            "the ancestor walk skips the plain container to the enclosing surface"
        );
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on spawned ECS state"
    )]
    fn autofocus_first_wins_sets_scope_and_input_focus() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::UiFoundationPlugin));
        let first = spawn_surface(&mut app, FocusSurface::new("first").autofocus(true), None);
        let second = spawn_surface(&mut app, FocusSurface::new("second").autofocus(true), None);
        app.update();

        // Flutter `_Autofocus.applyIfValid` (focus_manager.dart:166-178):
        // applies only while the scope has no focused child, so the first
        // autofocused surface added wins.
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("first")
        );
        assert!(app.world().resource::<FocusScopeState>().focus_visible);
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(first));
        assert_ne!(app.world().resource::<InputFocus>().get(), Some(second));
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on spawned ECS state"
    )]
    fn autofocus_does_not_steal_an_existing_focus() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::UiFoundationPlugin));
        {
            let mut scope = app.world_mut().resource_mut::<FocusScopeState>();
            scope.register("existing");
            assert!(scope.focus("existing"));
        }
        spawn_surface(&mut app, FocusSurface::new("late").autofocus(true), None);
        app.update();
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("existing"),
            "autofocus never steals when the scope already has a focused child"
        );
        assert_eq!(app.world().resource::<InputFocus>().get(), None);
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on spawned ECS state"
    )]
    fn despawn_unregisters_scope_map_and_input_focus() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::UiFoundationPlugin));
        let solo = spawn_surface(&mut app, FocusSurface::new("solo").autofocus(true), None);
        let other = spawn_surface(&mut app, FocusSurface::new("other"), None);
        app.update();
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(solo));

        app.world_mut().despawn(solo);
        app.update();

        {
            let scope = app.world().resource::<FocusScopeState>();
            assert!(!scope.is_registered("solo"), "despawn unregisters the ID");
            assert!(scope.is_registered("other"));
            assert_eq!(scope.focused_id(), None, "no history to restore");
        }
        assert_eq!(
            app.world().resource::<FocusEntityMap>().entity_of("solo"),
            None
        );
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            None,
            "the removal hook clears a dangling InputFocus"
        );
        assert!(app.world().get_entity(other).is_ok());
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on spawned ECS state"
    )]
    fn removed_component_unregisters_but_replacement_binding_survives() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::UiFoundationPlugin));
        let stale = spawn_surface(&mut app, FocusSurface::new("dup"), None);
        app.update();
        let replacement = spawn_surface(&mut app, FocusSurface::new("dup"), None);
        app.update();
        assert_eq!(
            app.world().resource::<FocusEntityMap>().entity_of("dup"),
            Some(replacement),
            "the newer surface owns the binding"
        );

        app.world_mut().despawn(stale);
        app.update();
        assert_eq!(
            app.world().resource::<FocusEntityMap>().entity_of("dup"),
            Some(replacement),
            "removing the stale surface must not drop the replacement"
        );
        assert!(
            app.world()
                .resource::<FocusScopeState>()
                .is_registered("dup")
        );
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on spawned ECS state"
    )]
    fn input_focus_mirror_moves_scope_and_ignores_unbound_entities() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::UiFoundationPlugin));
        let _a = spawn_surface(&mut app, FocusSurface::new("a"), None);
        let b = spawn_surface(&mut app, FocusSurface::new("b"), None);
        let unbound = app.world_mut().spawn_empty().id();
        app.update();

        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(b, FocusCause::Navigated);
        app.update();
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("b"),
            "InputFocus change mirrors into the scope"
        );

        // Widgets that use InputFocus directly carry no binding: the
        // mirror must not counteract them or clear the scope.
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(unbound, FocusCause::Pressed);
        app.update();
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("b"),
            "unbound InputFocus targets leave the scope alone"
        );
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(unbound));
        assert_eq!(app.world().resource::<FocusEntityMap>().len(), 2);
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on spawned ECS state"
    )]
    fn bevy_tab_under_primary_window_moves_scope_focus_with_input_focus() {
        use bevy::ecs::hierarchy::ChildOf;
        use bevy::input_focus::InputDispatchPlugin;
        use bevy::input_focus::tab_navigation::TabNavigationPlugin;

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
        // Bevy's tab gathering skips subtrees whose computed
        // `InheritedVisibility` is false. UI entities carry the component
        // (required by `Visibility`, defaulting to hidden) and this
        // headless `MinimalPlugins` stack has no visibility propagation to
        // recompute it, so the test marks the subtree visible directly —
        // the same fake-layout device the rect-sync test below uses.
        let group = app
            .world_mut()
            .spawn((TabGroup::new(0), bevy::prelude::Visibility::Visible))
            .id();
        let first = spawn_surface(&mut app, FocusSurface::new("first"), Some(group));
        let second = spawn_surface(&mut app, FocusSurface::new("second"), Some(group));
        // FOK-01: surfaces derive `TabIndex(0)` at spawn, so Bevy tabbing
        // lands on them with no per-surface wiring — the host only
        // provides the `TabGroup` ancestor above.
        assert_eq!(app.world().get::<TabIndex>(first), Some(&TabIndex(0)));
        assert_eq!(app.world().get::<TabIndex>(second), Some(&TabIndex(0)));
        {
            let mut commands = app.world_mut().commands();
            for entity in [group, first, second] {
                commands
                    .entity(entity)
                    .insert(bevy::camera::visibility::InheritedVisibility::VISIBLE);
            }
        }
        app.world_mut().flush();
        app.update();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(first, FocusCause::Navigated);
        app.update();
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("first"),
            "mirror follows the initial InputFocus"
        );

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
            "Bevy tab navigation owns Tab under a primary window"
        );
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("second"),
            "the scope mirrors the Bevy-owned tab step (no double-step)"
        );
        assert!(
            app.world().resource::<FocusScopeState>().focus_visible,
            "keyboard navigation shows the focus indicator"
        );
        assert!(app.world().get_entity(group).is_ok());
        assert!(matches!(
            app.world().get::<ChildOf>(first),
            Some(ChildOf(parent)) if *parent == group
        ));
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on spawned ECS state"
    )]
    fn without_input_focus_plugin_headless_polling_publishes_to_input_focus() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::UiFoundationPlugin));
        app.insert_resource(ButtonInput::<KeyCode>::default());
        let name = spawn_surface(&mut app, FocusSurface::new("name"), None);
        spawn_surface(&mut app, FocusSurface::new("email"), None);
        app.update();

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Tab);
        app.update();

        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("name"),
            "foundation polling still traverses headless"
        );
        assert!(
            app.world().resource::<FocusScopeState>().focus_visible,
            "keyboard polling shows the focus indicator"
        );
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(name),
            "the reverse mirror publishes the polling step (FOK-01 bidirectional sync)"
        );
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on spawned ECS state"
    )]
    fn headless_polling_after_autofocus_is_not_reverted_by_mirror() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::UiFoundationPlugin));
        app.insert_resource(ButtonInput::<KeyCode>::default());
        let first = spawn_surface(&mut app, FocusSurface::new("first").autofocus(true), None);
        let second = spawn_surface(&mut app, FocusSurface::new("second"), None);
        app.update();
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("first")
        );
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(first));

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Tab);
        app.update();
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("second"),
            "headless polling moves the scope past the autofocused surface"
        );
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(second),
            "the reverse mirror follows the polling step instead of reverting it"
        );
        // A stateless mirror would revert this on the next frame because
        // polling never writes InputFocus; the observed-pair mirror must not.
        // (Clear the just-pressed tracker first: a bare ButtonInput never
        // clears its own trackers — the real InputPlugin does that every
        // PreUpdate — so without this the polling step would wrap around.)
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear_just_pressed(KeyCode::Tab);
        app.update();
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("second"),
            "polling focus survives later frames (mirror only follows InputFocus changes)"
        );
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on spawned ECS state"
    )]
    fn pointer_focus_hides_the_indicator_via_focus_cause() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, InputFocusPlugin, crate::UiFoundationPlugin));
        let field = spawn_surface(&mut app, FocusSurface::new("field"), None);
        app.update();
        app.world_mut()
            .resource_mut::<FocusScopeState>()
            .focus_visible = true;

        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(field, FocusCause::Pressed);
        app.update();

        let scope = app.world().resource::<FocusScopeState>();
        assert_eq!(scope.focused_id(), Some("field"));
        assert!(
            !scope.focus_visible,
            "pointer focus hides the keyboard indicator (FocusCause::Pressed)"
        );
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on spawned ECS state"
    )]
    fn at_focus_action_syncs_both_systems_and_hides_indicator() {
        use accesskit::{Action, NodeId, TreeId};
        use bevy::a11y::ActionRequest;

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, InputFocusPlugin, crate::UiFoundationPlugin));
        let field = spawn_surface(&mut app, FocusSurface::new("field"), None);
        app.update();
        app.world_mut()
            .resource_mut::<FocusScopeState>()
            .focus_visible = true;

        assert!(
            app.world_mut()
                .write_message(ActionRequest(accesskit::ActionRequest {
                    action: Action::Focus,
                    target_tree: TreeId::ROOT,
                    target_node: NodeId(field.to_bits()),
                    data: None,
                }))
                .is_some(),
            "the foundation plugin registers the ActionRequest store"
        );
        app.update();

        assert_eq!(app.world().resource::<InputFocus>().get(), Some(field));
        let scope = app.world().resource::<FocusScopeState>();
        assert_eq!(
            scope.focused_id(),
            Some("field"),
            "AT focus syncs the string scope (SEM-03)"
        );
        assert!(
            !scope.focus_visible,
            "AT focus is programmatic assignment, not keyboard navigation"
        );
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on spawned ECS state"
    )]
    fn rect_sync_fills_scope_rects_from_computed_node() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::UiFoundationPlugin));
        let card = spawn_surface(
            &mut app,
            FocusSurface::new("card").w_px(80.0).h_px(40.0),
            None,
        );
        app.update();
        // Fake the layout pass: 80x40 node centered at (100, 100).
        app.world_mut().entity_mut(card).insert((
            ComputedNode {
                size: Vec2::new(80.0, 40.0),
                ..ComputedNode::default()
            },
            UiGlobalTransform::from_translation(Vec2::new(100.0, 100.0)),
        ));
        app.update();

        assert_eq!(
            app.world().resource::<FocusScopeState>().rect_of("card"),
            Some((Vec2::new(60.0, 80.0), Vec2::new(80.0, 40.0))),
            "origin = center - size/2 in logical pixels"
        );
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on spawned ECS state"
    )]
    fn skip_traversal_surface_registers_skipped_but_stays_focusable() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::UiFoundationPlugin));
        let hidden = spawn_surface(
            &mut app,
            FocusSurface::new("hidden").skip_traversal(true),
            None,
        );
        spawn_surface(&mut app, FocusSurface::new("shown"), None);
        app.update();

        {
            let scope = app.world().resource::<FocusScopeState>();
            assert!(scope.is_skipped("hidden"));
            assert_eq!(scope.traversal_ids(), vec!["shown"]);
        }

        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(hidden, FocusCause::Navigated);
        app.update();
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("hidden"),
            "explicit/mirrored focus still lands on a skipped surface"
        );
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on spawned ECS state"
    )]
    fn scope_focus_sets_input_focus_and_blur_clears_it() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::UiFoundationPlugin));
        spawn_surface(&mut app, FocusSurface::new("name"), None);
        let email = spawn_surface(&mut app, FocusSurface::new("email"), None);
        app.update();

        // FOK-01 reverse direction: a programmatic scope focus publishes
        // to `InputFocus` (cause `Auto`, so the keyboard indicator flag a
        // direct `scope.focus(..)` never touches stays as it was).
        {
            let mut scope = app.world_mut().resource_mut::<FocusScopeState>();
            scope.focus_visible = true;
            assert!(scope.focus("email"));
        }
        app.update();
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(email),
            "scope.focus(..) sets InputFocus on the bound entity"
        );
        assert!(
            app.world().resource::<FocusScopeState>().focus_visible,
            "programmatic assignment does not toggle the focus indicator"
        );

        app.world_mut().resource_mut::<FocusScopeState>().blur();
        app.update();
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            None,
            "clearing the scope focus clears the bound InputFocus"
        );
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on spawned ECS state"
    )]
    fn external_input_focus_clear_is_not_repushed() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::UiFoundationPlugin));
        let first = spawn_surface(&mut app, FocusSurface::new("first"), None);
        app.update();
        {
            let mut scope = app.world_mut().resource_mut::<FocusScopeState>();
            assert!(scope.focus("first"));
        }
        app.update();
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(first));

        // An external clear (e.g. pointer dismissal) is not re-pushed by
        // the reverse mirror: its guard observes only scope-side changes,
        // and the scope-side pair did not change.
        app.world_mut().resource_mut::<InputFocus>().clear();
        app.update();
        app.update();
        assert_eq!(app.world().resource::<InputFocus>().get(), None);
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("first"),
            "the forward mirror likewise leaves the scope on a cleared InputFocus"
        );
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on spawned ECS state"
    )]
    fn spawn_derives_tab_index_and_group_from_builders() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::UiFoundationPlugin));
        let plain = spawn_surface(&mut app, FocusSurface::new("plain"), None);
        let skipped = spawn_surface(
            &mut app,
            FocusSurface::new("skipped").skip_traversal(true),
            None,
        );
        let explicit = spawn_surface(
            &mut app,
            FocusSurface::new("explicit")
                .skip_traversal(true)
                .tab_index(5),
            None,
        );
        let group = spawn_surface(
            &mut app,
            FocusSurface::new("group").tab_group(2, true),
            None,
        );

        // FOK-01 spawn mapping: skip_traversal ⇒ TabIndex(-1), otherwise
        // 0; an explicit tab_index wins over the derivation.
        assert_eq!(app.world().get::<TabIndex>(plain), Some(&TabIndex(0)));
        assert_eq!(app.world().get::<TabIndex>(skipped), Some(&TabIndex(-1)));
        assert_eq!(app.world().get::<TabIndex>(explicit), Some(&TabIndex(5)));
        let tab_group = app.world().get::<TabGroup>(group).expect("TabGroup");
        assert_eq!(tab_group.order, 2);
        assert!(tab_group.modal);
        assert!(
            app.world().get::<TabGroup>(plain).is_none(),
            "plain surfaces carry no TabGroup (Bevy excludes group entities from tab stops)"
        );
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on spawned ECS state"
    )]
    fn descendants_traversable_builder_excludes_child_from_traversal() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::UiFoundationPlugin));
        spawn_surface(
            &mut app,
            FocusSurface::new("panel")
                .descendants_traversable(false)
                .child(FocusSurface::new("inner")),
            None,
        );
        app.update();

        // Flutter `descendantsAreTraversable: false`
        // (focus_scope.dart): the descendant leaves Tab order but stays
        // explicitly focusable; the surface itself is untouched.
        let scope = app.world().resource::<FocusScopeState>();
        assert!(scope.is_skipped("inner"));
        assert_eq!(scope.traversal_ids(), vec!["panel"]);
        assert!(scope.can_request_focus("inner"));
        assert!(scope.can_request_focus("panel"));
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on spawned ECS state"
    )]
    fn exclude_focus_builder_blocks_child_focus_and_traversal() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::UiFoundationPlugin));
        spawn_surface(
            &mut app,
            FocusSurface::new("section")
                .exclude_focus(true)
                .child(FocusSurface::new("field")),
            None,
        );
        app.update();

        // Flutter `ExcludeFocus` (focus_scope.dart:958-996): the whole
        // subtree is unfocusable and untraversable, and the surface
        // itself is skipped and cannot request focus.
        let scope = app.world().resource::<FocusScopeState>();
        assert!(!scope.can_request_focus("field"));
        assert!(scope.is_skipped("field"));
        assert!(scope.is_skipped("section"));
        assert!(!scope.can_request_focus("section"));
        assert_eq!(scope.traversal_ids(), [] as [&str; 0]);
    }

    /// Builds the Bevy-native tab app (headless `MinimalPlugins` stack
    /// with a spawned primary window, so Startup attaches Bevy's tab
    /// observer to it) and returns the window entity. Plugin order
    /// puts `TabNavigationPlugin` before the foundation plugin, so the
    /// build-time probe already reports the native engine active.
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::drop_non_drop,
        reason = "test harness on spawned ECS state"
    )]
    fn bevy_tab_app() -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::input::InputPlugin,
            InputFocusPlugin,
            bevy::input_focus::InputDispatchPlugin,
            bevy::input_focus::tab_navigation::TabNavigationPlugin,
            crate::UiFoundationPlugin,
        ));
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        (app, window)
    }

    /// Marks entities visible for Bevy's tab gathering (headless stacks
    /// have no visibility propagation; see
    /// `bevy_tab_under_primary_window_moves_scope_focus_with_input_focus`).
    fn mark_tab_visible(app: &mut App, entities: &[Entity]) {
        {
            let mut commands = app.world_mut().commands();
            for &entity in entities {
                commands
                    .entity(entity)
                    .insert(bevy::camera::visibility::InheritedVisibility::VISIBLE);
            }
        }
        app.world_mut().flush();
    }

    /// Sends one real Tab press through the message path and runs a frame.
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on spawned ECS state"
    )]
    fn send_tab(app: &mut App, window: Entity) {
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
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::drop_non_drop,
        reason = "test assertions on spawned ECS state"
    )]
    fn order_key_builder_maps_numeric_to_tab_index_and_registers_scope_key() {
        use crate::input::focus::FocusOrderKey;

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::UiFoundationPlugin));
        let plain = spawn_surface(&mut app, FocusSurface::new("plain"), None);
        let numeric = spawn_surface(
            &mut app,
            FocusSurface::new("numeric").order_key(FocusOrderKey::numeric(3.0)),
            None,
        );
        let skipped_numeric = spawn_surface(
            &mut app,
            FocusSurface::new("skipped-numeric")
                .skip_traversal(true)
                .order_key(FocusOrderKey::numeric(3.0)),
            None,
        );
        app.update();

        // WP-6 spawn mapping: numeric key -> TabIndex value,
        // skipTraversal still wins over the key.
        assert_eq!(app.world().get::<TabIndex>(plain), Some(&TabIndex(0)));
        assert_eq!(app.world().get::<TabIndex>(numeric), Some(&TabIndex(3)));
        assert_eq!(
            app.world().get::<TabIndex>(skipped_numeric),
            Some(&TabIndex(-1))
        );
        assert_eq!(
            app.world()
                .get::<FocusSurfaceState>(numeric)
                .expect("state")
                .order_key,
            Some(FocusOrderKey::numeric(3.0))
        );

        // The shadow scope keeps the key exactly: ordered traversal
        // puts keyed IDs first, then unkeyed in widget order; the
        // skipped surface stays out of traversal.
        {
            let scope = app.world().resource::<FocusScopeState>();
            assert_eq!(
                scope.traversal_ids(),
                vec!["numeric", "plain"],
                "ordered policy: keyed first, unkeyed last, skipped excluded"
            );
        }

        // Lexical keys live in a separate scope: Flutter defines mixing
        // numeric and lexical keys in one ordered policy as undefined
        // (the scope debug-asserts on the mix), and Bevy has no string
        // index, so the lexical surface keeps the derived TabIndex(0)
        // while the shadow scope still honors its key.
        let mut lexical_app = App::new();
        lexical_app.add_plugins((MinimalPlugins, crate::UiFoundationPlugin));
        let lexical_plain = spawn_surface(&mut lexical_app, FocusSurface::new("plain"), None);
        let lexical = spawn_surface(
            &mut lexical_app,
            FocusSurface::new("lexical").order_key(FocusOrderKey::lexical("first")),
            None,
        );
        lexical_app.update();
        assert_eq!(
            lexical_app.world().get::<TabIndex>(lexical_plain),
            Some(&TabIndex(0))
        );
        assert_eq!(
            lexical_app.world().get::<TabIndex>(lexical),
            Some(&TabIndex(0)),
            "lexical keys keep the derived index (no i32 form in Bevy)"
        );
        assert_eq!(
            lexical_app
                .world()
                .resource::<FocusScopeState>()
                .traversal_ids(),
            vec!["lexical", "plain"],
            "the shadow scope still orders by the lexical key"
        );
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::drop_non_drop,
        reason = "test assertions on spawned ECS state"
    )]
    fn native_tab_indices_follow_reading_order_not_hierarchy() {
        use crate::input::focus::TraversalPolicy;

        let (mut app, window) = bevy_tab_app();
        let group = app
            .world_mut()
            .spawn((TabGroup::new(0), bevy::prelude::Visibility::Visible))
            .id();
        // Hierarchy (and registration) order is bottom, top, middle —
        // the reverse of the reading order the rects describe.
        let bottom = spawn_surface(&mut app, FocusSurface::new("bottom"), Some(group));
        let top = spawn_surface(&mut app, FocusSurface::new("top"), Some(group));
        let middle = spawn_surface(&mut app, FocusSurface::new("middle"), Some(group));
        app.update();
        {
            let mut scope = app.world_mut().resource::<FocusScopeState>().clone();
            scope.traversal_policy = TraversalPolicy::ReadingOrder;
            scope.set_rect("top", Vec2::new(0.0, 0.0), Vec2::new(10.0, 10.0));
            scope.set_rect("middle", Vec2::new(0.0, 100.0), Vec2::new(10.0, 10.0));
            scope.set_rect("bottom", Vec2::new(0.0, 200.0), Vec2::new(10.0, 10.0));
            app.world_mut().insert_resource(scope);
        }
        app.update();

        // WP-21-1/FOK-01: under the native engine the scope's effective
        // (reading) order is published as distinct TabIndex ranks, so
        // Bevy's observer steps top -> middle -> bottom regardless of
        // hierarchy/spawn order.
        assert_eq!(app.world().get::<TabIndex>(top), Some(&TabIndex(0)));
        assert_eq!(app.world().get::<TabIndex>(middle), Some(&TabIndex(1)));
        assert_eq!(app.world().get::<TabIndex>(bottom), Some(&TabIndex(2)));

        mark_tab_visible(&mut app, &[group, bottom, top, middle]);
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(top, FocusCause::Navigated);
        app.update();
        send_tab(&mut app, window);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(middle),
            "Bevy tab follows the reading-order ranks, not the hierarchy"
        );
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("middle"),
            "the scope mirrors the native step"
        );
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::drop_non_drop,
        reason = "test assertions on spawned ECS state"
    )]
    fn native_tab_indices_rank_lexical_exclude_untraversable_keep_explicit() {
        use crate::input::focus::FocusOrderKey;

        let (mut app, _window) = bevy_tab_app();
        let panel = spawn_surface(
            &mut app,
            FocusSurface::new("panel")
                .descendants_traversable(false)
                .child(FocusSurface::new("inner")),
            None,
        );
        let plain = spawn_surface(&mut app, FocusSurface::new("plain"), None);
        let lexical = spawn_surface(
            &mut app,
            FocusSurface::new("lexical").order_key(FocusOrderKey::lexical("first")),
            None,
        );
        let explicit = spawn_surface(&mut app, FocusSurface::new("explicit").tab_index(7), None);
        // The inner surface entity is panel's spawned child.
        let inner = app
            .world()
            .get::<bevy::ecs::hierarchy::Children>(panel)
            .expect("panel children")
            .first()
            .copied()
            .expect("inner child");
        app.update();
        app.update();

        // Effective order: ordered policy puts the keyed lexical first,
        // then the unkeyed traversable surfaces (panel, plain, and the
        // exempt-but-traversable explicit, whose slot the ranks keep)
        // in registration order — the Added-pass registration order
        // across archetypes is not spawn order, so panel/plain are
        // asserted as a distinct pair after the keyed slot rather than
        // by exact value. Inner is inside an untraversable subtree:
        // rank -1, directly focusable only.
        assert_eq!(
            app.world().get::<TabIndex>(lexical),
            Some(&TabIndex(0)),
            "lexical key ranks first natively (was hierarchy-tied at 0)"
        );
        let panel_index = app.world().get::<TabIndex>(panel).expect("panel index");
        let plain_index = app.world().get::<TabIndex>(plain).expect("plain index");
        assert!(
            panel_index.0 >= 1 && plain_index.0 >= 1 && panel_index.0 != plain_index.0,
            "unkeyed surfaces rank distinctly after the keyed slot: panel={panel_index:?}, plain={plain_index:?}"
        );
        assert_eq!(
            app.world().get::<TabIndex>(inner),
            Some(&TabIndex(-1)),
            "descendantsAreTraversable: false reaches the native indices"
        );
        assert_eq!(
            app.world().get::<TabIndex>(explicit),
            Some(&TabIndex(7)),
            "an explicit builder index is exempt from rank ownership"
        );
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on spawned ECS state"
    )]
    fn nested_autofocus_applies_per_enclosing_scope() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::UiFoundationPlugin));
        let top = spawn_surface(&mut app, FocusSurface::new("top").autofocus(true), None);
        app.update();
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("top")
        );
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(top));

        // Flutter `_Autofocus.applyIfValid` (focus_manager.dart:152-170)
        // checks the *enclosing* scope: the panel scope has no focused
        // child yet, so its nested autofocus applies even though the
        // root scope already focused `top`.
        let panel = spawn_surface(
            &mut app,
            FocusSurface::new("panel").child(FocusSurface::new("inner").autofocus(true)),
            None,
        );
        app.update();
        let inner = app
            .world()
            .resource::<FocusEntityMap>()
            .entity_of("inner")
            .expect("inner bound");
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("inner"),
            "nested autofocus wins inside its own scope"
        );
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(inner));

        // A second autofocused sibling under the same panel does not
        // steal: that scope's focused child now exists (first-wins).
        spawn_surface(
            &mut app,
            FocusSurface::new("inner2").autofocus(true),
            Some(panel),
        );
        app.update();
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("inner"),
            "sibling autofocus under the same enclosing scope is blocked"
        );
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(inner));
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on spawned ECS state"
    )]
    fn modal_tab_group_cycles_internally_under_bevy_tab_navigation() {
        let (mut app, window) = bevy_tab_app();
        // Modal scope (WP-6/F-06): the group surface carries
        // `TabGroup { modal: true }` for its subtree; `outside` sits in
        // a separate non-modal group and must never be reached by
        // tabbing from inside the modal scope.
        let modal = spawn_surface(
            &mut app,
            FocusSurface::new("modal").tab_group(0, true),
            None,
        );
        let a = spawn_surface(&mut app, FocusSurface::new("a"), Some(modal));
        let b = spawn_surface(&mut app, FocusSurface::new("b"), Some(modal));
        let outside_group = app
            .world_mut()
            .spawn((TabGroup::new(1), bevy::prelude::Visibility::Visible))
            .id();
        let outside = spawn_surface(&mut app, FocusSurface::new("outside"), Some(outside_group));
        mark_tab_visible(&mut app, &[modal, a, b, outside_group, outside]);
        app.update();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(b, FocusCause::Navigated);
        app.update();
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("b")
        );

        // One Tab press: exactly one step (Bevy owns Tab via the probe
        // gate; foundation polling stays off), wrapping b -> a inside
        // the modal group instead of leaving for `outside`.
        send_tab(&mut app, window);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(a),
            "modal group cycles internally (b wraps to a, never outside)"
        );
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("a"),
            "the shadow scope mirrors the single Bevy step"
        );

        send_tab(&mut app, window);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(b),
            "second press cycles a -> b, still inside the modal scope"
        );
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("b")
        );
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on spawned ECS state"
    )]
    fn bevy_tab_skips_skip_traversal_surface_that_stays_programmatically_focusable() {
        let (mut app, window) = bevy_tab_app();
        let group = app
            .world_mut()
            .spawn((TabGroup::new(0), bevy::prelude::Visibility::Visible))
            .id();
        let first = spawn_surface(&mut app, FocusSurface::new("first"), Some(group));
        let hidden = spawn_surface(
            &mut app,
            FocusSurface::new("hidden").skip_traversal(true),
            Some(group),
        );
        let last = spawn_surface(&mut app, FocusSurface::new("last"), Some(group));
        mark_tab_visible(&mut app, &[group, first, hidden, last]);
        app.update();
        // Flutter `skipTraversal` (focus_scope.dart:286-298): spawned as
        // TabIndex(-1), so Bevy sequential tabbing passes it by.
        assert_eq!(app.world().get::<TabIndex>(hidden), Some(&TabIndex(-1)));

        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(first, FocusCause::Navigated);
        app.update();
        send_tab(&mut app, window);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(last),
            "one Tab press lands on last, skipping the skip_traversal surface"
        );
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("last")
        );

        // …but it stays programmatically focusable (direct selection):
        // focusing it through InputFocus mirrors into the scope.
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(hidden, FocusCause::Navigated);
        app.update();
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("hidden"),
            "skip_traversal surfaces remain explicitly focusable"
        );
    }

    /// WP-25-3/F-38: stops under a parentless UI root container tab
    /// through the native engine with no host group wiring — the
    /// root group materializes on the container, and one `Tab` press
    /// steps exactly once in native (`TabIndex`) order (explicit
    /// indices exempt from rank sync make the native successor of
    /// `a` be `c`, where scope-widget order would step to `b`).
    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on spawned ECS state"
    )]
    fn bevy_tab_in_parentless_root_moves_exactly_once_in_native_order() {
        let (mut app, window) = bevy_tab_app();
        let root = app
            .world_mut()
            .spawn((
                bevy::ui::Node::default(),
                bevy::prelude::Visibility::Visible,
            ))
            .id();
        let a = spawn_surface(&mut app, FocusSurface::new("a").tab_index(0), Some(root));
        let b = spawn_surface(&mut app, FocusSurface::new("b").tab_index(2), Some(root));
        let c = spawn_surface(&mut app, FocusSurface::new("c").tab_index(1), Some(root));
        mark_tab_visible(&mut app, &[root, a, b, c]);
        app.update();
        app.update();
        let group = app
            .world()
            .get::<TabGroup>(root)
            .expect("root TabGroup materialized on the parentless root");
        assert_eq!(group.order, 0);
        assert!(!group.modal, "the materialized root group is non-modal");

        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(a, FocusCause::Navigated);
        app.update();
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("a")
        );

        send_tab(&mut app, window);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(c),
            "one Tab press steps exactly once, in native TabIndex order"
        );
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("c"),
            "the shadow scope mirrors the single native step"
        );
    }

    /// WP-25-3/FOK-18: in a mixed app (grouped stops exist elsewhere),
    /// a focus in a parentless root *without* a group ancestor keeps
    /// the foundation scope step — exactly once — instead of being
    /// jumped into the foreign group by upstream's
    /// `NoTabGroupForCurrentFocus` recovery. The dispatch terminal
    /// step owns the press (`closedLoop` included) before the window.
    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on spawned ECS state"
    )]
    fn bevy_tab_from_ungrouped_parentless_root_steps_scope_not_foreign_group() {
        let (mut app, window) = bevy_tab_app();
        let group = app
            .world_mut()
            .spawn((TabGroup::new(0), bevy::prelude::Visibility::Visible))
            .id();
        let grouped_first = spawn_surface(&mut app, FocusSurface::new("g1"), Some(group));
        let grouped_second = spawn_surface(&mut app, FocusSurface::new("g2"), Some(group));
        // No Node, no TabGroup: the F-38 materialization must not
        // claim this root, so its stops stay ungrouped.
        let plain_root = app.world_mut().spawn_empty().id();
        let first = spawn_surface(&mut app, FocusSurface::new("u1"), Some(plain_root));
        let second = spawn_surface(&mut app, FocusSurface::new("u2"), Some(plain_root));
        let third = spawn_surface(&mut app, FocusSurface::new("u3"), Some(plain_root));
        mark_tab_visible(
            &mut app,
            &[
                group,
                grouped_first,
                grouped_second,
                plain_root,
                first,
                second,
                third,
            ],
        );
        app.update();
        app.update();
        assert!(
            app.world().get::<TabGroup>(plain_root).is_none(),
            "the plain (non-Node) root stays ungrouped"
        );

        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(first, FocusCause::Navigated);
        app.update();
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("u1")
        );

        send_tab(&mut app, window);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(second),
            "Tab from the ungrouped focus steps the scope exactly once, never into the foreign group"
        );
        assert_eq!(
            app.world().resource::<FocusScopeState>().focused_id(),
            Some("u2")
        );
    }
}
