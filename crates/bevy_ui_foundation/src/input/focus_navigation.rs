//! Bevy-native tab-navigation bridge: the plugin probe and the
//! `FocusSurface` spawn mapping.
//!
//! Flutter has exactly one traversal authority — the `FocusManager` tree
//! (`focus_manager.dart:456,1351,1668`; `focus_traversal.dart:1432,1620,1942`
//! for the traversal policies that run on it). The Bevy mirror of that
//! single authority is `bevy_input_focus`'s `TabNavigation`: entities carry
//! `TabIndex`/`TabGroup`, and its `TabNavigationPlugin` observer (fed by
//! `InputDispatchPlugin` through a primary window) owns the `Tab` key.
//! This module is the thin mapping layer that keeps the string-ID
//! [`FocusScopeState`] a shadow of that engine instead of a second one
//! (finding A-10, `plans/bevy-ui-integration.md` WP-6):
//!
//! * [`NativeTabNavigationActive`] records — latched in the foundation
//!   plugin's `build` and re-evaluated in `finish` against the final
//!   plugin set, the same pattern `Md3CorePlugin` uses for its plugin
//!   probes — whether the native tab engine ended up registered, i.e.
//!   both `TabNavigationPlugin` *and* `InputDispatchPlugin` (upstream's
//!   observer is fed by dispatch and attaches to the primary window at
//!   `Startup`, so either plugin alone can never step). Plugin presence
//!   alone is not sufficient for the engine to *fire* (F-01/WP-22-1):
//!   upstream `navigate` fails with `NoTabGroups` while no group is
//!   queryable and with `NoFocusableEntities` while every group subtree
//!   holds no visible sequential stop, so the polling/fallback gates
//!   additionally require a gatherable group
//!   ([`TabGroupGatherable::is_gatherable_for`], WP-25-3/FOK-18+F-38:
//!   decided *per focused entity* — the current focus's nearest
//!   `TabGroup` ancestor must be the group upstream would gather from,
//!   so a grouped stop elsewhere never silences the fallback for a
//!   focus living outside every group). The foundation plugin spawns
//!   the non-modal root group (`TabGroup::new(0)` on the primary
//!   window at `Startup`, Flutter's always-present root scope,
//!   `focus_manager.dart:1668`) so window-parented subtrees tab
//!   natively with no host wiring, and materializes the same root
//!   group on parentless Bevy UI roots
//!   (`ensure_root_tab_groups_on_parentless_roots`) — the window is
//!   not a `ChildOf` ancestor of those roots, so without a real group
//!   on the root container itself upstream gathered only
//!   window-parented subtrees and the default app shape never tabbed
//!   natively (F-38). The polling traversal
//!   ([`super::handle_focus_traversal_system`]) and the design-crate
//!   fallbacks stay the stepping engines for a focus the native
//!   engine cannot gather from (no group ancestor, or the gathered
//!   set is empty), so a windowed app never double-steps, a headless
//!   host (window absent, observer unreachable) still steps exactly
//!   once through the scope, and a windowed app *without* the native
//!   plugins (the old primary-window gate's dead-Tab case) still
//!   traverses. String-scope
//!   policies with
//!   no Bevy equivalent (`TraversalEdgeBehavior::Leave`/`Stop`/`ParentScope`
//!   — Bevy tab always wraps — `descendantsAreTraversable`, …) stay
//!   effective in the scope itself; under the native engine the scope
//!   mirrors [`InputFocus`](bevy::input_focus::InputFocus) instead
//!   ([`super::mirror_input_focus_system`]) — except a
//!   non-`closedLoop` sequential edge, which the dispatch terminal
//!   step owns before the bubble reaches the window (WP-23-3/FOK-02).
//! * [`derived_tab_index`] is the one place builder flags become a Bevy
//!   `TabIndex`: an explicit builder index wins, then Flutter's
//!   `skipTraversal` (`focus_scope.dart:286-298` — programmatically
//!   focusable, never a tab stop) maps to `-1`, then a numeric
//!   [`FocusOrderKey`] (`focus_traversal.dart:1847`,
//!   `NumericFocusOrder`) maps to its (clamped) integer value. Lexical
//!   keys (`focus_traversal.dart:1884`) have no `i32` equivalent: they
//!   register into the scope's ordered policy only and keep the derived
//!   index, so Bevy orders them by hierarchy while the shadow scope
//!   still honors the lexical order.
//! * [`sync_focus_tab_indices_system`] closes that last gap while the
//!   native engine is registered (WP-21-1/FOK-01): it publishes the
//!   scope's *effective* traversal order ([`FocusScopeState::traversal_ids`]
//!   — the configured policy over widget order, reading order from the
//!   synced rects, or ordered keys, lexical ones included) as distinct
//!   `TabIndex` ranks on the bound surfaces, and `-1` (out of sequential
//!   order, still directly focusable) on registered-but-non-traversable
//!   ones (`skipTraversal`, `canRequestFocus: false`,
//!   `descendantsAreTraversable: false` subtrees). Bevy's stable
//!   `(tab group, TabIndex)` sort then steps in the scope's order
//!   instead of hierarchy order with truncated/clamped spawn indices.
//!   Explicit builder indices ([`super::FocusSurface::tab_index`]) are
//!   exempt. The spawn derivation above remains the initial value for
//!   the frames before the first sync (and the value in shapes without
//!   the native engine, where the polling traversal owns the order).
//! * [`enclosing_scope_has_focused_child`] implements Flutter's
//!   `_Autofocus.applyIfValid` gate (`focus_manager.dart:152-170`):
//!   autofocus applies only when the *enclosing scope* has no focused
//!   child yet, so nested scopes autofocus independently while siblings
//!   under one scope keep first-wins.

use super::focus::{FocusOrderKey, FocusScopeState};
use super::focus_surface::{ExplicitTabIndex, FocusSurfaceState};
use crate::core::MAX_ANCESTOR_WALK;
use bevy::app::App;
use bevy::camera::visibility::InheritedVisibility;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::{With, Without};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Query, Res, SystemParam};
use bevy::input_focus::InputDispatchPlugin;
use bevy::input_focus::directional_navigation::DirectionalNavigationPlugin;
use bevy::input_focus::tab_navigation::{
    NavAction, TabGroup, TabIndex, TabNavigation, TabNavigationPlugin,
};
use bevy::window::PrimaryWindow;
use std::collections::HashMap;

/// Whether Bevy's native tab engine is registered in this app: both
/// `TabNavigationPlugin` and `InputDispatchPlugin`.
///
/// Set by [`crate::UiFoundationPlugin`] in `build` and re-evaluated in
/// `finish` (see `refresh_native_tab_navigation_active`), so the
/// registration order of the foundation plugin against the host's
/// `DefaultPlugins`/design-crate bundles does not matter.
///
/// While this is `true` *and* a primary window exists (upstream attaches
/// its observer to the primary window at `Startup`), Bevy's tab observer
/// owns `Tab`/`Shift+Tab` and the foundation headless polling traversal
/// stays off — the string [`FocusScopeState`] then only mirrors
/// [`InputFocus`](bevy::input_focus::InputFocus) for bound entities.
///
/// While `false`, or with no primary window (headless hosts included),
/// the polling traversal is the one stepping engine: a lone
/// `TabNavigationPlugin` without dispatch — or without a window for its
/// observer — can never fire, so gating on it alone would reintroduce
/// the dead-`Tab` case the probe exists to remove.
///
/// The resource is absent when the traversal system is used standalone
/// without [`crate::UiFoundationPlugin`]; the system then polls
/// (headless-first default — register the foundation plugin for the
/// native-owned shapes).
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct NativeTabNavigationActive(pub bool);

/// Whether Bevy's native focused-input dispatch is registered in
/// this app: `InputDispatchPlugin` alone (WP-22-5/F-03).
///
/// Latched exactly like [`NativeTabNavigationActive`]: set by
/// [`crate::UiFoundationPlugin`] in `build` and re-evaluated in
/// `finish` against the final plugin set (see
/// `refresh_native_input_dispatch_active`), and seeded by
/// [`super::AppInteractionUiExt::register_interaction_primitives`]
/// for direct callers.
///
/// While this is `true` *and* a primary window exists (upstream dispatch
/// reads `Single<PrimaryWindow>` and does nothing without one), the
/// foundation keyboard paths run as `On<FocusedInput<KeyboardInput>>`
/// observers in `PreUpdate` dispatch — the same channel native widgets
/// and the tab observer already use.
///
/// The `Update` polling systems then stand down, so a key is never
/// handled twice and a `Handled` key can actually suppress the
/// ancestors' shortcut/escape handling via `propagate(false)` (Flutter's
/// `Focus.onKeyEvent` bubble, `focus_manager.dart:2366-2374`).
///
/// In every other shape (no dispatch plugin, or no primary window for
/// it to dispatch to — headless hosts included) the polling systems are
/// the one dispatch engine, unchanged.
///
/// The resource is absent when the polling systems are used standalone
/// without [`crate::UiFoundationPlugin`]/`register_interaction_primitives`;
/// they then poll (headless-first default).
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct NativeInputDispatchActive(pub bool);

/// Re-evaluates [`NativeInputDispatchActive`] against the app's
/// current plugin set and inserts it.
///
/// Called from [`crate::UiFoundationPlugin`]'s `build` and again
/// from its `finish` (covering bundles that register
/// `InputDispatchPlugin` after the foundation layer), plus from
/// `register_interaction_primitives` for direct callers.
///
/// Md3/Cupertino register the plugin inside their own `build`, so
/// only `finish` sees the final set. Idempotent: the resource is
/// simply overwritten with the current answer.
#[allow(
    clippy::redundant_pub_crate,
    reason = "probe refresh shared with the crate root via the crate-visible re-export in input/mod.rs; the private module alone does not surface it there"
)]
pub(crate) fn refresh_native_input_dispatch_active(app: &mut App) {
    app.insert_resource(NativeInputDispatchActive(
        app.is_plugin_added::<InputDispatchPlugin>(),
    ));
}

/// Returns `true` when the native dispatch path owns this frame's
/// keyboard input.
///
/// The [`NativeInputDispatchActive`] probe must be on *and* a primary
/// window must exist for upstream dispatch to target. Without a window,
/// `dispatch_focused_input` never triggers, so the polling fallback must
/// stay live (WP-22-5/F-03 gate).
#[must_use]
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-internal dispatch gate shared by the sibling input modules; pub would widen it into public API"
)]
pub(crate) fn native_dispatch_owns(
    probe: Option<&NativeInputDispatchActive>,
    has_primary_window: bool,
) -> bool {
    probe.is_some_and(|probe| probe.0) && has_primary_window
}

/// Whether Bevy's native directional-navigation stack is registered
/// in this app: `DirectionalNavigationPlugin` alone (WP-22-9/F-08).
///
/// Latched exactly like [`NativeTabNavigationActive`]: set by
/// [`crate::UiFoundationPlugin`] in `build` and re-evaluated in
/// `finish` against the final plugin set (see
/// `refresh_native_directional_navigation_active`), and seeded by
/// [`super::AppInteractionUiExt::register_interaction_primitives`]
/// for direct callers.
///
/// The plugin registers the
/// [`DirectionalNavigationMap`](bevy::input_focus::directional_navigation::DirectionalNavigationMap)
/// and the `AutoNavigationConfig` the map feed
/// ([`super::sync_directional_navigation_map_system`]) and the
/// `AutoDirectionalNavigator` delegation in
/// [`super::handle_focus_directional_system`] read.
///
/// Upstream registers no observer of its own, so a foundation arrow
/// system is the caller (Flutter's `DirectionalFocusAction`,
/// `focus_traversal.dart:2522`).
///
/// While the probe is explicitly `false` the feed and the navigator
/// tier stand down (manual map edges still work through the design
/// crates' own map consult); a missing probe resource (systems used
/// standalone) leaves the resource-presence checks in charge,
/// mirroring the tab-rank sync.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct NativeDirectionalNavigationActive(pub bool);

/// Re-evaluates [`NativeDirectionalNavigationActive`] against the
/// app's current plugin set and inserts it.
///
/// Called from [`crate::UiFoundationPlugin`]'s `build` and again
/// from its `finish` (covering bundles that register
/// `DirectionalNavigationPlugin` after the foundation layer), plus
/// from `register_interaction_primitives` for direct callers.
///
/// Md3 and Cupertino register the plugin inside their own `build`, so
/// only `finish` sees the final set. Idempotent: the resource is
/// simply overwritten with the current answer.
#[allow(
    clippy::redundant_pub_crate,
    reason = "probe refresh shared with the crate root via the crate-visible re-export in input/mod.rs; the private module alone does not surface it there"
)]
pub(crate) fn refresh_native_directional_navigation_active(app: &mut App) {
    app.insert_resource(NativeDirectionalNavigationActive(
        app.is_plugin_added::<DirectionalNavigationPlugin>(),
    ));
}

/// Re-evaluates [`NativeTabNavigationActive`] against the app's current
/// plugin set and inserts it.
///
/// Called from [`crate::UiFoundationPlugin`]'s `build` (covering hosts
/// that register the navigation plugins first) and again from its
/// `finish` (covering hosts and design-crate bundles that register them
/// afterwards).
///
/// `CupertinoPlugin`, for example, registers the navigation plugins
/// after the foundation layer inside its own `build`, so only `finish`
/// sees the final set. Idempotent: the resource is simply overwritten
/// with the current answer.
#[allow(
    clippy::redundant_pub_crate,
    reason = "probe refresh shared with the crate root via the crate-visible re-export in input/mod.rs; the private module alone does not surface it there"
)]
pub(crate) fn refresh_native_tab_navigation_active(app: &mut App) {
    // Both halves of the upstream engine: the tab observer alone never
    // fires without `InputDispatchPlugin` feeding it `FocusedInput`s
    // (the Md3/Cupertino bundles register dispatch only when
    // `InputPlugin` is present, so a lone `TabNavigationPlugin` is a
    // real, reachable shape — see the dispatch-absent tests).
    app.insert_resource(NativeTabNavigationActive(
        app.is_plugin_added::<TabNavigationPlugin>()
            && app.is_plugin_added::<InputDispatchPlugin>(),
    ));
}

/// Answers whether Bevy's native tab engine can actually step right
/// now (WP-22-1/F-01, WP-25-3/FOK-18+F-38).
///
/// Plugin presence ([`NativeTabNavigationActive`]) and a primary window
/// are necessary but not sufficient.
///
/// Upstream `TabNavigation::navigate` returns `NoTabGroups` while no
/// group is queryable (its group query requires `Children`) and
/// `NoFocusableEntities` while every group subtree holds no visible
/// sequential stop; its observer only recovers from
/// `NoTabGroupForCurrentFocus` by jumping to the first gathered stop.
///
/// Gating the polling/fallback engines on plugin presence alone
/// therefore left `Tab` dead in the default windowed app, where no
/// group exists at all (F-01).
///
/// The gate is decided *per focused entity* ([`Self::is_gatherable_for`]):
/// upstream gathers from the focused entity's nearest `TabGroup`
/// ancestor (a modal group traps the gather inside itself; a non-modal
/// group gathers every non-modal group), exactly the shape its gather
/// walks. The walk is bounded by `MAX_ANCESTOR_WALK`, like the other
/// ancestor walks.
///
/// Existence of a gathered stop *somewhere* is not enough: a focus in a
/// parentless root without a group ancestor must keep the
/// polling/fallback engines, not be jumped into a foreign group by
/// upstream's `NoTabGroupForCurrentFocus` recovery (FOK-18).
///
/// The non-modal root group spawned on the primary window
/// (`spawn_root_tab_group_on_primary_windows`) gathers only
/// window-parented subtrees. Parentless Bevy UI roots gather once
/// `ensure_root_tab_groups_on_parentless_roots` materializes the root
/// group on the root container (or a host group container, a
/// [`FocusSurface`](super::FocusSurface) built with `tab_group(..)`, or
/// a modal dialog/sheet subtree provides the ancestor).
///
/// The [`NativeTabNavigationActive`] probe stays as the plugin-presence
/// half and this parameter is the gather-presence half of every
/// "native tab owns" gate.
#[derive(SystemParam)]
pub struct TabGroupGatherable<'w, 's> {
    /// Sequential-stop candidates (any `TabIndex`; filtered in the check).
    stops: Query<
        'w,
        's,
        (
            Entity,
            &'static TabIndex,
            Option<&'static InheritedVisibility>,
        ),
    >,
    /// `ChildOf` links for the ancestor walk.
    parents: Query<'w, 's, &'static ChildOf>,
    /// `TabGroup` values by entity (modal/order drive the gather shape).
    groups: Query<'w, 's, &'static TabGroup>,
}

impl TabGroupGatherable<'_, '_> {
    /// Returns `true` when some visible `TabIndex >= 0` stop has a
    /// `TabGroup` ancestor.
    ///
    /// That is the precondition for upstream's `TabNavigation::navigate`
    /// to return a stop instead of `NoTabGroups`/`NoFocusableEntities`.
    /// Hidden stops are skipped exactly as upstream's gather skips them;
    /// an entity with no `InheritedVisibility` counts as visible,
    /// entities without visibility propagation included.
    ///
    /// Existential over the whole app (WP-22-1/F-01). Kept for the
    /// no-current-focus case ([`Self::is_gatherable_for`] with `None`:
    /// upstream then returns the first gathered stop) and for hosts
    /// probing gatherability without a focus; the stepping gates
    /// themselves use the per-entity form (WP-25-3/FOK-18).
    #[must_use]
    pub fn is_gatherable(&self) -> bool {
        self.stops
            .iter()
            .filter(|(_, tab_index, visibility)| {
                tab_index.0 >= 0 && visibility.is_none_or(|visible| visible.get())
            })
            .any(|(entity, _, _)| self.nearest_group_ancestor(entity).is_some())
    }

    /// Returns `true` when upstream's tab engine would step *from
    /// `entity`* without its `NoTabGroupForCurrentFocus` recovery jump
    /// (WP-25-3/FOK-18).
    ///
    /// The entity must have a `TabGroup` ancestor (bounded by
    /// `MAX_ANCESTOR_WALK`; the entity itself does not count, matching
    /// upstream's ancestor walk), and the entity itself must be one
    /// of the visible sequential stops upstream gathers from that
    /// nearest group — upstream steps by position in the gathered
    /// list, so a descendant focus (an inner editor child of a stop)
    /// would only ever return the first/last stop, never its own
    /// neighbour (#351). For a modal ancestor that group is the
    /// modal group itself; otherwise it is every non-modal group.
    /// Descendant focuses are stepped from their ancestor stop by
    /// [`Self::step_tab_from_descendant_focus`] instead.
    ///
    /// An entity outside every group never gathers, even when grouped
    /// stops exist elsewhere: the polling/fallback engines own its `Tab`
    /// then, instead of upstream jumping it into a foreign group.
    ///
    /// `None` (no current focus) falls back to the existential
    /// [`Self::is_gatherable`]: upstream returns the first gathered
    /// stop from no focus, so any gathered stop means the engine can
    /// fire. Callers pass the primary window entity as `None`; upstream
    /// treats a window focus the same way (its recovery lands on the
    /// first gathered stop).
    #[must_use]
    pub fn is_gatherable_for(&self, entity: Option<Entity>) -> bool {
        let Some(entity) = entity else {
            return self.is_gatherable();
        };
        // Upstream steps *from* a gathered stop: its position lookup
        // runs over the gathered list, so a focus that merely lives
        // inside a gathering group (a widget's inner editor child,
        // say) is not stepped from — upstream would return the
        // first/last gathered stop instead (#351). The gate therefore
        // requires the entity itself to be a gathered stop.
        let Some(current_group) = self.nearest_group_ancestor(entity) else {
            return false;
        };
        self.stops
            .iter()
            .filter(|(_, tab_index, visibility)| {
                tab_index.0 >= 0 && visibility.is_none_or(|visible| visible.get())
            })
            .any(|(stop, _, _)| stop == entity && self.stop_gathered_from(stop, current_group))
    }

    /// The nearest ancestor of `entity` that is itself a visible
    /// sequential tab stop (`TabIndex >= 0`), bounded by
    /// `MAX_ANCESTOR_WALK`.
    ///
    /// Widgets whose live focus rests on an inner child (the native
    /// text editor of a text field, whose stop is the field root)
    /// resolve their `Tab` step from that ancestor stop: upstream
    /// cannot step from the child, because the child is not in its
    /// gathered list.
    #[must_use]
    pub fn ancestor_tab_stop(&self, entity: Entity) -> Option<Entity> {
        self.parents
            .iter_ancestors(entity)
            .take(MAX_ANCESTOR_WALK)
            .find(|ancestor| {
                self.stops
                    .get(*ancestor)
                    .is_ok_and(|(_, tab_index, visibility)| {
                        tab_index.0 >= 0 && visibility.is_none_or(|visible| visible.get())
                    })
            })
    }

    /// The tab stop `entity` itself represents for traversal: the
    /// entity when it is a visible sequential stop, else its nearest
    /// ancestor stop ([`Self::ancestor_tab_stop`]).
    ///
    /// Polling gates that ask whether upstream already stepped this
    /// press resolve the current focus through here: by the time an
    /// `Update` system runs, a widget's sync may already have moved
    /// focus from the stop upstream landed on onto its inner editor
    /// child, and the stricter [`Self::is_gatherable_for`] would
    /// otherwise read that as "upstream never stepped" and step a
    /// second time (#351).
    #[must_use]
    pub fn tab_stop_of(&self, entity: Entity) -> Option<Entity> {
        if self
            .stops
            .get(entity)
            .is_ok_and(|(_, tab_index, visibility)| {
                tab_index.0 >= 0 && visibility.is_none_or(|visible| visible.get())
            })
        {
            Some(entity)
        } else {
            self.ancestor_tab_stop(entity)
        }
    }

    /// Steps `Tab`/`Shift+Tab` from the ancestor tab stop of a
    /// descendant focus (`entity`), publishing the target through
    /// `focus`.
    ///
    /// The step itself is upstream's: `TabNavigation::navigate` runs
    /// over a temporary [`InputFocus`](bevy::input_focus::InputFocus)
    /// holding the ancestor stop, so tree (children) order, group
    /// order, and modal traps are exactly upstream's — never a
    /// rebuilt gather ordered by entity index, which entity reuse
    /// and out-of-order insertion would skew. Only an ancestor stop
    /// outside every `TabGroup` (upstream cannot gather from it)
    /// falls back to the plain sequential stop list.
    ///
    /// Returns the published target (`Some`) when an ancestor stop
    /// exists — the ancestor itself when it is the only gathered
    /// stop, so the press is owned and focus stays — and `None`
    /// when `entity` has no ancestor stop.
    pub fn step_tab_from_descendant_focus(
        &self,
        nav: &TabNavigation,
        focus: &mut bevy::input_focus::InputFocus,
        entity: Entity,
        forward: bool,
    ) -> Option<Entity> {
        let ancestor = self.ancestor_tab_stop(entity)?;
        if self.nearest_group_ancestor(ancestor).is_none() {
            let mut stops: Vec<(i32, u32, Entity)> = self
                .stops
                .iter()
                .filter(|(_, tab_index, visibility)| {
                    tab_index.0 >= 0 && visibility.is_none_or(|visible| visible.get())
                })
                .map(|(stop, tab_index, _)| (tab_index.0, stop.index().index(), stop))
                .collect();
            stops.sort_by_key(|(index, ordinal, _)| (*index, *ordinal));
            return Some(
                step_tab_focus(focus, &stops, Some(ancestor), forward).unwrap_or(ancestor),
            );
        }
        let temp = bevy::input_focus::InputFocus::from_entity(ancestor);
        let action = if forward {
            NavAction::Next
        } else {
            NavAction::Previous
        };
        nav.navigate(&temp, action)
            .map_or(Some(ancestor), |target| {
                focus.set(target, bevy::input_focus::FocusCause::Navigated);
                Some(target)
            })
    }

    /// The nearest `TabGroup` ancestor of `entity` (ancestors only,
    /// bounded by `MAX_ANCESTOR_WALK`), copied out of the query.
    fn nearest_group_ancestor(&self, entity: Entity) -> Option<(Entity, TabGroup)> {
        self.parents
            .iter_ancestors(entity)
            .take(MAX_ANCESTOR_WALK)
            .find_map(|ancestor| {
                self.groups
                    .get(ancestor)
                    .ok()
                    .map(|group| (ancestor, *group))
            })
    }

    /// Whether upstream's gather from `current_group` (the focused
    /// entity's nearest group) would include `stop`.
    ///
    /// For a modal group, `stop` must descend from it without crossing
    /// another modal group (non-modal groups pass through). For a
    /// non-modal group, `stop`'s own nearest group must be non-modal
    /// (upstream gathers every non-modal group directly and skips modal
    /// subtrees).
    fn stop_gathered_from(&self, stop: Entity, current_group: (Entity, TabGroup)) -> bool {
        let (group_entity, group) = current_group;
        if group.modal {
            for ancestor in self.parents.iter_ancestors(stop).take(MAX_ANCESTOR_WALK) {
                let Ok(found) = self.groups.get(ancestor) else {
                    continue;
                };
                if ancestor == group_entity {
                    return true;
                }
                if found.modal {
                    return false;
                }
            }
            false
        } else {
            self.nearest_group_ancestor(stop)
                .is_some_and(|(_, found)| !found.modal)
        }
    }
}

/// Spawns the non-modal root `TabGroup::new(0)` on every primary window
/// at `Startup` (WP-22-1/F-01).
///
/// This is Flutter's always-present root focus scope
/// (`focus_manager.dart:1668`, traversal from
/// `focus_traversal.dart:780`) in Bevy terms.
///
/// Registered by
/// [`super::AppInteractionUiExt::register_interaction_primitives`], so
/// [`crate::UiFoundationPlugin`] hosts — including the Md3/Cupertino
/// bundles, which register the foundation plugin — get it with no host
/// wiring, and direct `register_interaction_primitives` callers get the
/// same.
///
/// A window already carrying a `TabGroup` keeps the host's value
/// (order/modal are the host's choice there); the insert only fills the
/// gap upstream's observer needs before its own `Startup` attach runs
/// in the same schedule.
///
/// This group gathers stops parented under the window itself (the
/// common test/manual shape, and window-hosted subtrees). Parentless
/// Bevy UI roots are not window descendants and get their own root
/// group from `ensure_root_tab_groups_on_parentless_roots`
/// (WP-25-3/F-38) — see [`TabGroupGatherable`].
#[allow(
    clippy::redundant_pub_crate,
    reason = "registered from the sibling register module; the private focus_navigation module alone does not surface it there"
)]
pub(crate) fn spawn_root_tab_group_on_primary_windows(
    mut commands: Commands,
    windows: Query<(Entity, Option<&TabGroup>), With<PrimaryWindow>>,
) {
    for (window, existing) in &windows {
        if existing.is_none() {
            commands.entity(window).insert(TabGroup::new(0));
        }
    }
}

/// Materializes the non-modal root `TabGroup::new(0)` on every
/// parentless Bevy UI root container (WP-25-3/F-38).
///
/// This is Flutter's always-present root focus scope
/// (`focus_manager.dart:1668`) in Bevy terms, for the trees the window
/// group cannot reach.
///
/// Bevy UI roots are parentless `Node` entities, not descendants of
/// the primary window, so the window root group
/// (`spawn_root_tab_group_on_primary_windows`) never gathers stops
/// under them and the native engine never owned `Tab` in the default
/// app shape.
///
/// Inserting the root group on the root container itself makes its
/// stops gatherable (upstream walks the group's descendants), so the
/// native observer owns `Tab` for the default shape. Meanwhile the
/// per-entity gate ([`TabGroupGatherable::is_gatherable_for`]) keeps
/// ungrouped focuses (stops outside any `Node` root, before the first
/// materialization run) on the polling/fallback engines.
///
/// Guards, all preserving existing ownership: a root that already
/// carries a `TabGroup` keeps the host's value (order/modal are the
/// host's choice); a root that is itself a sequential stop
/// (`TabIndex >= 0`) is skipped.
///
/// Upstream excludes `TabGroup` entities from its gather, so grouping
/// a stop root would drop the stop itself (its descendants are reached
/// as before, through the fallback engines or a host group container).
/// Primary windows are excluded (they get the window root group above).
///
/// Registered by
/// [`super::AppInteractionUiExt::register_interaction_primitives`]
/// in `Startup` (roots spawned before the first update) and in
/// `Update` at the head of the focus chain (roots spawned later
/// gather from the next frame; a `Tab` press is never that fast).
///
/// Each run only inserts where the group is missing.
#[allow(
    clippy::redundant_pub_crate,
    reason = "registered from the sibling register module; the private focus_navigation module alone does not surface it there"
)]
pub(crate) fn ensure_root_tab_groups_on_parentless_roots(
    mut commands: Commands,
    roots: Query<
        (Entity, Option<&TabIndex>),
        (
            With<bevy::ui::Node>,
            Without<ChildOf>,
            Without<TabGroup>,
            Without<PrimaryWindow>,
        ),
    >,
) {
    for (root, tab_index) in &roots {
        if tab_index.is_none_or(|index| index.0 < 0) {
            commands.entity(root).insert(TabGroup::new(0));
        }
    }
}

/// Maps builder flags to the Bevy `TabIndex` spawned on a focus surface.
///
/// This is the initial value; [`sync_focus_tab_indices_system`]
/// republishes the effective order as ranks while the native engine is
/// registered, explicit indices excepted.
///
/// Precedence (highest first): an explicit builder index; then
/// `skip_traversal` (Flutter's `skipTraversal`,
/// `focus_scope.dart:286-298`) as `-1` — out of sequential tab order but
/// still directly/programmatically focusable; then a numeric
/// [`FocusOrderKey`] as its clamped integer value; otherwise `0`.
///
/// Fractions truncate, and negatives clamp to `0` because Bevy treats
/// every negative index as "not sequential", which would silently drop
/// negative Flutter orders from tabbing altogether. Lexical keys return
/// the derived `skip_traversal`/`0` index — see the module docs.
#[must_use]
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-internal spawn-mapping helper shared by the sibling focus modules; pub would widen it into public API"
)]
pub(crate) fn derived_tab_index(
    skip_traversal: bool,
    explicit: Option<i32>,
    order_key: Option<&FocusOrderKey>,
) -> i32 {
    if let Some(index) = explicit {
        return index;
    }
    if skip_traversal {
        return -1;
    }
    match order_key {
        Some(FocusOrderKey::Numeric(order)) => numeric_tab_index(*order),
        _ => 0,
    }
}

/// Clamps a numeric Flutter order (`NumericFocusOrder`,
/// `focus_traversal.dart:1847`) to a tabbable Bevy index.
///
/// Non-finite values fall back to `0`, the finite range saturates at the
/// `i32` bounds, fractions truncate toward zero, and the result clamps to
/// `>= 0` (see [`derived_tab_index`]).
///
/// The exact `f64` key stays registered in the string scope, whose
/// ordered policy never loses the fractional/negative ordering the Bevy
/// index cannot express.
#[must_use]
#[allow(
    clippy::cast_possible_truncation,
    reason = "the f64 order is clamped to the finite i32 range first; truncating the fraction is the documented mapping"
)]
fn numeric_tab_index(order: f64) -> i32 {
    if !order.is_finite() {
        return 0;
    }
    let clamped = order.clamp(f64::from(i32::MIN), f64::from(i32::MAX));
    (clamped as i32).max(0)
}

/// Publishes the scope's effective traversal order as Bevy `TabIndex`
/// ranks on bound [`FocusSurfaceState`] entities (WP-21-1/FOK-01).
///
/// One authority, one order: while the [`NativeTabNavigationActive`]
/// probe reports Bevy's native tab engine registered, Bevy's observer
/// owns `Tab`.
///
/// So the order it steps through must be the scope's, not hierarchy
/// order over spawn-derived indices (lexical keys at `0`, numeric keys
/// truncated and clamped `>= 0`, reading order and
/// `descendantsAreTraversable` invisible natively).
///
/// This system writes each surface's position in
/// [`FocusScopeState::traversal_ids`] as its `TabIndex` (distinct ranks;
/// Bevy sorts stably by tab group, then index). Registered IDs that are
/// not traversable — skipped, `canRequestFocus: false`, or inside an
/// untraversable subtree — get `-1`, so they stay directly focusable but
/// out of sequential order, exactly as in the scope.
///
/// Registration, policy, flag, or rect changes are picked up on the next
/// run (rects arrive from `sync_focus_rects_system`, registered before
/// this system).
///
/// Exempt: surfaces spawned with an explicit builder `tab_index`
/// (`ExplicitTabIndex`) keep the host's value, and surfaces whose ID
/// is not (yet) registered in the scope are left alone.
///
/// While the probe reports the engine *absent*, the system stands down
/// and spawn-derived indices stand (the polling traversal owns the order
/// then); with no probe resource at all (system registered standalone)
/// it runs — the manual registrant asked for rank ownership explicitly.
///
/// Entities carrying only a host-set `TabIndex` without a surface
/// binding are never touched; their stops keep Bevy's hierarchy
/// tie-break among equal indices, as before.
#[allow(
    clippy::redundant_pub_crate,
    reason = "re-exported through the input module like the sibling focus systems; the private module alone does not surface it there"
)]
pub fn sync_focus_tab_indices_system(
    probe: Option<Res<NativeTabNavigationActive>>,
    scope: Option<Res<FocusScopeState>>,
    mut surfaces: Query<(
        Entity,
        &FocusSurfaceState,
        Option<&mut TabIndex>,
        Option<&ExplicitTabIndex>,
    )>,
    mut commands: Commands,
) {
    if probe.is_some_and(|probe| !probe.0) {
        return;
    }
    let Some(scope) = scope.as_deref() else {
        return;
    };
    let ranks: HashMap<&str, i32> = scope
        .traversal_ids()
        .into_iter()
        .enumerate()
        .map(|(index, id)| (id, i32::try_from(index).unwrap_or(i32::MAX)))
        .collect();
    for (entity, state, tab_index, explicit) in &mut surfaces {
        if explicit.is_some() || !scope.is_registered(&state.id) {
            continue;
        }
        let desired = ranks.get(state.id.as_str()).copied().unwrap_or(-1);
        match tab_index {
            Some(mut tab_index) => {
                if tab_index.0 != desired {
                    tab_index.0 = desired;
                }
            }
            None => {
                commands.entity(entity).insert(TabIndex(desired));
            }
        }
    }
}

/// Returns `true` when the scope enclosing a surface already has a
/// focused child.
///
/// This is Flutter's `_Autofocus` gate (`focus_manager.dart:152-170`:
/// autofocus applies only while `scope.focusedChild == null`).
///
/// `parent_id` is the surface's nearest enclosing surface ID (its
/// registered scope parent), or `None` for a top-level surface.
///
/// The root check is global: any focused ID's topmost ancestor is a
/// focused child of the root scope, so a top-level autofocus never
/// steals. A nested surface instead asks only about its own enclosing
/// scope — focus elsewhere in the tree does not block it, while a
/// focused sibling (or a focused descendant of a sibling subtree) under
/// the same scope does, preserving first-wins per scope.
#[must_use]
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-internal autofocus-gate helper shared by the sibling focus modules; pub would widen it into public API"
)]
pub(crate) fn enclosing_scope_has_focused_child(
    scope: &FocusScopeState,
    parent_id: Option<&str>,
) -> bool {
    if scope.focused_id().is_none() {
        return false;
    }
    parent_id.is_none_or(|parent| scope.has_focus(parent))
}

/// Steps `InputFocus` to the next or previous tab stop.
///
/// This backs WP-14/C52 `textInputAction.next`/`previous` (Flutter
/// `focusNode.nextFocus()`/`previousFocus()`,
/// `editable_text.dart:4011-4014`).
///
/// `stops` are `(TabIndex, Entity ordinal, entity)` triples already
/// sorted ascending (the MD3 `TextInputAction` stepper order); the
/// ordinal is [`bevy::ecs::entity::Entity`]'s generation-stripped index
/// so equal `TabIndex` values keep spawn order.
///
/// `current` is the entity whose stop to step from (the owning field
/// root or the focused native value entity — either may carry the stop).
///
/// Returns the entity focus moved to, or `None` when fewer than two
/// stops exist.
pub fn step_tab_focus(
    focus: &mut bevy::input_focus::InputFocus,
    stops: &[(i32, u32, Entity)],
    current: Option<Entity>,
    forward: bool,
) -> Option<Entity> {
    if stops.len() < 2 {
        return None;
    }
    let position = current
        .and_then(|entity| stops.iter().position(|(_, _, stop)| *stop == entity))
        .unwrap_or(0);
    let len = stops.len();
    let next = if forward {
        (position + 1) % len
    } else {
        (position + len - 1) % len
    };
    let target = stops[next].2;
    focus.set(target, bevy::input_focus::FocusCause::Navigated);
    Some(target)
}

#[cfg(test)]
mod tests {
    use super::{
        NativeDirectionalNavigationActive, NativeInputDispatchActive, NativeTabNavigationActive,
        TabGroupGatherable, derived_tab_index, enclosing_scope_has_focused_child,
        native_dispatch_owns, refresh_native_directional_navigation_active,
        refresh_native_input_dispatch_active, refresh_native_tab_navigation_active, step_tab_focus,
    };
    use crate::input::focus::{FocusOrderKey, FocusScopeState};
    use bevy::app::App;
    use bevy::camera::visibility::InheritedVisibility;
    use bevy::ecs::hierarchy::ChildOf;
    use bevy::ecs::system::SystemState;
    use bevy::input_focus::tab_navigation::{
        TabGroup, TabIndex, TabNavigation, TabNavigationPlugin,
    };
    use bevy::prelude::MinimalPlugins;
    use bevy::window::{PrimaryWindow, Window};

    #[test]
    fn derived_tab_index_maps_skip_explicit_and_numeric_keys() {
        // Flutter `skipTraversal` (focus_scope.dart:286-298): -1 keeps the
        // surface programmatic-focusable but out of sequential tab order.
        assert_eq!(derived_tab_index(false, None, None), 0);
        assert_eq!(derived_tab_index(true, None, None), -1);
        // An explicit index wins over every derivation.
        assert_eq!(derived_tab_index(true, Some(5), None), 5);
        assert_eq!(
            derived_tab_index(false, Some(2), Some(&FocusOrderKey::numeric(9.0))),
            2
        );
        // NumericFocusOrder (focus_traversal.dart:1847) maps to its value;
        // skip still wins over the key because a skipped node never tabs.
        assert_eq!(
            derived_tab_index(false, None, Some(&FocusOrderKey::numeric(3.0))),
            3
        );
        assert_eq!(
            derived_tab_index(true, None, Some(&FocusOrderKey::numeric(3.0))),
            -1
        );
        // Fractions truncate; negatives clamp to 0 (Bevy reads every
        // negative index as "not sequential"); non-finite falls back to 0.
        assert_eq!(
            derived_tab_index(false, None, Some(&FocusOrderKey::numeric(1.9))),
            1
        );
        assert_eq!(
            derived_tab_index(false, None, Some(&FocusOrderKey::numeric(-4.0))),
            0
        );
        assert_eq!(
            derived_tab_index(false, None, Some(&FocusOrderKey::numeric(f64::NAN))),
            0
        );
        assert_eq!(
            derived_tab_index(false, None, Some(&FocusOrderKey::numeric(f64::INFINITY))),
            0
        );
        // LexicalFocusOrder (focus_traversal.dart:1884) has no i32 form:
        // the derived index stands and the scope keeps the key.
        assert_eq!(
            derived_tab_index(false, None, Some(&FocusOrderKey::lexical("first"))),
            0
        );
        assert_eq!(
            derived_tab_index(true, None, Some(&FocusOrderKey::lexical("first"))),
            -1
        );
    }

    #[test]
    fn enclosing_scope_gate_blocks_per_scope_not_globally() {
        // Flutter `_Autofocus` (focus_manager.dart:152-170): the gate is
        // the *enclosing* scope's focusedChild, so nested scopes decide
        // independently.
        let mut scope = FocusScopeState::new();
        scope.register_child("inner", "panel");
        scope.register("other");
        assert!(!enclosing_scope_has_focused_child(&scope, None));
        assert!(!enclosing_scope_has_focused_child(&scope, Some("panel")));

        assert!(scope.focus("inner"));
        // Root scope: panel is its focused child (via inner) — blocked.
        assert!(enclosing_scope_has_focused_child(&scope, None));
        // Panel scope: inner is focused — blocked for its siblings.
        assert!(enclosing_scope_has_focused_child(&scope, Some("panel")));
        // An unrelated scope has no focused child — autofocus applies.
        assert!(!enclosing_scope_has_focused_child(&scope, Some("other")));
    }

    #[test]
    fn step_tab_focus_wraps_in_both_directions() {
        use bevy::input_focus::InputFocus;
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        let (a, b, c) = {
            let mut commands = app.world_mut().commands();
            (
                commands.spawn_empty().id(),
                commands.spawn_empty().id(),
                commands.spawn_empty().id(),
            )
        };
        app.world_mut().flush();
        let stops = [
            (0, a.index().index(), a),
            (0, b.index().index(), b),
            (0, c.index().index(), c),
        ];
        let mut focus = InputFocus::default();
        assert_eq!(step_tab_focus(&mut focus, &stops, Some(a), true), Some(b));
        assert_eq!(focus.get(), Some(b));
        assert_eq!(step_tab_focus(&mut focus, &stops, Some(c), true), Some(a));
        assert_eq!(step_tab_focus(&mut focus, &stops, Some(a), false), Some(c));
        assert_eq!(step_tab_focus(&mut focus, &stops[..1], Some(a), true), None);
    }

    #[test]
    fn probe_refresh_reads_the_current_plugin_set() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        refresh_native_tab_navigation_active(&mut app);
        assert_eq!(
            app.world().resource::<NativeTabNavigationActive>(),
            &NativeTabNavigationActive(false),
            "no native tab engine registered yet"
        );

        // The observer alone is not the engine: without
        // `InputDispatchPlugin` nothing ever feeds it a `Tab`, so the
        // probe must stay off (the refresh adds both halves).
        app.add_plugins(TabNavigationPlugin);
        refresh_native_tab_navigation_active(&mut app);
        assert_eq!(
            app.world().resource::<NativeTabNavigationActive>(),
            &NativeTabNavigationActive(false),
            "TabNavigationPlugin without InputDispatchPlugin can never fire"
        );

        app.add_plugins(bevy::input_focus::InputDispatchPlugin);
        refresh_native_tab_navigation_active(&mut app);
        assert_eq!(
            app.world().resource::<NativeTabNavigationActive>(),
            &NativeTabNavigationActive(true),
            "the refresh sees plugins added after the first evaluation"
        );
    }

    /// WP-22-5/F-03: the dispatch probe mirrors `InputDispatchPlugin`
    /// presence alone (no tab plugin needed), and the owns-gate
    /// conjoins a primary window — upstream dispatch silently does
    /// nothing without one, so polling must stay live windowless.
    #[test]
    fn dispatch_probe_refresh_reads_plugin_set_and_gate_requires_window() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        refresh_native_input_dispatch_active(&mut app);
        assert_eq!(
            app.world().resource::<NativeInputDispatchActive>(),
            &NativeInputDispatchActive(false),
            "no dispatch plugin registered yet"
        );
        assert!(
            !native_dispatch_owns(Some(&NativeInputDispatchActive(false)), true),
            "probe off never owns, window or not"
        );
        app.add_plugins(bevy::input_focus::InputDispatchPlugin);
        refresh_native_input_dispatch_active(&mut app);
        assert_eq!(
            app.world().resource::<NativeInputDispatchActive>(),
            &NativeInputDispatchActive(true),
            "the refresh sees plugins added after the first evaluation"
        );
        assert!(
            native_dispatch_owns(Some(&NativeInputDispatchActive(true)), true),
            "probe on plus a primary window: dispatch owns the frame"
        );
        assert!(
            !native_dispatch_owns(Some(&NativeInputDispatchActive(true)), false),
            "probe on without a primary window cannot dispatch: polling stays"
        );
        assert!(
            !native_dispatch_owns(None, true),
            "an absent probe (standalone polling use) never owns"
        );
    }

    /// #351: a focus resting on a descendant of a stop (a text
    /// field's native editor child) is not itself gatherable —
    /// upstream steps by position in the gathered list and would
    /// return the first stop — but it resolves to its ancestor stop,
    /// and stepping from the descendant moves to the ancestor stop's
    /// neighbour in both directions, wrapping.
    #[test]
    #[allow(
        clippy::expect_used,
        reason = "test assertions on the spawned tab stops"
    )]
    fn descendant_focus_resolves_to_ancestor_stop_and_steps_from_it() {
        use bevy::ecs::system::SystemState;
        use bevy::input_focus::InputFocus;

        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        let root = app.world_mut().spawn(TabGroup::new(0)).id();
        let first = app.world_mut().spawn((TabIndex(0), ChildOf(root))).id();
        let inner = app.world_mut().spawn(ChildOf(first)).id();
        let second = app.world_mut().spawn((TabIndex(0), ChildOf(root))).id();

        let mut state = SystemState::<(TabGroupGatherable, TabNavigation)>::new(app.world_mut());
        let (gate, nav) = state.get(app.world()).expect("gatherable probe");
        assert!(
            gate.is_gatherable_for(Some(first)),
            "the stop itself gathers"
        );
        assert!(
            !gate.is_gatherable_for(Some(inner)),
            "a descendant of a stop does not gather: upstream would \
             return the first stop instead of stepping from it"
        );
        assert_eq!(
            gate.ancestor_tab_stop(inner),
            Some(first),
            "the descendant resolves to its ancestor stop"
        );
        assert_eq!(gate.ancestor_tab_stop(first), None);

        let mut focus = InputFocus::default();
        assert_eq!(
            gate.step_tab_from_descendant_focus(&nav, &mut focus, inner, true),
            Some(second),
            "forward from the descendant steps past its ancestor stop"
        );
        focus.set(inner, bevy::input_focus::FocusCause::Navigated);
        assert_eq!(
            gate.step_tab_from_descendant_focus(&nav, &mut focus, inner, false),
            Some(second),
            "backward from the first stop's descendant wraps to the last stop"
        );
    }

    /// #351 (dialog trap): a descendant step inside a modal group
    /// wraps inside the modal group only — stops outside it are
    /// never stepped to.
    #[test]
    #[allow(
        clippy::expect_used,
        reason = "test assertions on the spawned tab stops"
    )]
    fn descendant_step_inside_modal_group_traps_focus() {
        use bevy::ecs::system::SystemState;
        use bevy::input_focus::InputFocus;

        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        let root = app.world_mut().spawn(TabGroup::new(0)).id();
        let outside = app.world_mut().spawn((TabIndex(0), ChildOf(root))).id();
        let modal = app
            .world_mut()
            .spawn((
                TabGroup {
                    order: 0,
                    modal: true,
                },
                ChildOf(root),
            ))
            .id();
        let first = app.world_mut().spawn((TabIndex(0), ChildOf(modal))).id();
        let inner = app.world_mut().spawn(ChildOf(first)).id();
        let second = app.world_mut().spawn((TabIndex(0), ChildOf(modal))).id();

        let mut state = SystemState::<(TabGroupGatherable, TabNavigation)>::new(app.world_mut());
        let (gate, nav) = state.get(app.world()).expect("gatherable probe");
        assert!(!gate.is_gatherable_for(Some(inner)));
        let mut focus = InputFocus::default();
        assert_eq!(
            gate.step_tab_from_descendant_focus(&nav, &mut focus, inner, true),
            Some(second),
            "forward inside the modal group reaches its second stop"
        );
        focus.set(inner, bevy::input_focus::FocusCause::Navigated);
        assert_eq!(
            gate.step_tab_from_descendant_focus(&nav, &mut focus, inner, false),
            Some(second),
            "backward wraps to the modal group's last stop, not outside"
        );
        let _ = outside;
    }

    /// WP-22-9/F-08: the directional probe mirrors
    /// `DirectionalNavigationPlugin` presence alone, latched like the
    /// tab/dispatch probes (build/finish refresh against the final
    /// plugin set, so bundle registration order does not matter).
    #[test]
    fn directional_probe_refresh_reads_plugin_set() {
        use bevy::input_focus::directional_navigation::DirectionalNavigationPlugin;

        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        refresh_native_directional_navigation_active(&mut app);
        assert_eq!(
            app.world().resource::<NativeDirectionalNavigationActive>(),
            &NativeDirectionalNavigationActive(false),
            "no directional plugin registered yet"
        );
        app.add_plugins(DirectionalNavigationPlugin);
        refresh_native_directional_navigation_active(&mut app);
        assert_eq!(
            app.world().resource::<NativeDirectionalNavigationActive>(),
            &NativeDirectionalNavigationActive(true),
            "the refresh sees plugins added after the first evaluation"
        );
    }

    /// WP-22-1/F-01: the interaction registrations spawn the non-modal
    /// root `TabGroup::new(0)` on the primary window at `Startup`
    /// (Flutter's always-present root scope,
    /// `focus_manager.dart:1668`), with no host group wiring. A window
    /// the host already grouped keeps the host's order/modal.
    #[test]
    #[allow(
        clippy::expect_used,
        reason = "test assertions on the spawned root TabGroup component"
    )]
    fn root_tab_group_spawned_on_primary_window_at_startup() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::UiFoundationPlugin));
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        app.update();
        let group = app
            .world()
            .get::<TabGroup>(window)
            .expect("root TabGroup spawned on the primary window");
        assert_eq!(group.order, 0, "root group order is TabGroup::new(0)");
        assert!(!group.modal, "the root group is non-modal");

        // A host-chosen group on the window is never overwritten.
        let mut host_app = App::new();
        host_app.add_plugins((MinimalPlugins, crate::UiFoundationPlugin));
        let host_window = host_app
            .world_mut()
            .spawn((
                Window::default(),
                PrimaryWindow,
                TabGroup {
                    order: 7,
                    modal: true,
                },
            ))
            .id();
        host_app.update();
        let host_group = host_app
            .world()
            .get::<TabGroup>(host_window)
            .expect("host TabGroup kept");
        assert_eq!(host_group.order, 7);
        assert!(
            host_group.modal,
            "host modal choice survives the spawn pass"
        );
    }

    /// WP-22-1/F-01 gate half: plugin presence plus a window is not
    /// enough — upstream `navigate` needs a group that actually gathers
    /// a visible sequential stop. The root group on the window gathers
    /// nothing while stops live under a parentless UI root (Bevy roots
    /// are not window descendants); a window-parented or explicitly
    /// grouped stop flips the gate, a negative or hidden one does not.
    #[test]
    #[allow(
        clippy::unwrap_used,
        reason = "SystemState parameter extraction in the gatherable probe test"
    )]
    fn gatherable_requires_grouped_visible_sequential_stop() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow, TabGroup::new(0)))
            .id();
        let root = app.world_mut().spawn_empty().id();
        let _parentless_stop = app.world_mut().spawn((TabIndex(0), ChildOf(root))).id();

        let mut state = SystemState::<TabGroupGatherable>::new(app.world_mut());
        assert!(
            !state.get(app.world()).unwrap().is_gatherable(),
            "the window root group alone gathers no parentless-root stop"
        );

        // Negative stops never count (out of sequential order upstream).
        let negative = app.world_mut().spawn((TabIndex(-1), ChildOf(window))).id();
        assert!(
            !state.get(app.world()).unwrap().is_gatherable(),
            "a grouped TabIndex(-1) is not a sequential stop"
        );

        // Hidden stops never count (upstream gather skips hidden subtrees;
        // the default `InheritedVisibility` is hidden).
        app.world_mut()
            .entity_mut(negative)
            .insert(TabIndex(0))
            .insert(InheritedVisibility::default());
        assert!(
            !state.get(app.world()).unwrap().is_gatherable(),
            "a grouped but hidden stop is not gathered"
        );

        app.world_mut()
            .entity_mut(negative)
            .insert(InheritedVisibility::VISIBLE);
        assert!(
            state.get(app.world()).unwrap().is_gatherable(),
            "a grouped visible sequential stop makes the engine gatherable"
        );

        // Removing the only grouped stop closes the gate again.
        app.world_mut().entity_mut(negative).remove::<TabIndex>();
        assert!(
            !state.get(app.world()).unwrap().is_gatherable(),
            "no grouped stops left: polling/fallback must stay active"
        );

        // An explicit group container gathers its subtree the same way.
        let group = app.world_mut().spawn(TabGroup::new(0)).id();
        let _grouped_stop = app.world_mut().spawn((TabIndex(0), ChildOf(group))).id();
        assert!(
            state.get(app.world()).unwrap().is_gatherable(),
            "an explicit TabGroup ancestor gathers its stops"
        );
    }

    /// WP-25-3/FOK-18: the gatherable gate decides per focused entity,
    /// not existentially. A grouped stop elsewhere makes
    /// [`TabGroupGatherable::is_gatherable`] true (the `None` case),
    /// but a focus without a `TabGroup` ancestor must not gather —
    /// upstream would jump it into the foreign group via
    /// `NoTabGroupForCurrentFocus` — while a focus inside a group
    /// (modal groups trap their own gather) gathers as before.
    #[test]
    #[allow(
        clippy::unwrap_used,
        reason = "SystemState parameter extraction in the per-entity gatherable probe test"
    )]
    fn gatherable_gate_decides_per_focused_entity() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow, TabGroup::new(0)))
            .id();
        let grouped_stop = app
            .world_mut()
            .spawn((TabIndex(0), ChildOf(window), InheritedVisibility::VISIBLE))
            .id();
        // Parentless root with no group ancestor (no `Node` root for
        // the F-38 materialization to claim): its stop is reachable
        // only through the polling/fallback engines.
        let plain_root = app.world_mut().spawn_empty().id();
        let ungrouped_stop = app
            .world_mut()
            .spawn((TabIndex(0), ChildOf(plain_root)))
            .id();
        // A modal group whose only stops are non-sequential/hidden:
        // from inside it upstream gathers nothing, so the visible
        // grouped stop elsewhere must not count for its focuses.
        let modal_container = app
            .world_mut()
            .spawn(TabGroup {
                order: 0,
                modal: true,
            })
            .id();
        let modal_skipped = app
            .world_mut()
            .spawn((TabIndex(-1), ChildOf(modal_container)))
            .id();
        let _modal_hidden = app
            .world_mut()
            .spawn((
                TabIndex(0),
                ChildOf(modal_container),
                InheritedVisibility::default(),
            ))
            .id();

        let mut state = SystemState::<TabGroupGatherable>::new(app.world_mut());
        let gate = state.get(app.world()).unwrap();
        assert!(
            gate.is_gatherable(),
            "a grouped visible stop exists somewhere (existential form)"
        );
        assert!(
            gate.is_gatherable_for(None),
            "no current focus: upstream lands on the first gathered stop"
        );
        assert!(
            gate.is_gatherable_for(Some(grouped_stop)),
            "focus with a group ancestor gathers (unchanged WP-22-1 shape)"
        );
        assert!(
            !gate.is_gatherable_for(Some(ungrouped_stop)),
            "focus without a group ancestor never gathers into a foreign group"
        );
        assert!(
            !gate.is_gatherable_for(Some(modal_skipped)),
            "modal gather with no visible sequential stop does not count outside stops"
        );

        // A visible stop inside the modal group flips only the modal focus.
        let modal_stop = app
            .world_mut()
            .spawn((
                TabIndex(0),
                ChildOf(modal_container),
                InheritedVisibility::VISIBLE,
            ))
            .id();
        let gate = state.get(app.world()).unwrap();
        assert!(
            !gate.is_gatherable_for(Some(modal_skipped)),
            "a skipped (TabIndex -1) focus inside the modal group does \
             not gather for itself (#351: upstream steps by position in \
             the gathered list, which excludes it)"
        );
        assert!(
            gate.is_gatherable_for(Some(modal_stop)),
            "focus inside the modal group gathers inside it"
        );
        assert!(
            !gate.is_gatherable_for(Some(ungrouped_stop)),
            "the ungrouped focus still does not gather"
        );
    }

    /// WP-25-3/F-38: the root `TabGroup` materializes on parentless
    /// UI root containers (not only on the primary window), so stops
    /// under them traverse through upstream's native gather. A root
    /// that is itself a sequential stop keeps no group (upstream
    /// excludes group entities from stops, so grouping it would drop
    /// the stop), and a host-chosen group on a root is preserved.
    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on the materialized root TabGroup and native navigation"
    )]
    fn parentless_root_group_materializes_and_gathers_natively() {
        use bevy::camera::visibility::Visibility;
        use bevy::input_focus::InputFocus;
        use bevy::input_focus::tab_navigation::{NavAction, TabNavigation};
        use bevy::ui::Node;

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::UiFoundationPlugin));
        let root = app
            .world_mut()
            .spawn((Node::default(), Visibility::Visible))
            .id();
        let first = app
            .world_mut()
            .spawn((TabIndex(0), ChildOf(root), InheritedVisibility::VISIBLE))
            .id();
        let second = app
            .world_mut()
            .spawn((TabIndex(1), ChildOf(root), InheritedVisibility::VISIBLE))
            .id();
        let leaf_stop_root = app.world_mut().spawn((Node::default(), TabIndex(0))).id();
        let host_root = app
            .world_mut()
            .spawn((
                Node::default(),
                TabGroup {
                    order: 7,
                    modal: true,
                },
            ))
            .id();
        app.update();
        app.update();

        let group = app.world().get::<TabGroup>(root).expect("root group");
        assert_eq!(
            group.order, 0,
            "materialized root group is TabGroup::new(0)"
        );
        assert!(!group.modal, "the materialized root group is non-modal");
        assert!(
            app.world().get::<TabGroup>(leaf_stop_root).is_none(),
            "a sequential stop root carries no group (upstream excludes groups from stops)"
        );
        let host_group = app.world().get::<TabGroup>(host_root).expect("host group");
        assert_eq!(host_group.order, 7, "host root group order survives");
        assert!(host_group.modal, "host root modal choice survives");

        // The native engine traverses the parentless root's stops.
        let mut nav_state = SystemState::<TabNavigation>::new(app.world_mut());
        let navigation = nav_state.get(app.world()).unwrap();
        assert_eq!(
            navigation.navigate(&InputFocus::from_entity(first), NavAction::Next),
            Ok(second),
            "Tab from the first parentless-root stop lands on the second natively"
        );
        assert_eq!(
            navigation.navigate(&InputFocus::from_entity(second), NavAction::Next),
            Ok(first),
            "native gather wraps within the parentless root"
        );

        let mut gate_state = SystemState::<TabGroupGatherable>::new(app.world_mut());
        assert!(
            gate_state
                .get(app.world())
                .unwrap()
                .is_gatherable_for(Some(first)),
            "the per-entity gate admits the materialized root's focuses"
        );
    }
}
